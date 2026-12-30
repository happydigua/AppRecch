## AppRecch 0.1.16

本次更新覆盖凭据保护、客户隔离、应用发布、备份与命令行交付。升级前请把原有数据目录备份到仅自己可访问的安全位置。

- 首次读取应用库会把旧版审核资料迁入当前客户的本机凭据文件。列表、预览和 MCP 只返回必要信息。发布页临时填写的资料仅用于本次发布，长期保存请用应用编辑页。
- 发布确认会核对客户、账号、应用、包、素材及商店状态。提交中断后，请先在商店后台确认。仅校验推送只支持华为 Android 和 FCM。
- 加密备份可携带应用、商店账号、签名、素材、发版记录及推送与小程序配置。环境变量和云端备份目标凭据不随包迁移。请在空客户中恢复并检查结果。
- 增加 PKG、MSIX、MSIXBundle 与 AppX 识别。Apple 需精确匹配构建并由发布者确认出口合规。实际提交前请用自己的商店账号核对预览。
- 安装包包含 CLI，17 种界面语言已补齐。命令行审核字段改用环境变量名，推送配置导出需指定私有文件。小程序上传需预装对应工具。

### 下载

| 平台 | 文件 |
| --- | --- |
| macOS Apple Silicon / Intel | `*_aarch64.dmg` / `*_x64.dmg` |
| Windows x64 | `*-setup.exe` 或 `*.msi` |
| Linux x64 | `*.AppImage`、`*.deb` 或 `*.rpm` |

自动更新包带有独立的更新签名。社区安装包没有商业代码签名或 Apple 公证，请核对来源和校验值。

**English**
Back up your local data securely before upgrading. This release isolates review credentials, strengthens release confirmation and duplicate prevention, expands encrypted backups, and bundles the CLI. Restore into an empty client. Push configuration export now requires a file. The updater verifies signed packages. Community installers lack commercial code signing and Apple notarization.
