<!-- English or Chinese, either is fine. / 用中文或英文都可以。 -->

## What changed / 改了什么



## How it was tested / 怎么测试的

<!-- swift test, lmd dry runs (without --yes), screenshots of the app… / swift test、lmd 预演（不加 --yes）、App 截图…… -->

## Checklist / 检查清单

- [ ] Affected platform builds and tests run (`cargo test --workspace` or `swift test`) / 已构建并测试所涉及的平台
- [ ] macOS user-facing text has both languages `L("中文", "English")` / macOS 界面文字中英都有
- [ ] Docs updated in both `*.md` and `*.zh-CN.md` (or noted below which one is missing) / 文档中英两份都已更新（或在下面注明缺哪份）
- [ ] `CHANGELOG.md` and `CHANGELOG.zh-CN.md` updated under *Unreleased*, if users would notice / 用户能感知的改动已写进两份 CHANGELOG 的「未发布」

**If this changes what is listed, preselected or deleted / 如果改动了列出、预选或删除的内容：**

- [ ] Cleanup uses the platform executor and retains its checks / 清理只走对应平台的执行器，保留所有保护检查
- [ ] Preselected only with strong evidence; restore command and reason given / 只在证据充分时预选，并写了恢复命令和原因
- [ ] Shared data (clones, hard links) is accounted for / 考虑了克隆和硬链接共享的数据
- [ ] Windows cleanup tests only touch isolated fixtures / Windows 清理测试仅操作隔离样本
- [ ] macOS privacy-prompting folders are skipped without Full Disk Access / 没有完全磁盘访问时跳过了会弹隐私提示的文件夹
- [ ] Tests cover what is found, preselected and left alone / 测试覆盖了会找到什么、预选什么、不碰什么
- [ ] `SNAP_MAGIC` bumped if the index format changed / 索引格式变了的话已更新 `SNAP_MAGIC`
