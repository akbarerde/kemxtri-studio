# Audit repositori KEMXTRI Studio

11 Desember 2026 · Windows · Profil standar · Working tree `master` di atas `c99ff892fc8ff6f21594906da5a59ecfcff97965`. Audit mencakup perubahan lokal saat pemeriksaan. Sidik berkas di awal dan akhir audit cocok. Seluruh hasil audit ditulis di luar repositori.

## Keputusan rilis

Operator akan memulai produksi dengan database baru. Ekspor pertama harus mengunci revisi yang dipakai untuk membuat PDF. Tombol Continue dan judul langkah Preview harus membawa operator ke revisi kanvas yang sama. Jika satu lembar rusak, operator harus bisa mencetak ulang hanya lembar itu dengan kode dan posisi gelang seperti pada cetakan asal. Untuk pemulihan, uji backup yang dibuat Studio dari database baru setelah satu proyek dicetak. PDF, jendela aplikasi, dan pemulihan database belum diuji dalam sesi ini.

Ada **11 masalah produk**. Empat berprioritas P1 untuk instalasi baru. Satu P1 tambahan berlaku untuk migrasi database yang menyimpan riwayat modul pensiun. Pemeriksaan keamanan mencakup **18 unit** dan menghasilkan **10 dugaan yang memerlukan validasi**. Tidak ada kerentanan yang mencapai ambang konfirmasi dalam audit ini. Impor tabel dan artwork punya jalur langsung di UI. Pertukaran proyek dan pemulihan penuh punya jalur host/service, dengan keterjangkauan yang berbeda bagi pengguna. [Bukti dan kriteria validasi keamanan](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/NEEDS-VALIDATION.md>)

## Produksi cetak dan antarmuka

P1 menandai risiko hasil produksi berbeda, pemulihan gagal, atau alur inti tidak tersedia. P2 menandai hambatan penyelesaian tugas dan pemulihan dari kesalahan. P3 menandai masalah keterbacaan yang lebih sempit.

### 1. Ekspor pertama bisa mengunci revisi yang berbeda dari PDF · P1

Host membaca artwork, baris dan tata letak sebelum merender PDF. Sambil render berjalan di latar belakang, operator masih dapat menyimpan perubahan kanvas pada gelang yang belum dikunci. Ekspor semua baris melewati pemeriksaan revisi sebelum mencatat run dan mengunci data saat itu. Hasil cetak awal bisa berisi posisi lama, sementara cetak ulang membaca posisi baru.

Catat revisi seluruh input saat mulai merender. Di transaksi pencatatan ekspor, periksa revisi tersebut atau simpan snapshot yang dipakai untuk cetak ulang. Uji bahwa perubahan kanvas saat ekspor pertama menghasilkan konflik yang terlihat atau lembar cetak ulang dengan isi dan posisi yang sama. [Snapshot ekspor semua baris](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:325>) · [Pencatatan dan penguncian](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:420>) · [Penyimpanan kanvas](<D:/Projects/kemxtri-studio/crates/host/src/workflows/canvas.rs:113>) · [Ekspor di latar belakang](<D:/Projects/kemxtri-studio/app/src/shell.rs:9334>)

### 2. Backup otomatis dari database lama bisa ditolak oleh versi yang membuatnya · P1 untuk migrasi

Studio masih bisa membuka database yang menyimpan riwayat migrasi modul pensiun, misalnya `inventory`. Pembuat backup menyalin semua nama modul ke manifest. Saat backup diinspeksi untuk restore, pembaca hanya menerima modul aktif dan menandai backup itu sebagai versi lebih baru. Masalah ini relevan untuk operator yang membawa database dari versi lama.

**Uji untuk instalasi operator.** Mulai dari database baru, cetak satu proyek fiktif, buat backup penuh, lalu pulihkan ke direktori data uji yang kosong. Cetak ulang lembar yang sama. Bandingkan kode gelang, urutan baris, dan posisi pada lembar dengan cetakan sebelum backup.

Gunakan aturan kompatibilitas yang sama untuk penulisan manifest, pemeriksaan manifest, dan pemeriksaan migrasi di database cadangan. Tambahkan tes yang membuat backup dari database bermodul pensiun lalu memulihkannya ke folder kosong. [Daftar modul pensiun](<D:/Projects/kemxtri-studio/crates/project-file/src/db.rs:51>) · [Kebijakan pembukaan database lama](<D:/Projects/kemxtri-studio/crates/project-file/src/db.rs:280>) · [Penulis manifest](<D:/Projects/kemxtri-studio/crates/host/src/workflows/backup.rs:517>) · [Penolakan restore](<D:/Projects/kemxtri-studio/crates/host/src/workflows/backup.rs:629>)

### 3. Klik Preview dapat melewati penyimpanan kanvas · P1

Setelah operator mengubah tata letak yang sudah pernah disimpan, tombol Continue menyimpan perubahan sebelum membuka Preview. Klik langsung pada judul langkah Preview memanggil fungsi lain. Pratinjau membaca `canvas_saved`, lalu generator membaca tata letak lama dari SQLite.

Satukan perpindahan langkah. Tawarkan penyimpanan atau pembatalan jika kanvas telah berubah. Pastikan kedua jalur menampilkan dan mencetak revisi yang sama. [Klik langkah](<D:/Projects/kemxtri-studio/app/src/shell.rs:5848>) · [Penyimpanan lewat Continue](<D:/Projects/kemxtri-studio/app/src/shell.rs:9256>) · [Input pratinjau](<D:/Projects/kemxtri-studio/app/src/shell.rs:9283>) · [Tata letak yang dicetak](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:277>)

### 4. Operator tidak dapat memilih lembar untuk cetak ulang · P1

Operator membutuhkan satu lembar pengganti jika terjadi kerusakan. Saat ini tombol Merge meminta seluruh batch beserta file data pendamping. Host sudah dapat mencari baris yang dahulu dicetak pada nomor lembar pilihan operator. Hubungkan pilihan satu nomor lembar dari riwayat cetak ke mode `Reprint`, dengan nomor awal dan akhir yang sama. [Permintaan dari wizard](<D:/Projects/kemxtri-studio/app/src/shell.rs:9335>) · [Mode cetak ulang](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:303>) · [Pemetaan lembar ke baris](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:495>)

**Uji penerimaan cetak ulang.** Buat PDF awal yang memuat setidaknya tiga lembar, lalu pilih lembar ke-3 dari jendela Studio. PDF pengganti harus berisi tepat satu halaman. Bandingkan setiap gelang dengan lembar ke-3 PDF awal. Nilai kode, urutan gelang, dan posisi cetaknya harus sama. Alur cetak ulang memakai kode yang sudah diterbitkan dan menghasilkan PDF saja. [Keluaran mode cetak ulang](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:317>)

### 5. Perintah transfer proyek yang dijanjikan README belum tersedia di jendela · P1

Service menyediakan inspeksi, impor dan ekspor `.kemxtri`. Shell saat ini menampilkan daftar proyek, detail dan wizard. Penelusuran pemanggil di `app/src` menemukan ketiga operasi transfer hanya pada definisi service. Operator belum dapat memindahkan proyek ke PC lain lewat alur yang didokumentasikan.

Hubungkan Export project… di proyek terpilih dan Import project… di daftar. Pada impor, tampilkan hasil inspeksi dan minta keputusan jika proyek dengan ID yang sama sudah ada. Cocokkan README dengan fitur yang bisa dipakai. [Kontrak transfer proyek](<D:/Projects/kemxtri-studio/README.md:31>) · [Service transfer](<D:/Projects/kemxtri-studio/app/src/service.rs:100>) · [Rute shell](<D:/Projects/kemxtri-studio/app/src/shell.rs:6154>)

### 6. Status ekspor hilang begitu PDF selesai · P2

Setelah berhasil, shell menulis jumlah baris dan folder ke `merge_result`. Pemanggilan `refresh_merge_preview()` langsung mengosongkannya sebelum `cx.notify()`. Selama proses, tombol hanya melihat jumlah baris dan callback kemajuan dibuang. Klik ulang dapat berakhir dengan konflik pekerjaan atau file yang sudah ada.

Simpan status pekerjaan per gelang, pertahankan hasil saat menyegarkan pratinjau, dan perbarui status kunci dari host. Tampilkan folder hasil serta nonaktifkan pengiriman ulang selama pekerjaan aktif. [Penetapan hasil](<D:/Projects/kemxtri-studio/app/src/shell.rs:9341>) · [Pengosongan hasil](<D:/Projects/kemxtri-studio/app/src/shell.rs:9274>) · [Kondisi tombol](<D:/Projects/kemxtri-studio/app/src/shell.rs:5138>)

### 7. Pilihan proyek dalam tabel tidak menjadi tujuan Tab · P2

Nama proyek dan kontrol seleksi dibangun dari `div` berperan `Button` dengan `on_click`. Implementasi GPUI yang terkunci menyimpan peran aksesibilitas dan fokus secara terpisah. Baris proyek maupun gelang tersebut tidak mendaftarkan fokus atau tab stop. Pengujian shell juga membuka proyek dengan memanggil metode langsung.

Gunakan Button, Checkbox atau delegate tabel yang menyediakan navigasi keyboard. Tambahkan uji interaksi yang memilih dan membuka baris lewat keyboard, lalu memeriksa fokus setelah kembali. [Seleksi dan buka proyek](<D:/Projects/kemxtri-studio/app/src/shell.rs:1895>) · [Buka gelang](<D:/Projects/kemxtri-studio/app/src/shell.rs:2855>) · [Tes navigasi saat ini](<D:/Projects/kemxtri-studio/app/src/shell.rs:10708>)

### 8. Tombol tambah elemen hanya membuat teks · P2

Pada kanvas baru, pilihan kolom selalu dikirim sebagai `PresetDto::StaticText`. Operator dapat mencetak nilai kode sebagai teks, tetapi tidak dapat menambahkan panel QR lewat kontrol ini. Preset QR sudah tersedia di host.

Tawarkan teks dan QR pada perintah tambah elemen. Setelah kolom dipilih, tampilkan jenis elemen di kanvas dan periksa hasil cetaknya. [Pilihan preset di kanvas](<D:/Projects/kemxtri-studio/app/src/shell.rs:8884>) · [Preset QR di host](<D:/Projects/kemxtri-studio/crates/host/src/workflows/canvas.rs:142>)

### 9. Pesan kesalahan proyek menunjuk kolom yang salah · P2

Semua kegagalan dari `create_project` mengaktifkan flag yang sama dengan nama kosong. Nama sepanjang 121 karakter, misalnya, menampilkan “Name is required.” meskipun nama sudah diisi. Kegagalan basis data mendapat pesan yang sama.

Pertahankan `CommandError`, petakan kesalahan validasi ke kolom asal dan tampilkan kesalahan penyimpanan pada formulir. Untuk nama yang terlalu panjang, sebutkan batas 120 karakter. [Penanganan kesalahan](<D:/Projects/kemxtri-studio/app/src/shell.rs:9819>) · [Pesan yang ditampilkan](<D:/Projects/kemxtri-studio/app/src/shell.rs:6452>) · [Batas panjang nama](<D:/Projects/kemxtri-studio/crates/projects/src/domain/project.rs:14>)

### 10. Ekspor aktif sebelum artwork dan kanvas siap · P2

Satu baris data cukup untuk mengaktifkan Merge. Host juga mewajibkan artwork dan setidaknya satu elemen kanvas. Akibatnya operator dapat memilih folder tujuan untuk pekerjaan yang sudah dapat diketahui belum siap.

Pakai status kesiapan yang sama pada tombol dan host. Sebutkan langkah yang masih diperlukan di dekat kontrol sebelum membuka pemilih folder. [Syarat UI](<D:/Projects/kemxtri-studio/app/src/shell.rs:4998>) · [Tombol Merge](<D:/Projects/kemxtri-studio/app/src/shell.rs:5138>) · [Syarat generator](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:278>)

### 11. Teks bantuan Preview pada tema terang sedikit di bawah acuan kontras · P3

Pada keadaan tanpa gambar, teks kecil memakai `muted_foreground` (`#71717a`) di atas `secondary` (`#f4f4f5`). Rasio dari warna sumber adalah 4,40∶1. Acuan WCAG untuk teks normal adalah 4,5∶1. Ini perhitungan dari token tema.

Gunakan token teks dengan kontras memadai pada permukaan sekunder dan periksa keadaan kosong di kedua tema. [Teks bantuan](<D:/Projects/kemxtri-studio/app/src/shell.rs:5058>) · [Token tema terang](<D:/Projects/kemxtri-studio/app/src/theme.rs:129>) · [WCAG 2.2, kontras minimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)

## Perilaku jaringan pada aplikasi offline

Shell menjalankan pemeriksaan TCP untuk indikator Online saat dibuka, lalu menunggu 30 detik sebelum pemeriksaan berikutnya. Ada hingga tiga alamat publik yang dicoba bila koneksi sebelumnya gagal. Endpoint yang tercapai dapat melihat alamat IP sumber dan waktu koneksi. Fungsi tersebut tidak menulis isi proyek ke soket. Untuk produk yang dirancang sepenuhnya lokal, hilangkan pemeriksaan otomatis jika indikator itu tidak membantu operator menyelesaikan pekerjaan. [Percobaan koneksi](<D:/Projects/kemxtri-studio/app/src/shell.rs:6910>) · [Pemanggilan saat startup](<D:/Projects/kemxtri-studio/app/src/shell.rs:7989>) · [Jeda pemeriksaan](<D:/Projects/kemxtri-studio/app/src/shell.rs:8040>) · [Kontrak offline](<D:/Projects/kemxtri-studio/README.md:3>)

## Keamanan

| Tingkat | Temuan terkonfirmasi | Batas yang terdampak | Hasil yang diamati |
| --- | --- | --- | --- |
| — | 0 pada audit ini | — | Eksekusi aplikasi terisolasi belum tersedia. |

### Keterangan operator setelah audit

- Operator memulai dengan database baru. Hanya operator yang dapat mengubah artwork dan tabel sejak pratinjau hingga konfirmasi impor. Ia memakai hasil ekspor `.kemxtri` dan backup penuh miliknya sendiri, termasuk ketika pindah PC. Untuk alur ini, uji kesesuaian pratinjau, keutuhan proyek setelah dipindah, dan pemulihan riwayat kode dari backup yang pernah dibuat Studio.
- Aplikasi penerima memakai kolom kode di CSV untuk mengenali gelang. Menurut operator, penerima menolak impor yang berisi kode ganda dan meminta koreksi. Semua kode gelang, termasuk yang dimasukkan manual atau diimpor, wajib diawali huruf atau angka sebelum ekspor. Untuk nilai yang memenuhi aturan itu, fungsi ekspor CSV mempertahankan teks kode. [Penulisan nilai CSV](<D:/Projects/kemxtri-studio/crates/dataset/src/application/facade.rs:593>)
- Studio memeriksa awalan UID dan nomor berurutan yang dibuat generator. Saat membaca tabel impor, Studio memangkas spasi pada sel. Pemeriksaan karakter awal yang sama belum ditemukan pada jalur kolom kode impor yang ditinjau. Cakupan penerapan aturan itu masih perlu dipastikan. [Validasi generator](<D:/Projects/kemxtri-studio/crates/dataset/src/domain/column.rs:54>) · [Pembacaan sel impor](<D:/Projects/kemxtri-studio/crates/dataset/src/application/table.rs:109>) · [Pencatatan kode dari kolom QR](<D:/Projects/kemxtri-studio/crates/host/src/workflows/codes.rs:74>)

### Rekomendasi validasi kode gelang

Studio sebaiknya memeriksa karakter pertama setiap nilai pada kolom yang dipakai sebagai identitas gelang. Jika kolom itu sudah diketahui saat impor, tampilkan kesalahan saat itu. Jika baru dipilih di kanvas, periksa nilainya ketika operator memilih kolom tersebut. Pesan harus menyebut baris, nama kolom, dan syarat awalan huruf atau angka. Pertahankan kode sebagai teks agar nol di depan tetap utuh.

Gunakan aturan yang sama di host sebelum menerbitkan PDF atau CSV baru. Dengan begitu operator dapat memperbaiki data sebelum mencetak gelang yang akan ditolak aplikasi penerima. Cetak ulang lembar yang sudah terbit harus memakai identitas yang tercatat pada cetakan asal. [Penyimpanan kanvas](<D:/Projects/kemxtri-studio/crates/host/src/workflows/canvas.rs:121>) · [Pemeriksaan sebelum mencetak](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:347>)

### Dugaan pada saat pemeriksaan sumber

Urutan berikut mendahulukan alur yang dapat dicapai dari jendela Studio. Untuk jalur host, pengujian ditujukan pada pemanggil Rust dengan data fiktif. Setiap dugaan telah ditinjau oleh dua pemeriksa sumber independen. Dokumen pendamping memuat jejak lengkap, kontrol yang sudah ada, batas kewenangan, dan uji penerimaan per kasus. [Rincian sepuluh dugaan](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/NEEDS-VALIDATION.md>)

| Dugaan | Pihak terkait dan bukti yang masih kurang | Pemeriksaan penentu dan sumber |
| --- | --- | --- |
| Pemeriksaan cetak melewatkan kode pensiun milik gelang lain pada data masukan | Pemilik UID lama dan gelang tujuan. Belum teramati apakah UID pensiun milik gelang lain diterima sampai ke PDF baru. | Bandingkan registri dan hasil cetak dua gelang fiktif, termasuk cetak ulang gelang asal. [codes.rs L150](<D:/Projects/kemxtri-studio/crates/host/src/workflows/codes.rs:150>) · [i18n_catalog.rs L2994](<D:/Projects/kemxtri-studio/app/src/i18n_catalog.rs:2994>) |
| Impor tabel membaca kembali file setelah memeriksa identitasnya | Pemasok tabel dan operator. Belum diketahui siapa yang dapat menulis sumber dan apakah baris yang tersimpan dapat berbeda dari pratinjau. | Periksa izin kedua folder. Uji bahwa konfirmasi mengimpor versi yang disetujui atau membatalkan transaksi. [dataset.rs L83](<D:/Projects/kemxtri-studio/crates/host/src/workflows/dataset.rs:83>) · [table_file.rs L80](<D:/Projects/kemxtri-studio/crates/dataset/src/infrastructure/table_file.rs:80>) |
| Pratinjau PNG/JPEG dan aset yang disetujui dapat berbeda | Pemasok gambar dan operator. Hak penulis lain dan perbedaan nyata antara gambar persetujuan dan aset yang terpasang belum teramati. | Bandingkan SHA-256 buffer pratinjau dan aset yang berhasil dipasang. Periksa izin folder pemasok. [shell.rs L8651](<D:/Projects/kemxtri-studio/app/src/shell.rs:8651>) · [shell.rs L4731](<D:/Projects/kemxtri-studio/app/src/shell.rs:4731>) |
| Dua kode QR berbeda dapat menjadi satu nilai di CSV pendamping | Pemasok data dan penerima CSV. Dampak pada pemegang gelang bergantung pada pemakaian kolom sebagai kunci serta perlakuan nilai ganda di sistem penerima. | Bandingkan jumlah kode unik pada QR, registri dan CSV. Pemilik memeriksa aturan pencocokan penerima. [facade.rs L606](<D:/Projects/kemxtri-studio/crates/dataset/src/application/facade.rs:606>) · [generate.rs L1016](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:1016>) |
| Komit impor mendahului pembaruan benturan kode | Pembuat proyek dan proyek lokal yang sudah ada. Keadaan database setelah impor melaporkan galat belum diamati. | Bandingkan kedua proyek dan registri sebelum dan sesudah galat rekonsiliasi terkendali. [project_file.rs L239](<D:/Projects/kemxtri-studio/crates/host/src/workflows/project_file.rs:239>) · [sqlite.rs L27](<D:/Projects/kemxtri-studio/crates/merge/src/infrastructure/sqlite.rs:27>) |
| Impor proyek mungkin meloloskan UID yang sudah aktif pada gelang lain | Pembuat proyek dan pemegang UID lokal. Belum teramati apakah rencana cetak menerima UID aktif milik gelang lain. | Periksa status rencana dan pemilik UID pada dua proyek fiktif. [codes.rs L53](<D:/Projects/kemxtri-studio/crates/host/src/workflows/codes.rs:53>) · [project_file.rs L255](<D:/Projects/kemxtri-studio/crates/host/src/workflows/project_file.rs:255>) |
| Registri dan PDF mencocokkan nama kolom QR dengan aturan berbeda | Pembuat tata letak dan registri lokal. Belum teramati cetak yang memakai kolom QR yang dilewati pemeriksaan benturan. | Untuk semua nama kolom yang diakui renderer, nilai QR yang bentrok harus menghalangi cetak. [codes.rs L30](<D:/Projects/kemxtri-studio/crates/host/src/workflows/codes.rs:30>) · [canvas.rs L256](<D:/Projects/kemxtri-studio/crates/host/src/workflows/canvas.rs:256>) |
| Impor satu proyek dapat mengubah atribusi riwayat kode proyek lain | Pembuat proyek dan riwayat proyek lain. Perubahan nyata pada pemilik atau status kode lokal lain setelah impor belum teramati. | Bandingkan atribusi kode proyek yang tidak diimpor, termasuk gelang yang telah dihapus. [lib.rs L296](<D:/Projects/kemxtri-studio/crates/project-file/src/lib.rs:296>) · [migrations.rs L38](<D:/Projects/kemxtri-studio/crates/dataset/src/infrastructure/migrations.rs:38>) |
| Jurnal cadangan penuh dapat memicu permintaan hapus berkas pada PC penerima | Pembuat backup penuh dan berkas PC penerima. Belum ada pengamatan permintaan hapus di luar pekerjaan lokal atau bukti bahwa operator menerima backup pihak lain lewat host. | Catat permintaan operasi pada berkas fiktif di memori. Pemilik memeriksa asal backup yang diterima. [backup.rs L397](<D:/Projects/kemxtri-studio/crates/host/src/workflows/backup.rs:397>) · [cascade.rs L87](<D:/Projects/kemxtri-studio/crates/host/src/workflows/cascade.rs:87>) |
| Pemulihan cadangan penuh dapat melewatkan objek skema tambahan | Pembuat backup penuh dan skema database aktif. Belum teramati apakah pemeriksaan menerima objek skema tambahan sampai ke database tujuan. Asal backup yang diterima juga perlu dipastikan. | Periksa klasifikasi metadata skema yang inert dan katalog tujuan. Tinjau kebijakan asal backup penuh. [db.rs L233](<D:/Projects/kemxtri-studio/crates/project-file/src/db.rs:233>) · [db.rs L214](<D:/Projects/kemxtri-studio/crates/project-file/src/db.rs:214>) |

### Kontrol yang sudah ada

- Saat menyimpan artwork, host mencocokkan sidik buffer impor dengan hasil inspeksi, lalu meneruskan buffer yang sama untuk disimpan. Kontrol ini melindungi aset tersimpan. Konsistensi gambar konfirmasi diperiksa tersendiri. [Verifikasi buffer](<D:/Projects/kemxtri-studio/crates/host/src/workflows/artwork.rs:70>) · [Penyimpanan aset](<D:/Projects/kemxtri-studio/crates/artwork/src/application/facade.rs:76>)
- Sebelum menyalin proyek, host mengecek persetujuan penggantian dan menolak ID gelang aktif milik proyek lain. Aktivitas pemulihan penuh memakai SQLite Backup API dan membuat cadangan pengaman sebelum mengganti database. [Kepemilikan gelang](<D:/Projects/kemxtri-studio/crates/host/src/workflows/project_file.rs:186>) · [Cadangan pengaman](<D:/Projects/kemxtri-studio/crates/host/src/workflows/backup.rs:390>) · [SQLite Backup API](https://www.sqlite.org/backup.html)
- Publikasi hasil menyimpan pekerjaan tertunda bersama catatan ekspor. Jika operator tidak memilih penimpaan, langkah penerbitan berkas mempertahankan keluaran yang sudah ada. [Jurnal publikasi](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:583>) · [Publikasi tanpa penimpaan](<D:/Projects/kemxtri-studio/crates/host/src/workflows/generate.rs:780>)

### Pemeliharaan

- Setiap penyusunan tabel proyek memindai daftar lengkap gelang untuk setiap proyek. Untuk koleksi besar, kelompokkan gelang menurut ID proyek sekali saat sumber data berubah. Dampak waktu render belum diukur. [Pemindaian per proyek](<D:/Projects/kemxtri-studio/app/src/shell.rs:1493>) · [Pemanggil tabel](<D:/Projects/kemxtri-studio/app/src/shell.rs:2226>)
- Dependensi eksternal `embed-resource`, `cpal`, dan `gpui` dideklarasikan langsung di manifest aplikasi. Konvensi proyek menempatkan versinya di `[workspace.dependencies]`. Pemindahan deklarasi dapat mempertahankan versi yang terkunci serta fitur `hot-reload`. [Deklarasi crate aplikasi](<D:/Projects/kemxtri-studio/app/Cargo.toml:17>) · [Dependensi workspace](<D:/Projects/kemxtri-studio/Cargo.toml:42>)
- Pemulihan penuh menyimpan ulang reservasi lama hanya untuk gelang yang masih ada di snapshot. Sebelum mengandalkan restore sebagai sumber riwayat UID, uji kasus gelang yang dibuat sesudah tanggal backup. Database sebelum restore disimpan sebagai cadangan pengaman. [Kontrak restore](<D:/Projects/kemxtri-studio/crates/host/src/workflows/backup.rs:157>) · [Penerapan reservasi](<D:/Projects/kemxtri-studio/crates/host/src/workflows/backup.rs:259>)

## Cakupan dan verifikasi

Pemeriksaan mencakup shell native GPUI, sepuluh crate, manifes, lockfile, integrasi build, jalur penyimpanan, dan kontrak produk. Aturan QC/pengiriman ditinjau sebagai API pustaka. Arsip multi-app berada di luar working tree. Tidak ditemukan ledger audit terdahulu di lokasi standar. Profil standar dipakai tanpa batas jumlah pemeriksa yang ditetapkan pengguna. [Peta arsitektur dan batas kewenangan](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/architecture.md>) · [Metadata pemeriksaan](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/run-metadata.json>)

Ledger berisi 20 unit. Delapan unit selesai tanpa kandidat, sepuluh unit menautkan kandidat, dua unit berada di luar cakupan. Tidak ada unit tertunda atau terblokir pada pemeriksaan **sumber**. Dua unit tambahan yang diajukan peninjau cakupan pertama membahas kesamaan pemilihan kolom QR dan atomisitas rekonsiliasi impor. Peninjau gelombang kedua dan peninjau akhir yang terpisah tidak menemukan unit tambahan. Sebelas kandidat unik ditinjau. Sepuluh memerlukan validasi dan satu ditolak sebagai klaim pelanggaran keamanan. Kasus DoS, kerentanan upstream semata, serangan fisik atau sosial, dan hasil pemindai tanpa dampak berada di luar batas yang ditetapkan repositori. [Ledger cakupan](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/coverage-ledger.json>) · [Keputusan per kandidat](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/findings.json>) · [Cakupan kebijakan repositori](<D:/Projects/kemxtri-studio/SECURITY.md:13>)

| Pemeriksaan | Hasil |
| --- | --- |
| `cargo fmt --all --check` | Lulus, kode keluar 0. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Belum dijalankan. |
| `cargo test --workspace --locked -j 1` | Belum dijalankan. |
| Jendela native, PDF dan restore nyata | Belum dijalankan. Pemeriksaan komponen, fokus dan kontras memakai implementasi GPUI serta token tema. Tampilan pada 1024 × 680, tema gelap, skala DPI, pembaca layar dan hasil cetak fisik belum diamati. |
| Validator temuan dan ledger | Kedua modul validator resmi lulus atas 11 rekaman dan 20 unit. Pembacaan masukan memakai handle Windows yang memeriksa reparse point, ukuran serta identitas berkas. CLI bawaan berhenti sebelum parsing karena flag POSIX yang dimintanya tidak tersedia pada runtime Windows ini. |

Skill `security-audit` mensyaratkan runner Windows tanpa jaringan, sumber dan toolchain hanya-baca, penulisan terbatas pada direktori uji, serta batas CPU, memori, proses, ukuran berkas, disk dan waktu. Windows Sandbox tersedia sebagai fitur, tetapi konfigurasi dengan semua pembatas tersebut belum terverifikasi di mesin ini. Karena itu, hasil pemeriksaan sumber tidak membuktikan keberhasilan build, tes atau perilaku aplikasi saat berjalan. [Rincian lingkungan](<C:/Users/akbarerde/security-audit-skill/kemxtri-studio/run-1/run-metadata.json>) · [Konfigurasi Windows Sandbox](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-configure-using-wsb-file)
