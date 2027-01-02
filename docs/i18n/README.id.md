<div align="center">

# AppRecch

**Unggah iOS `.ipa` ke App Store dari Windows & Linux tanpa Mac — publikasi terpadu untuk 14+ toko aplikasi global & Tiongkok.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Total pengguna](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Total pengguna](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Total pengguna](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · **🇮🇩 Bahasa Indonesia**

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Penerbit aplikasi multi-toko lokal" width="900" />

</div>

<br />

AppRecch adalah manajer rilis **100% lokal tanpa server perantara**. Arahkan ke folder build Anda dan distribusikan paket `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, dan `.msix` ke **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore, dan RuStore** dalam satu alur.

---

## Keunggulan Utama

- **Unggah iOS `.ipa` dari Windows & Linux tanpa Mac atau Apple Transporter**: unggah langsung ke App Store Connect, pantau pemrosesan, perbarui versi, dan kirim untuk ditinjau; sekaligus kelola sertifikat, Bundle ID, dan profil Apple.
- **14+ toko aplikasi global & Tiongkok dalam satu dasbor**: pantau versi aktif, status peninjauan, dan alasan penolakan secara real time.
- **Alur rilis 3 langkah + pemeriksaan lokal sebelum kirim**: pemindaian paket otomatis, penandaan toko yang sedang ditinjau, validasi tanda tangan & teks lokal, serta progres unggah real time.
- **Kelola metadata toko, tangkapan layar, dan sertifikat di satu tempat**: sinkronkan teks dan gambar dengan penyesuaian ukuran otomatis, plus brankas lokal sertifikat Android, HarmonyOS, dan Apple.
- **Ekspor & pulihkan terenkripsi lokal (file .age)**  Arsip terenkripsi mencakup aplikasi, media, riwayat, tanda tangan, kredensial toko dan push, serta data program mini lama. Variabel lingkungan, kunci cloud dan paket instalasi dikecualikan. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + Server MCP**: siap digunakan bersama Claude Code, Codex, Gemini CLI, dan Cursor.

---

## Toko Aplikasi yang Didukung

Dukungan transparan sesuai batas API resmi masing-masing toko:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (baca saja)

---

## Privasi dan jaringan

Operasi daring terhubung langsung ke layanan yang dipilih. Tim AppRecch tidak menyimpan kredensial Anda.

**Hitungan pengguna anonim (v0.1.25+)** · Saat pertama kali dipakai, komputer ini dihitung satu kali saja sebagai pengguna Mac, Windows, atau Linux. Totalnya terbuka untuk umum di Pengaturan → Tentang dan di GitHub. Aplikasi mengirim satu permintaan ke GitHub, dan GitHub yang menghitung. Aplikasi tidak menyimpan berkas dan tidak mengirim ID perangkat atau data akun, aplikasi, maupun toko. Fitur ini aktif secara bawaan. Anda dapat mematikannya di Pengaturan → Privasi dan jaringan sebelum dihitung. Hitungan yang sudah tercatat tidak dapat dibatalkan. [Privasi dan jaringan](../privacy.md#anonymous-user-count)

**v0.1.25** · Rilis dari alat AI cukup dengan meminta: “Gunakan AppRecch untuk merilis versi baru ke semua toko.” AI lebih dulu menampilkan versi, catatan rilis, dan masalah tiap toko, lalu mengunggah hanya setelah Anda setuju. Jika sudah terhubung sebelumnya, perbarui alat baris perintah di halaman alat AI, lalu mulai ulang alat AI. Hitungan pengguna baru yang publik dan anonim: setiap komputer dihitung sekali saat pertama dipakai, sebagai Mac, Windows, atau Linux. Lihat totalnya di Pengaturan → Tentang. Aktif secara bawaan dan dapat dimatikan di Pengaturan → Privasi dan jaringan sebelum dihitung. Pengingat aturan toko kini ada di ikon lonceng di atas dengan daftar sendiri. Bilah sisi dan Tentang menautkan ke proyek GitHub.

**v0.1.24** · “Halaman toko” memiliki tab baru “Perbarui info saja”: ubah teks, ikon, dan tangkapan layar aplikasi yang sudah terbit, lalu kirim untuk ditinjau tanpa versi baru. Berlaku untuk Huawei (HarmonyOS, Android, dan global), Honor, Xiaomi, OPPO, Meizu, Google Play, dan Samsung. Amazon dan Microsoft hanya teks. Ada pratinjau dan konfirmasi sebelum pengiriman. Proses berhenti jika ada yang sedang ditinjau atau ada versi baru yang belum terbit. Pengelolaan program mini dihapus. Data yang tersimpan tetap ada di komputer ini.

**v0.1.23** · Dasbor dan pemeriksaan sebelum pengiriman menampilkan aturan baru App Store dan Google Play yang memengaruhi tiap aplikasi, lengkap dengan sisa hari, yang harus dilakukan, dan halaman resmi. Saat AppRecch terbuka, notifikasi sistem muncul 30, 14, 7, 3, dan 1 hari sebelumnya serta pada hari itu. Anda dapat mematikannya. Pengingat tidak pernah memblokir rilis. Tandai sebagai selesai atau tidak berlaku.

**v0.1.22** · Tombol ekspor di halaman Cadangkan & pulihkan berfungsi lagi; sebelumnya selalu nonaktif. Ekspor dan pemulihan kini terpisah, menyebutkan bahwa hanya klien saat ini yang tercakup, dan menampilkan hasil di bawah tombol. Pengaturan kini dibagi menjadi lima tab, dari opsi umum hingga enkripsi dan informasi versi. Sakelar privasi dan jaringan langsung disimpan saat diubah.

**v0.1.20** · Halaman alat AI berisi contoh perintah untuk meninjau dan mengonfirmasi pengaturan program mini. Aktifkan unggahan versi pengembangan WeChat per proyek dan konfirmasikan setiap unggahan. Lihat riwayat lokal dan buka WeChat untuk peninjauan dan penerbitan. Periksa ketersediaan App Store berdasarkan negara atau wilayah. Tautan konsol notifikasi telah diperbaiki. Klik nomor versi untuk melihat kembali catatan rilis.

**v0.1.19** · [Domain dan sertifikat](../domains.md) · [App Store · Rilis versi ini](../apple-release.md) · [Privasi dan jaringan](../privacy.md) · [Periksa paket secara luring](../store-release-audit.md)

Gunakan kredensial toko untuk sesi ini saja atau simpan di komputer ini. Cadangkan dahulu. Gunakan frasa minimal 12 karakter untuk mengenkripsi kredensial tersimpan, data peninjauan dan berkas tanda tangan yang dikelola untuk semua klien. Berkas asli eksternal dan cadangan lama tetap sama. Frasa yang hilang tidak dapat dipulihkan.

---

## Mulai Cepat

> Gunakan [rilis resmi](https://github.com/happydigua/AppRecch/releases/latest) dan CLI bawaan yang bisa dipasang dari pengaturan aplikasi desktop. Langkah kompilasi di bawah hanya untuk verifikasi.

Memerlukan [Rust](https://rustup.rs) 1.92+ dan dependensi sistem Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Integrasi Alat AI (MCP)

```bash
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Lisensi

Mulai v0.1.17 berlaku [lisensi penggunaan gratis dan peninjauan kode sumber (bahasa Inggris dan Mandarin)](../../LICENSE). Rilis hingga dan termasuk v0.1.16 tetap menggunakan [lisensi semula](../licenses/LICENSE-through-v0.1.16.txt).

Individu dan perusahaan dapat menggunakan versi resmi secara gratis untuk menerbitkan dan memelihara aplikasi komersial sendiri. Dengan izin klien, Anda juga dapat memungut biaya atas layanan tersebut untuk aplikasi mereka. Tidak ada kewajiban berbagi pendapatan.

Anda boleh meninjau, mengkloning, mengompilasi, dan menguji kode sumber untuk verifikasi. Modifikasi, penerbitan dengan merek lain, distribusi ulang, penjualan kembali, integrasi ke produk lain, atau pemberian akses langsung kepada pihak ketiga melalui layanan yang dihosting memerlukan izin tertulis sebelumnya, meskipun gratis.
