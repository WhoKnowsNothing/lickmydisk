<p align="center"><img src="docs/images/icon.png" width="108" alt="lickmydisk"></p>

# lickmydisk

[English](README.md) · **简体中文**

从占用空间最多的文件夹开始，看看哪些是可以重建的项目依赖，哪些是要自己决定是否保留的大文件。先预演，再按清单处理。

![Windows 概览，使用虚构数据](docs/images/windows/overview.png)

## 安装

**Windows 11 x64**　解压 `lickmydisk-0.3.0-windows-x64.zip`，双击 **`lickmydisk.exe`**。GUI 与命令行 `lmd.exe` 都可以单独运行，无需安装 .NET。点「查看演示」可以先熟悉界面，演示不会执行清理。

用 Rust MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK 在本地生成 EXE。打 ZIP 包另需 Python 3。

```powershell
cd WindowsRust
cargo build --workspace --release --locked
.\target\x86_64-pc-windows-msvc\release\lickmydisk.exe --demo
python package.py
```

便携包和校验文件在 `WindowsRust\artifacts`。详见 [Windows 使用、构建与验证](docs/windows-port.zh-CN.md)。

**macOS 15+**　SwiftUI 客户端和 Swift 包位于 `App` 和 `Packages/DiskCore`。在 Mac 上用 Xcode 26 和 XcodeGen 生成工程，详见[开发环境](CONTRIBUTING.zh-CN.md#开发环境)、[使用指南](docs/user-guide.zh-CN.md)和[架构说明](docs/architecture.zh-CN.md)。Windows 和 macOS 的功能、版本号及发布包独立。

## 在 Windows 上使用

- 将文件夹拖到窗口里，或选择一个盘。概览显示分类和占用，点「全盘」查看[方块图](docs/images/windows/map.png)，点「时间线」查看[历次变化](docs/images/windows/timeline.png)。
- 在[项目](docs/images/windows/projects.png)中点「休眠…」查看这个项目的可重建内容。清理后可以在记录中复制恢复命令。
- 打开[清理预演](docs/images/windows/preview.png)核对路径。项目产物和工具缓存会**永久清除**。个人大文件默认不选，只能送入回收站。

```powershell
.\lmd.exe things . --json
.\lmd.exe reclaim .
.\lmd.exe journal
```

清理和休眠默认只预演，命令行仅在明确提供 `--yes` 时执行。

## 项目

[贡献指南](CONTRIBUTING.zh-CN.md) · [安全报告](SECURITY.md) · [打包](docs/releasing.zh-CN.md) · [Logo 原图](branding/lickmydisk.png) · [MIT 许可](LICENSE)

基于 Kada Liao 的 [SuckMyDisk](https://github.com/kadaliao/suck-my-disk)。`WindowsRust` 是当前 Windows 版，`Windows` 保留 0.2.0 WPF 源码供对照。
