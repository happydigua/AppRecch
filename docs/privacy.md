# Privacy, network access and recovery

**[v0.1.25](https://github.com/happydigua/AppRecch/releases/tag/v0.1.25)** · [中文摘要](#中文摘要) · [Store coverage](store-release-audit.md) · [Configuration](config.md)

AppRecch runs on your computer. It has no AppRecch account, hosted vault or notification relay. From v0.1.25 it includes an [anonymous user count](#anonymous-user-count), which you can turn off. You can inspect a package or open the sample without configuring a store. A release uses your computer, the selected store and its upload services. Network providers and third-party tools can have their own retention policies.

## Domains and approved versions

Store rule reminders use rules and dates bundled with the app, with no network request. Handled marks and reminder history stay in the current client's `store-policies.json`. The file holds no credentials and does not enter AppRecch backups.

[Domains & TLS](domains.md#english-guide) keeps a private, per-client metadata inventory in `domains.json`. It sits outside vault encryption and does not enter AppRecch backups. No private key, certificate file or provider credential is stored by this module. Manual and explicitly enabled automatic checks use OS resolution and a direct TLS connection. The resolver and endpoint can see routine DNS and TLS metadata. No HTTP request is sent, so these checks do not appear in recent HTTP activity. Offline mode blocks new checks. The automatic status setting also pauses scheduled checks. Local reminders use saved dates. JSON exports disclose service details, while calendar entries and system notifications omit hostnames.

[Releasing an approved Apple version](apple-release.md) uses the selected local account. AppRecch checks the approved version and build before and after a native confirmation, then sends one request directly to Apple. The client folder keeps a minimal duplicate guard outside portable backups.

## Anonymous user count

From v0.1.25 the desktop app helps count how many people use AppRecch. This is **on by default**. The totals for Mac, Windows and Linux are public, in Settings → About and on the README.

- **What is counted**: each computer once, on first use. Updates and reinstalls do not count again. Erasing the AppRecch data folder, or using another computer or system account, counts as new.
- **How**: every release carries three tiny counter files, such as `users-mac.txt`. The app requests the one for its system, and GitHub's public download counter goes up by one. The app does not open or save the file. There is no AppRecch server.
- **What is not sent**: device or installation IDs, accounts, client, app and package names, stores, credentials or signing data. GitHub sees an ordinary request, including your IP address and the AppRecch version in the user agent. We see only the totals.
- **When**: the dashboard shows a notice first. Counting happens when you dismiss it, or at the next launch.
- **Turn it off**: Settings → Privacy and network → Anonymous user count, before you are counted. A count already made stays in the total, because nothing links it to you. Offline mode also prevents counting. The CLI, MCP server and development builds never count.

The totals are approximate. People who cannot reach GitHub are missing, a request interrupted after GitHub counted it may be repeated, and anyone can request the files directly. Opening Settings → About asks GitHub for the current totals.

## Choose what stays on disk

| Choice | What happens | How to end access |
| --- | --- | --- |
| No account | Inspect files and review local checks. The copyable diagnostic summary excludes paths, package names, hashes and signing identities. | Clear the results. Original files remain yours. |
| Session only in a store account form | The desktop process uses the supplied values for up to 30 minutes. It leaves any saved entry unchanged. A backup includes the saved entry, if present. | Clear the session, switch client, lock or quit. An expired override blocks fallback until you clear or replace it. |
| Save locally | Store accounts, reviewer details and other private settings use the data folder’s `secrets.json`. Until you turn on encryption this file is unencrypted. Files referenced by path may still live outside AppRecch. | Remove the entry or client. Check external files, historical backups and exported copies separately. |
| Encrypt the local vault | Settings → Credential encryption. One passphrase covers **all clients** in this data folder. Managed signing files, managed credential copies and Harmony CSR private keys are included. | Lock in Settings or quit. Unlock again in each process that needs stored keys. |

Before enabling encryption, make a verified encrypted backup for **each client**, preserve external originals securely, and close other processes writing to this data folder. Use a unique passphrase of at least 12 characters. Store it independently. There is no password reset or server recovery. The archive passphrase and local vault passphrase are separate choices.

The [vault implementation](../crates/core/src/protection.rs) uses [age](https://docs.rs/age/latest/age/) to protect a generated identity with the passphrase in `vault-key.age`. It checks encrypted copies before replacement. If migration stops part way through, keep the directory intact, including the key and pending marker. Retry the same unlock. Never delete the key to reset the password. Locking is a control on future vault access. It cannot retract an upload or clear data that another process already holds.

App and account names, local paths, app IDs, package metadata, signing indexes, media, cached status and release history can still identify your business. These records are outside vault encryption. Protect the entire profile with OS access controls and disk encryption. Previous unencrypted copies, filesystem snapshots and externally selected files are unaffected.

## Network and data flows

Settings → Privacy and network controls this data directory through `network.json`. A missing policy permits networking by default. An unreadable or malformed policy blocks new requests. **Offline mode** blocks new AppRecch HTTP calls, opening external links and update checks. It cannot stop a browser, external CLI or request already running. Local package inspection, cached results, local archives and unlocked signing files remain available.

| Trigger | Receiver and data | Retention and controls |
| --- | --- | --- |
| Launch, dashboard, periodic checks | The selected stores receive authentication material and app identifiers. The desktop can show a generic local notification on change. | Status, version, last success and errors may be cached locally. Disable automatic status checks and the watcher. A manual refresh can still contact stores when online. |
| Verify, preview, read listings or check signing assets | The corresponding provider receives the identifiers and authentication required for the request. Google Play listing reads can create a temporary edit. | The interface asks before the Play edit. Inspect the console after a cleanup failure. Use offline mode to prevent new requests. |
| Confirm a submission or a listing or media change | The store and its upload endpoints receive the selected package, listing fields, screenshots, release notes, schedule and applicable reviewer details. | The store controls remote drafts and submissions. Local receipts persist in the client library. Check the store before repeating any uncertain operation. |
| Start an update check or download | The configured release host receives the ordinary network request, including platform-specific asset selection. | Disable automatic checks or use offline mode. Installer downloads on GitHub cannot measure active installations. See [download metrics](downloads.md). |
| First use of the desktop app, from v0.1.25 | GitHub receives one request for a tiny counter file named after the operating system. | See [anonymous user count](#anonymous-user-count). Turn it off before it is sent, or use offline mode. |
| Open Settings → About | GitHub receives a request for the public release list, to show the user totals. | Offline mode blocks it. |
| Open an external link | The selected URL opens in the operating system’s browser. | Disable external links. Browser history and cookies belong to that browser. |
| Test a push | The selected provider receives the necessary credentials and payload. | Explicit action. |
| Export or restore | Encrypted local archives include the selected client’s saved accounts, apps, media, reviewer details, history, signing assets and saved push settings. Mini-program data saved by older versions is kept and included too. | Keep the archive and passphrase separately. Session and environment overrides, cloud access keys, source projects, installation packages and cached store results are excluded. Check warnings and restore to an empty client first. |
| Transfer an archive to a configured bucket | Your COS, OSS or S3 endpoint receives an authenticated request and the encrypted archive. Object names and transfer metadata can be visible. | Disable cloud backup access. Delete remote objects and versions through your own bucket policy. |
| Use CLI or MCP | Local callers see the requested business data. Online status queries contact stores. Only the MCP tool `submit_release` sends anything to a store: the packages and release notes previewed beforehand. | MCP has no interactive vault unlock. Use `apprecch --unlock` from a terminal for a single CLI invocation. Review the client’s logging and sharing settings. |
| Export push configuration, private files or a key | The chosen local destination can contain plaintext. | Restrict access, keep files out of Git, and remove obsolete copies. Vault encryption does not follow exported files. |

The recent HTTP view contains up to 20 entries from the shared transport in this process. Only time, a fixed service category, method and HTTP result appear. It excludes URLs, headers, bodies and provider-specific errors. Locking, switching client and quitting clear the view. It does not audit the browser, updater, third-party tools or other processes.

For default store accounts a temporary override takes precedence over client-specific environment settings. Only the default client can also use the unscoped environment settings. Explicit configuration imports can **persist resolved references**. The original configuration stays under your control. See [configuration details](config.md).

## 中文摘要

- 以下说明适用于 v0.1.25。首次使用可直接体检安装包。商店账号表单可选「仅本次」，有效期 30 分钟。切换客户、清空会话、锁定或退出都会结束临时授权。已保存的旧凭据仍会进入备份。
- 保存到本机时，未开启加密的凭据库仍是明文。先分别备份各个客户，再到设置里的「凭据加密」开启加密。口令至少 12 个字符，遗失无法找回。应用资料、路径、缓存、历史、外部原件、旧备份和主动导出的明文文件需要另行保护。
- 离线模式阻止新的联网操作。已发出的请求和已启动的第三方进程无法撤回。诊断仅显示最近 20 条请求的服务类别、方法、时间和结果。关机或完全退出后，本机不再轮询商店。
- 升级与恢复请先用空客户核对数据。上传中断、商店响应丢失或临时编辑清理失败时，先到官方后台核实。请勿把原始日志、配置、凭据、签名文件或真实业务资料贴到公开 Issue。

**匿名用户统计**　自 v0.1.25 起默认开启。每台电脑只在首次使用时计一位用户，区分 Mac、Windows 和 Linux，升级和重装不重复计。清空 AppRecch 数据目录、换电脑或换系统账户会再计一次。做法是向 GitHub 请求一次发布附件里的计数文件（如 `users-mac.txt`），由 GitHub 的下载数累计，应用不打开也不保存该文件，没有 AppRecch 服务器。不发送设备标识、账号、客户、应用、商店、凭据或签名信息。GitHub 会看到普通请求，包括 IP 地址和 AppRecch 版本号，我们只能看到总数。看板会先显示说明，点「知道了」或下次启动时才计入。计入前可在「设置 → 隐私与网络 → 匿名用户统计」关闭，已计入的数字与你没有关联，无法撤回。离线模式、命令行、MCP 和开发版不计数。累计人数公开显示在「设置 → 关于」和 README，数字是近似值：连不上 GitHub 的用户不会计入，请求中断后重试可能多计，直接请求这些文件也会增加数字。

**商店新规提醒**　规则和日期随应用内置，不联网获取。处理标记和提醒记录保存在当前客户目录的 `store-policies.json`，不含凭据，不进入 AppRecch 备份。

**桌面端**　[域名与证书](domains.md)按客户在本地保存元数据，位于凭据库加密范围之外，不进入 AppRecch 备份。手动或逐条授权的定时检查使用系统解析和直连 TLS，解析器和目标可见常规连接信息。检查不发送 HTTP 请求，因此不会出现在最近 HTTP 活动中。离线模式阻止新检查，关闭自动刷新会暂停定时检查。系统通知和日历隐藏域名，JSON 报告包含业务信息。手动发布已审核的苹果版本时，AppRecch 使用所选本地账号直连苹果，系统确认前后分别核对版本及构建。客户目录保存防重标记，不进入迁移备份。
