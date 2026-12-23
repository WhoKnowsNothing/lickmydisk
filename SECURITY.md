# Security policy · 安全政策

[English](#english) · [简体中文](#简体中文)

## English

lickmydisk deletes files, so for this project a security problem includes
anything that could make it remove data it shouldn't.

### What to report privately

- On Windows, any cleanup that bypasses the preview or CLI confirmation, follows a junction, or permanently removes a personal file.

- lickmydisk deleted or trashed something that was not rebuildable, or
  something inside a protected location (iCloud Drive, cloud-storage folders,
  Photos / Mail / Messages libraries, `.git`, git-tracked files, `.ssh`,
  Keychains).
- A way to make a recognizer or the executor act outside what it listed, for
  example through a crafted file or folder name, a symlink, or a cleanup
  command.
- lickmydisk reading privacy-protected folders without Full Disk Access, or
  sending data off the Mac.
- A way to make the updater install anything other than a newer, genuine,
  notarized lickmydisk release.
- A way to make the helper (the part that runs as root once you turn on
  **Uninstall system apps without a password**) act for anything other than
  lickmydisk itself, or do anything other than move an app from the
  Applications folder to the caller's own Trash, stopping that app's own
  background programs first.
- Problems with the signed and notarized release builds.

Ordinary bugs (wrong numbers, a missing recognizer, a crash) can go in a
public issue.

### How to report

Report privately to the maintainer of your distribution. If available, use **Security → Report a vulnerability** in that repository.

Please include the lickmydisk version, your Windows or macOS version, whether you used
the app or `lmd`, what was removed, and the matching lines from `lmd journal`
(edit out paths you don't want to share). Steps to reproduce on a test folder
help most.

The maintainer aims to reply within a week, and will credit you in the
release notes unless you'd rather not be named.

### Supported versions

Fixes go into the latest release. Please update before reporting.

### If you lost data

- For personal files, check the Windows Recycle Bin or macOS Trash first.
- Rebuildable items have a restore command in `lmd journal` and `lmd wake`.
- Time Machine, or a local APFS snapshot (`tmutil listlocalsnapshots /`), may
  still hold the data. Avoid writing large amounts to the disk until you have
  checked.

## 简体中文

lickmydisk 会删除文件，所以在这个项目里，凡是可能让它删掉不该删的数据的问题，都算安全问题。

### 哪些问题请私下报告

- Windows 清理绕过确认、跟随目录联接，或永久删除了个人文件。
- lickmydisk 删除了不可再生的东西，或者把受保护位置里的东西删掉或移进了废纸篓（iCloud 云盘、云存储文件夹、照片 / 邮件 / 信息的资料库、`.git`、git 跟踪的文件、`.ssh`、钥匙串）。
- 能让识别器或执行器越过它列出的范围去动别的东西，比如借助特制的文件名或文件夹名、符号链接、清理命令。
- 没有「完全磁盘访问」时读取了受隐私保护的文件夹，或者把数据发到了本机以外。
- 能让自动更新装上任何不是「更新的、正版的、经过公证的 lickmydisk 版本」的东西。
- 能让卸载助手（打开 **卸载系统应用时不用输密码** 以后以 root 身份运行的那部分）听 lickmydisk 以外的程序的话，或者做「把『应用程序』文件夹里的应用移到调用者自己的废纸篓，并在此之前停掉这个应用自己的后台程序」以外的任何事。
- 已签名、已公证的发布版本本身有问题。

一般的 bug（数字不对、少了某个识别器、崩溃）直接提公开 issue 就行。

### 怎么报告

请私下联系所用发行版的维护者。如果仓库支持私密报告，可使用 **Security → Report a vulnerability**。

请写明 lickmydisk 版本、Windows 或 macOS 版本、用的是 App 还是 `lmd`、删掉了什么，以及 `lmd journal` 里对应的几行（不想公开的路径可以抹掉）。最有帮助的是能在测试文件夹里复现的步骤。

维护者会尽量在一周内回复。发布说明里会致谢报告人，不想署名可以说一声。

### 支持的版本

修复只进最新版本。报告前请先升级。

### 如果数据已经丢了

- 个人文件请先在 Windows 回收站或 macOS 废纸篓查找。
- 可再生的东西在 `lmd journal` 和 `lmd wake` 里有恢复命令。
- 时间机器或本地 APFS 快照（`tmutil listlocalsnapshots /`）可能还留着数据。确认之前，尽量别往这块盘写入大量数据。
