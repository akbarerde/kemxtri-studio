# Tugas perbaikan Studio

Kriteria produk dan urutan pelaksanaan ada di [PLAN.md](PLAN.md). Centang menandai pekerjaan yang sudah diperiksa.

## Tindak lanjut audit UI/UX

- [x] Draf QR tetap tersedia setelah Back, Forward, breadcrumb, pencarian, dan perpindahan gelang.
- [x] Startup menuju Projects dan operator dapat memulai pekerjaan lewat keyboard.
- [x] Centang Artwork, Data, dan Canvas mengikuti kondisi yang benar-benar tersimpan.
- [x] Aksi buat/impor terlihat pada ukuran minimum dan form dapat digunakan tanpa memecah teks dashboard.
- [x] Tema Nova bertahan melalui terang → gelap → terang pada permukaan utama, sidebar, popover, dan input.
- [x] Default generator terlihat. Nilai yang keliru tetap di field dengan pesan dan fokus untuk memperbaikinya.
- [x] Penghapusan proyek/gelang menunjukkan cakupan, mendukung batal, serta menyebut dan memilih kembali objek yang gagal.
- [x] Setiap destinasi yang tampil berfungsi, menunjukkan pilihan aktif, dan dapat dijangkau dengan keyboard.
- [x] Lulus tes regresi, pemeriksaan jendela Windows, format, Clippy, dan tes workspace.

Pemeriksaan 11 Desember 2026 meluluskan `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, dan **62 tes** melalui `cargo test --workspace --locked -j 1`. Tujuh tes berada di crate aplikasi. Tes cetak ulang membandingkan raster lembar ketiga dengan raster PDF penggantinya. Ukuran jendela, warna terukur, dan hasil tiap skenario ada di [laporan verifikasi](UI-UX-AUDIT.md#hasil-verifikasi-perbaikan).

## Cetak dan kode

- [x] Lindungi input ekspor pertama sampai transaksi pencatatan selesai.
- [x] Satukan penyimpanan kanvas saat masuk ke Preview.
- [x] Sediakan cetak ulang satu lembar dari riwayat dan uji lembar ke-3 terhadap PDF asli.
- [x] Validasi awalan dan benturan pada kolom identitas di host. Pertahankan kode lama untuk cetak ulang serta nol di depan pada CSV.

## Transfer dan pemulihan

- [x] Hubungkan ekspor dan impor proyek milik operator beserta konfirmasi penggantian.
- [x] Periksa backup dan restore database baru setelah cetak, termasuk kesamaan lembar saat cetak ulang.
- [x] Sesuaikan kompatibilitas backup untuk riwayat modul pensiun dan uji kasus migrasi tersendiri.

## Antarmuka

- [x] Sediakan preset QR dan teks pada kanvas.
- [x] Periksa kesiapan sebelum memilih folder, cegah pengiriman berulang, dan pertahankan hasil ekspor.
- [x] Perbaiki akses keyboard pada baris proyek dan gelang, pesan pembuatan proyek, dan kontras teks pada Preview.
- [x] Selaraskan indikator koneksi dengan alur kerja offline.

## Pemeriksaan akhir

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace --locked -j 1`

## Hasil verifikasi

Pemeriksaan dijalankan di Windows dengan Rust 1.100.0. Format dan Clippy lulus. Seluruh 59 tes workspace lulus.

| Alur operator | Hasil |
| --- | --- |
| Lembar ke-3 | Batch uji berisi 65 gelang dalam tiga lembar. Dari jendela GPUI, operator memilih lembar 3 dan memperoleh satu PDF satu halaman. Hasil render halaman itu identik piksel demi piksel dengan halaman ketiga PDF asal. Hanya gelang baris 61–65 yang tercetak. |
| Pindah PC dan restore | Setelah impor `.kemxtri` maupun pemulihan backup penuh ke database baru, lembar ke-3 tetap identik pada render selebar 1.200 piksel. Seluruh 65 kode tetap terdaftar. Pembatalan penggantian proyek mempertahankan gelang lokal. |
| Perubahan selama ekspor pertama | Perubahan posisi elemen saat PDF sedang dibuat membatalkan ekspor. Folder keluaran tetap kosong, data masih dapat diedit, dan percobaan berikutnya berhasil. |
| Identitas gelang | Kode `000123` tetap utuh di CSV. Studio menolak duplikat, awalan tanda baca, dan nilai kosong pada kolom identitas. Pesan menunjuk baris dan kolom. Kolom keterangan menerima tanda baca. Kode historis dari cetakan lama dapat dicetak ulang. |
| Pemulihan riwayat | Backup dengan riwayat modul `inventory` dapat dipulihkan. Jika backup mendahului pembuatan suatu gelang, kode yang sudah pernah diterbitkan untuk gelang itu tetap tercatat sebagai kode pensiun. |
| Alur jendela | Tab, Spasi, dan Enter memilih serta membuka baris. Kembali mengembalikan fokus ke gelang. Klik Preview dan Continue sama-sama menyimpan kanvas yang berubah. Tes juga memeriksa pilihan teks dan QR, nomor lembar di luar batas, status ekspor, dan nama proyek di atas 120 karakter. |
| Tampilan dan koneksi | Rasio kontras teks bantuan Preview terhadap permukaan sekundernya adalah 16,12∶1 pada tema terang dan 14,27∶1 pada tema gelap, dihitung dari warna tema. Indikator ruang kerja lokal ditampilkan tanpa pemeriksaan koneksi TCP. |

Perbandingan memakai PDF yang dihasilkan Studio. Interaksi jendela memakai pengujian GPUI dengan pemilih berkas simulasi. Printer fisik dan aplikasi penerima CSV belum diuji.

Tes regresi berada di [alur cetak dan pemulihan](../crates/host/tests/print_workflow.rs) dan [pengujian jendela Studio](../app/src/shell.rs).
