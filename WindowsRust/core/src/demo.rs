use crate::*;
use Kind::*;
use Treatment::*;

pub fn demo() -> (Report, Vec<Point>) {
    let mut s = Snapshot::new(
        r"D:\".into(),
        Drive {
            serial: "Demo".into(),
            format: "NTFS".into(),
            total: 995_000_000_000,
            free: 61_400_000_000,
            ..Default::default()
        },
        true,
    );
    for (path, kind, gb, action, command, days) in [
        (
            r"workspace\pixel-forge\target",
            Project,
            18.4,
            Rebuild,
            "cargo build",
            74,
        ),
        (
            r"workspace\pixel-forge\node_modules",
            Project,
            1.3,
            Rebuild,
            "pnpm install --frozen-lockfile",
            74,
        ),
        (
            r"workspace\pixel-forge\.next",
            Project,
            0.62,
            Rebuild,
            "pnpm run build",
            74,
        ),
        (
            r"workspace\comfy-workflows\.venv",
            Project,
            4.6,
            Rebuild,
            "uv sync",
            9,
        ),
        (
            r"workspace\storyboard-ai\node_modules",
            Project,
            2.9,
            Rebuild,
            "pnpm install --frozen-lockfile",
            2,
        ),
        (
            r"workspace\storyboard-ai\.next",
            Project,
            0.5,
            Rebuild,
            "pnpm run build",
            2,
        ),
        (
            r"workspace\voice-clone-lab\.venv",
            Project,
            8.58,
            Rebuild,
            "uv sync",
            46,
        ),
        (r"workspace\promo-video\frames", Media, 21.6, Guide, "", 0),
        (r"workspace\intro\render", Media, 11.3, Guide, "", 0),
        (r"Development\uv\cache", Cache, 31.5, Managed, "uv", 0),
        (
            r"Development\pnpm\store",
            Cache,
            28.1,
            Managed,
            "pnpm store",
            0,
        ),
        (
            r"Development\.nuget\packages",
            Cache,
            24.1,
            Managed,
            "NuGet",
            0,
        ),
        (r"Models\Ollama", Model, 30.7, Guide, "", 0),
        (r"Models\Hugging Face", Model, 27.1, Guide, "", 0),
        (r"Models\LM Studio", Model, 15.6, Guide, "", 0),
        (r"Downloads\archive-2026.7z", Large, 39.1, Personal, "", 0),
        (r"Downloads\scene-01.mov", Large, 24.6, Personal, "", 0),
        (r"Downloads\Studio.iso", Large, 15.3, Personal, "", 0),
        (r"Program Files\Visual Studio", App, 54.2, Guide, "", 0),
        (r"Program Files\Blender", App, 7.8, Guide, "", 0),
        (r"Program Files\Unity", App, 26.8, Guide, "", 0),
        (r"AppData\Local\Video Studio", Data, 73., Guide, "", 0),
        (r"AppData\Local\Browser", Data, 27., Guide, "", 0),
        (r"Windows\System32", System, 32.5, Guide, "", 0),
        (r"Windows\WinSxS", System, 19.2, Guide, "", 0),
        (r"Pictures\Films", Other, 122., Guide, "", 0),
        (r"Pictures\Travel", Other, 98., Guide, "", 0),
        (r"Documents\Assets", Other, 128., Guide, "", 0),
    ] {
        let bytes = (gb * 1e9) as u64;
        let mut id = 0;
        for part in path.split('\\') {
            id = s.nodes[id]
                .children
                .iter()
                .copied()
                .find(|&c| s.nodes[c].name == part)
                .unwrap_or_else(|| s.add(id, part.into(), true, Other));
            s.nodes[id].bytes += bytes;
            s.nodes[id].logical += bytes;
        }
        s.nodes[id].kind = kind;
        s.nodes[id].folder = kind != Large;
        *s.categories.entry(kind).or_default() += bytes;
        s.nodes[0].bytes += bytes;
        s.nodes[0].logical += bytes;
        let reason = match kind {
            Project => "可通过项目锁文件或源码重新构建",
            Media => "编号图片序列，保留原始素材。",
            Cache => "工具管理的共享缓存，实际释放量由工具决定。",
            Model => "模型仓库包含共享权重，请通过模型管理器管理。",
            Large => "个人文件。移入回收站不会立即腾出空间。",
            _ => continue,
        };
        let mut item = Item {
            path: s.path(id),
            kind,
            group: if kind == Project {
                s.path(s.nodes[id].parent.unwrap())
            } else {
                kind.label().into()
            },
            title: if kind == Cache {
                command.into()
            } else {
                s.nodes[id].name.clone()
            },
            reason: reason.into(),
            treatment: action,
            restore: (kind == Project).then(|| command.to_owned()),
            idle_days: (days > 0).then_some(days),
            warning: (days > 0 && days < 7).then(|| "近 7 天有改动，未预选".into()),
            bytes,
            logical: bytes,
            suggested: days >= 30,
            estimate: match action {
                Rebuild => Some(bytes),
                Managed => None,
                _ => Some(0),
            },
            ..Default::default()
        };
        item.action();
        s.assign(id, item);
    }
    s.allocated_bytes = s.nodes[0].bytes;
    s.logical_bytes = s.nodes[0].logical;
    let history = (0..12)
        .map(|d| {
            let categories: Categories = s
                .categories
                .iter()
                .map(|(&k, &v)| (k, (v as f64 * (1. - (11 - d) as f64 * 0.013)) as u64))
                .collect();
            Point {
                at: s.at - chrono::Duration::days(11 - d),
                free: s.free + s.allocated_bytes - categories.values().sum::<u64>(),
                total: s.total,
                categories,
            }
        })
        .collect();
    (Report(s), history)
}
