<div align="center">

# AppRecch

**Tải trực tiếp iOS `.ipa` lên App Store từ Windows & Linux không cần Mac — phát hành tất cả trong một lên 14+ kho ứng dụng toàn cầu & Trung Quốc.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Tổng số người dùng](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Tổng số người dùng](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Tổng số người dùng](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · **🇻🇳 Tiếng Việt** · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Công cụ phát hành ứng dụng đa kho cục bộ" width="900" />

</div>

<br />

AppRecch là công cụ quản lý phát hành **chạy 100% cục bộ, không máy chủ trung gian**. Chỉ cần trỏ tới thư mục build để phân phối `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` và `.msix` tới **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore và RuStore** trong một quy trình thống nhất.

---

## Điểm nổi bật

- **Tải iOS `.ipa` lên App Store từ Windows & Linux không cần Mac hay Apple Transporter**: tải phân mảnh trực tiếp lên App Store Connect, tự động cập nhật phiên bản và gửi duyệt, đồng thời quản lý chứng chỉ, Bundle ID và provisioning profile của Apple.
- **14+ kho ứng dụng toàn cầu & Trung Quốc trên một bảng điều khiển**: theo dõi phiên bản đang phát hành, tiến độ duyệt và lý do từ chối theo thời gian thực.
- **Quy trình phát hành 3 bước kèm kiểm tra trước khi gửi**: tự quét gói mới, tự đánh dấu kho đang duyệt để tránh xung đột, kiểm tra chữ ký và mô tả cục bộ, hiển thị tiến độ theo byte thời gian thực.
- **Quản lý tập trung mô tả, ảnh chụp màn hình và chứng chỉ ký**: so sánh, đồng bộ nội dung đa kho tự điều chỉnh kích thước ảnh cùng kho lưu trữ chứng chỉ Android, HarmonyOS và Apple cục bộ.
- **Xuất & khôi phục mã hóa cục bộ (tệp .age)**  Bản sao mã hóa gồm ứng dụng, nội dung, lịch sử, chữ ký, thông tin xác thực cửa hàng và thông báo đẩy, cùng dữ liệu chương trình nhỏ cũ. Không gồm biến môi trường, khóa đám mây và gói cài đặt. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + MCP Server**: tích hợp mượt mà với Claude Code, Codex, Gemini CLI và Cursor.

---

## Các kho ứng dụng hỗ trợ

Hiển thị minh bạch đúng khả năng API chính thức:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (chỉ đọc)

---

## Quyền riêng tư và mạng

Các thao tác trực tuyến kết nối trực tiếp với dịch vụ đã chọn. Nhóm AppRecch không lưu giữ thông tin đăng nhập của bạn.

**Đếm người dùng ẩn danh (v0.1.25+)** · Ở lần dùng đầu tiên, máy tính này được tính đúng một lần là một người dùng Mac, Windows hoặc Linux. Tổng số được công khai trong Cài đặt → Giới thiệu và trên GitHub. Ứng dụng chỉ gửi một yêu cầu tới GitHub và GitHub thực hiện việc đếm. Ứng dụng không lưu tệp nào, không gửi mã thiết bị hay thông tin tài khoản, ứng dụng, cửa hàng. Tính năng này bật sẵn. Bạn có thể tắt trong Cài đặt → Quyền riêng tư và mạng trước khi được tính. Lượt đã tính không thể hoàn tác. [Quyền riêng tư và mạng](../privacy.md#anonymous-user-count)

**v0.1.25** · Phát hành ngay từ công cụ AI chỉ bằng một câu: “Dùng AppRecch phát hành phiên bản mới lên tất cả cửa hàng.” AI sẽ liệt kê phiên bản, ghi chú phát hành và vấn đề của từng cửa hàng trước, và chỉ tải lên sau khi bạn đồng ý. Nếu đã kết nối từ trước, hãy cập nhật công cụ dòng lệnh ở trang công cụ AI rồi khởi động lại công cụ AI. Mới có thống kê số người dùng ẩn danh, công khai: mỗi máy tính được tính một lần ở lần dùng đầu tiên, theo Mac, Windows hoặc Linux. Xem tổng số trong Cài đặt → Giới thiệu. Tính năng bật sẵn và có thể tắt trong Cài đặt → Quyền riêng tư và mạng trước khi được tính. Nhắc nhở quy định cửa hàng chuyển vào biểu tượng chuông ở trên cùng, có danh sách riêng. Thanh bên và Giới thiệu có liên kết tới dự án GitHub.

**v0.1.24** · “Hồ sơ cửa hàng” có thẻ mới “Chỉ cập nhật thông tin”: thay đổi văn bản, biểu tượng và ảnh chụp màn hình của ứng dụng đang phát hành rồi gửi duyệt mà không cần phiên bản mới. Hỗ trợ Huawei (HarmonyOS, Android và toàn cầu), Honor, Xiaomi, OPPO, Meizu, Google Play và Samsung. Amazon và Microsoft chỉ hỗ trợ văn bản. Bạn xem trước và xác nhận trước khi gửi. Thao tác dừng lại nếu có nội dung đang được duyệt hoặc có phiên bản mới chưa phát hành. Đã gỡ bỏ phần quản lý chương trình mini. Dữ liệu đã lưu vẫn nằm trên máy tính này.

**v0.1.23** · Bảng điều khiển và bước kiểm tra trước khi gửi hiển thị các quy định mới của App Store và Google Play liên quan đến từng ứng dụng, kèm số ngày còn lại, việc cần làm và trang chính thức. Khi AppRecch đang mở, thông báo hệ thống xuất hiện trước 30, 14, 7, 3, 1 ngày và trong ngày đến hạn. Bạn có thể tắt thông báo. Lời nhắc không chặn việc phát hành. Hãy đánh dấu là đã xử lý hoặc không áp dụng.

**v0.1.22** · Nút xuất trên trang Sao lưu & khôi phục đã hoạt động lại; trước đây nút này luôn bị vô hiệu hóa. Xuất và khôi phục được tách riêng, ghi rõ chỉ áp dụng cho khách hàng hiện tại và hiển thị kết quả bên dưới nút. Cài đặt được chia thành năm thẻ, từ tùy chọn chung đến mã hóa và thông tin phiên bản. Công tắc quyền riêng tư và mạng được lưu ngay khi bật hoặc tắt.

**v0.1.20** · Trang công cụ AI có các câu lệnh mẫu để xem trước và xác nhận cấu hình chương trình nhỏ. Bật tải bản phát triển WeChat theo từng dự án và xác nhận mỗi lần tải. Xem lịch sử cục bộ và mở WeChat để gửi duyệt và phát hành. Kiểm tra trạng thái phân phối trên App Store theo quốc gia hoặc vùng. Đã sửa liên kết đến bảng điều khiển thông báo. Nhấn số phiên bản để xem lại nội dung cập nhật.

**v0.1.19** · [Tên miền và chứng chỉ](../domains.md) · [App Store · Phát hành phiên bản này](../apple-release.md) · [Quyền riêng tư và mạng](../privacy.md) · [Kiểm tra gói ngoại tuyến](../store-release-audit.md)

Dùng thông tin đăng nhập cửa hàng cho phiên này hoặc lưu trên máy tính. Hãy sao lưu trước. Dùng cụm mật khẩu ít nhất 12 ký tự để mã hóa thông tin đăng nhập đã lưu, dữ liệu xét duyệt và tệp ký được quản lý của mọi khách hàng. Tệp gốc bên ngoài và bản sao lưu cũ không đổi. Không thể khôi phục mật khẩu đã mất.

---

## Bắt đầu nhanh

> Hãy dùng [bản phát hành chính thức](https://github.com/happydigua/AppRecch/releases/latest) và CLI đi kèm có thể cài từ phần cài đặt của ứng dụng máy tính. Các bước biên dịch dưới đây chỉ dành cho việc xác minh.

Yêu cầu [Rust](https://rustup.rs) 1.92+ và các thư viện hệ thống của Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Kết nối công cụ AI (MCP)

```bash
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Giấy phép

Từ v0.1.17, [giấy phép sử dụng miễn phí và kiểm tra mã nguồn (tiếng Anh và tiếng Trung)](../../LICENSE) được áp dụng. Các bản phát hành đến hết v0.1.16 giữ nguyên [giấy phép ban đầu](../licenses/LICENSE-through-v0.1.16.txt).

Cá nhân và doanh nghiệp được dùng miễn phí bản chính thức để phát hành và bảo trì ứng dụng thương mại của mình. Khi được khách hàng ủy quyền, bạn có thể thu phí dịch vụ phát hành và bảo trì ứng dụng của họ. Bạn không phải chia sẻ doanh thu.

Bạn có thể xem, sao chép, biên dịch và kiểm thử mã nguồn để xác minh. Việc sửa đổi, phát hành dưới thương hiệu khác, phân phối lại, bán lại, tích hợp vào sản phẩm khác hoặc cung cấp dịch vụ cho bên thứ ba trực tiếp sử dụng các chức năng đều cần được cho phép trước bằng văn bản, kể cả khi miễn phí.
