use crate::{native::*, rules::*, *};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File, OpenOptions},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use uuid::Uuid;

fn check_path(r: &Report, i: &Item) -> Result<Drive> {
    let path = &i.path;
    ensure!(
        absolute(path)? == *path
            && path != &r.root
            && Path::new(path).starts_with(&r.root)
            && i.proof.entry.id != [0; 16],
        "目标超出扫描范围或无法验证"
    );
    let drive = Drive::get(path)?;
    ensure!(
        drive.fixed && drive.format == "NTFS" && drive.serial == r.volume && r.volume.len() == 8,
        "仅允许在扫描时的本机 NTFS 固定磁盘执行"
    );
    let home = history::home()?;
    ensure!(!under(path, &home.to_string_lossy()), "数据目录受保护");
    for sensitive in [
        home,
        env::current_exe()?,
        env::current_dir()?,
        env::var_os("USERPROFILE").context("找不到用户目录")?.into(),
    ] {
        ensure!(
            !under(&sensitive.to_string_lossy(), path),
            "目标包含程序、工作目录或用户目录，已保护"
        );
    }
    ensure!(
        !matches!(zone(path, Kind::Other), Kind::System | Kind::App),
        "系统和应用目录受保护"
    );
    Ok(drive)
}
fn ancestors(i: &Item, cancel: &Cancel) -> Result<Vec<File>> {
    let mut pins = vec![];
    let mut repo = None;
    let mut parts: Vec<_> = Path::new(&i.path).ancestors().skip(1).collect();
    ensure!(
        !unsafe_name(&i.proof.entry.name),
        "路径中包含受保护的文件名"
    );
    while let Some(part) = parts.pop() {
        cancel.check()?;
        let p = part.to_str().context("路径编码无效")?;
        if let Some(name) = part.file_name() {
            ensure!(
                !unsafe_name(&name.to_string_lossy()),
                "路径中包含受保护的目录"
            );
            pins.push(pin(p, true, None, false, false)?);
        }
        match fs::symlink_metadata(extended(&join(p, ".git"))) {
            Ok(m) => {
                ensure!(
                    m.is_dir() && !avoid(m.file_attributes()),
                    "无法验证 Git 工作区"
                );
                repo = Some(p.to_owned());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    ensure!(repo == i.proof.repo, "Git 工作区已改变，请重新扫描");
    Ok(pins)
}

fn verify_project(r: &Report, i: &Item, cancel: &Cancel) -> Result<()> {
    let parent = Path::new(&i.path).parent().context("无法核实项目归属")?;
    ensure!(
        i.proof.owner.is_some()
            && parent.starts_with(&i.group)
            && zone(&i.path, Kind::Other) == Kind::Other,
        "无法确认项目归属"
    );
    let mut reader = Reader::default();
    let mut marks = 0;
    let mut seen_owner = false;
    for p in parent.ancestors() {
        if !p.starts_with(&r.root) {
            break;
        }
        let dir = p.to_str().context("无法核对项目路径")?;
        let mut here = 0;
        for e in reader.list(dir, cancel)? {
            if !e.avoided() && (!e.folder() || e.name.eq_ignore_ascii_case(".git")) {
                here |= mark(&e.name);
            }
        }
        if dir == i.group {
            seen_owner = here & PROJECTS != 0 || i.reason == "Python 虚拟环境" && here & LOCKS != 0;
        }
        if p == parent {
            marks = here;
        } else {
            marks |= here & LOCKS;
        }
        if here & GIT != 0
            || (seen_owner
                && !matches!(
                    i.title.to_ascii_lowercase().as_str(),
                    "node_modules"
                        | ".venv"
                        | "venv"
                        | ".next"
                        | ".nuxt"
                        | ".turbo"
                        | ".svelte-kit"
                        | ".parcel-cache"
                ))
        {
            break;
        }
    }
    ensure!(seen_owner, "项目标记已变化，请重新扫描");
    if i.reason == "Python 虚拟环境" {
        let cfg = fs::symlink_metadata(extended(&join(&i.path, "pyvenv.cfg")))?;
        ensure!(
            cfg.is_file()
                && !avoid(cfg.file_attributes())
                && venv(marks) == i.restore.as_deref()
                && matches!(i.title.to_ascii_lowercase().as_str(), ".venv" | "venv"),
            "虚拟环境标记或锁文件已改变"
        );
    } else {
        let (_, cmd, strong) = project(&i.title, marks).context("项目重建依据已改变")?;
        ensure!(
            cmd == i.restore.as_deref() && strong == i.proof.strong,
            "项目重建方式已改变"
        );
    }
    Ok(())
}

struct Tree {
    dirs: Vec<File>,
    files: Vec<(String, Entry)>,
    permanent: bool,
}
impl Tree {
    fn check(i: &Item, cancel: &Cancel) -> Result<Self> {
        let permanent = i.treatment == Treatment::Rebuild;
        let root = pin(&i.path, true, Some(&i.proof.entry), permanent, false)?;
        let mut tree = Self {
            dirs: vec![root],
            files: vec![],
            permanent,
        };
        let mut stack = vec![(i.path.clone(), 0)];
        let mut manifest = Manifest::default();
        let mut reader = Reader::default();
        let nuget = i.title == "NuGet" && i.treatment == Treatment::Managed;
        while let Some((dir, level)) = stack.pop() {
            cancel.check()?;
            let entries = reader.list(&dir, cancel)?;
            if nuget && level <= 2 {
                if level == 2 {
                    let names: Vec<_> = dir.rsplit('\\').take(2).collect();
                    let archive = format!("{}.{}.nupkg", names[1], names[0]);
                    ensure!(
                        entries
                            .iter()
                            .any(|e| !e.folder() && e.name.eq_ignore_ascii_case(&archive)),
                        "无法确认 NuGet 包结构，已保护"
                    );
                } else {
                    ensure!(
                        !entries.is_empty() && entries.iter().all(Entry::folder),
                        "NuGet 缓存混有非包文件，已保护"
                    );
                }
            }
            for mut e in entries {
                cancel.check()?;
                ensure!(!unsafe_name(&e.name), "路径中包含受保护的目录或文件");
                let allow_link = permanent
                    && i.title.eq_ignore_ascii_case("node_modules")
                    && e.link()
                    && e.attr & (0x440000 | 0x1000) == 0;
                ensure!(
                    e.id != [0; 16] && (!e.avoided() || allow_link),
                    "目录中存在受保护的链接或云文件"
                );
                let path = join(&dir, &e.name);
                if e.folder() && !e.link() {
                    e.refresh_dir(&path)?;
                }
                manifest.add(&dir, &e);
                if e.folder() && !e.link() {
                    tree.dirs
                        .push(pin(&path, true, Some(&e), permanent, false)?);
                    stack.push((path, level + 1));
                } else {
                    ensure!(!permanent || e.attr & 1 == 0, "包含只读文件");
                    ensure!(
                        !permanent
                            || !i.title.eq_ignore_ascii_case("__pycache__")
                            || e.name.to_ascii_lowercase().ends_with(".pyc"),
                        "包含非 Python 缓存文件"
                    );
                    drop(pin(&path, e.folder(), Some(&e), permanent, true)?);
                    tree.files.push((path, e));
                }
            }
        }
        ensure!(manifest == i.proof.contents, "目录内容已变化，请重新扫描");
        Ok(tree)
    }
    fn remove(self, removed: &mut usize) -> Result<()> {
        ensure!(self.permanent, "未授权的操作类型");
        for (path, e) in self.files {
            dispose(pin(&path, e.folder(), Some(&e), true, true)?)?;
            *removed += 1;
        }
        for dir in self.dirs.into_iter().rev() {
            dispose(dir)?;
            *removed += 1;
        }
        Ok(())
    }
    fn cache_result(&self, i: &Item) -> Result<String> {
        let mut stack = vec![i.path.clone()];
        let (mut count, mut bytes) = (0, 0);
        let mut reader = Reader::default();
        while let Some(dir) = stack.pop() {
            for e in reader.list(&dir, &Cancel::default())? {
                ensure!(!e.avoided() && !protected(&e.name), "受保护的目录");
                if e.folder() {
                    stack.push(join(&dir, &e.name))
                } else {
                    count += 1;
                    bytes += e.len;
                }
            }
        }
        if count == self.files.len() && bytes == i.logical {
            return Ok("工具已运行，缓存文件数和总大小未变化".into());
        }
        Ok(format!(
            "缓存文件 {} → {count}，逻辑大小 {} → {}",
            self.files.len(),
            size(i.logical),
            size(bytes)
        ))
    }
}
fn perform(
    r: &Report,
    i: &Item,
    cancel: &Cancel,
    started: &mut bool,
    removed: &mut usize,
) -> Result<(String, Option<i64>)> {
    check_path(r, i)?;
    let _parents = ancestors(i, cancel)?;
    let tree = if i.treatment == Treatment::Personal {
        drop(pin(&i.path, false, Some(&i.proof.entry), false, true)?);
        None
    } else {
        let tree = Tree::check(i, cancel)?;
        if i.treatment == Treatment::Rebuild {
            verify_project(r, i, cancel)?;
        }
        Some(tree)
    };
    tools::recheck_git(i, cancel)?;
    let before = check_path(r, i)?.free;
    cancel.check()?;
    let message = match (i.treatment, tree) {
        (Treatment::Rebuild, Some(tree)) => {
            *started = true;
            tree.remove(removed)?;
            "已移除可重建产物".into()
        }
        (Treatment::Managed, Some(mut tree)) => {
            tree.dirs.truncate(1);
            i.proof
                .tool
                .as_ref()
                .context("工具未经核实")?
                .run(i, cancel, started)?;
            tree.cache_result(i)
                .unwrap_or_else(|_| "工具已运行，无法完整核实剩余缓存".into())
        }
        (Treatment::Personal, None) => {
            *started = true;
            recycle::send(&i.path, &i.proof.entry)?;
            "可从 Windows 回收站还原".into()
        }
        _ => bail!("未授权的操作类型"),
    };
    let net = Drive::get(&r.root)
        .ok()
        .map(|d| d.free as i64 - before as i64);
    Ok((message, net))
}

pub fn execute(
    r: &Report,
    ids: &Selection,
    cancel: &Cancel,
    mut progress: impl FnMut(Progress),
) -> Result<Execution> {
    ensure!(
        !r.demo && !ids.is_empty() && r.picked(ids).count() == ids.len(),
        "只能执行本次扫描中明确选定的可操作条目"
    );
    let home = history::home()?;
    fs::create_dir_all(&home)?;
    let _lease = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(home.join("cleanup.lock"))
        .context("不能取得清理锁，请确认其他清理已结束")?;
    let initial = Drive::get(&r.root)?.free;
    let mut entries = vec![];
    let mut targets: Vec<_> = r.picked(ids).collect();
    targets.sort_by_key(|i| (i.treatment, &i.path));
    for i in targets {
        if cancel.stopped() {
            break;
        }
        progress(Progress {
            path: i.path.clone(),
            current: entries.len() + 1,
            count: ids.len(),
            ..Default::default()
        });
        let mut record = LogEntry {
            id: Uuid::new_v4(),
            at: now(),
            path: i.path.clone(),
            group: i.group.clone(),
            action: i.action.clone(),
            restore: i.restore.clone(),
            status: Outcome::Started,
            message: "操作尚未确认完成".into(),
            net_bytes: None,
            status_text: Outcome::Started.label().into(),
        };
        history::write(&record)?;
        let (mut started, mut removed) = (false, 0);
        match perform(r, i, cancel, &mut started, &mut removed) {
            Ok((msg, net)) => {
                record.status = Outcome::Done;
                record.message = msg;
                record.net_bytes = net;
            }
            Err(e) => {
                record.status = if removed > 0 {
                    Outcome::Partial
                } else if started {
                    Outcome::Failed
                } else {
                    Outcome::Skipped
                };
                record.message = format!("{e:#}");
            }
        }
        record.status_text = record.status.label().into();
        history::write(&record)?;
        entries.push(record);
    }
    Ok(Execution {
        completed: entries.iter().filter(|e| e.status == Outcome::Done).count(),
        stopped: entries.len() < ids.len(),
        entries,
        net_bytes: Drive::get(&r.root)?.free as i64 - initial as i64,
    })
}
