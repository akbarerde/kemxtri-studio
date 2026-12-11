# Rencana perbaikan KEMXTRI Studio

## Tindak lanjut audit UI/UX

Delapan temuan di [audit Windows](UI-UX-AUDIT.md) menjadi cakupan pekerjaan ini. Panduan visualnya adalah [Design System KEMXTRI](DESIGN.md). Verifikasi tiap temuan dicatat di [daftar tugas](TASKS.md).

1. **Lindungi pekerjaan operator.** Simpan draf canvas per gelang selama sesi navigasi. Bersihkan draf saat layout disimpan, objek dihapus, atau proyek diganti lewat impor. Hitung centang langkah dari prasyarat cetak. Berikan default angka yang terlihat dan validasi field generator sebelum mengubah data.
2. **Sederhanakan navigasi Studio.** Mulai di Projects. Tampilkan navigasi yang bisa dioperasikan melalui keyboard, penanda destinasi aktif, pilihan tema yang bekerja, serta isi Code Registry dan History dari database lokal. Gunakan ruang title bar untuk perintah yang dapat dijalankan.
3. **Pulihkan ruang kerja dan tema.** Tempatkan buat/impor proyek di bagian atas. Sesuaikan ringkasan, sidebar, dan form terhadap ruang yang tersedia pada 1024 × 680 dan 1440 × 900. Terapkan kembali token Nova setelah pergantian tema, termasuk ketika mengikuti tampilan Windows.
4. **Perjelas penghapusan.** Satukan jalur toolbar dan perintah baris melalui alert dialog dengan objek, cakupan, batal, dan konfirmasi. Pertahankan pilihan yang gagal agar dapat dicoba lagi.
5. **Buktikan hasil.** Ulangi skenario audit melalui view produksi dengan data uji terisolasi, periksa layout dan tema pada jendela Windows, lalu jalankan format, Clippy, dan seluruh tes workspace, termasuk pembanding PDF cetak ulang.

## Hasil yang harus diperoleh operator

Operator memulai dengan database baru, bekerja offline, dan mengelola sendiri artwork, tabel, file proyek `.kemxtri` serta backup penuh. File proyek memindahkan satu proyek antar-PC. Backup penuh memulihkan seluruh database dan aset milik operator.

Jika hanya lembar ke-3 rusak, operator harus dapat memilih lembar ke-3 dari riwayat cetak. PDF pengganti berisi satu halaman dengan kode, urutan gelang, nomor lembar dan posisi seperti pada PDF asal. Cetak ulang memakai kode yang sudah diterbitkan.

Aplikasi penerima mengenali gelang melalui kolom kode di CSV dan menolak impor yang memuat kode ganda. Studio perlu mendeteksi masalah sebelum gelang dicetak. Kode yang diketik, dibuat atau diimpor harus diawali huruf atau angka. Kode seperti `000123` harus tetap utuh pada data, QR dan CSV. Kolom keterangan boleh diawali tanda baca.

## Urutan pengerjaan

1. **Konsistensi cetak.** Lindungi input yang dipakai selama render sampai riwayat cetak dan kunci tersimpan. Jalur Continue dan klik Preview harus menyimpan revisi kanvas yang sama. Hubungkan cetak ulang satu lembar ke pemetaan lembar yang sudah tersedia di host.
2. **Identitas gelang.** Periksa nilai saat suatu kolom diketahui sebagai kolom kode, termasuk saat impor, pemilihan kolom QR dan penerbitan baru. Tunjukkan nomor baris serta nama kolom untuk nilai yang perlu diperbaiki. Pertahankan aturan benturan kode dan identitas cetakan lama ketika mencetak ulang.
3. **Pindah PC dan pemulihan.** Hubungkan inspeksi, impor dan ekspor `.kemxtri` ke jendela Studio. Penggantian proyek yang sudah ada memerlukan persetujuan. Uji backup database baru setelah cetak dan pemulihan di direktori kosong. Samakan pemeriksaan kompatibilitas backup lama dengan pemeriksaan migrasi saat membuka database.
4. **Alur kerja di jendela.** Tampilkan status kesiapan, pekerjaan aktif dan hasil ekspor untuk gelang yang sedang dibuka. Sediakan pilihan teks atau QR di kanvas, akses keyboard pada tabel, pesan formulir sesuai kesalahan, serta teks Preview yang terbaca. Gunakan status lokal yang sesuai dengan aplikasi offline.
5. **Verifikasi.** Gunakan fixture lokal untuk proyek, gambar, kode dan folder keluaran. Jalankan pemeriksaan format, Clippy dan seluruh tes workspace. Catat hasil sesungguhnya di [TASKS.md](TASKS.md).

## Kriteria penerimaan

| Skenario | Bukti yang diperiksa |
| --- | --- |
| Ekspor pertama | Perubahan input selama render tidak dapat menghasilkan PDF yang berbeda dari revisi yang terkunci. |
| Cetak ulang | Cetak batch minimal tiga lembar. Pilih satu nomor lembar. Bandingkan halaman PDF pengganti dengan halaman asal serta periksa jumlah halaman dan berkas keluaran. |
| Preview dan kesiapan | Kedua jalur menuju Preview memakai revisi tersimpan terakhir yang disetujui. Operator mengetahui apa yang harus dilengkapi sebelum memilih folder ekspor. |
| Validasi identitas | Nol di depan tetap terbaca. Kesalahan pada kolom kode ditunjukkan sebelum penerbitan. Duplikat ditolak dan keterangan biasa tetap dapat memuat tanda baca. |
| Transfer dan restore | Setelah pindah PC atau memulihkan backup buatan sendiri, gelang pada lembar yang sudah terbit dapat dicetak ulang dengan isi dan posisi semula. |
| Interaksi | Tabel dapat dipakai dengan keyboard. Status ekspor selesai tetap terlihat dan operator dapat menindaklanjuti kesalahan formulir. |
