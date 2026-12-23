<p align="center"><img src="docs/images/icon.png" width="108" alt="lickmydisk"></p>

# lickmydisk

**English** · [简体中文](README.zh-CN.md)

Find what uses disk space, review rebuildable project dependencies and large personal files, and preview the effect of each selection before cleaning.

![Windows overview using sample data](docs/images/windows/overview.png)

## Install

**Windows 11 x64** · Extract `lickmydisk-0.3.0-windows-x64.zip` and open **`lickmydisk.exe`**. Both the desktop app and `lmd.exe` run independently without .NET. The Windows interface is in Simplified Chinese. Choose **查看演示** for a read-only tour.

Build locally with Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Packaging the ZIP also uses Python 3.

```powershell
cd WindowsRust
cargo build --workspace --release --locked
.\target\x86_64-pc-windows-msvc\release\lickmydisk.exe --demo
python package.py
```

The ZIP and checksums are in `WindowsRust\artifacts`. See the [Windows guide, build and verification instructions](docs/windows-port.md).

**macOS 15+** · The SwiftUI client and Swift package live in `App` and `Packages/DiskCore`. Build on a Mac with Xcode 26 and XcodeGen. See the [development setup](CONTRIBUTING.md), [macOS guide](docs/user-guide.md) and [architecture](docs/architecture.md). The two platforms have separate feature sets, versions and packages.

## Using Windows

- Drop a folder or pick a drive. Explore the [treemap](docs/images/windows/map.png) and compare previous scans in the [timeline](docs/images/windows/timeline.png).
- In [Projects](docs/images/windows/projects.png), hibernate a project to review the outputs it can rebuild. Copy restore commands from the journal.
- Review the paths in the [preview](docs/images/windows/preview.png). Removing project outputs and tool caches is **permanent**. Personal files start unchecked and can only go to the Recycle Bin.

```powershell
.\lmd.exe things . --json
.\lmd.exe reclaim .
.\lmd.exe journal
```

Cleanup and hibernation are previews by default. The CLI only executes with an explicit `--yes`.

## Project

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Packaging](docs/releasing.md) · [Logo](branding/lickmydisk.png) · [MIT license](LICENSE)

Based on [SuckMyDisk](https://github.com/kadaliao/suck-my-disk) by Kada Liao. `WindowsRust` is the current Windows implementation. `Windows` holds the WPF 0.2.0 reference sources.
