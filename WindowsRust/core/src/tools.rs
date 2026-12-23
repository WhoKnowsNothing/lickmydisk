use crate::{native::*, *};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    env,
    io::Read,
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn output(mut cmd: Command, cancel: &Cancel, seconds: u64, git: bool) -> Result<String> {
    cancel.check()?;
    let mut child = cmd
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let read = thread::spawn(move || {
        let mut s = Vec::new();
        stdout.take(16 * 1024 * 1024 + 1).read_to_end(&mut s)?;
        std::io::Result::Ok(s)
    });
    let errors = thread::spawn(move || std::io::copy(&mut { stderr }, &mut std::io::sink()));
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let data = read
                .join()
                .map_err(|_| anyhow::anyhow!("读取工具结果失败"))??;
            let err = errors
                .join()
                .map_err(|_| anyhow::anyhow!("读取工具状态失败"))??;
            ensure!(
                status.success() && (!git || err == 0) && data.len() <= 16 * 1024 * 1024,
                "工具未能完成核验或操作，返回代码 {}",
                status.code().unwrap_or(-1)
            );
            return Ok(String::from_utf8(data)?);
        }
        if cancel.stopped() || started.elapsed() > Duration::from_secs(seconds) {
            let _ = child.kill();
            let _ = child.wait();
            cancel.check()?;
            bail!("工具超时，请核对操作状态")
        }
        thread::sleep(Duration::from_millis(20));
    }
}
fn trusted(p: &Path) -> bool {
    p.is_absolute()
        && p.is_file()
        && p.ancestors()
            .all(|a| std::fs::symlink_metadata(a).is_ok_and(|m| !avoid(m.file_attributes())))
}
fn root(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn tracked(repo: &str, paths: &[&Item], cancel: &Cancel) -> Result<Vec<bool>> {
    let git = root("ProgramFiles")
        .context("找不到 Git")?
        .join(r"Git\cmd\git.exe");
    let index = Path::new(repo).join(r".git\index");
    ensure!(trusted(&git) && trusted(&index), "无法核对 Git 索引");
    let names = paths
        .iter()
        .map(|i| {
            Path::new(&i.path)
                .strip_prefix(repo)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut protected = vec![false; paths.len()];
    for others in [false, true] {
        let mut cmd = Command::new(&git);
        cmd.current_dir(repo);
        for (key, _) in env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                cmd.env_remove(key);
            }
        }
        cmd.env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "--no-optional-locks",
                "--no-pager",
                "--literal-pathspecs",
                "-c",
                "core.fsmonitor=false",
                "ls-files",
            ]);
        if others {
            cmd.args(["--others", "--exclude-standard"]);
        } else {
            cmd.arg("--cached");
        }
        cmd.args(["-z", "--"]);
        let subset = (0..paths.len())
            .filter(|&id| {
                !others
                    || (paths[id].kind == Kind::Project
                        && matches!(paths[id].title.to_ascii_lowercase().as_str(), "bin" | "obj"))
            })
            .collect::<Vec<_>>();
        if subset.is_empty() {
            continue;
        }
        cmd.args(subset.iter().map(|&id| &names[id]));
        let files = output(cmd, cancel, 6, true)?;
        for filename in files.split('\0').filter(|n| !n.is_empty()) {
            let lower = filename.to_lowercase();
            let mut matched = false;
            for &id in &subset {
                let name = names[id].to_lowercase();
                if lower == name
                    || lower
                        .strip_prefix(&name)
                        .is_some_and(|tail| tail.starts_with('/'))
                {
                    protected[id] = true;
                    matched = true;
                }
            }
            ensure!(matched, "无法核对 Git 路径");
        }
    }
    Ok(protected)
}
pub(crate) fn git_check(items: &mut [Item], cancel: &Cancel) -> Result<()> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (id, i) in items.iter().enumerate() {
        if i.selectable
            && let Some(repo) = &i.proof.repo
        {
            groups.entry(repo.clone()).or_default().push(id);
        }
    }
    for (repo, group) in groups {
        for ids in group.chunks(64) {
            cancel.check()?;
            let result = tracked(
                &repo,
                &ids.iter().map(|&id| &items[id]).collect::<Vec<_>>(),
                cancel,
            );
            cancel.check()?;
            for (n, &id) in ids.iter().enumerate() {
                match &result {
                    Ok(status) if status[n] => {
                        items[id].protect("存在 Git 跟踪或未被忽略的文件，已保护")
                    }
                    Err(_) => items[id].protect("无法完整核对 Git，已保护"),
                    _ => (),
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn recheck_git(item: &Item, cancel: &Cancel) -> Result<()> {
    if let Some(repo) = &item.proof.repo {
        ensure!(
            !tracked(repo, &[item], cancel).context("无法完整核对 Git，已保护")?[0],
            "存在 Git 跟踪或未被忽略的文件，已保护"
        );
    }
    Ok(())
}

fn executable(name: &str) -> Option<PathBuf> {
    let programs = root("ProgramFiles")?;
    let user = root("USERPROFILE")?;
    for dir in env::split_paths(&env::var_os("PATH")?) {
        let eq = |p: PathBuf| {
            p.to_string_lossy()
                .trim_end_matches('\\')
                .eq_ignore_ascii_case(dir.to_string_lossy().trim_end_matches('\\'))
        };
        let last = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let ok = match name {
            "python.exe" => last.starts_with("python"),
            "node.exe" => matches!(last.as_str(), "node" | "nodejs"),
            "dotnet.exe" => eq(programs.join("dotnet")),
            "uv.exe" => {
                eq(programs.join("uv"))
                    || eq(user.join(r".local\bin"))
                    || last == "scripts"
                        && dir.parent().is_some_and(|p| trusted(&p.join("python.exe")))
            }
            _ => false,
        };
        let file = dir.join(name);
        if ok && trusted(&file) {
            return Some(file);
        }
    }
    None
}

#[derive(Debug, PartialEq)]
pub(crate) struct Tool {
    pub label: &'static str,
    exe: PathBuf,
    script: Option<PathBuf>,
    ids: Vec<Id>,
    query: Vec<String>,
    clean: Vec<String>,
}
impl Tool {
    pub fn resolve(i: &Item) -> Option<Self> {
        let local = root("LOCALAPPDATA")?;
        let path = i.path.as_str();
        let at = |key: &str, normal: PathBuf| {
            let actual = env::var_os(key)
                .filter(|v| !v.is_empty())
                .map_or(normal, PathBuf::from);
            actual.is_absolute()
                && actual.parent().is_some()
                && absolute(&actual.to_string_lossy()).is_ok_and(|p| p.eq_ignore_ascii_case(path))
        };
        let mut script = None;
        let (label, exe, query, clean) = match i.title.as_str() {
            "uv" if at("UV_CACHE_DIR", local.join(r"uv\cache")) => (
                "uv cache prune",
                executable("uv.exe")?,
                vec!["cache", "dir", "--no-config", "--cache-dir", path],
                vec![
                    "cache",
                    "prune",
                    "--no-config",
                    "--offline",
                    "--cache-dir",
                    path,
                ],
            ),
            "pip" if at("PIP_CACHE_DIR", local.join(r"pip\Cache")) => (
                "pip cache purge",
                executable("python.exe")?,
                vec![
                    "-I",
                    "-m",
                    "pip",
                    "--isolated",
                    "--cache-dir",
                    path,
                    "cache",
                    "dir",
                ],
                vec![
                    "-I",
                    "-m",
                    "pip",
                    "--isolated",
                    "--disable-pip-version-check",
                    "--cache-dir",
                    path,
                    "cache",
                    "purge",
                ],
            ),
            "NuGet"
                if at(
                    "NUGET_PACKAGES",
                    root("USERPROFILE")?.join(r".nuget\packages"),
                ) =>
            {
                (
                    "dotnet nuget locals global-packages --clear",
                    executable("dotnet.exe")?,
                    vec![
                        "nuget",
                        "locals",
                        "global-packages",
                        "--list",
                        "--force-english-output",
                    ],
                    vec!["nuget", "locals", "global-packages", "--clear"],
                )
            }
            "npm"
                if at("NPM_CONFIG_CACHE", local.join("npm-cache"))
                    && Path::new(path).join("_cacache").is_dir() =>
            {
                let node = executable("node.exe")?;
                script = Some(node.parent()?.join(r"node_modules\npm\bin\npm-cli.js"));
                (
                    "npm cache clean --force",
                    node,
                    vec!["config", "get", "cache", "--cache", path, "--logs-max=0"],
                    vec![
                        "cache",
                        "clean",
                        "--force",
                        "--cache",
                        path,
                        "--logs-max=0",
                        "--offline",
                    ],
                )
            }
            "pnpm store"
                if local
                    .join(r"pnpm\store")
                    .to_string_lossy()
                    .eq_ignore_ascii_case(path) =>
            {
                let node = executable("node.exe");
                let mut roots = vec![root("APPDATA")?.join("npm")];
                if let Some(node) = &node {
                    roots.push(node.parent()?.to_owned());
                }
                // pnpm.mjs can fetch its runtime. Only use an installed program.
                let program = if let Some(native) = roots
                    .iter()
                    .map(|p| p.join(r"node_modules\pnpm\pnpm.exe"))
                    .find(|p| trusted(p))
                {
                    native
                } else {
                    script = Some(
                        roots
                            .iter()
                            .map(|p| p.join(r"node_modules\pnpm\bin\pnpm.cjs"))
                            .find(|p| trusted(p))?,
                    );
                    node?
                };
                (
                    "pnpm store prune",
                    program,
                    vec!["store", "path"],
                    vec!["store", "prune"],
                )
            }
            _ => return None,
        };
        let mut ids = vec![];
        for file in std::iter::once(&exe).chain(script.iter()) {
            if !trusted(file) || under(file.to_str()?, path) {
                return None;
            }
            ids.push(inspect(file.to_str()?).ok()?.0);
        }
        let args = |a: Vec<&str>| a.into_iter().map(str::to_owned).collect();
        Some(Self {
            label,
            exe,
            script,
            ids,
            query: args(query),
            clean: args(clean),
        })
    }
    fn invoke(&self, args: &[String], cancel: &Cancel) -> Result<String> {
        let mut cmd = Command::new(&self.exe);
        cmd.current_dir(
            root("SystemRoot")
                .context("系统目录不可用")?
                .join("System32"),
        );
        for key in [
            "NODE_OPTIONS",
            "NODE_PATH",
            "PYTHONPATH",
            "PYTHONHOME",
            "DOTNET_STARTUP_HOOKS",
            "DOTNET_ADDITIONAL_DEPS",
        ] {
            cmd.env_remove(key);
        }
        cmd.env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .env("UV_LOCK_TIMEOUT", "2")
            .env("NPM_CONFIG_UPDATE_NOTIFIER", "false")
            .args(self.script.iter())
            .args(args);
        output(cmd, cancel, 180, false)
    }
    pub fn run(&self, i: &Item, cancel: &Cancel, started: &mut bool) -> Result<()> {
        ensure!(
            Self::resolve(i).as_ref() == Some(self),
            "工具位置或身份已改变"
        );
        let mut pins = vec![];
        for (path, id) in std::iter::once(&self.exe)
            .chain(self.script.iter())
            .zip(&self.ids)
        {
            let f = pin(
                path.to_str().context("无效工具路径")?,
                false,
                None,
                false,
                false,
            )?;
            ensure!(identity(&f)? == *id, "工具身份已变化");
            pins.push(f);
        }
        let result = self.invoke(&self.query, cancel)?;
        let mut dir = result.trim();
        if i.title == "NuGet" {
            dir = dir.strip_prefix("global-packages:").unwrap_or(dir).trim();
        }
        ensure!(
            Path::new(dir).is_absolute() && !dir.contains(['\n', '\r']),
            "工具未报告有效缓存位置"
        );
        let mut actual = absolute(dir)?;
        if i.title == "pnpm store"
            && let Some((parent, version)) = actual.rsplit_once('\\')
            && version
                .strip_prefix('v')
                .is_some_and(|v| v.parse::<u32>().is_ok())
        {
            actual = parent.into();
        }
        ensure!(
            actual.eq_ignore_ascii_case(&i.path),
            "工具使用的目录与清单不一致"
        );
        cancel.check()?;
        *started = true;
        self.invoke(&self.clean, &Cancel::default())?;
        Ok(())
    }
}
