# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

Terjemahan ini membantu pembacaan; README berbahasa Inggris adalah versi acuan. Dokumentasi dan antarmuka mungkin masih berbahasa Inggris.

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Berikan agen ruang kerjanya sendiri, bukan milik Anda.**

Agent Computer menyediakan ruang kerja Linux persisten bagi agen yang kompatibel untuk berkas masukan, draf, dan hasil akhir. Hentikan hari ini lalu lanjutkan laporan besok tanpa memerlukan percakapan asli. Anda memberikan izin terpisah untuk perintah, operasi browser, dan berkas tersimpan.

**Pratinjau pengembang Linux tahap awal.** Akses desktop penuh masih dalam pengembangan.

**[Instal CLI](#install-the-cli) · [Sebelum memulai](#before-you-start) · [Buat ruang kerja](#create-your-persistent-workspace) · [Lihat penampil browser](#see-the-browser-handoff) · [Panduan](#guides)**

<a id="see-the-browser-handoff"></a>
## Lihat alih kendali browser

**Penampil ini adalah fitur eksperimental Podman.** [Pastikan Chromium dapat berjalan di ruang kerja Anda dengan sandbox aktif](docs/workspace-guide.md#work-with-a-browser-inside-the-computer). Chromium gagal dimulai dalam pengujian kami dengan konfigurasi bawaan Podman dan Docker dalam mode rootless. Kami belum berhasil memverifikasi alih kendali langsung di dalam kontainer.

Pada host Linux yang didukung, [pratinjau browser offline dengan KVM](docs/microvm.md#use-the-browser-from-an-mcp-client) menyediakan alat browser melalui MCP. Penampil memerlukan Podman.

![Penampil browser desktop Agent Computer dalam kontrol manual, menampilkan contoh laporan pengembalian barang dan tombol Return to agent](docs/screenshots/browser-handoff-desktop.png)

*Tangkapan layar desktop penampil browser dengan contoh laporan dan ruang kerja pengujian lokal.*

<a id="what-you-can-do-with-it"></a>
## Yang dapat Anda lakukan

<a id="pick-up-a-report-tomorrow"></a>
### Lanjutkan laporan besok

Berikan file CSV kepada agen dan minta agar laporan singkat disimpan di sampingnya. Hentikan ruang kerja setelah selesai. Besok, jalankan kembali dan buka laporan yang telah disimpan atau minta sesi baru untuk memperbaikinya. Anda tidak perlu membuka chat asli untuk mendapatkan file itu kembali. Ruang kerja menyimpan file, bukan ingatan agen tentang percakapan.

<a id="check-the-same-page-your-agent-sees"></a>
### Periksa halaman yang sama dengan yang dilihat agen

Jika Chromium berjalan dengan sandbox aktif, minta agen membuka laporan HTML yang tersimpan dan memeriksa tata letaknya. [Pratinjau Podman](#see-the-browser-handoff) dirancang agar Anda dapat memeriksa halaman lokal, mengambil alih kendali, dan mengembalikan tab yang sama kepada agen.

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### Serahkan hasil tanpa menyerahkan seluruh komputer

Misalnya, agen kedua hanya perlu meninjau laporan. Hubungkan agen tersebut ke ruang kerja dengan izin membaca file tertentu itu, tanpa memberikan akses ke perintah. Status ruang kerja tersedia secara bawaan; menjalankan perintah, menggunakan browser, dan membaca hasil yang disimpan memerlukan izin terpisah.

*Bagian dari [infrastruktur tim agen Soulsteads](https://github.com/soulsteads/soulsteads); berfungsi secara independen dari runtime agen.*

<a id="where-it-fits"></a>
## Kapan menggunakannya

Gunakan Agent Computer bersama agen yang telah Anda jalankan. Anda dapat mengelola ruang kerja dari baris perintah atau menghubungkan agen yang mendukung MCP. Tidak diperlukan harness Soulsteads atau layanan pendamping. Gunakan pratinjau ini dengan agen lokal dan operator yang tepercaya.

Siklus hidup lokal di Linux, CLI perintah guest yang dibatasi, dan adaptor stdio MCP yang terikat pada ruang kerja telah diimplementasikan dalam pratinjau ini.

<a id="before-you-start"></a>
## Sebelum memulai

- **CLI dan host ruang kerja:** CLI dikemas untuk Linux dan macOS (x86-64 dan ARM64). Ruang kerja itu sendiri memerlukan Linux dengan [Podman atau Docker](docs/workspace-guide.md#use-docker-instead) rootless yang didukung; CLI macOS tidak menyediakan host, engine, atau VM tersebut. Tidak ada paket Windows yang diterbitkan.
- **Cakupan pratinjau:** Gunakan dengan agen lokal dan operator tepercaya. Penampil browser merupakan pratinjau Podman lokal; akses desktop penuh dan kombinasi runtime/browser tertentu memiliki batas tersendiri.
- **Periksa host:** jalankan `agent-computer --version` setelah instalasi, lalu `agent-computer doctor` pada host Linux ruang kerja. Ikuti penyiapan ruang kerja di bawah ini.

<a id="install-the-cli"></a>
## Instal CLI

[Pilih arsip native atau paket Debian](packaging/README.md) untuk host Anda. Penginstal tidak mengubah pengaturan engine dan ruang kerja Anda.

Instal CLI yang telah diterbitkan tanpa melakukan clone pada repositori:

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

Penginstal memilih rilis stabil terbaru, memeriksa arsip yang dipilih terhadap manifes rilis, dan menginstal ke `~/.soulsteads/bin`. Lihat [verifikasi rilis dan Homebrew](packaging/README.md#homebrew) untuk alternatif serta penggunaan offline.

Jalankan pemasang yang sama untuk memperbarui CLI terverifikasi di lokasi standar. Ruang kerja dan sesi yang sedang berjalan tidak diubah. Tambahkan `-s -- --version v0.3.0` setelah `bash` untuk memilih versi tertentu. Gunakan `-s -- --replace` hanya jika Anda memang ingin mengganti berkas yang tidak dapat diverifikasi.

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## Buat ruang kerja persisten Anda

Setelah menginstal CLI yang diterbitkan, [siapkan ruang kerja bernama](docs/workspace-guide.md#create-your-persistent-workspace) di host Linux Anda sendiri. Gunakan Podman atau Docker rootless, sediakan image yang diperlukan agen, dan gunakan kembali ruang kerja tersebut di berbagai sesi. Pratinjau microVM KVM opsional memerlukan host Linux yang kompatibel dan guest yang disiapkan operator.

**Keberhasilan pertama:** setelah `init` dan `start`, pastikan status ruang kerja `running`. Simpan berkas, hentikan ruang kerja, dan buka kembali untuk memastikan berkasnya masih ada. Status berjalan memverifikasi siklus hidup ruang kerja, bukan kesiapan browser.

<a id="guides"></a>
## Panduan

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Pengaturan Docker](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Hubungkan klien MCP](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Periksa browser offline dan siapkan penampil](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Pulihkan pekerjaan setelah koneksi terputus](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Masukkan file dan ambil hasil](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Peta jalan](ROADMAP.md) · [Pengemasan](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
