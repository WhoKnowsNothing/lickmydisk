use lmd_core::*;
use std::{
    env,
    fs::{self, FileTimes, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

fn fixture(root: &Path, rel: &str, length: usize) -> PathBuf {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, vec![0x5a; length]).unwrap();
    old(&p);
    p
}
fn old(p: &Path) {
    let time = SystemTime::now() - Duration::from_secs(90 * 86400);
    OpenOptions::new()
        .access_mode(0x100)
        .custom_flags(0x02000000)
        .open(p)
        .unwrap()
        .set_times(FileTimes::new().set_modified(time))
        .unwrap();
}
fn git(repo: &Path, args: &[&str]) {
    assert!(
        Command::new("git.exe")
            .current_dir(repo)
            .args(args)
            .status()
            .unwrap()
            .success()
    );
}
fn read(p: &Path) -> Report {
    scan(p.to_str().unwrap(), &Cancel::default(), |_| {}).unwrap()
}
fn find(r: &Report, name: &str) -> usize {
    r.items
        .iter()
        .position(|i| i.path.ends_with(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}
fn run(r: &Report, ids: &[usize]) -> Execution {
    execute(
        r,
        &ids.iter().copied().collect(),
        &Cancel::default(),
        |_| {},
    )
    .unwrap()
}
#[test]
fn isolated_cleanup() {
    if env::var_os("LMD_TEST_CHILD").is_none() {
        let dir = tempfile::tempdir().unwrap();
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "isolated_cleanup", "--nocapture"])
            .env("LMD_TEST_CHILD", "1")
            .env("LMD_HOME", dir.path().join("history"))
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let area = tempfile::tempdir().unwrap();
    let root = area.path().join("样本");
    let f = |name, len| fixture(&root, name, len);
    let mb = 1 << 20;
    for project in [
        "工程",
        "active",
        "stale",
        "replaced",
        "repo",
        "locked",
        "missing",
        "protected",
    ] {
        fixture(&root, &format!(r"{project}\package.json"), 0);
        fixture(&root, &format!(r"{project}\pnpm-lock.yaml"), 0);
        fixture(&root, &format!(r"{project}\node_modules\own"), mb);
        old(&root.join(project).join("node_modules"));
    }
    let common = f(r"工程\node_modules\common", mb * 2);
    f(r"other\Cargo.toml", 0);
    f(r"other\target\CACHEDIR.TAG", 0);
    fs::hard_link(&common, root.join(r"other\target\common")).unwrap();
    let outside = area.path().join("outside");
    fs::hard_link(f(r"other\target\outside", mb), &outside).unwrap();
    f(r"py\pyproject.toml", 0);
    f(r"py\uv.lock", 0);
    f(r"py\.venv\pyvenv.cfg", 4096);
    f(r"py\.venv\Lib\blob", mb);
    old(&root.join(r"py\.venv"));
    f(r"other\.ssh\key", mb);
    f(r"OneDrive\data", mb);
    f(r".ollama\models\part", mb);
    f(r"unrelated\bin\data", mb);
    f(r"protected\node_modules\.env", 10);
    f(r"repo\web.csproj", 0);
    f(r"repo\bin\Debug\sample.deps.json", 4096);
    f(r"repo\obj\project.assets.json", 4096);
    fs::write(root.join(r"repo\.gitignore"), "bin/\n").unwrap();
    let repo = root.join("repo");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-f", "node_modules/own"]);
    fs::write(root.join(r"active\node_modules\own"), vec![1; mb]).unwrap();
    let r = read(&root);
    let a = find(&r, r"工程\node_modules");
    let b = find(&r, r"other\target");
    let py = find(&r, r"py\.venv");
    let bin = find(&r, r"repo\bin");
    assert_eq!(r.allocated_bytes, r.categories.values().sum::<u64>());
    assert_eq!(r.items[a].estimate, Some(mb as u64));
    assert_eq!(r.items[b].estimate, Some(0));
    assert_eq!(r.plan(&Selection::from([a, b])).immediate, 3 * mb as u64);
    assert!(r.items[py].suggested);
    assert_eq!(r.items[py].estimate, Some(mb as u64 + 4096));
    assert!(!r.items[find(&r, r"active\node_modules")].suggested);
    assert!(!r.items[find(&r, r"repo\node_modules")].selectable);
    assert!(r.items[bin].selectable && !r.items[find(&r, r"repo\obj")].selectable);
    assert!(r.skipped >= 3 && r.items.iter().all(|i| !i.path.contains("unrelated")));
    assert_eq!(r.items[find(&r, r".ollama\models")].kind, Kind::Model);
    assert_eq!(save(&r).unwrap().len(), 1);
    for _ in 0..61 {
        save(&r).unwrap();
    }
    let history = save(&read(&root)).unwrap();
    assert_eq!(history.len(), 60);
    assert_eq!(history[0].categories, history.last().unwrap().categories);
    assert_eq!(save(&read(&repo)).unwrap().len(), 1);
    let (demo, _) = demo();
    assert!(execute(&demo, &demo.suggested(), &Cancel::default(), |_| {}).is_err());
    assert!(save(&demo).is_err());
    let stop = Cancel::default();
    stop.stop();
    assert!(scan(root.to_str().unwrap(), &stop, |_| {}).is_err());
    let reject = |name| {
        let id = find(&r, name);
        let result = run(&r, &[id]);
        assert_eq!(result.entries[0].status, Outcome::Skipped, "{result:?}");
        assert!(root.join(name).join("own").is_file());
    };
    let guard = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(root.join(r"locked\node_modules\own"))
        .unwrap();
    reject(r"locked\node_modules");
    drop(guard);
    f(r"stale\node_modules\new", 1024);
    reject(r"stale\node_modules");
    let replaced = root.join(r"replaced\node_modules");
    fs::rename(&replaced, root.join(r"replaced\previous")).unwrap();
    f(r"replaced\node_modules\own", mb);
    old(&replaced);
    reject(r"replaced\node_modules");
    fs::remove_file(root.join(r"missing\pnpm-lock.yaml")).unwrap();
    reject(r"missing\node_modules");
    reject(r"protected\node_modules");
    let result = run(&r, &[a, b, py, bin]);
    assert_eq!(result.completed, 4, "{result:?}");
    assert!(
        outside.is_file() && repo.join(r"node_modules\own").exists() && repo.join("obj").exists()
    );
    assert!(!common.exists() && !repo.join("bin").exists());
    assert_eq!(
        wake(&r.items[a].group).unwrap()[0].command(),
        Some("pnpm install --frozen-lockfile")
    );
    assert!(
        journal(None)
            .unwrap()
            .iter()
            .all(|e| e.status != Outcome::Started)
    );
    let active = root.join("active");
    let r = read(&root);
    let ids = r.hibernate(active.to_str().unwrap());
    assert_eq!(ids.len(), 1);
    assert_eq!(
        execute(&r, &ids, &Cancel::default(), |_| {})
            .unwrap()
            .completed,
        1
    );
    f(r"repo\sub\package.json", 0);
    f(r"repo\sub\node_modules\own", 8192);
    let r = read(&root);
    let id = find(&r, r"sub\node_modules");
    assert!(r.items[id].selectable);
    git(&repo, &["add", "-f", "sub/node_modules/own"]);
    assert_eq!(run(&r, &[id]).entries[0].status, Outcome::Skipped);
    assert!(repo.join(r"sub\node_modules\own").exists());
}
#[test]
fn cancellation_during_scan() {
    let area = tempfile::tempdir().unwrap();
    for n in 0..120 {
        fixture(area.path(), &format!(r"d{n}\item"), 16);
    }
    let c = Cancel::default();
    assert!(scan(area.path().to_str().unwrap(), &c, |_| c.stop()).is_err());
}
