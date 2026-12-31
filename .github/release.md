## AppRecch 0.1.20

Windows、macOS 和 Linux 同步更新，支持 17 种界面语言。

- **AI 工具接入**　侧栏新增独立入口。选好客户端，查看配置预览并确认，重启客户端后可复制示例验证连接。已接入的用户请核对命令行路径。使用 Linux AppImage 时，可在这一页更新本机 CLI。
- **小程序**　MCP 可以预览并保存普通参数，查询本机版本记录。要上传微信开发版，请在桌面端选择上传密钥，按项目启用 MCP 上传，准备好 Node.js、miniprogram-ci 和编译产物。每次上传需单独确认。提审和发布可从项目卡片前往微信后台完成，手动标记只更新本机记录。
- **App Store 分发地区**　在 iOS 或 macOS 商店详情里按需查询，按地区名、代码或状态筛选。区分已选地区和 Apple 明确返回的可用状态。
- **日常体验**　修复推送通知页的后台链接。升级后首次启动可查看更新内容，点击版本号随时回看。

升级前请分别备份每个客户。上传密钥请放在上传目录之外，切勿发送到 AI 对话。保留客户端的逐次审批，先核对客户、项目、版本和上传目录。商店查询和上传通过模拟响应与本地替身验证，未使用真实商店账户。

[接入与使用说明](https://github.com/happydigua/AppRecch/blob/v0.1.20/README.md) · [隐私与恢复](https://github.com/happydigua/AppRecch/blob/v0.1.20/docs/privacy.md#中文摘要)

## English

- **AI tools** has its own sidebar page with connection checks and sample prompts. Preview the configuration and restart your AI client. Check the CLI path if already connected. Linux AppImage users can update the installed CLI here.
- **Mini programs** now support previewing and saving project settings via MCP and reading local history. To upload a WeChat development build, select the key on the desktop, opt in per project and prepare Node.js, miniprogram-ci and a clean build. Approve each upload separately. Open WeChat from the project card for review and publication. Manual status changes are local notes.
- **App Store availability** is available on demand for iOS and macOS. Filter by region name, code or status. A territory selected for distribution is listed separately from confirmed availability.
- **Everyday fixes** restore push console links and show release notes on first launch after an update. Click the version number to see them again.

Back up each client before upgrading. Keep upload keys outside the build folder and out of chat. Keep tool approvals enabled and review the client, project, version and folder for every upload. Store lookups and uploads were tested with simulated responses and local stubs.

[Setup and examples](https://github.com/happydigua/AppRecch/blob/v0.1.20/README.en.md) · [Privacy and recovery](https://github.com/happydigua/AppRecch/blob/v0.1.20/docs/privacy.md)

### 下载 / Downloads

| 平台 / Platform | 安装包 / Installer |
| --- | --- |
| macOS Apple Silicon / Intel | `*_aarch64.dmg` / `*_x64.dmg` |
| Windows x64 | `*-setup.exe`, `*.msi` |
| Linux x64 | `*.AppImage`, `*.deb`, `*.rpm` |

自动更新包有独立更新签名。安装包未使用商业代码签名或 Apple 公证，请核对来源和 SHA-256。官方版继续允许个人和企业免费商用及受托代发，历史授权不变。

The updater checks signed update packages. Installers do not carry commercial code signatures or Apple notarization. Check the source and SHA-256. Official builds remain free for personal and business use, including authorized client publishing. See the [v0.1.20 license](https://github.com/happydigua/AppRecch/blob/v0.1.20/LICENSE). Releases through v0.1.16 retain their [original license](https://github.com/happydigua/AppRecch/blob/v0.1.16/LICENSE).
