# 0.1.16 升级和使用说明

## 升级前与首次启动

1. 退出旧版，先把原有数据目录备份到受保护的位置。旧目录可能含有明文审核资料。不要把目录、导出文件、截图或终端日志作为公开 Issue 附件。
2. 首次读取应用库时，程序在本机保存旧审核资料，成功后再改写应用列表。凭据文件受文件权限保护，文件内容没有单独加密。应用编辑页留空会保留原资料，重新填写会替换整组，勾选清除会删除。发版页改动只用于本次操作。
3. 若以前为多个客户恢复过文件型凭据，请在本机核对每个客户的证书指纹或服务账号所属项目。新版防止新增交叉覆盖，无法还原此前已经被覆盖的文件。旧版的迁移副本和已删除客户目录不会自动清空。
4. 从桌面设置安装随包 CLI。命令行与 MCP 从当前客户读取应用绑定。用 `apprecch clients --json` 查看客户标识。切换客户前完成正在执行的动作。

## 哪些操作会联网或写入

| 操作 | 范围 |
| --- | --- |
| 选择配置文件 | 本地检查。相对路径以所选文件所在目录为基准。在线验证使用只读请求，确认导入时会再次验证。 |
| MCP 与状态查询 | 九个工具均为只读。在线模式会发送商店查询。缓存查询按当前应用和商店筛选，不接受临时包名。时间为每家商店最后一次检查的 Unix 秒数。 |
| 发版预检 | 只覆盖已实现规则及当前所选包。驳回或草稿仅与在架版本比较。执行前会重新查询商店，远端状态或本地提交资料变化后须再次预览。 |
| 发布 | 商店账号分组提交，最多同时处理四组。定时按北京时间，适用于华为 Android、鸿蒙、AppGallery 海外、荣耀、小米、OPPO 和 vivo。其余渠道请单独立即提交。 |
| 备份与删除 | 为当前客户导出加密归档，保留原客户。删除会移除本机客户目录和凭据，保留自行导入前的外部原件和已导出副本。 |
| 安装 MCP | 预览仅显示 AppRecch 条目。写入前在原文件旁保留带时间戳的受限权限备份，可能含其他服务的凭据。确认可用后可手动清理。 |

在发版页查看本机记录。程序提交前会写入进行中记录。异常中断后先去商店确认，确需重复时再明确同意。关闭程序不会撤销已经发出的请求。

加密备份使用 age，包含当前客户的应用、素材、发布记录、签名库、商店、推送和小程序配置及其已保存凭据。仅环境变量中的值、云存储访问密钥、安装包、项目源码、商店状态缓存及其他客户不在范围内。请保存好口令，恢复时选空客户，核对摘要和警告，再按新机器调整项目路径。新版能读取旧版备份。

## 命令行变更与渠道限制

- 审核覆盖参数改为 `--test-account-env`、`--test-password-env`、`--test-code-env` 和 `--review-notes-env`，值为环境变量名。一旦提供覆盖参数，请提供完整的本次审核资料。
- `apprecch push export --output /private/path/push.env` 只写新文件。推送测试使用 `--token-env` 传变量名。仅华为 Android 和 FCM 实现了不发送的校验模式。
- 预装经核对的厂商小程序 CLI。程序不会临时通过 npx 下载工具。厂商进程可读取上传所需的项目和密钥文件，请确保工具来源可信。
- Google Play 优先 AAB，鸿蒙发布用 APP，RuStore 只接收 APK。Amazon 需单独填写商店 App ID。Microsoft 需填写 Store ID，并匹配包中的 Windows 身份。可解析 MSIX、MSIXBundle、AppX 和含单一主应用的平面 PKG。安装包解析不能替代平台签名验证。
- Apple 按应用、平台、营销版本及完整构建号匹配。出口合规信息不明时会停下，请在 App Store Connect 完成声明。Apple 和 Microsoft 流程已用模拟响应测试。实际审核结果以平台为准。

## English

Before upgrading, close the old app and securely back up its data directory. Legacy review details move into the local credentials file when the library opens. Previously exported data and historical migration folders remain where they were. Check the ownership of any certificate files restored with older versions. App editing replaces the entire review record or explicitly clears it. Release form overrides apply only to the current release.

The installer includes a CLI. The four reviewer override options above and the device token option now take environment variable names. Use a new private file for push exports. Validate-only pushes are implemented for Huawei Android and FCM. Install trusted vendor tools locally for mini programs. The nine MCP tools are read-only. Online checks contact stores. Cached queries select the current app and requested stores with per-store timestamps.

Restore age archives into an empty client and review any conflicts. Archives include saved accounts, review details, signing material, push and mini program settings, applications, media and release history. They exclude environment-only overrides, bucket access keys, binaries and source projects. Deleting a client is permanent. Keep the encrypted archive and passphrase separately.

The publisher processes up to four independent credential groups. Scheduled releases use China Standard Time for Huawei Android, HarmonyOS, global AppGallery, Honor, Xiaomi, OPPO and vivo. Recheck the store before repeating an interrupted action. Recreate the preview after changes. Apple requires a matching platform, marketing version, full build identifier and publisher-confirmed export compliance. Windows submissions require the Store ID and matching package identity. Automated tests use simulated store responses.
