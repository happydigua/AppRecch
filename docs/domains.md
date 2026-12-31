# 域名与证书 · Domains & TLS

**AppRecch v0.1.19** 入口在「资产与凭证 → 域名与证书」。以下说明适用于 macOS、Windows 和 Linux。界面使用应用当前语言。[English guide](#english-guide)

## 第一张证书

- **只登记**　点「添加域名」，填主机名和端口，按需选择用途、服务商及受影响的应用。默认端口为 443，默认关闭自动检查。保存后仍可离线查看。每个客户最多 500 条记录。
- **立即检查**　空列表可用「保存并检查」。已有记录点「检查」。批量检查只处理筛选后的在线目标，需要单独确认，包含未开自动监控的记录。取消会停止后续检查。
- **只看文件**　点「打开证书文件」，或在本页拖入一份公开证书。支持不超过 1 MiB 的 PEM、CRT、CER、DER 文件。PEM 链应将站点证书放在第一位。混有密钥、其他类型数据、尾随内容或使用符号链接的文件会被拒绝。换证时打开该条记录的详情，选择「替换证书」可保留应用关联和上一次指纹。文件解析只能说明证书内容，无法证明线上部署或信任状态。
- **批量建档**　粘贴主机名，或选择单列无表头的 UTF-8 TXT、CSV，每行一项。支持国际化域名、`api.example.com:8443` 和 `[2001:db8::1]:443`。可以从当前客户的应用隐私政策链接中提取候选域名。预览会标明无效行号和已存在的记录。检查主机和端口，勾选后才写入。网址路径、查询和片段不会入库，带账号的链接不接受。导入不会触发网络检查。

## 续期后怎样确认生效

假设网站和两个应用共用 `api.example.com`，域名前面有 CDN。

1. 添加「CDN」记录，关联两个应用。再添加「源站」记录，主机名仍填 `api.example.com`，源站地址填实际源站主机名或 IP。连接源站时，TLS 仍按公开主机名验证。
2. 分别检查两条记录。详情显示证书覆盖的名称、签发机构、有效期、SHA-256 指纹、主机名匹配、证书链信任和握手结果。验证依据是本机可用的信任根。内部 CA 或专用源站证书可能不在本机信任范围内。
3. 在自己的服务商处续期和部署。可在详情中选择「与本地文件对比」，记录预期指纹，再检查实际站点。指纹不同说明这次收到的证书不同，可能与 CDN 独立签发、节点或算法选择有关。指纹一致也要核对有效期和验证结果。
4. 变更记录保留上一张不同证书的指纹与到期时间。连接失败时保留上次观测及时间，并单独标明本次失败。结果仅代表本次连接的节点。修改主机、端口、连接方式或源站会清空该目标旧的检查历史和文件对比。

AppRecch 不申请、续签、替换或部署证书，不登录服务商，也不修改 DNS 或服务器配置。「已在服务商处开启自动续期」由用户标记，只影响提醒时间。服务商入口打开固定网址，不附加目标信息。

## 提醒和导出

- **域名注册期限**由用户手动登记，按所填日期的 UTC 当天结束计算，和 TLS 有效期分别提醒。AppRecch 不向注册商或 RDAP 查询。请以服务商的实际截止时间为准。
- **自动检查**需逐条开启。桌面应用运行、当前客户处于选中状态、凭据库解锁且网络设置允许自动刷新时，按上次检查时间每 6 小时复查。休眠、切换客户、锁定或离线期间可能推迟，恢复后分批补查。未开自动检查也可按已有日期提醒。
- **到期提醒**默认提前 30、14、7、3、1 天，可设 1 至 365 天内最多 8 档。短于 90 天的证书按有效期比例缩短提前量。标记为服务商自动续期的证书按最多提前 7 天计算。桌面系统通知默认关闭，开启后只显示通用提示，同一风险在同一档位去重。系统通知权限和免打扰设置可能影响送达。关机或完全退出应用后没有后台服务。
- **ICS** 在用户选择的文件中写入匿名事件和提醒。TLS 使用 UTC 时间，域名注册使用所填日期的全天事件。同一主机在同一天的注册提醒只导出一次。事件不含域名、应用名、地址或指纹。文件是导出时的快照，续期后应更新日历。导入日历前检查该日历是否同步到云端。
- **JSON** 是当前客户全部记录的明文报告，含域名、源站、应用 ID 和证书元数据。请选新的本地文件名，避免保存到同步目录，勿公开分享。筛选列表不会缩小导出范围。

## 隐私边界

记录保存在当前客户资料夹的 `domains.json`，使用与其他本地资料相同的私有文件写入方式。记录不含原始证书、文件路径、私钥或服务商凭证。元数据仍可能透露业务关系，位于凭据库加密范围之外，请保护系统账户和磁盘。锁定后应用会停止访问这些记录。AppRecch 的迁移备份和云备份不包含这份清单。删除记录不动原始文件、其他记录或已导出的副本。

只有手动检查和用户启用的定时检查会从本机连接目标。系统解析器可能接触域名，目标会看到连接来源和通常随 TLS 发送的服务器名称。检查通过系统解析和直接 TCP 连接完成，不使用应用的 HTTP 代理，不发送 HTTP 请求、客户端凭证或业务数据，不经 AppRecch 服务器或第三方扫描服务。离线模式阻止新的检查。请只添加有权检查的服务。内网目标需明确输入私有 IP，回环和链路本地地址不能作为检查目标。

## English guide

Available in AppRecch v0.1.19. Open **Assets & Credentials → Domains & TLS**. Add an endpoint to track it offline, or use **Save & check** for a one-time TLS connection. Import a single column of hosts with optional ports, review the preview and choose the apps that depend on them. Automatic checks and desktop notifications are off by default.

Keep CDN and origin records separate. Use the public hostname for certificate validation and a different address to reach the origin. Compare the live SHA-256 fingerprint with a public file after deployment. A match identifies the certificate seen on that connection. Review trust, hostname and expiry separately. A failed connection keeps the previous observation with its timestamp. AppRecch never issues or installs certificates, changes DNS or signs into provider accounts.

Open or drop a public PEM, CRT, CER or DER file up to 1 MiB. For PEM chains, put the leaf first. Mixed key bundles are rejected. The per-client `domains.json` contains metadata only, outside vault encryption and excluded from AppRecch backups. Protect the whole data folder. Checks use the system resolver and a direct TLS connection to the target. The resolver and endpoint can see ordinary DNS and TLS connection information. No HTTP request or client credential is sent. Offline mode blocks new checks.

Opted-in checks run roughly every six hours for the active, unlocked client while the desktop app is running and automatic status checks are allowed. Enter registration deadlines manually as UTC dates. Certificate times and registration deadlines are independent. Short-lived certificates use proportionally shorter lead times. System notifications and exported calendar entries omit hostnames. An ICS export is a snapshot. The full JSON report includes sensitive endpoint and app identifiers. Use a private folder and check calendar sync settings before importing.
