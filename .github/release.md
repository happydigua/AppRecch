## AppRecch 0.1.19

Windows、macOS 和 Linux 同步提供，支持 17 种界面语言。

- **域名与证书**　从「资产与凭证 → 域名与证书」添加主机，按应用关联，分开检查 CDN 和源站。可离线读取公有证书、对比线上指纹，查看换证记录和受影响应用。
- **本机提醒**　证书期限和域名注册日期分别管理。支持批量导入、系统通知、匿名 ICS 日历及本地 JSON 报告。自动检查逐条开启，只在桌面程序运行、当前客户解锁且网络策略允许时进行。
- **发布已审核的苹果版本**　发布看板和详情页新增「发布此版本」。只对等待开发者手动发布的 iOS 或 macOS 版本开放。确认前后核对账号、应用、平台、版本和构建。网络中断不会自动重发。

升级前请分别备份每个客户。域名清单只保存在本机，位于凭据库加密范围之外，不进 AppRecch 备份。在线检查由本机直接连接目标，读证书无需私钥。JSON 报告包含业务信息，请妥善保存。Apple 操作使用模拟响应验证，实际权限和上架状态以 App Store Connect 为准。

[域名与证书](https://github.com/happydigua/AppRecch/blob/v0.1.19/docs/domains.md) · [审核后手动发布](https://github.com/happydigua/AppRecch/blob/v0.1.19/docs/apple-release.md) · [隐私与恢复](https://github.com/happydigua/AppRecch/blob/v0.1.19/docs/privacy.md#中文摘要)

## English

- **Domains & TLS** links endpoints to apps and checks the CDN and origin separately. Inspect public files offline, compare deployed fingerprints and review changes.
- **Local reminders** track certificate expiry separately from manually entered registration deadlines. Import hosts, export an anonymous calendar or save a private JSON report. Scheduled checks are opt-in per endpoint and run only for the active, unlocked desktop client when network settings allow.
- **Release approved Apple versions** individually from the dashboard or store details. Only versions waiting for developer release qualify. The account, app, platform, version and build are checked again after confirmation. No automatic retry.

Back up each client before upgrading. The local TLS inventory is outside vault encryption and excluded from AppRecch backups. Online checks connect directly to the selected endpoint. No TLS private key is needed. Protect exported JSON reports. The Apple action was tested with simulated responses. Check real permissions and availability in App Store Connect.

[Domains & TLS](https://github.com/happydigua/AppRecch/blob/v0.1.19/docs/domains.md#english-guide) · [Release an approved app](https://github.com/happydigua/AppRecch/blob/v0.1.19/docs/apple-release.md#english) · [Privacy](https://github.com/happydigua/AppRecch/blob/v0.1.19/docs/privacy.md)

### 下载 / Downloads

| 平台 / Platform | 安装包 / Installer |
| --- | --- |
| macOS Apple Silicon / Intel | `*_aarch64.dmg` / `*_x64.dmg` |
| Windows x64 | `*-setup.exe`, `*.msi` |
| Linux x64 | `*.AppImage`, `*.deb`, `*.rpm` |

自动更新包有独立更新签名。安装包未使用商业代码签名或 Apple 公证，请核对来源和 SHA-256。官方版继续允许个人和企业免费商用及受托代发，历史授权不变。

The updater checks signed update packages. Installers do not carry commercial code signatures or Apple notarization. Check the source and SHA-256. Official builds remain free for personal and business use, including authorized client publishing. See the [v0.1.19 license](https://github.com/happydigua/AppRecch/blob/v0.1.19/LICENSE). Releases through v0.1.16 retain their [original license](https://github.com/happydigua/AppRecch/blob/v0.1.16/LICENSE).
