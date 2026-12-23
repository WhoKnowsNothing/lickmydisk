# lickmydisk 打包

[English](releasing.md) · **简体中文**

## Windows x64

版本由 `WindowsRust/Cargo.toml` 的工作区版本定义。GUI 和 CLI 使用相同版本号、产品名和图标。图标来自 [透明 PNG](../branding/lickmydisk.png)，在 Windows 上执行 `python scripts/make-icon.py` 可重新生成平台资源。

在安装了 Rust MSVC、C++ 构建工具、Windows SDK、Git for Windows 和 Python 3.10+ 的机器上运行以下命令。

```powershell
cd WindowsRust
cargo test --workspace --release --locked
python package.py
python tests/package_check.py artifacts/lickmydisk-0.3.0-windows-x64.zip
Get-FileHash .\artifacts\lickmydisk.exe -Algorithm SHA256
```

从 `artifacts` 取得 `lickmydisk.exe`、`lmd.exe`、`lickmydisk-<版本>-windows-x64.zip` 和 `SHA256SUMS.txt`。压缩包内另含中文说明、许可证、第三方声明和包内文件的摘要。外部校验文件还包含 ZIP 的摘要。打包脚本仅生成本地未签名文件。可选的隔离清理测试见 [Windows 说明](windows-port.zh-CN.md#构建与复验)。

## macOS

`project.yml` 定义版本、构建号、最低系统和签名配置。使用 Xcode 26 和 XcodeGen，在 Mac 上先运行 `cd Packages/DiskCore && swift test`。选择与发行方相符的证书和团队，核对更新器与特权助手的签名要求。开发构建方式见[贡献指南](../CONTRIBUTING.zh-CN.md)。

在仓库根目录运行 `scripts/release.sh`。脚本重新创建 `build/release`，将通用 App、助手与 `Contents/Helpers/lmd` 一起签名。`SIGN_IDENTITY` 指定 Developer ID Application 证书。公证可用 `NOTARY_PROFILE` 指定钥匙串配置，也可通过 `NOTARY_KEY`、`NOTARY_KEY_ID`、`NOTARY_ISSUER` 指定 App Store Connect 配置。凭据留在本机。没有公证凭据时只签名，不公证。

本地产物为 `lickmydisk-<版本>.dmg`、`lickmydisk-<版本>.zip`、`lmd-<版本>-macos.zip` 及 `SHA256SUMS`。分发前在 Mac 核实签名、公证、启动和命令行。自动更新需要在 App 的 Info.plist 设置 `LMDReleaseRepository`（`owner/repo`）且满足签名检查。本地默认关闭，不从上游获取更新。
