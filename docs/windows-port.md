# lickmydisk for Windows

**English** · [简体中文](windows-port.zh-CN.md) · [Home](../README.md)

**0.3.0 · Windows 11 x64 · Simplified Chinese UI**. Extract the portable ZIP and open `lickmydisk.exe`. The desktop application and `lmd.exe` run independently without .NET or administrator privileges. The local package is unsigned.

![Demo overview](images/windows/overview.png)

## Scan and review

1. Pick a local drive, removable disk or folder, or drop a folder into the window. Esc requests cancellation. **查看演示** opens a read-only sample.
2. Search by name or path within a category. Click a directory in the [treemap](images/windows/map.png) to drill into it, right-click for options and use Esc to go up. Select a bar or a point in the [timeline](images/windows/timeline.png) to compare adjacent scans of the same location.
3. In [Projects](images/windows/projects.png), **休眠…** replaces your selection with the rebuildable outputs of one project, including eligible recent projects. Automatic suggestions consider projects idle for at least 30 days and exclude recently modified outputs.
4. Open the [preview](images/windows/preview.png) via **清理预演**. Check paths, actions and recovery instructions. Click **清理…**, acknowledge any permanent removal, then click **确认清理**. Stopping prevents subsequent operations. Completed operations cannot be rolled back.
5. After a rescan, **清理记录** shows results, changes in free space and restore commands. Other disk activity affects measurements. Check the commands before running them in the project. They cannot restore unique files you stored in build folders.

`Ctrl+O` opens the folder picker, `F5` refreshes, `Ctrl++` and `Ctrl+-` zoom, `Ctrl+0` resets zoom. The save icon exports JSON. You can also start a scan with `.\lickmydisk.exe "D:\Work"`.

## Scope and safety

Execution is restricted to **local fixed NTFS drives**. Keep your only copy of any personal file outside build and cache directories.

| Type | Behavior |
| --- | --- |
| Project outputs | Permanent removal for eligible Node dependencies, standard Python virtual environments and caches, web build caches, Gradle project caches and Rust build artifacts. `bin` and `obj` also require build markers and Git ignore rules. |
| Tool caches | Use the verified uv, pip, npm, pnpm or NuGet command after checking the tool and its actual cache path. The command may prune unused files or clear a whole cache. Only NuGet requires an external `dotnet`. Unverified targets are informational or skipped. |
| Personal files and standalone models | Unchecked by default. The general threshold is 100 MB, or 20 MB for MSI, MSIX and ISO. Recycle Bin only, with zero immediate savings. Permanent deletion is never a fallback. |
| System, installed apps, virtual disks, shared model stores and image sequences | Show usage and guidance or open Windows Settings. No direct uninstall, virtual disk removal or browser history cleanup. |

Execution checks scope, volume, resolved paths, IDs, timestamps, lengths, project markers, Git, directory contents and file locks. The journal reports skipped targets. Git checks use the standard Git for Windows installation. Recognized sync folders, protected names, offline files and reparse points are skipped. Only link entries inside `node_modules` can be removed without following their targets. Custom sync locations may be unrecognized.

The app retains a temporary hard link while waiting for the Shell recycle receipt and NTFS link count. If interrupted, preserve any `.lmd-recover-*` file named in the journal and check both the original location and the Recycle Bin.

Visible hard links share the allocated total. A selection contributes savings for shared data only when it covers all actual links. Tool-managed savings can be unknown. Small files are grouped by folder, and dependency trees and caches appear as single entries.

The GUI retains the latest 60 category summaries per scope in `%LOCALAPPDATA%\lickmydisk\history.db`. If the new database does not exist, an existing `%LOCALAPPDATA%\SuckMyDisk\history.db` is used in place. Set `LMD_HOME` for a separate directory. `SMD_HOME` is also accepted. Demo and CLI scans do not append timeline points. Exported JSON and journal entries include paths.

## CLI

Run these examples from the extracted directory in PowerShell. Substitute the appropriate paths. All examples leave your files in place.

```powershell
.\lmd.exe --version
.\lmd.exe scan "D:\Work"
.\lmd.exe things "D:\Work" --json
.\lmd.exe top "D:\Work"
.\lmd.exe reclaim "D:\Work"
.\lmd.exe reclaim "D:\Work" --item "D:\Work\sample\node_modules"
.\lmd.exe hibernate "D:\Work\sample"
.\lmd.exe wake "D:\Work\sample"
.\lmd.exe journal --json
```

`reclaim` and `hibernate` preview by default. Only an explicit `--yes` executes. `reclaim` uses current suggestions unless you supply one or more `--item` values. Each must be an exact absolute path to a selectable entry. An unmatched path cancels the whole plan. `wake` prints restore hints. All commands accept `--json`. Scan and preview reports use Windows 0.2.0 schema 2. Exit codes are 0 for success, 1 for failure or skipped cleanup, 2 for invalid arguments and 130 for interruption.

## Build and verify

Install stable Rust MSVC x64, Visual Studio C++ Build Tools and the Windows SDK. Run Cargo inside [WindowsRust](../WindowsRust) to apply the workspace x64 and static CRT configuration. SQLite is linked into the programs. Packaging and package tests use the Python 3.10+ standard library. Git tests require Git for Windows.

```powershell
cd WindowsRust
cargo build --workspace --release --locked
.\target\x86_64-pc-windows-msvc\release\lickmydisk.exe --demo
cargo test --workspace --release --locked
cargo clippy --workspace --all-targets --release --locked -- -D warnings
python package.py
python tests/package_check.py artifacts/lickmydisk-0.3.0-windows-x64.zip
```

The packager uses `target/package`, checks the PE architecture, subsystem and CLR directory, verifies ZIP contents and writes `artifacts`. The desktop tests exercise Iced interactions and rendering against synthetic data and temporary files, including confirmation, cancellation, execution, history and restore hints. The package check uses a Windows desktop and the extracted EXE's built-in demo renderer. Pass `--screens new-folder` to keep its five PNGs.

```powershell
python tests/package_check.py artifacts/lickmydisk-0.3.0-windows-x64.zip --compare --cache --pnpm --recycle
```

Optional flags depend on locally available tools. `--compare` runs `..\Windows\artifacts\smd.exe` on the same fixture and excludes time, free space and ordering differences. `--cache` redirects uv, Python/pip, Node/npm and dotnet caches to temporary locations. `--pnpm` copies the native npm-installed pnpm program into a temporary profile and checks its isolated store. `--recycle` leaves one synthetic 20 MB ISO in the Windows Recycle Bin. The tests never empty the bin.

On the local NTFS fixture both versions reported 1,343 files, 281,059,328 allocated bytes and 4,198,400 bytes of suggested savings. Selecting the two linked project outputs together accounted for 3 MiB including 2 MiB shared. An additional 1 MiB with an outside link was excluded. Allocation units vary by volume.

## Source

[core](../WindowsRust/core/src) handles native enumeration, classification, hard links, SQLite, Git and cleanup. Each refresh walks the directory tree without MFT or USN access. [desktop](../WindowsRust/desktop/src) uses Iced, TinySkia, Microsoft YaHei UI and Segoe Fluent Icons. [cli](../WindowsRust/cli/src) shares the Rust core. [Windows](../Windows) and [scripts/windows](../scripts/windows) hold the reference and fallback implementation, independent of the Rust build.
