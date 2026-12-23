# Packaging lickmydisk

**English** · [简体中文](releasing.zh-CN.md)

## Windows x64

The workspace version in `WindowsRust/Cargo.toml` supplies the GUI and CLI versions. Both executables embed the same icon. Run `python scripts/make-icon.py` on Windows to regenerate platform assets from the [transparent PNG](../branding/lickmydisk.png).

Use Rust MSVC, Visual Studio C++ Build Tools, the Windows SDK, Git for Windows and Python 3.10+.

```powershell
cd WindowsRust
cargo test --workspace --release --locked
python package.py
python tests/package_check.py artifacts/lickmydisk-0.3.0-windows-x64.zip
Get-FileHash .\artifacts\lickmydisk.exe -Algorithm SHA256
```

Under `artifacts` find `lickmydisk.exe`, `lmd.exe`, `lickmydisk-<version>-windows-x64.zip` and `SHA256SUMS.txt`. The ZIP includes a Chinese quick guide, the license, third-party notices and internal checksums. The external checksum file also covers the ZIP. Packaging produces unsigned local files. See the [Windows guide](windows-port.md#build-and-verify) for optional isolated cleanup tests.

## macOS

`project.yml` defines the version, build number, deployment target and signing configuration. On a Mac with Xcode 26 and XcodeGen, first run `cd Packages/DiskCore && swift test`. Configure the signing team and certificates for the distribution and check both updater and helper signature requirements. See [Contributing](../CONTRIBUTING.md) for development builds.

From the repository root, run `scripts/release.sh`. It recreates `build/release` and signs the universal app, helper and `Contents/Helpers/lmd`. Set `SIGN_IDENTITY` to the Developer ID Application identity. For notarization use a `NOTARY_PROFILE` keychain profile or the App Store Connect settings `NOTARY_KEY`, `NOTARY_KEY_ID` and `NOTARY_ISSUER`. Keep credentials local. Without notarization credentials the script only signs.

Local outputs are `lickmydisk-<version>.dmg`, `lickmydisk-<version>.zip`, `lmd-<version>-macos.zip` and `SHA256SUMS`. Verify signatures, notarization, launch and CLI on a Mac before distributing. Automatic updates require an `LMDReleaseRepository` entry (`owner/repo`) in the app's Info.plist and successful signature checks. Local builds have no update repository and do not fetch updates from upstream.
