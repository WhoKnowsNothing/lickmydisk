# lickmydisk Windows 版

[English](windows-port.md) · **简体中文** · [项目首页](../README.zh-CN.md)

**0.3.0 · Windows 11 x64 · 中文界面**　解压便携包，双击 `lickmydisk.exe`。桌面程序和 `lmd.exe` 都可单独使用，无需安装 .NET 或以管理员身份运行。本地包未签名。

![演示概览](images/windows/overview.png)

## 从扫描到清理

1. 选择本地盘、移动盘或文件夹，也可以拖入文件夹。扫描显示进度，可按 Esc 停止。「查看演示」只使用虚构数据，无法执行清理。
2. 在分类页搜索名称或路径。在[全盘方块图](images/windows/map.png)中点目录下钻，右键查看路径和操作，Esc 返回上层。[时间线](images/windows/timeline.png)支持点选柱形或折线，比较同一位置两次相邻扫描的变化。
3. 在[项目](images/windows/projects.png)中点「休眠…」，清单会替换为该项目能重建的产物，包含符合条件的近期项目。自动建议仅考虑沉睡至少 30 天、近期没有改动的产物。另可从分类手动勾选。
4. 打开[清理预演](images/windows/preview.png)，核对每个路径、处理方式和恢复提示。点「清理…」，涉及永久清除时需勾选不可撤销提示，再点「确认清理」。停止只取消后续操作，已完成的部分不会回滚。
5. 操作结束后程序重新扫描。到「清理记录」查看状态、可用空间变化和可复制的恢复命令。其他程序同时读写会影响实测值。恢复命令需自行核对、在对应项目中运行，无法恢复自存文件。

`Ctrl+O` 选文件夹，`F5` 刷新，`Ctrl++` 和 `Ctrl+-` 缩放，`Ctrl+0` 复原。右上角保存按钮导出 JSON。命令行传入目录也可启动扫描，例如 `.\lickmydisk.exe "D:\Work"`。

## 处理范围

只在**本机固定 NTFS 盘**执行清理。扫描识别依赖于目录结构和项目标记。请勿在可重建目录中存放唯一副本。

| 对象 | 处理方式 |
| --- | --- |
| 项目产物 | 永久清除有重建依据的 Node 依赖、标准 Python 虚拟环境及缓存、前端构建缓存、Gradle 项目缓存和 Rust 构建产物等。`bin`、`obj` 还要求构建标记和 Git 忽略规则。 |
| 开发缓存 | 核对工具身份和具体缓存目录后，交给 uv、pip、npm、pnpm 或 NuGet 的清理命令。工具可能只移除未用文件，也可能清空整个缓存。NuGet 使用可选的外部 `dotnet`。工具缺失或无法核实时只提供指引或跳过。 |
| 个人大文件、独立模型 | 默认不选。一般文件从 100 MB 起，MSI、MSIX、ISO 从 20 MB 起。仅移入 Windows 回收站，立即释放量为零。不能确认回收时拒绝永久删除。 |
| 系统、应用、虚拟磁盘、共享模型仓库、图片序列 | 查看占用或管理指引。应用与系统可打开相应 Windows 设置。不会直接卸载软件、删除虚拟磁盘或清除浏览器记录。 |

- 执行前核对扫描范围、卷、实际路径、文件 ID、时间、大小、项目归属、Git、目录清单与文件占用。对无法核实的对象跳过并记入日志。Git 核验使用标准位置的 Git for Windows。
- 避开已识别的同步目录、敏感目录、重解析点和离线文件。仅允许清除 `node_modules` 内联接或符号链接本身。自定义同步目录可能无法识别。
- 回收通过 Windows Shell 执行。保留临时硬链接直到回收回执和 NTFS 链接数一致。若系统中断并提示 `.lmd-recover-*` 路径，请先保留该文件并核对原路径和回收站。
- 同一文件的多个可见硬链接分摊占用。只有组合选中所有实际链接时才计入释放量。工具管理的缓存可能无法估算。小文件按目录合并，依赖与缓存目录整体显示。拒绝访问和跳过的内容不会计作可释放。
- 桌面扫描按位置保留最近 60 次分类汇总。历史默认在 `%LOCALAPPDATA%\lickmydisk\history.db`。若新库不存在、原有 `%LOCALAPPDATA%\SuckMyDisk\history.db` 存在，则原地共用旧库。可用 `LMD_HOME` 指定数据目录，也兼容 `SMD_HOME`。演示和 CLI 扫描不保存时间线。清理记录和导出报告含完整路径，分享前请检查。

## 命令行

在解压目录使用 PowerShell。以下命令均不执行清理，请将示例路径换成实际目录。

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

`reclaim` 和 `hibernate` 默认预演。明确加 `--yes` 才执行。`reclaim` 未指定条目时使用本次扫描建议，可重复提供 `--item` 精确选择扫描清单中的绝对路径。路径不匹配会取消整份计划。`wake` 只显示恢复提示。各命令支持 `--json`，扫描与预演沿用 Windows 0.2.0 的 schema 2。退出码 0 表示完成，1 表示失败或有跳过，2 表示参数无效，130 表示中断。

## 构建与复验

使用 Rust 稳定版 MSVC x64、Visual Studio C++ 构建工具和 Windows SDK。在 [WindowsRust](../WindowsRust) 中运行 Cargo，使 `.cargo/config.toml` 的 x64 目标和静态 CRT 配置生效。SQLite 随程序链接。打包和包测试另用 Python 3.10+ 标准库，Git 测试需要 Git for Windows。

```powershell
cd WindowsRust
cargo build --workspace --release --locked
.\target\x86_64-pc-windows-msvc\release\lickmydisk.exe --demo
cargo test --workspace --release --locked
cargo clippy --workspace --all-targets --release --locked -- -D warnings
python package.py
python tests/package_check.py artifacts/lickmydisk-0.3.0-windows-x64.zip
```

`package.py` 在 `target/package` 独立构建，检查 PE 架构、子系统及 CLR 目录，校验 ZIP 内容。产物在 `artifacts`。桌面测试使用 Iced 事件和渲染器，在新建样本中验证导航、图表、取消、确认、真实执行、历史与恢复提示。包测试需要可用的 Windows 桌面，由解压出的 EXE 自行渲染五页演示图。可用 `--screens 新目录` 留存图像。

```powershell
python tests/package_check.py artifacts/lickmydisk-0.3.0-windows-x64.zip --compare --cache --pnpm --recycle
```

可选参数按本机条件启用。`--compare` 读取 `..\Windows\artifacts\smd.exe` 对照同一批合成样本，排除扫描时间、空闲空间和同值排序。`--cache` 使用已安装的 uv、Python/pip、Node/npm 和 dotnet，缓存重定向到临时目录。`--pnpm` 把 npm 全局安装的原生 pnpm 复制到临时用户目录，核对独立 store。`--recycle` 将一个新建的 20 MB 模拟 ISO 送入系统回收站并留在那里。测试不会清空回收站。

本机 NTFS 对照样本共 1,343 个文件，实际占用 281,059,328 字节，默认建议释放 4,198,400 字节。单独组合两个含共享硬链接的目录时，预计释放 3 MiB，其中共享部分 2 MiB，样本外仍有链接的 1 MiB 不计入。不同卷的分配单元会影响数值。

## 源码位置

- [core](../WindowsRust/core/src) 负责 Windows 原生目录枚举、分类、硬链接计算、SQLite、Git 与清理。每次刷新都重新枚举，无需 MFT 或 USN 权限。
- [desktop](../WindowsRust/desktop/src) 使用 Iced、TinySkia、微软雅黑和 Segoe Fluent Icons。图形及命令行共用 Rust 核心。
- [cli](../WindowsRust/cli/src) 提供 `lmd.exe`。[Windows](../Windows) 和 [scripts/windows](../scripts/windows) 保留原版对照与回退流程，构建当前版本无需调用它们。
