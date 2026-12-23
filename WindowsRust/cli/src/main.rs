use anyhow::{Context, Result};
use lmd_core::*;
use std::{env, path::Path, process::ExitCode};

const HELP: &str = concat!(
    "lickmydisk ",
    env!("CARGO_PKG_VERSION"),
    r#"
lmd (scan|things|top) <folder> [--json]
lmd reclaim <folder> [--item <absolute-path> ...] [--yes] [--json]
lmd hibernate <project> [--yes] [--json]
lmd wake <project> [--json]
lmd journal [--json]
lmd --license
清理和休眠默认只预演。--yes 才执行，永久清除不能撤销。
Cleanup defaults to a preview. --yes executes the plan."#
);

fn usage() -> Result<u8> {
    println!("{HELP}");
    Ok(2)
}
fn main() -> ExitCode {
    let cancel = Cancel::default();
    let signal = cancel.clone();
    let result = ctrlc::set_handler(move || signal.stop())
        .map_err(anyhow::Error::from)
        .and_then(|_| run(&cancel));
    let code = match result {
        Ok(n) => n,
        Err(_) if cancel.stopped() => 130,
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    };
    ExitCode::from(code)
}
fn run(cancel: &Cancel) -> Result<u8> {
    let args = env::args_os()
        .skip(1)
        .map(|a| a.into_string().ok().context("参数包含不支持的字符"))
        .collect::<Result<Vec<_>>>()?;
    if args.is_empty() || args == ["--help"] {
        println!("{HELP}");
        return Ok(0);
    }
    if args == ["--license"] {
        print!("{LICENSE}");
        return Ok(0);
    }
    if args == ["--version"] {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    let cmd = args[0].as_str();
    if !matches!(
        cmd,
        "things" | "top" | "scan" | "reclaim" | "hibernate" | "journal" | "wake"
    ) {
        return usage();
    }
    let write = matches!(cmd, "reclaim" | "hibernate");
    let mut args = args.iter().skip(1);
    let root = if cmd == "journal" {
        ""
    } else {
        let Some(p) = args.next() else { return usage() };
        if p.starts_with("--") || p.trim().is_empty() {
            return usage();
        }
        p.as_str()
    };
    let (mut yes, mut json) = (false, false);
    let mut filters = vec![];
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--yes" if write && !yes => yes = true,
            "--json" if !json => json = true,
            "--item" if cmd == "reclaim" => {
                let Some(p) = args.next() else { return usage() };
                if !Path::new(p).is_absolute() {
                    return usage();
                }
                filters.push(absolute(p)?);
            }
            _ => return usage(),
        }
    }
    if matches!(cmd, "journal" | "wake") {
        let entries = if cmd == "wake" {
            wake(root)?
        } else {
            journal(None)?
        };
        if json {
            println!("{}", serde_json::to_string_pretty(&entries)?);
        } else {
            if entries.is_empty() {
                println!("暂无记录")
            }
            for e in entries {
                println!(
                    "{}  {}  {}  {}  {}",
                    e.at.format("%Y-%m-%d %H:%M"),
                    e.status_text,
                    e.action,
                    e.path,
                    e.message
                );
                if let Some(command) = e.command() {
                    println!("  在 {} 恢复  {command}", e.group);
                }
            }
        }
        return Ok(0);
    }
    let r = scan(root, cancel, |_| {})?;
    let ids = if cmd == "hibernate" {
        r.hibernate(&r.root)
    } else if filters.is_empty() {
        r.suggested()
    } else {
        filters
            .into_iter()
            .map(|path| {
                r.items
                    .iter()
                    .position(|i| i.selectable && i.path == path)
                    .with_context(|| format!("清单中没有此可操作路径，已取消整个计划  {path}"))
            })
            .collect::<Result<Selection>>()?
    };
    if yes {
        if ids.is_empty() {
            println!(
                "{}",
                if json {
                    r#"{"entries":[],"completed":0}"#
                } else {
                    "没有可执行的条目"
                }
            );
            return Ok(0);
        }
        let result = execute(&r, &ids, cancel, |_| {})?;
        if json {
            println!("{}", serde_json::to_string_pretty(&result)?);
        } else {
            for e in &result.entries {
                println!("{}  {}  {}", e.status_text, e.path, e.message);
            }
            println!(
                "完成 {}/{}，磁盘可用空间变化 {:+} B",
                result.completed,
                ids.len(),
                result.net_bytes
            );
        }
        return Ok(if result.stopped {
            130
        } else if result.completed == ids.len() {
            0
        } else {
            1
        });
    }
    if json {
        println!("{}", r.json(&ids)?);
    } else {
        println!(
            "{}    {}    {} 个文件    跳过 {} 项",
            r.root,
            size(r.allocated_bytes),
            r.files,
            r.skipped + r.denied
        );
        if cmd == "top" {
            for id in r.top(0).into_iter().take(25) {
                let n = &r.nodes[id];
                println!("{:>12}  {}", size(n.bytes), n.name);
            }
        }
        if cmd == "things" || write {
            for (id, i) in r.items.iter().enumerate() {
                if !write || ids.contains(&id) {
                    println!(
                        "{} {:>12}  {}  {}  {}",
                        if i.suggested { "*" } else { " " },
                        size(i.bytes),
                        i.action,
                        i.path,
                        i.warning.as_ref().unwrap_or(&i.reason)
                    );
                }
            }
            println!(
                "预演 {} 项 · 预计释放 {}",
                ids.len(),
                size(r.plan(&ids).immediate)
            );
        }
    }
    Ok(0)
}
