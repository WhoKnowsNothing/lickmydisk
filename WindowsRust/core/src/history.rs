use crate::*;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf, time::Duration};

pub(crate) fn home() -> Result<PathBuf> {
    let base = ["LMD_HOME", "SMD_HOME"]
        .into_iter()
        .find_map(|key| env::var_os(key).filter(|s| !s.is_empty()))
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("LOCALAPPDATA").map(|p| {
                let local = PathBuf::from(p);
                let current = local.join("lickmydisk");
                let legacy = local.join("SuckMyDisk");
                if !current.join("history.db").exists() && legacy.join("history.db").is_file() {
                    legacy
                } else {
                    current
                }
            })
        })
        .context("找不到本地数据目录")?;
    Ok(std::path::absolute(base)?)
}
fn database() -> Result<Connection> {
    let root = home()?;
    fs::create_dir_all(&root)?;
    let db = Connection::open(root.join("history.db"))?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS snapshots (id INTEGER PRIMARY KEY, scope TEXT, data TEXT);
        CREATE INDEX IF NOT EXISTS by_scope ON snapshots(scope,id);
        CREATE TABLE IF NOT EXISTS journal(id TEXT PRIMARY KEY,data TEXT NOT NULL);",
    )?;
    Ok(db)
}
pub fn save(r: &Report) -> Result<Vec<Point>> {
    ensure!(!r.demo, "演示不写入历史");
    let scope = format!(
        "{:X}",
        Sha256::digest(format!("{}|{}", r.volume, &r.root[2..]))
    );
    let mut db = database()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let point = Point {
        at: r.at,
        free: r.free,
        total: r.total,
        categories: r.categories.clone(),
    };
    tx.execute(
        "INSERT INTO snapshots(scope,data) VALUES(?1,?2)",
        params![scope, serde_json::to_string(&point)?],
    )?;
    tx.execute("DELETE FROM snapshots WHERE scope=?1 AND id NOT IN (SELECT id FROM snapshots WHERE scope=?1 ORDER BY id DESC LIMIT 60)",[&scope])?;
    let mut points = vec![];
    {
        let mut stmt = tx.prepare("SELECT data FROM snapshots WHERE scope=?1 ORDER BY id")?;
        for record in stmt.query_map([scope], |row| row.get::<_, String>(0))? {
            points.push(serde_json::from_str(&record?)?);
        }
    }
    tx.commit()?;
    Ok(points)
}

// The SQLite payload uses numeric status codes. The CLI serializes names.
const STATUS: [Outcome; 5] = [
    Outcome::Started,
    Outcome::Done,
    Outcome::Skipped,
    Outcome::Failed,
    Outcome::Partial,
];
pub(crate) fn write(log: &LogEntry) -> Result<()> {
    let mut data = serde_json::to_value(log)?;
    data["Status"] = serde_json::json!(log.status as u8);
    database()?.execute(
        "INSERT OR REPLACE INTO journal(id,data) VALUES(?1,?2)",
        params![log.id.to_string(), data.to_string()],
    )?;
    Ok(())
}
pub fn journal(group: Option<&str>) -> Result<Vec<LogEntry>> {
    let db = database()?;
    let mut stmt = db.prepare("SELECT data FROM journal ORDER BY rowid DESC")?;
    let mut entries = vec![];
    for record in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let mut value: serde_json::Value = serde_json::from_str(&record?)?;
        if let Some(n) = value["Status"].as_u64() {
            value["Status"] =
                serde_json::to_value(STATUS.get(n as usize).context("操作状态未知")?)?;
        }
        let mut entry: LogEntry = serde_json::from_value(value)?;
        entry.status_text = entry.status.label().into();
        if group.is_none_or(|p| entry.group.eq_ignore_ascii_case(p)) {
            entries.push(entry);
        }
        if entries.len() == 200 {
            break;
        }
    }
    Ok(entries)
}
pub fn wake(group: &str) -> Result<Vec<LogEntry>> {
    let mut seen = std::collections::HashSet::new();
    Ok(journal(Some(&absolute(group)?))?
        .into_iter()
        .filter(|e| e.command().is_some() && seen.insert((e.path.clone(), e.restore.clone())))
        .collect())
}
