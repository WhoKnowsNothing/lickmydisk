use crate::{native::*, rules::*, *};
use anyhow::{Result, ensure};
use std::{
    collections::HashMap,
    fs,
    os::windows::fs::MetadataExt,
    path::Path,
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

struct Job {
    path: String,
    node: usize,
    owner: Option<usize>,
    inherited: Marks,
    repo: Option<String>,
    estimate: bool,
}
#[derive(Default)]
struct Ledger {
    seen: HashMap<Id, (usize, u64)>,
    duplicates: HashMap<Id, Vec<usize>>,
    shared: HashMap<Id, (u32, u64, Vec<usize>)>,
}
impl Ledger {
    fn account(&mut self, s: &mut Snapshot, node: usize, e: &Entry) {
        let n = &mut s.nodes[node];
        n.latest = n.latest.max(e.modified);
        n.logical += e.len;
        if e.allocation < 0 {
            s.unknown_sizes += 1;
            n.partial = true;
            return;
        }
        let size = e.allocation as u64;
        if size == 0 {
            return;
        }
        n.referenced += size;
        if e.id == [0; 16] {
            n.bytes += size
        } else if let Some(&(first, _)) = self.seen.get(&e.id) {
            self.duplicates
                .entry(e.id)
                .or_insert_with(|| vec![first])
                .push(node);
        } else {
            self.seen.insert(e.id, (node, size));
            n.bytes += size;
        }
        if let Some(id) = n.item {
            let i = &mut s.items[id];
            if i.treatment == Treatment::Rebuild {
                match e.links {
                    Some(1) if e.id != [0; 16] && s.format == "NTFS" => i.proof.known += size,
                    Some(count) if count > 1 && e.id != [0; 16] && s.format == "NTFS" => {
                        self.shared
                            .entry(e.id)
                            .or_insert_with(|| (count, size, vec![]))
                            .2
                            .push(id);
                    }
                    _ => i.uncertain = true,
                }
            }
        }
    }
    fn finish(self, s: &mut Snapshot, cancel: &Cancel) -> Result<()> {
        for (id, nodes) in self.duplicates {
            cancel.check()?;
            let (first, size) = self.seen[&id];
            s.nodes[first].bytes -= size;
            let count = nodes.len() as u64;
            for &node in &nodes {
                s.nodes[node].bytes += size / count;
            }
            if !size.is_multiple_of(count) {
                let &min = nodes.iter().min_by_key(|&&id| s.path(id)).unwrap();
                s.nodes[min].bytes += size % count;
            }
        }
        for (_, (links, size, ids)) in self.shared {
            if ids.len() != links as usize {
                continue;
            }
            let ids: Selection = ids.into_iter().collect();
            if ids.len() == 1 {
                s.items[*ids.first().unwrap()].proof.known += size
            } else {
                s.shared.push((size, ids));
            }
        }
        Ok(())
    }
}

pub fn scan(path: &str, cancel: &Cancel, mut progress: impl FnMut(Progress)) -> Result<Report> {
    cancel.check()?;
    let root = absolute(path)?;
    let drive = Drive::get(&root)?;
    let mut repo = None;
    for part in std::path::Path::new(&root).ancestors() {
        let p = part.to_str().unwrap();
        let name = part
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        ensure!(
            !protected(name) && !avoid(fs::symlink_metadata(extended(p))?.file_attributes()),
            "该目录受保护，或包含链接与云端占位文件"
        );
        if repo.is_none() && fs::symlink_metadata(extended(&join(p, ".git"))).is_ok() {
            repo = Some(p.to_owned());
        }
    }
    ensure!(Path::new(&extended(&root)).is_dir(), "找不到扫描目录");
    let mut s = Snapshot::new(root.clone(), drive, false);
    s.nodes[0].kind = zone(&root, Kind::Other);
    let roots = Roots::new();
    let mut ledger = Ledger::default();
    let mut jobs = vec![Job {
        path: root,
        node: 0,
        repo,
        owner: None,
        inherited: 0,
        estimate: false,
    }];
    let mut last = Instant::now() - Duration::from_secs(1);
    let workers = thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(2, 6));
    // Workers only read the filesystem. A single reducer owns all indices and
    // ledger updates. Bound in-flight directories to keep cancellation prompt.
    let (tx, rx) = mpsc::channel::<Job>();
    let rx = Mutex::new(rx);
    thread::scope(|scope| -> Result<()> {
        let (done, results) = mpsc::channel();
        for _ in 0..workers {
            let rx = &rx;
            let done = done.clone();
            scope.spawn(move || {
                let mut reader = Reader::default();
                loop {
                    let Ok(job) = rx.lock().unwrap().recv() else {
                        break;
                    };
                    let mut entries = reader.list(&job.path, cancel);
                    if let Ok(es) = &mut entries {
                        for e in es {
                            if cancel.stopped() {
                                break;
                            }
                            e.verify_size(&job.path, job.estimate);
                        }
                    }
                    if done.send((job, entries)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(done);
        let tx = tx;
        let mut active = 0;
        loop {
            cancel.check()?;
            while active < workers * 2 {
                let Some(job) = jobs.pop() else { break };
                if last.elapsed() >= Duration::from_millis(140) {
                    progress(Progress {
                        path: job.path.clone(),
                        files: s.files,
                        directories: s.directories,
                        skipped: s.skipped + s.denied,
                        ..Default::default()
                    });
                    last = Instant::now();
                }
                cancel.check()?;
                tx.send(job).map_err(|_| anyhow::anyhow!("扫描已中止"))?;
                active += 1;
            }
            if active == 0 {
                break;
            }
            let (job, entries) = results.recv()?;
            cancel.check()?;
            active -= 1;
            s.directories += 1;
            match entries {
                Ok(entries) => visit(&mut s, &mut ledger, &roots, &mut jobs, job, entries, cancel)?,
                Err(_) => {
                    s.nodes[job.node].partial = true;
                    s.denied += 1;
                }
            }
        }
        Ok(())
    })?;
    ensure!(s.directories > s.denied, "无法访问这个目录，请换一个位置");
    progress(Progress {
        path: s.root.clone(),
        files: s.files,
        directories: s.directories,
        skipped: s.skipped + s.denied,
        finalizing: true,
        ..Default::default()
    });
    ledger.finish(&mut s, cancel)?;
    aggregate(&mut s, cancel)?;
    tools::git_check(&mut s.items, cancel)?;
    for i in &mut s.items {
        cancel.check()?;
        if i.selectable
            && let Some(reason) = restrict(i, s.fixed && s.format == "NTFS")
        {
            i.protect(reason);
        }
        i.action();
    }
    reorder(&mut s);
    Ok(Report(s))
}

fn visit(
    s: &mut Snapshot,
    ledger: &mut Ledger,
    roots: &Roots,
    jobs: &mut Vec<Job>,
    job: Job,
    mut entries: Vec<Entry>,
    cancel: &Cancel,
) -> Result<()> {
    let Job {
        path,
        node,
        mut repo,
        mut owner,
        inherited,
        estimate,
    } = job;
    let folded = s.nodes[node].item;
    let mut marks = 0;
    let mut frames = 0;
    let mut frame_bytes = 0;
    let mut children = 0;
    for e in &mut entries {
        cancel.check()?;
        if let Some(id) = folded {
            let i = &mut s.items[id];
            if e.folder()
                && !e.avoided()
                && !protected(&e.name)
                && e.refresh_dir(&join(&path, &e.name)).is_err()
            {
                s.nodes[node].partial = true;
            }
            i.proof.contents.add(&path, e);
            if !e.folder() && !e.avoided() && !i.proof.build {
                i.proof.build = match i.title.to_ascii_lowercase().as_str() {
                    "target" => {
                        path == i.path
                            && matches!(e.name.as_str(), "CACHEDIR.TAG" | ".rustc_info.json")
                    }
                    "bin" => e.name.to_ascii_lowercase().ends_with(".deps.json"),
                    "obj" => path == i.path && e.name == "project.assets.json",
                    _ => false,
                };
            }
            if e.link() && i.title.eq_ignore_ascii_case("node_modules") && !protected(&e.name) {
                s.skipped += 1;
                continue;
            }
        }
        if e.name.eq_ignore_ascii_case(".git") {
            marks |= GIT;
            if folded.is_some() {
                s.nodes[node].partial = true;
            }
            s.skipped += 1;
            continue;
        }
        if e.avoided() || e.folder() && protected(&e.name) {
            s.nodes[node].partial = true;
            s.skipped += 1;
            continue;
        }
        if e.folder() {
            children += 1;
            if folded.is_some() {
                jobs.push(Job {
                    path: join(&path, &e.name),
                    node,
                    owner,
                    inherited: 0,
                    repo: None,
                    estimate,
                });
            }
        } else {
            s.files += 1;
            if folded.is_some() {
                ledger.account(s, node, e);
            } else {
                marks |= mark(&e.name);
                if frame(&e.name) {
                    frames += 1;
                    frame_bytes += e.len
                }
            }
        }
    }
    if folded.is_some() {
        return Ok(());
    }
    let locks = if marks & GIT != 0 {
        repo = Some(path.clone());
        0
    } else {
        inherited & LOCKS
    };
    let kind = s.nodes[node].kind;
    let env = marks & ENV != 0 && marks & GIT == 0 && node != 0 && kind == Kind::Other;
    if env {
        let group = owner.or(s.nodes[node].parent).unwrap();
        let restore = venv(locks);
        let n = &s.nodes[node];
        let mut entry = Entry {
            name: n.name.clone(),
            id: n.identity,
            modified: n.latest,
            attr: 16,
            ..Default::default()
        };
        let title = n.name.clone();
        if entry.refresh_dir(&path).is_err() {
            s.nodes[node].partial = true;
        }
        s.nodes[node].latest = entry.modified;
        s.assign(
            node,
            Item {
                path: path.clone(),
                title,
                group: s.path(group),
                kind: Kind::Project,
                treatment: Treatment::Rebuild,
                reason: "Python 虚拟环境".into(),
                restore: restore.map(str::to_owned),
                proof: Evidence {
                    entry,
                    strong: restore.is_some(),
                    owner: Some(group),
                    repo: repo.clone(),
                    ..Default::default()
                },
                ..Default::default()
            },
        );
    } else if frames >= 300 && frame_bytes >= 50_000_000 && children == 0 && kind == Kind::Other {
        s.assign(
            node,
            Item {
                path: path.clone(),
                title: s.nodes[node].name.clone(),
                group: "图片序列".into(),
                kind: Kind::Media,
                reason: format!("发现 {frames} 张编号图片，尚未核实成片，保留原始素材。"),
                ..Default::default()
            },
        );
    }
    if marks & PROJECTS != 0 {
        owner = Some(node);
    }
    for e in &mut entries {
        cancel.check()?;
        if e.avoided() || e.name.eq_ignore_ascii_case(".git") || e.folder() && protected(&e.name) {
            continue;
        }
        if env {
            let id = s.nodes[node].item.unwrap();
            if e.folder() && e.refresh_dir(&join(&path, &e.name)).is_err() {
                s.nodes[node].partial = true;
            }
            s.items[id].proof.contents.add(&path, e);
            if e.folder() {
                jobs.push(Job {
                    path: join(&path, &e.name),
                    node,
                    owner,
                    inherited: 0,
                    repo: None,
                    estimate: true,
                });
            } else {
                e.verify_size(&path, true);
                ledger.account(s, node, e);
            }
        } else if e.folder() {
            let sub = join(&path, &e.name);
            let kind = zone(&sub, kind);
            let child = s.add(node, e.name.clone(), true, kind);
            s.nodes[child].latest = e.modified;
            s.nodes[child].identity = e.id;
            let mut estimate = false;
            if let Some(mut i) = roots.directory(&sub, kind, marks | locks, owner, s) {
                estimate = i.treatment == Treatment::Rebuild;
                if e.refresh_dir(&sub).is_err() {
                    s.nodes[child].partial = true;
                }
                s.nodes[child].latest = e.modified;
                i.proof.entry = e.clone();
                i.proof.repo = repo.clone();
                s.assign(child, i);
            }
            jobs.push(Job {
                path: sub,
                node: child,
                owner,
                inherited: marks | locks,
                repo: repo.clone(),
                estimate,
            });
        } else {
            let target = if e.len >= 1_048_576 {
                let child = s.add(node, e.name.clone(), false, s.nodes[node].kind);
                if let Some(mut i) = file(join(&path, &e.name), e, s.nodes[node].kind) {
                    i.proof.entry = e.clone();
                    i.proof.repo = repo.clone();
                    s.assign(child, i);
                }
                child
            } else {
                node
            };
            ledger.account(s, target, e);
            s.nodes[node].source = s.nodes[node].source.max(e.modified);
        }
    }
    Ok(())
}

fn age_days(at: &Time, modified: i64) -> i64 {
    // FILETIME counts 100 ns intervals from 1601-01-01 UTC.
    let ticks = 116_444_736_000_000_000
        + at.timestamp() * 10_000_000
        + i64::from(at.timestamp_subsec_nanos() / 100);
    (ticks.saturating_sub(modified) / 864_000_000_000).max(0)
}

fn aggregate(s: &mut Snapshot, cancel: &Cancel) -> Result<()> {
    for id in (0..s.nodes.len()).rev() {
        cancel.check()?;
        let (head, tail) = s.nodes.split_at_mut(id + 1);
        let n = &mut head[id];
        if n.bytes > 0 {
            *s.categories.entry(n.kind).or_default() += n.bytes;
        }
        for &child in &n.children {
            let c = &tail[child - id - 1];
            n.bytes += c.bytes;
            n.logical += c.logical;
            n.referenced += c.referenced;
            n.latest = n.latest.max(c.latest);
            n.partial |= c.partial;
            if c.item.is_none() {
                n.source = n.source.max(c.source)
            }
        }
        if let Some(ii) = n.item {
            if n.logical == 0 && n.referenced == 0 {
                n.item = None;
                continue;
            }
            let i = &mut s.items[ii];
            i.bytes = n.referenced;
            i.logical = n.logical;
            i.uncertain |= n.partial;
            let known = i.proof.known;
            i.estimate = match i.treatment {
                Treatment::Rebuild if i.uncertain && known == 0 => None,
                Treatment::Rebuild => Some(known),
                Treatment::Managed => None,
                _ => Some(0),
            };
            if i.uncertain {
                i.warning = Some("部分内容无法核实，仅统计已确认的空间".into());
            } else if i.treatment == Treatment::Rebuild {
                i.warning = if n.latest == 0 || age_days(&s.at, n.latest) < 7 {
                    Some("近 7 天有改动或时间未知，未预选")
                } else if !i.proof.strong {
                    Some("需手动确认重建条件")
                } else if known < i.bytes {
                    Some("包含共享文件，单独移除可能无法释放空间")
                } else {
                    None
                }
                .map(str::to_owned);
            }
        }
    }
    s.allocated_bytes = s.nodes[0].bytes;
    s.logical_bytes = s.nodes[0].logical;
    for i in &mut s.items {
        if i.treatment == Treatment::Rebuild
            && let Some(id) = i.proof.owner
        {
            let time = s.nodes[id].source;
            i.idle_days = (time > 0).then(|| age_days(&s.at, time));
            i.suggested = i.proof.strong
                && i.idle_days >= Some(30)
                && i.warning.is_none()
                && i.estimate > Some(0);
        }
    }
    Ok(())
}

fn reorder(s: &mut Snapshot) {
    let mut order: Vec<_> = std::mem::take(&mut s.items)
        .into_iter()
        .enumerate()
        .filter(|(_, i)| i.logical > 0 || i.bytes > 0)
        .collect();
    order.sort_by(|(_, a), (_, b)| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    let mut remap = HashMap::new();
    for (old, i) in order {
        remap.insert(old, s.items.len());
        s.items.push(i);
    }
    for n in &mut s.nodes {
        n.item = n.item.and_then(|id| remap.get(&id).copied());
    }
    s.shared.retain_mut(|(_, group)| {
        if group
            .iter()
            .any(|id| !remap.contains_key(id) || !s.items[remap[id]].selectable)
        {
            return false;
        }
        *group = group.iter().map(|id| remap[id]).collect();
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_changes_at_the_exact_filetime_boundary() {
        let modified = 116_444_736_000_000_000 + 1_234_567;
        for days in [7, 30, 90] {
            let at = chrono::DateTime::from_timestamp(days * 86_400, 123_456_700)
                .unwrap()
                .fixed_offset();
            assert_eq!(age_days(&at, modified + 1), days - 1);
            assert_eq!(age_days(&at, modified), days);
            assert_eq!(age_days(&at, modified - 1), days);
        }
    }
}
