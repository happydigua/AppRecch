<div align="center">

# AppRecch

**Tải trực tiếp iOS `.ipa` lên App Store từ Windows & Linux không cần Mac — phát hành tất cả trong một lên 14+ kho ứng dụng toàn cầu & Trung Quốc cùng Mini Program.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · **🇻🇳 Tiếng Việt** · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Công cụ phát hành ứng dụng đa kho cục bộ" width="900" />

</div>

<br />

AppRecch là công cụ quản lý phát hành **chạy 100% cục bộ, không máy chủ trung gian**. Chỉ cần trỏ tới thư mục build để phân phối `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix` và Mini Program (WeChat / Alipay / Douyin) tới **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore và RuStore** trong một quy trình thống nhất.

---

## Điểm nổi bật

- **Tải iOS `.ipa` lên App Store từ Windows & Linux không cần Mac hay Apple Transporter**: tải phân mảnh trực tiếp lên App Store Connect, tự động cập nhật phiên bản và gửi duyệt, đồng thời quản lý chứng chỉ, Bundle ID và provisioning profile của Apple.
- **14+ kho ứng dụng toàn cầu & Trung Quốc trên một bảng điều khiển**: theo dõi phiên bản đang phát hành, tiến độ duyệt và lý do từ chối theo thời gian thực.
- **Tải lên Mini Program WeChat / Alipay / Douyin một chạm**: tự động nhận diện nền tảng, AppID và phiên bản (`manifest.json` / `package.json`) từ thư mục máy cục bộ, tải mã nguồn và mở thẳng trang gửi duyệt chính thức.
- **Quy trình phát hành 3 bước kèm kiểm tra trước khi gửi**: tự quét gói mới, tự đánh dấu kho đang duyệt để tránh xung đột, kiểm tra chữ ký và mô tả cục bộ, hiển thị tiến độ theo byte thời gian thực.
- **Quản lý tập trung mô tả, ảnh chụp màn hình và chứng chỉ ký**: so sánh, đồng bộ nội dung đa kho tự điều chỉnh kích thước ảnh cùng kho lưu trữ chứng chỉ Android, HarmonyOS và Apple cục bộ.
- **Xuất & khôi phục mã hóa cục bộ (tệp .age)**  Bản sao mã hóa gồm ứng dụng, nội dung, lịch sử, chữ ký, thông tin xác thực cửa hàng, thông báo đẩy và chương trình nhỏ. Không gồm biến môi trường, khóa đám mây và gói cài đặt. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + MCP Server**: tích hợp mượt mà với Claude Code, Codex, Gemini CLI và Cursor.

---

## Các kho ứng dụng hỗ trợ

Hiển thị minh bạch đúng khả năng API chính thức:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (chỉ đọc) · **Mini Program WeChat / Alipay / Douyin**

---

## Bắt đầu nhanh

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
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Giấy phép

Phát hành theo giấy phép [CC BY-NC-SA 4.0](../../LICENSE). Miễn phí cho mục đích phi thương mại; mọi mục đích thương mại cần giấy phép thương mại riêng.
