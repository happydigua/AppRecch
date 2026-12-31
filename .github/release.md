## AppRecch 0.1.18

这次更新集中改进桌面发布、审核跟踪和本机隐私。Windows、macOS 和 Linux 同步提供。

- **离线体检**　首次打开即可拖入安装包或试用虚构样例，无需配置商店账号。
- **凭据管理**　商店账号可选仅本次使用，有效期 30 分钟。切换客户、清空会话、锁定或退出后清除临时授权。可在「设置 → 隐私与网络」开启本机凭据库加密和离线模式。
- **防止重复提交**　切换客户、账号、安装包或轨道后需重新核对。提交中断时保留已完成步骤，批量发布跳过已提交及待核对渠道。遇到不确定结果，请先查看商店后台。
- **全球发布**　按应用选择目标市场，支持独立的 macOS Bundle ID、Google Play 发布轨道、文案与素材语言和定时时区。修复 RuStore 草稿编号、Apple 语言匹配等问题。
- **审核看板**　区分审核中、待上线和已上架。短暂查询失败时保留最后一次成功记录，标明错误和时间。

**升级前**　请为各客户分别备份并验证恢复。本机加密由你主动开启，启用前已保存的凭据文件仍是明文。妥善保管口令，遗失无法找回。外部原件、旧备份与已导出的明文文件需另行保护。[隐私与恢复](https://github.com/happydigua/AppRecch/blob/v0.1.18/docs/privacy.md#中文摘要) · [逐店支持与验收范围](https://github.com/happydigua/AppRecch/blob/v0.1.18/docs/store-release-audit.md)

## English

This release improves desktop publishing, review tracking and local privacy on Windows, macOS and Linux.

- **Inspect packages offline.** Drop in a package or try the sample without connecting a store account.
- **Choose how credentials are kept.** Session-only store access lasts up to 30 minutes. Switching clients, clearing the session, locking or quitting ends it. Enable local vault encryption or offline mode in Settings → Privacy and network.
- **Avoid duplicate submissions.** Review changed accounts, packages and tracks again. Interrupted operations retain their progress. Batch publishing skips completed or uncertain submissions. Check the store console before repeating an uncertain action.
- **Choose the right target.** Select markets per app, a separate Mac bundle ID, Google Play tracks, listing and media languages, and time zones. Fixes include RuStore draft IDs and Apple localization selection.
- **Track reviews more accurately.** Distinguish in review, pending release and live. Temporary query errors preserve the timestamped last successful result.

**Before upgrading**, back up and verify each client separately. Local encryption is opt-in. Until enabled, saved credentials remain unencrypted. Keep your passphrase safe. It cannot be recovered. Protect external originals, old backups and exported plaintext separately. [Privacy and recovery](https://github.com/happydigua/AppRecch/blob/v0.1.18/docs/privacy.md)

### 下载 / Downloads

| 平台 / Platform | 安装包 / Installer |
| --- | --- |
| macOS Apple Silicon / Intel | `*_aarch64.dmg` / `*_x64.dmg` |
| Windows x64 | `*-setup.exe`, `*.msi` |
| Linux x64 | `*.AppImage`, `*.deb`, `*.rpm` |

自动更新包有独立更新签名。安装包未使用商业代码签名或 Apple 公证，请核对来源和 SHA-256。官方版继续允许个人和企业免费商用及受托代发，历史授权不变。

The updater checks signed update packages. Installers do not carry commercial code signatures or Apple notarization. Check the source and SHA-256. Official builds remain free for personal and business use, including authorized client publishing. See the [v0.1.18 license](https://github.com/happydigua/AppRecch/blob/v0.1.18/LICENSE). Releases through v0.1.16 retain their [original license](https://github.com/happydigua/AppRecch/blob/v0.1.16/LICENSE).
