use crate::{
    native::{Entry, absolute, under},
    *,
};
use std::{collections::HashMap, env, path::Path};
pub(crate) type Marks = u32;
pub(crate) const GIT: Marks = 1;
const NODE: Marks = 2;
const PYTHON: Marks = 4;
const RUST: Marks = 8;
const MAVEN: Marks = 16;
const GRADLE: Marks = 32;
const DOTNET: Marks = 64;
const OTHER: Marks = 128;
const PNPM: Marks = 256;
const BUN: Marks = 512;
const YARN: Marks = 1024;
const NPM: Marks = 2048;
const UV: Marks = 4096;
const POETRY: Marks = 8192;
pub(crate) const ENV: Marks = 16384;
pub(crate) const PROJECTS: Marks = 255;
pub(crate) const LOCKS: Marks = PNPM | BUN | YARN | NPM | UV | POETRY;
pub(crate) fn mark(name: &str) -> Marks {
    match name.to_ascii_lowercase().as_str() {
        ".git" => GIT,
        "package.json" => NODE,
        "pyproject.toml" | "setup.py" | "requirements.txt" => PYTHON,
        "cargo.toml" => RUST,
        "pom.xml" => MAVEN,
        "build.gradle" | "build.gradle.kts" => GRADLE,
        "go.mod" | "cmakelists.txt" | "package.swift" | "pubspec.yaml" => OTHER,
        "pnpm-lock.yaml" => PNPM,
        "bun.lock" | "bun.lockb" => BUN,
        "yarn.lock" => YARN,
        "package-lock.json" => NPM,
        "uv.lock" => UV,
        "poetry.lock" => POETRY,
        "pyvenv.cfg" => ENV,
        n if matches!(ext(n), "csproj" | "fsproj" | "vbproj" | "vcxproj") => DOTNET,
        _ => 0,
    }
}
fn ext(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, x)| x)
}
pub(crate) fn frame(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, suf)| {
        stem.len() >= 4
            && stem.ends_with(|c: char| c.is_ascii_digit())
            && matches!(
                suf.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "exr" | "webp"
            )
    })
}
pub(crate) fn protected(name: &str) -> bool {
    let n = name.trim_end_matches([' ', '.']).to_ascii_lowercase();
    matches!(
        n.as_str(),
        ".ssh"
            | ".gnupg"
            | ".aws"
            | ".azure"
            | ".git"
            | "$recycle.bin"
            | "system volume information"
            | "onedrive"
            | "dropbox"
            | "google drive"
            | "icloud drive"
            | "icloudrive"
            | "icloudphotos"
            | "baidusyncdisk"
            | ".kube"
    ) || n.starts_with("onedrive - ")
}
pub(crate) fn unsafe_name(name: &str) -> bool {
    name.trim().is_empty()
        || name.contains([':', '/', '\\', '\0'])
        || name.ends_with([' ', '.'])
        || protected(name)
        || matches!(
            name.to_ascii_lowercase().as_str(),
            ".hg" | ".svn" | ".env" | "id_rsa" | ".codex" | ".claude"
        )
}
pub(crate) fn zone(path: &str, parent: Kind) -> Kind {
    use Kind::*;
    if parent != Other {
        return parent;
    }
    let p = path[2..].to_ascii_lowercase();
    match p.split('\\').nth(1).unwrap_or_default() {
        "windows" => return System,
        "program files" | "program files (x86)" => return App,
        "programdata" => return Data,
        _ => (),
    }
    if p.split('\\').any(|s| s == "appdata") && !under(path, &env::temp_dir().to_string_lossy()) {
        Data
    } else {
        Other
    }
}

pub(crate) struct Roots(HashMap<String, &'static str>);
impl Roots {
    pub fn new() -> Self {
        Self(
            [
                "OLLAMA_MODELS",
                "HF_HUB_CACHE",
                "HUGGINGFACE_HUB_CACHE",
                "MODELSCOPE_CACHE",
                "UV_CACHE_DIR",
                "PIP_CACHE_DIR",
                "NUGET_PACKAGES",
                "NPM_CONFIG_CACHE",
                "YARN_CACHE_FOLDER",
            ]
            .into_iter()
            .filter_map(|k| {
                let s = env::var(k).ok()?;
                if !Path::new(&s).is_absolute() {
                    return None;
                }
                Some((absolute(&s).ok()?.to_lowercase(), k))
            })
            .collect(),
        )
    }
    fn managed(&self, path: &str) -> Option<(Kind, &'static str)> {
        use Kind::*;
        let p = path.to_lowercase();
        let n = p.rsplit('\\').next()?;
        let result = match self.0.get(&p).copied().unwrap_or_default() {
            "OLLAMA_MODELS" => (Model, "Ollama"),
            "HF_HUB_CACHE" | "HUGGINGFACE_HUB_CACHE" => (Model, "Hugging Face"),
            "MODELSCOPE_CACHE" => (Model, "ModelScope"),
            "NUGET_PACKAGES" => (Cache, "NuGet"),
            "UV_CACHE_DIR" => (Cache, "uv"),
            "PIP_CACHE_DIR" => (Cache, "pip"),
            "NPM_CONFIG_CACHE" => (Cache, "npm"),
            "YARN_CACHE_FOLDER" => (Cache, "Yarn"),
            _ if n == "npm-cache" => (Cache, "npm"),
            _ if n == ".pnpm-store" => (Cache, "pnpm store"),
            _ => [
                (r"\.ollama\models", Model, "Ollama"),
                (r"\.lmstudio\models", Model, "LM Studio"),
                (r"\huggingface\hub", Model, "Hugging Face"),
                (r"\modelscope\hub", Model, "ModelScope"),
                (r"\.npm\_cacache", Cache, "npm"),
                (r"\pnpm\store", Cache, "pnpm store"),
                (r"\.nuget\packages", Cache, "NuGet"),
                (r"\.gradle\caches", Cache, "Gradle"),
                (r"\.cargo\registry", Cache, "Cargo"),
                (r"\.bun\install\cache", Cache, "Bun"),
                (r"\yarn\cache", Cache, "Yarn"),
                (r"\pip\cache", Cache, "pip"),
                (r"\.cache\pip", Cache, "pip"),
                (r"\uv\cache", Cache, "uv"),
                (r"\.cache\uv", Cache, "uv"),
                (r"\.cache\puppeteer", Cache, "Puppeteer"),
                (r"\microsoft\visualstudio\packages", Cache, "Visual Studio"),
            ]
            .into_iter()
            .find(|(s, _, _)| p.ends_with(s))
            .map(|(_, k, t)| (k, t))?,
        };
        Some(result)
    }
    pub fn directory(
        &self,
        path: &str,
        zone: Kind,
        marks: Marks,
        owner: Option<usize>,
        s: &Snapshot,
    ) -> Option<Item> {
        if matches!(zone, Kind::System | Kind::App) {
            return None;
        }
        if let Some((kind, title)) = self.managed(path) {
            let reason = if kind == Kind::Model {
                "模型仓库可能包含共享权重，建议通过模型管理器逐项管理。"
            } else {
                "由工具管理的下载及构建缓存。未引用的部分由工具判定，未计入可释放量。"
            };
            return Some(Item {
                path: path.into(),
                kind,
                title: title.into(),
                group: title.into(),
                reason: reason.into(),
                treatment: Treatment::Managed,
                ..Default::default()
            });
        }
        if zone != Kind::Other {
            return None;
        }
        let id = owner?;
        let name = path.rsplit('\\').next()?;
        let (reason, cmd, strong) = project(name, marks)?;
        Some(Item {
            path: path.into(),
            title: name.into(),
            group: s.path(id),
            kind: Kind::Project,
            treatment: Treatment::Rebuild,
            reason: reason.into(),
            restore: cmd.map(str::to_owned),
            proof: Evidence {
                strong,
                owner,
                ..Default::default()
            },
            ..Default::default()
        })
    }
}
pub(crate) fn venv(m: Marks) -> Option<&'static str> {
    if m & UV != 0 {
        Some("uv sync")
    } else if m & POETRY != 0 {
        Some("poetry install")
    } else {
        None
    }
}
pub(crate) fn project(name: &str, m: Marks) -> Option<(&'static str, Option<&'static str>, bool)> {
    let has = |flag| m & flag != 0;
    Some(match name.to_ascii_lowercase().as_str() {
        "node_modules" if has(NODE) => {
            let cmd = if has(PNPM) {
                "pnpm install --frozen-lockfile"
            } else if has(BUN) {
                "bun install"
            } else if has(YARN) {
                "yarn install"
            } else if has(NPM) {
                "npm ci"
            } else {
                return Some((
                    "没有发现锁文件，重装版本可能不同",
                    Some("npm install"),
                    false,
                ));
            };
            ("可按项目锁文件重新安装依赖", Some(cmd), true)
        }
        "target" if has(RUST | MAVEN) => (
            "编译产物，可由源码重新构建",
            Some(if has(RUST) {
                "cargo build"
            } else {
                "mvn package"
            }),
            has(RUST),
        ),
        "bin" | "obj" if has(DOTNET) => (
            ".NET 构建输出，请确认没有自行保存的文件",
            Some("dotnet build"),
            false,
        ),
        ".next" | ".nuxt" | ".turbo" | ".svelte-kit" | ".parcel-cache" if has(NODE) => (
            "前端构建缓存",
            Some(if has(PNPM) {
                "pnpm run build"
            } else {
                "npm run build"
            }),
            true,
        ),
        "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" => {
            ("Python 缓存，运行相关工具后会自动重建", None, true)
        }
        ".gradle" if has(GRADLE) => ("Gradle 项目缓存", Some(r".\gradlew.bat build"), true),
        _ => return None,
    })
}
pub(crate) fn file(path: String, e: &Entry, zone: Kind) -> Option<Item> {
    let n = e.name.to_ascii_lowercase();
    let extension = ext(&n);
    let disk = matches!(extension, "vhdx" | "vhd" | "vmdk" | "vdi" | "qcow2");
    let model = matches!(extension, "gguf" | "safetensors" | "onnx" | "pt" | "ckpt");
    let threshold = if matches!(extension, "msi" | "msix" | "iso") {
        20_000_000
    } else {
        100_000_000
    };
    if e.len < threshold
        || (!disk && zone != Kind::Other)
        || matches!(zone, Kind::System | Kind::App)
        || matches!(
            n.as_str(),
            "pagefile.sys" | "hiberfil.sys" | "swapfile.sys" | "memory.dmp"
        )
    {
        return None;
    }
    let group = if disk {
        "虚拟磁盘"
    } else if model {
        "独立模型权重"
    } else {
        match extension {
            "msi" | "msix" | "iso" | "exe" => "程序与磁盘映像",
            "mp4" | "mov" | "avi" | "mkv" | "webm" => "视频",
            "zip" | "7z" | "tar" | "gz" | "rar" => "压缩包",
            _ => "其他大文件",
        }
    };
    Some(Item {
        path,
        title: e.name.clone(),
        group: group.into(),
        kind: if model { Kind::Model } else { Kind::Large },
        treatment: if disk {
            Treatment::Guide
        } else {
            Treatment::Personal
        },
        reason: if disk {
            "虚拟磁盘可能包含 WSL、Docker 或虚拟机数据，请在所属工具中管理。"
        } else {
            "个人文件。移入回收站不会立即腾出空间。"
        }
        .into(),
        ..Default::default()
    })
}
pub(crate) fn restrict(i: &mut Item, fixed_ntfs: bool) -> Option<&'static str> {
    use Treatment::*;
    if !fixed_ntfs || i.proof.entry.id == [0; 16] {
        return Some("此磁盘只支持分析");
    }
    if i.uncertain {
        return Some("目录中有未核实的内容，已保护");
    }
    if matches!(i.kind, Kind::System | Kind::App | Kind::Data)
        || matches!(zone(&i.path, Kind::Other), Kind::System | Kind::App)
    {
        return Some("系统与安装目录受保护");
    }
    match i.treatment {
        Rebuild => {
            if i.proof.owner.is_none() {
                return Some("无法确认项目归属");
            }
            let n = i.title.to_ascii_lowercase();
            if matches!(n.as_str(), "target" | "bin" | "obj") {
                if !i.proof.build {
                    return Some("未发现可核实的构建标记，已保护");
                }
                if n != "target" && i.proof.repo.is_none() {
                    return Some("需要 Git 忽略规则才能确认此构建目录");
                }
            } else if !i.proof.strong {
                return Some("没有充分的重建依据，已保护");
            }
            if i.reason == "Python 虚拟环境" && !matches!(n.as_str(), ".venv" | "venv") {
                return Some("非标准虚拟环境，已保护");
            }
        }
        Managed => {
            if i.kind != Kind::Cache {
                return Some("请通过模型管理器管理共享权重");
            }
            i.proof.tool = tools::Tool::resolve(i);
            if i.proof.tool.is_none() {
                return Some("未核实工具和缓存位置，请在对应工具中管理");
            }
        }
        Personal if !matches!(i.kind, Kind::Large | Kind::Model) => return Some("个人数据受保护"),
        _ => (),
    }
    None
}
