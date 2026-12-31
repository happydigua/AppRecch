# 审核通过后手动发布 · App Store

AppRecch v0.1.19 的桌面端支持手动发布已通过审核、正在等待开发者发布的 App Store 及 Mac App Store 版本。[English](#english)

1. 在发布看板选择客户和应用，刷新商店状态。确认原始状态为「等待开发者手动发布」。
2. 点击该行或商店详情页的「发布此版本」。AppRecch 使用绑定的本机 Apple 账号查询 App Store Connect。
3. 在系统确认框核对客户、账号、应用名称、Bundle ID、Apple ID、平台、版本和构建号。取消会停止操作。在确认前仅查询状态。
4. 确认后 AppRecch 再次查询，核对通过才发送一次请求。无需重新上传或提审。Apple 接受请求后，请刷新状态并到官方后台核对实际可用性。

iOS 和 macOS 要分别发布。只有 `PENDING_DEVELOPER_RELEASE` 可操作。等待 Apple 发布、等待合同、已接受审核、分发处理中和旧缓存中的查询失败记录均不提供此操作。离线、锁定或正在刷新时按钮会停用。

确认有效期为 5 分钟。账号、凭据、版本资源、所绑定的构建或审核状态变化时停止。发送前在当前客户目录写入防重标记，成功或结果不确定时，15 分钟内阻止对同一平台、同一版本资源重复发送。出现超时或响应异常时不会自动重试。请先在 App Store Connect 确认，避免重复操作。

按[苹果发布选项说明](https://developer.apple.com/help/app-store-connect/manage-your-apps-availability/select-an-app-store-version-release-option/)，手动发布需要账户持有人、管理员或 App 管理员权限。API 密钥还须获准访问该 App。开启预订的地区可能先开始预订，实际显示最长可能需要 24 小时。也可直接在 [App Store Connect](https://appstoreconnect.apple.com/apps) 选择对应版本并点击「发布此版本」。

## English

Select the correct client and app on the desktop dashboard and refresh the store. **Release this version** appears for iOS and macOS only when the exact state is `PENDING_DEVELOPER_RELEASE`. Check the account, app, bundle, platform, version and build in the native dialog. Cancel to leave the version unchanged. Each platform requires its own confirmation.

The app checks Apple again before sending one [release request](https://developer.apple.com/documentation/appstoreconnectapi/post-v1-appstoreversionreleaserequests). Confirm within five minutes. A recent accepted or uncertain request blocks a duplicate for 15 minutes. Check App Store Connect before taking further action after a timeout. There is no automatic retry. Acceptance does not establish availability. Check [Apple’s permissions and availability guidance](https://developer.apple.com/help/app-store-connect/manage-your-apps-availability/select-an-app-store-version-release-option/).

The implementation is covered by simulated responses for the two platforms, including changed versions and builds, permission errors, cancellation, duplicate requests and lost responses. Automated tests never release a real app.
