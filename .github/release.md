## AppRecch 0.1.22

Windows、macOS 和 Linux 同步更新，支持 17 种界面语言。

- 修复「备份与恢复」页导出按钮一直不可用的问题。
- 导出备份和从备份恢复分开显示，注明只处理当前客户的数据，结果显示在按钮下方。
- 设置页改为五个标签页：常规、通知和刷新、隐私与网络、凭据加密、关于。
- 隐私与网络的开关拨动后立即保存。

升级前请分别备份每个客户。v0.1.20 的「备份与恢复」页无法导出，已保存商店账号时，可先从「商店账号」页右上角的「导出凭据」导出。

[接入与使用说明](https://github.com/happydigua/AppRecch/blob/v0.1.22/README.md) · [隐私与恢复](https://github.com/happydigua/AppRecch/blob/v0.1.22/docs/privacy.md#中文摘要)

## English

- The export button on the Backup & restore page works again; it was always disabled.
- Export and restore are now separate, state that they cover the current client only, and show results below the button.
- Settings are now split into five tabs, from general options to credential encryption and version details.
- Privacy and network switches save as soon as you flip them.

Back up each client before upgrading. Export is unavailable on the Backup & restore page in v0.1.20; if you have saved store accounts, use Export credentials at the top of the store accounts page instead.

[Setup and examples](https://github.com/happydigua/AppRecch/blob/v0.1.22/README.en.md) · [Privacy and recovery](https://github.com/happydigua/AppRecch/blob/v0.1.22/docs/privacy.md)

### 下载 / Downloads

| 平台 / Platform | 安装包 / Installer |
| --- | --- |
| macOS Apple Silicon / Intel | `*_aarch64.dmg` / `*_x64.dmg` |
| Windows x64 | `*-setup.exe`, `*.msi` |
| Linux x64 | `*.AppImage`, `*.deb`, `*.rpm` |

自动更新包有独立更新签名。安装包未使用商业代码签名或 Apple 公证，请核对来源和 SHA-256。官方版继续允许个人和企业免费商用及受托代发，历史授权不变。

The updater checks signed update packages. Installers do not carry commercial code signatures or Apple notarization. Check the source and SHA-256. Official builds remain free for personal and business use, including authorized client publishing. See the [v0.1.22 license](https://github.com/happydigua/AppRecch/blob/v0.1.22/LICENSE). Releases through v0.1.16 retain their [original license](https://github.com/happydigua/AppRecch/blob/v0.1.16/LICENSE).
