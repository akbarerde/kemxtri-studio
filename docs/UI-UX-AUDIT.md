# Audit UI/UX KEMXTRI Studio

**11 Desember 2026 · Windows · GPUI Kit 0.13 · audit awal pada revisi `008923a`**

## Hasil verifikasi perbaikan

| Temuan | Hasil uji setelah perbaikan |
| --- | --- |
| Draf canvas | QR yang belum disimpan kembali setelah Back → Forward, breadcrumb, pencarian, dan perpindahan gelang. Layout di database tetap kosong sampai operator menyimpan atau melanjutkan ke Preview. Mengganti proyek lewat impor membersihkan draf lama, termasuk untuk ID gelang yang sama. |
| Halaman awal | Studio langsung membuka Projects. Tab dan Enter membuka New Project. Membatalkan form mengembalikan fokus ke tombol pembuka. |
| Kesiapan wizard | Melompat ke Preview pada gelang kosong menghasilkan nol centang dan tombol cetak nonaktif. Setelah data dibuat, hanya Data mendapat centang. |
| Ruang kerja | Pada 1024 × 680, tepi atas kedua perintah proyek berada di y = 185 px. Ketika form dibuka, lebar halaman utama 594 px dan form 430 px. Halaman diperiksa dengan database kosong dan dengan proyek. Pada 1440 × 900, sidebar 256 px dan kedua perintah tetap terlihat. |
| Tema Nova | Dalam urutan Light → Dark → Light, piksel workspace berubah dari `#FFFFFF` ke `#09090B` lalu kembali. Sidebar berubah dari `#FAFAFA` ke `#18181B` lalu kembali. Pada tema gelap, popover memakai warna card dan alpha token input sebesar 15%. |
| Generator | Default di dalam field adalah 8 karakter UID, 6 digit urutan, dan nomor awal 1. Nilai kosong atau di luar rentang serta `12x` ditolak di field terkait dengan fokus dan teks semula tetap tersedia. Nomor awal 0 dengan lebar 6 menghasilkan `000000`. |
| Hapus | Aksi baris dan toolbar membuka AlertDialog dengan nama atau jumlah, dampak terhadap data dan kode, serta pilihan batal. Pada penghapusan dua proyek, kegagalan database yang dipicu untuk proyek kedua menampilkan namanya dan mempertahankan pilihannya. Percobaan ulang berhasil. |
| Destinasi | Sidebar native menandai destinasi aktif serta mendukung Tab, panah, dan Enter. Code Registry menemukan kode lokal beserta status, proyek, gelang, dan baris. History menampilkan ekspor awal dan cetak ulang dari database. Pemilih tampilan menyediakan System, Light, dan Dark. |

Uji jendela Windows memakai direktori data sementara. Draf canvas berlaku selama sesi aplikasi. Pengujian pembaca layar, skala DPI lain, dan reduced motion berada di luar verifikasi ini. Skenario dan pemeriksaan workspace tercatat di [TASKS.md](TASKS.md).

## Kondisi awal

Tabel berikut merekam perilaku dan nomor baris sebelum perbaikan pada revisi `008923a`.

Pada gelang dengan artwork dan 65 baris kode, satu objek QR yang baru ditambahkan hilang setelah operator menekan Back lalu Forward pada bilah navigasi. Ini prioritas pertama karena perubahan desain cetak dapat hilang saat operator sekadar berpindah halaman. Prioritas berikutnya adalah akses ke Projects dari jendela awal, terutama dengan keyboard.

## Temuan pada jendela Windows

| Prioritas | Cara mereproduksi dan dampak | Perbaikan yang dapat diuji |
| --- | --- | --- |
| Tinggi | **Draf canvas hilang.** Tambahkan satu QR, biarkan `Save layout` belum ditekan, lalu gunakan Back dan Forward pada bilah navigasi. Sebelum Back ada satu objek di canvas dan nol tersimpan. Setelah kembali, canvas berisi nol objek. | Pertahankan draf per gelang atau tawarkan simpan/buang ketika meninggalkan perubahan. Ulangi lewat breadcrumb dan pencarian. Kembali ke gelang harus memulihkan QR atau mencerminkan keputusan eksplisit operator. [Pelepasan draf](../app/src/shell.rs#L8742) · [Navigasi antarobjek](../app/src/shell.rs#L9324) |
| Tinggi | **Instalasi kosong membuka Team.** Pusat layar menampilkan `This page will be rebuilt.` dan sidebar menyebut chat. Baru setelah memilih Studio lewat tombol mode di title bar, operator menemukan Projects. Tombol mode tidak mendapat fokus dalam 16 kali Tab. Saat menu dibuka dengan klik, Down lalu Enter tidak memilih mode dan Escape membiarkan menu terbuka. | Masuk langsung ke Projects. Jika pemilih mode masih diperlukan, gunakan menu GPUI yang dapat dioperasikan dengan Tab, panah, Enter, dan Escape, lalu pulihkan fokus ke pemicu. [Mode awal](../app/src/shell.rs#L175) · [Pemicu menu](../app/src/shell.rs#L954) · [Pemilihan halaman](../app/src/shell.rs#L6374) |
| Sedang | **Langkah kosong terlihat selesai.** Buka gelang baru dan langsung pilih `Preview + Merge`. Artwork, Data, dan Canvas mendapat centang, sementara preview meminta artwork, menunjukkan nol baris, dan menonaktifkan cetak. | Hitung status tiap langkah dari artwork, data, dan layout tersimpan. Perpindahan tab hanya memperbarui lokasi. Setelah lompatan yang sama, ketiga langkah harus tetap menunjukkan pekerjaan yang belum selesai. [Status stepper](../app/src/shell.rs#L6047) · [Prasyarat cetak](../crates/host/src/workflows/generate.rs#L136) |
| Sedang | **Aksi awal dan isi halaman kalah ruang.** Pada 1024 × 680, bagian atas `New Project` berada di y = 747 dan `Import project` di y = 749. Operator harus menggulir melewati tiga metrik nol dan grafik kosong. Setelah `New Project` dibuka, sidebar 256 px dan form 512 px menyisakan 256 px di tengah. Teks kartu terpotong menjadi potongan satu atau dua huruf per baris. | Tempatkan buat/impor di header atau empty state awal. Sesuaikan sidebar, panel form, dan susunan metrik ketika area kerja menyempit. Pada ukuran minimum, kedua perintah harus langsung terlihat dan teks pendamping form tetap terbaca. [Susunan halaman](../app/src/shell.rs#L2602) · [Lebar awal panel](../app/src/shell.rs#L8106) |
| Sedang | **Pergantian mode menimpa warna aplikasi.** Sesudah beralih dari terang ke gelap, piksel latar workspace terukur `#0A0A0A`. Fungsi aplikasi meminta `#18181B` dalam update yang juga mengganti mode. GPUI 0.13 kemudian memuat konfigurasi mode terdaftar. | Aktifkan mode tujuan dahulu dan terapkan token tujuan setelahnya, atau daftarkan kedua konfigurasi lengkap. Uji terang → gelap → terang pada workspace, sidebar, popover, dan input transparan terhadap token preset. [Pembaruan tema](../app/src/theme.rs#L45) · [Kontrak Theme 0.13](https://docs.rs/gpui-component/0.13.0/gpui_component/theme/struct.Theme.html#method.update) |

## Temuan dari kode

| Prioritas | Perilaku yang perlu diperbaiki | Kriteria penerimaan |
| --- | --- | --- |
| Tinggi | **Input angka yang keliru dapat menghasilkan kode berbeda.** Form pembuatan data menerima teks bebas. Nilai nonnumerik atau nol secara diam-diam menjadi panjang UID 8, jumlah digit 6, atau nomor awal 1. Sebagai contoh, `12x` pada nomor awal diproses sebagai `1`. | Sediakan default yang terlihat. Bila pengguna mengetik nilai salah, pertahankan isinya, tampilkan pesan di field terkait dan tahan proses pembuatan. [Pembacaan parameter generator](../app/src/shell.rs#L9856) |
| Sedang | **Konfirmasi hapus menyembunyikan cakupan dan kegagalan.** Tombol berubah menjadi `Confirm delete`. Menghapus proyek juga menghapus gelang serta riwayat ekspornya. Handler membuang hasil gagal per objek dan menyegarkan daftar, sehingga hasil parsial sulit diketahui. | Gunakan AlertDialog dengan nama atau jumlah objek, konsekuensi, `Cancel` dan aksi hapus yang spesifik. Jika satu objek gagal, sebutkan objeknya dan pertahankan jalur untuk mencoba kembali. [Toolbar](../app/src/shell.rs#L1699) · [Handler proyek](../app/src/shell.rs#L8374) · [Handler gelang](../app/src/shell.rs#L8440) · [Cakupan penghapusan](../crates/host/src/workflows/cascade.rs#L39) |
| Sedang | **Beberapa perintah berakhir di tempat.** Account, Settings, dan Help dalam menu akun memanggil aksi menutup menu. Code Registry dan History menuju tampilan placeholder. | Tampilkan destinasi ketika tersedia dan arahkan setiap perintah ke hasil yang dijanjikan labelnya. Sorot destinasi sidebar yang aktif. [Menu akun](../app/src/shell.rs#L625) · [Item sidebar](../app/src/shell.rs#L681) · [Halaman tujuan](../app/src/shell.rs#L6409) |

## Cakupan verifikasi

Jendela native memakai salinan sumber view produksi, hook observasi GPUI Kit, dan direktori data uji terisolasi. Pengukuran dilakukan pada 1440 × 900 dan 1024 × 680. Fokus, input keyboard, klik, hasil render, serta keadaan model diperiksa melalui GPUI. Pengujian pembaca layar, DPI Windows lain, dan reduced motion masih terbuka.

Format, Clippy, dan **59 tes workspace** lulus. Tes integrasi yang sudah ada mengonfirmasi operator dapat membuka baris proyek dan gelang lewat keyboard, meninjau impor, serta menghasilkan PDF cetak ulang yang gambarnya identik dengan lembar ketiga keluaran awal. [Tes alur cetak ulang](../app/src/shell.rs#L11069) · [Tes peninjauan impor](../app/src/shell.rs#L11212)
