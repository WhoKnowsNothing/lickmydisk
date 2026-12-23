use crate::{
    native::{Entry, Manifest},
    tools::Tool,
};
use chrono::{DateTime, FixedOffset, Local};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Deref,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub type Time = DateTime<FixedOffset>;
pub type Selection = BTreeSet<usize>;
pub type Categories = BTreeMap<Kind, u64>;
pub(crate) fn now() -> Time {
    Local::now().fixed_offset()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize, Default)]
pub enum Kind {
    Project,
    Media,
    Cache,
    Model,
    Large,
    App,
    Data,
    System,
    #[default]
    Other,
}
impl Kind {
    pub const ALL: [Self; 9] = [
        Self::Project,
        Self::Media,
        Self::Cache,
        Self::Model,
        Self::Large,
        Self::App,
        Self::Data,
        Self::System,
        Self::Other,
    ];
    pub fn label(self) -> &'static str {
        [
            "项目",
            "作品",
            "开发缓存",
            "模型",
            "大文件",
            "应用",
            "应用数据",
            "系统",
            "其他",
        ][self as usize]
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Default)]
pub enum Treatment {
    Rebuild,
    Managed,
    Personal,
    #[default]
    Guide,
}

#[derive(Default, Debug)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub folder: bool,
    pub bytes: u64,
    pub logical: u64,
    pub kind: Kind,
    pub partial: bool,
    pub children: Vec<usize>,
    pub item: Option<usize>,
    pub(crate) referenced: u64,
    pub(crate) latest: i64,
    pub(crate) source: i64,
    pub(crate) identity: [u8; 16],
}

#[derive(Debug, Default)]
pub(crate) struct Evidence {
    pub entry: Entry,
    pub contents: Manifest,
    pub build: bool,
    pub strong: bool,
    pub owner: Option<usize>,
    pub repo: Option<String>,
    pub known: u64,
    pub tool: Option<Tool>,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub path: String,
    pub title: String,
    pub group: String,
    pub kind: Kind,
    pub treatment: Treatment,
    pub reason: String,
    pub restore: Option<String>,
    pub warning: Option<String>,
    pub idle_days: Option<i64>,
    pub bytes: u64,
    pub logical: u64,
    pub estimate: Option<u64>,
    pub suggested: bool,
    pub selectable: bool,
    pub action: String,
    pub uncertain: bool,
    #[serde(skip)]
    pub(crate) proof: Evidence,
}
impl Item {
    pub(crate) fn action(&mut self) {
        self.selectable = self.treatment != Treatment::Guide;
        self.action = match self.treatment {
            Treatment::Rebuild => "永久清除",
            Treatment::Personal => "移入回收站",
            Treatment::Managed => self.proof.tool.as_ref().map_or("工具管理", |t| t.label),
            Treatment::Guide => "仅指引",
        }
        .into();
    }
    pub(crate) fn protect(&mut self, why: &str) {
        self.treatment = Treatment::Guide;
        self.warning = Some(why.into());
        self.suggested = false;
        self.estimate = Some(0);
        self.action();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Point {
    pub at: Time,
    pub free: u64,
    pub total: u64,
    pub categories: Categories,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub immediate: u64,
    pub recycled: u64,
    pub unknown: usize,
    pub additional: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub root: String,
    pub volume: String,
    pub format: String,
    pub at: Time,
    pub total: u64,
    pub free: u64,
    pub files: u64,
    pub directories: u64,
    pub skipped: u64,
    pub denied: u64,
    pub unknown_sizes: u64,
    pub demo: bool,
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
    pub read_only: bool,
    pub categories: Categories,
    pub items: Vec<Item>,
    #[serde(skip)]
    pub nodes: Vec<Node>,
    #[serde(skip)]
    pub(crate) shared: Vec<(u64, Selection)>,
    #[serde(skip)]
    pub(crate) fixed: bool,
}
// Only a live scan can produce a report. The view is immutable and JSON has no execution path.
#[derive(Debug)]
pub struct Report(pub(crate) Snapshot);
impl Deref for Report {
    type Target = Snapshot;
    fn deref(&self) -> &Snapshot {
        &self.0
    }
}
impl Snapshot {
    pub(crate) fn new(root: String, drive: crate::Drive, demo: bool) -> Self {
        Self {
            nodes: vec![Node {
                name: root.clone(),
                folder: true,
                ..Default::default()
            }],
            root,
            volume: drive.serial,
            format: drive.format,
            at: now(),
            total: drive.total,
            free: drive.free,
            files: 0,
            directories: 0,
            skipped: 0,
            denied: 0,
            unknown_sizes: 0,
            demo,
            allocated_bytes: 0,
            logical_bytes: 0,
            read_only: demo,
            categories: BTreeMap::new(),
            items: vec![],
            shared: vec![],
            fixed: drive.fixed,
        }
    }
    pub(crate) fn add(&mut self, parent: usize, name: String, folder: bool, kind: Kind) -> usize {
        let idx = self.nodes.len();
        self.nodes.push(Node {
            parent: Some(parent),
            name,
            folder,
            kind,
            ..Default::default()
        });
        self.nodes[parent].children.push(idx);
        idx
    }
    pub(crate) fn assign(&mut self, node: usize, mut item: Item) {
        self.nodes[node].kind = item.kind;
        self.nodes[node].item = Some(self.items.len());
        item.action();
        self.items.push(item);
    }
    pub fn path(&self, mut id: usize) -> String {
        let mut parts = vec![];
        while let Some(parent) = self.nodes[id].parent {
            parts.push(self.nodes[id].name.as_str());
            id = parent;
        }
        parts.reverse();
        if parts.is_empty() {
            self.root.clone()
        } else {
            crate::native::join(&self.root, &parts.join("\\"))
        }
    }
    pub fn suggested(&self) -> Selection {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(id, i)| (i.selectable && i.suggested).then_some(id))
            .collect()
    }
    pub fn hibernate(&self, group: &str) -> Selection {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(id, i)| {
                (i.kind == Kind::Project
                    && i.treatment == Treatment::Rebuild
                    && i.group.eq_ignore_ascii_case(group))
                .then_some(id)
            })
            .collect()
    }
    pub fn picked<'a>(&'a self, ids: &'a Selection) -> impl Iterator<Item = &'a Item> {
        ids.iter()
            .filter_map(|&id| self.items.get(id))
            .filter(|i| i.selectable)
    }
    pub fn plan(&self, ids: &Selection) -> Estimate {
        let mut est = Estimate::default();
        for i in self.picked(ids) {
            est.immediate += i.estimate.unwrap_or(0);
            if i.treatment == Treatment::Personal {
                est.recycled += i.bytes;
            }
            if i.uncertain || i.estimate.is_none() {
                est.unknown += 1;
            }
        }
        for (bytes, group) in &self.shared {
            if group.is_subset(ids) {
                est.additional += bytes;
            }
        }
        est.immediate += est.additional;
        est
    }
    pub fn top(&self, id: usize) -> Vec<usize> {
        let mut children = self.nodes[id].children.clone();
        children.sort_by_key(|&x| std::cmp::Reverse(self.nodes[x].bytes));
        children
    }
    pub fn json(&self, ids: &Selection) -> serde_json::Result<String> {
        let top=self.top(0).into_iter().take(100).map(|id|{
            let n=&self.nodes[id];
            json!({"name":n.name,"bytes":n.bytes,"logical":n.logical,"folder":n.folder,"partial":n.partial})
        }).collect::<Vec<_>>();
        serde_json::to_string_pretty(&json!({"schema":2,"preview":true,"report":self,
            "selected":self.picked(ids).map(|i|&i.path).collect::<Vec<_>>(),"estimate":self.plan(ids),"top":top}))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed)
    }
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub(crate) fn check(&self) -> anyhow::Result<()> {
        anyhow::ensure!(!self.stopped(), "已停止");
        Ok(())
    }
}
#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub path: String,
    pub files: u64,
    pub directories: u64,
    pub skipped: u64,
    pub finalizing: bool,
    pub current: usize,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Started,
    Done,
    Skipped,
    Failed,
    Partial,
}
impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Started => "结果待核实",
            Self::Done => "已完成",
            Self::Skipped => "已跳过",
            Self::Partial => "部分完成",
            Self::Failed => "失败",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LogEntry {
    pub id: uuid::Uuid,
    pub at: Time,
    pub path: String,
    pub group: String,
    pub action: String,
    pub restore: Option<String>,
    pub status: Outcome,
    pub message: String,
    pub net_bytes: Option<i64>,
    #[serde(default)]
    pub status_text: String,
}
impl LogEntry {
    pub fn command(&self) -> Option<&str> {
        matches!(
            self.status,
            Outcome::Started | Outcome::Done | Outcome::Partial
        )
        .then_some(self.restore.as_deref())
        .flatten()
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Execution {
    pub entries: Vec<LogEntry>,
    pub stopped: bool,
    pub net_bytes: i64,
    pub completed: usize,
}

pub fn units(bytes: u64) -> (String, &'static str) {
    let mut n = bytes as f64;
    for suffix in ["B", "KB", "MB", "GB", "TB", "PB"] {
        if n < 1000. || suffix == "PB" {
            let s = if n < 100. {
                format!("{n:.1}")
            } else {
                format!("{n:.0}")
            };
            return (s.trim_end_matches(".0").to_owned(), suffix);
        }
        n /= 1000.;
    }
    unreachable!()
}
pub fn size(bytes: u64) -> String {
    let (n, u) = units(bytes);
    format!("{n} {u}")
}
