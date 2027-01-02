# Release file downloads · 发布文件下载次数

The README badge counts downloads of **all GitHub Release assets**. This includes installers, updater packages, signatures, `latest.json`, verification runs, automated downloads and repeat requests. It cannot tell us who installed AppRecch or how often they use it. The Mac, Windows and Linux user badges are separate. They count first use, as explained in [privacy](privacy.md#anonymous-user-count). GitHub's generated source archives are separate. The badge can lag behind the API.

The optional [maintainer script](../scripts/release_downloads.py) reads GitHub Release metadata on demand. It runs independently of AppRecch. It does not download packages, open application data, call stores or identify devices.

```sh
python3 scripts/release_downloads.py
python3 scripts/release_downloads.py --json
```

It uses the GitHub CLI and includes current public, non-prerelease releases. Each asset appears in one category. The README badge and this breakdown can differ when prereleases exist. Save a baseline after verification to compare later snapshots of the same release. A removed or replaced asset can reset the visible count.

| Files | How to interpret downloads | 中文说明 |
| --- | --- | --- |
| DMG, MSI, DEB, RPM | Installer formats outside the current built-in updater | 现有自动更新流程不使用这些格式，适合观察安装包下载趋势 |
| Windows setup EXE, Linux AppImage | Shared by manual downloads and automatic updates | 手动下载和自动更新共用，不能分开统计 |
| macOS `.app.tar.gz` | Dedicated updater format | Mac 更新包，直接下载和验收也会产生记录 |
| `.sig`, `latest.json` | Signatures and update manifest | 签名和更新清单，不计入安装包 |
| `users-mac.txt`, `users-windows.txt`, `users-linux.txt` | Counters for the [anonymous user count](privacy.md#anonymous-user-count), from v0.1.25. Nothing to install | 匿名用户统计的计数文件，无需下载。验收时也不要下载，否则会多计用户 |
| Other | Excluded from the installer subtotal | 新增格式需先核对，默认单列 |

首页徽章表示 **GitHub 发布附件的下载总次数**。它包含安装包、更新包、签名、清单、重复请求和发布验收，存在刷新延迟。GitHub 自动生成的源码压缩包单独提供。不能据此计算安装人数、活跃用户、留存或付费意愿。

观察趋势时，在发版验收的计数稳定后记下基线，分别比较第 7 天和第 30 天的同版本、同格式增量。保留每次快照时间，单独记录自己的验收下载。发现计数回退、附件替换或版本删除时重新建立基线。安装包增量仍可能来自重复下载或自动化任务。

仓库浏览、克隆和 Star 反映项目关注度，与运行软件是不同的行为。对外只展示公开文件数据，不公开仓库后台流量，不在客户端加入设备标识或使用追踪。自 v0.1.25 起，每台电脑首次使用时匿名计一次，可以关闭，[说明见此](privacy.md#中文摘要)。

[GitHub Release assets](https://docs.github.com/en/rest/releases/assets) · [GitHub traffic](https://docs.github.com/en/rest/metrics/traffic) · [Shields download counter](https://github.com/badges/shields/blob/master/services/github/github-downloads.service.js)

## Installers

Download from [official releases](https://github.com/happydigua/AppRecch/releases/latest). Match the version and CPU. Only artifacts actually listed for that release are available.

| System | First installation | 选择说明 |
| --- | --- | --- |
| macOS | `.dmg` for Apple silicon or Intel | Apple 芯片选 aarch64，Intel 选 x64。更新用的压缩包和签名文件无需手动安装 |
| Windows x64 | `-setup.exe` or `.msi` | 任选一种安装方式，无需重复安装 |
| Linux x86_64 | `.AppImage`, `.deb` or `.rpm` | 按发行版选择。使用 AppImage 前请核对来源与执行权限 |

For a release that supplies a SHA-256 digest, compare it with the digest of the **same file**. Use `shasum -a 256 <file>` on macOS, `sha256sum <file>` on Linux or `Get-FileHash -Algorithm SHA256 <file>` in PowerShell. If no trusted digest is available, a locally computed value alone cannot establish authenticity. A Tauri updater signature covers its update artifact. Check operating-system signing and macOS notarization separately. Leave system protections enabled.

请从[官方发布页](https://github.com/happydigua/AppRecch/releases/latest)下载，核对版本、系统和处理器。若官方提供摘要，请核对同一个文件的 SHA-256。更新签名、系统代码签名和 macOS 公证是不同检查。升级或卸载前，先为各个客户分别备份并验证恢复，单独保护外部原件及手动导出的文件。[隐私与恢复说明](privacy.md#中文摘要)列出了 v0.1.25 的保存范围。
