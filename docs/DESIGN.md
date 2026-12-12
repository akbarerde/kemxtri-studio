# Sistem desain KEMXTRI

Panduan ini mencatat **Console dan Studio di Windows** yang dirender oleh GPUI Kit 0.13. Ukuran memakai piksel logis pada skala dasar 16 px per rem. Skala layar Windows dapat mengubah jumlah piksel fisik. Untuk alur, data contoh, pintasan, dan batas simulasi, baca [UI-UX.md](UI-UX.md).

Console memakai komposisi [Marlow Studio](https://marlow-studio-e-commerce-store-admin-v1.21st.app/) dengan identitas KEMXTRI. Studio mengikuti Console untuk struktur jendela, warna, tipografi, kartu, dan panel. Kontrol produksi tetap memakai GPUI Kit agar pemilihan, formulir, fokus, dan pintasan berjalan secara native.

## 1. Identitas

![Favicon KEMXTRI](../app/assets/brand/favicon.png)

Nama di antarmuka adalah **KEMXTRI**. Gunakan `kemxtri.com` pada kartu toko dan `https://kemxtri.com` untuk Visit serta Copy link. Alamat tim contoh memakai domain yang sama. Nama toko yang disunting operator bisa berbeda dari nama aplikasi.

| Peran | Warna | Pemakaian |
| --- | --- | --- |
| Moonlit Pool | `#205A61` | Aksi utama terang, pilihan aktif gelap, cahaya hijau kebiruan pada favicon |
| Berry Frappé | `#B3A1C6` | Aksi utama gelap, seri pembanding terang, cahaya lembayung |
| Light Youth | `#EAD7D5` | Teks tombol terang, sorotan lembut, isi Mark |
| Carbon 900 | `#121314` | Permukaan gelap, teks pada Berry Frappé, bayangan Mark |

**Favicon.** Pertahankan kontur tunggal dari [mark.svg](../app/assets/brand/mark.svg). Di bidang 512 × 512, terapkan translasi (137,018 px, 64 px) dan skala 0,75. Tinggi Mark menjadi 384 px. Bidang latar bersudut radius 104 px. Dua bidang gelap membentuk lengkung bercahaya di sisi kanan Mark. Cahaya diagonal menyatukan warna hijau kebiruan, lembayung dan merah muda dengan tekstur butiran. Bayangan Carbon memisahkan Mark dari bagian terang.

- [SVG](../app/assets/brand/favicon.svg) menyimpan Mark vektor dan tekstur JPEG tertanam. Gambar dapat dimuat tanpa mengambil aset dari jaringan.
- [PNG](../app/assets/brand/favicon.png) berukuran 512 × 512. Kartu toko memakai gambar 64 px.
- [ICO](../app/assets/brand/favicon.ico) menyertakan ukuran 16, 20, 24, 32, 40, 48, 64, 96, 128 dan 256 px. [build.rs](../app/build.rs) memasangnya sebagai resource Windows.
- [Logo](../app/assets/brand/logo.svg) dan Mark sumber tetap terpisah dari favicon. Jangan mengetik ulang simbol memakai font.

## 2. Warna dan kontras

Sumber palet ada di [theme.rs](../app/src/theme.rs). Nilai berikut memakai sRGB. GPUI mengonversinya ke HSLA. Angka Carbon mengurutkan tingkat terang ke gelap.

| Carbon | 50 | 100 | 200 | 300 | 400 |
| --- | --- | --- | --- | --- | --- |
| HEX | `#F8F7F4` | `#F2F0EB` | `#D3D0C9` | `#B4B0A7` | `#9A958A` |
| Carbon | 500 | 600 | 700 | 800 | 900 |
| HEX | `#7B7870` | `#5C5B56` | `#3D3D3C` | `#1E2022` | `#121314` |

| Token Console | Terang | Gelap | Fungsi |
| --- | --- | --- | --- |
| `bg` | Carbon 50 | Carbon 900 | Latar halaman |
| `fg` | Carbon 900 | Carbon 50 | Teks dan ikon utama |
| `muted` | Carbon 600 | Carbon 300 | Keterangan dan label sekunder |
| `soft` | Carbon 100 | Carbon 700 | Kontrol sekunder dan kelompok ringkas |
| `card` | Carbon 50 | Carbon 800 | Kartu, dialog, permukaan terangkat |
| `line` | Carbon 200 | Carbon 700 | Garis tepi dan pemisah |
| `side` | Carbon 100 | Carbon 900 | Sidebar Console dan Studio |
| `primary` | Moonlit Pool | Berry Frappé | Isi tombol utama |
| `on_primary` | Light Youth | Carbon 900 | Teks dan ikon pada tombol utama |
| `accent` | Moonlit Pool | Berry Frappé | Fokus, penanda, seri grafik pertama |
| `comparison` | Berry Frappé | Light Youth | Seri grafik kedua dan Ready to ship |
| `highlight` | Light Youth | Moonlit Pool | Tujuan aktif di sidebar |
| `green` | `#106539` | `#55CE8B` | Sukses, stok tersedia, kenaikan |
| `orange` | `#92400E` | `#FBB650` | Perlu tindak lanjut |
| `red` | `#AC2525` | `#FF8585` | Kesalahan, stok habis, penurunan |

Pasangan teks dan tombol utama bawaan memiliki rasio kontras sekitar **5,63∶1** dalam tema terang dan **7,82∶1** dalam tema gelap. Angka ini berlaku untuk warna solid bawaan pada keadaan diam.

**Aksen pilihan.** Account dan Settings → Appearance menyediakan Moonlit Pool, Berry Frappé, Light Youth, Carbon 900 dan Carbon 100. Console memakai Light Youth sebagai teks pada Moonlit Pool atau Carbon 900. Warna tombol lain memakai teks Carbon 900. Aksen untuk teks dan grafik hanya mengikuti pilihan gelap pada tema terang, atau pilihan terang pada tema gelap. Warna pembanding tetap mengikuti tema. Tombol pemilih memiliki tanda centang.

**Pemetaan GPUI.** `background` dan `foreground` memakai `bg` dan `fg`. `group_box` serta `popover` memakai `card`. `secondary` dan `muted` GPUI memakai `soft`. `muted_foreground` memakai `muted` Console. `accent` GPUI memakai `highlight`, sedangkan `ring`, `link` dan `info` memakai aksen palet. `input` memakai Carbon 300 atau 600. Sidebar kedua mode memakai `side`. Perubahan tema tidak mewarnai artwork pengguna, kode maupun lembar cetak.

## 3. Tipografi, angka dan ikon

| Bagian | Keluarga | Ukuran dan perilaku |
| --- | --- | --- |
| Judul, angka utama | Bricolage Grotesque | Judul halaman kedua mode dan judul panel Studio 18/24 px, dialog Console 16 px. Nomor detail pesanan memakai Geist Mono 16/24 px |
| Navigasi, isi, tombol | Geist | Akar Console 13/20 px. Teks utama reguler, nama atau pilihan memakai medium atau semibold |
| Keterangan dan metadata | Geist | 12 px. Judul kelompok sidebar dan badge status 11 px. Jumlah notifikasi 10 px |
| ID dan kode pada tabel | Geist Mono | Mengikuti ukuran konteks. Untuk angka sejajar gunakan fitur `tnum` bila diperlukan |

Gunakan tiga keluarga tersebut dari aset lokal. Nama yang dilaporkan DirectWrite untuk Bricolage Grotesque dapat menyertakan ukuran optik. Ikon berupa SVG katalog GPUI Kit, mengikuti warna teks. Contoh ukuran adalah 12 px pada kalender di kartu, 14 px pada aksi kecil, dan 16 px pada tombol. Nama atau tooltip harus menjelaskan fungsi tombol ikon. Teks satu baris yang tidak muat dapat dipotong dengan elipsis.

## 4. Tata letak dan responsivitas

Console dan Studio memakai Title Bar dan Status Bar selebar jendela. Di Console, Nav Bar membentang selebar jendela tepat di bawah Title Bar. Sidebar, halaman, dan panel dimulai di bawah Nav Bar dan berakhir di atas Status Bar. Di Studio, ketiganya dimulai langsung di bawah Title Bar. Menggulir halaman atau membuka panel tidak menggeser bilah. Di Console, Assistant yang ditambatkan berada di antara sidebar dan halaman.

| Elemen | Ukuran dan aturan |
| --- | --- |
| Title Bar Console | Tinggi 56 px seperti Studio. Area kiri 248 px memuat logo SVG setinggi 20 px dengan inset 20 px dan tombol sidebar 32 × 32 px di kanan. Ruang seret berada di tengah. Di kanan ada notifikasi, tema, Settings dan kontrol jendela. Minimize, Maximize atau Restore, dan Close masing-masing 32 × 32 px dengan jarak 4 px |
| Sidebar Console | Lebar 248 px. Area menu dan kartu profil memiliki inset 12 px. Baris standar 32 px dan beberapa anak 28 px. Kartu profil setinggi 48 px berisi foto 32 px, nama, email dan tombol tiga titik vertikal. Sorotan saat penunjuk berada di atas kartu mencakup seluruh permukaan. Area identitas dan tombol menu 40 × 48 px memiliki fokus terpisah. Settings, Get Help dan Search berada di atas kartu |
| Nav Bar Console | Tinggi 48 px di bawah Title Bar. Inset horizontal 12 px. Tombol Back, Forward, Up dan Refresh berjarak 12 px. Jalur halaman mengisi sisa ruang, diikuti celah 8 px dan Search di kanan |
| Status Bar | Tinggi 32 px di Console dan 28 px di Studio. Padding horizontal 20 px. Ikon penyimpanan lokal dan konteks mode di kiri, versi aplikasi di kanan |
| Konten | Umumnya padding 24 px. Judul dan subjudul membentuk blok 44 px dengan tinggi baris 24 dan 20 px, tanpa ikon dekoratif |
| Overview | Kartu metrik tinggi 118 px dengan padding 16 px. Panel toko 320 px di kanan |
| Assistant | Lebar 360 px. Pada viewport mulai 1260 px mengurangi ruang kerja, di bawahnya menumpuk setelah sidebar. Akses dari menu profil |
| Detail pesanan dan pelanggan | Panel kanan 320 px atau 248 px di bawah 952 px |
| Produk | Grid 4 kolom mulai 1132 px, 3 kolom di bawahnya. Mode daftar 1 kolom |
| Returns | Daftar kiri 340 px atau 246 px di bawah 932 px. Detail dan daftar dapat digulir sendiri |
| Settings | Navigasi bagian 180 px atau 145 px di bawah 1002 px |

Ambang konten memakai lebar ruang kerja. Kurangi lebar jendela dengan 248 px bila sidebar terlihat dan 360 px bila Assistant ditambatkan. Di bawah 1112 px, metrik Overview tersusun vertikal. Di bawah 952 px, panel toko Overview disembunyikan. Tabel dan papan lebar menyediakan gulir horizontal. Lebar Nav Bar tetap sama saat sidebar ditampilkan atau disembunyikan. Jalur dan bidang Search setinggi 32 px. Jalur dimulai dengan tombol Home dan memakai chevron sebagai pemisah. Bidang Search selebar 260 px memiliki ikon di kanan dan placeholder sesuai nama halaman. Panel hasil selebar 562 px rata kanan dengan bidang dan muncul 8 px di bawah Nav Bar.

## 5. Komponen

Pakai radius **8 px** dari `theme::RADIUS` pada permukaan persegi panjang di Console dan Studio, termasuk kartu, input, tombol, dialog, thumbnail, sorotan hover dan kartu yang diseret. Avatar, titik status, serta bagian gerak switch tetap bulat. Sudut jendela mengikuti Windows. Garis standar 1 px menggunakan `line`.

- **Jarak.** Halaman memakai inset 24 px. Bagian tabel dipisahkan 16 px, dengan 24 px setelah judul. Jarak umum di dalam kelompok adalah 12 px. Aksi yang bersebelahan berjarak 8 px. Tombol Console setinggi 32 px dengan inset horizontal 10 px dan jarak ikon 6 px. Aksi utama memakai pasangan `primary` dan `on_primary`.
- **Pencarian.** Ukuran dasar 32 px, inset horizontal 10 px, ikon 16 px, jarak 8 px dan teks Geist 13 px. Placeholder, teks masukan, seleksi dan caret memakai editor native yang sama. Filter daftar selebar 260 px. Ikon pencarian berada di kiri untuk filter daftar dan di kanan untuk Nav Bar.

- **Tab tabel.** Tinggi 36 px, padding horizontal 12 px, garis bawah aktif 2 px, jumlah 11 px. Tab produk dan Overview mempunyai tampilan tersendiri.
- **Tabel.** Maksimal 12 rekaman per halaman. Tinggi baris Orders, Draft orders dan Discounts 41 px. Customers, Team, Payments, Inventory dan Abandoned checkouts 60 px. Lebar minimum Orders 910 px, Abandoned checkouts dan Payments 900 px, Draft orders, Customers dan Inventory 800 px, tabel lain 650 px. Nilai uang dan jumlah rata kanan. Checkbox memilih baris, klik isi membuka aksi rekaman.
- **Badge.** Tinggi 19 px, radius 8 px, titik 6 px, warna latar dari warna teks pada opasitas 13%. Hijau untuk Active, Success, Succeeded, Open, Connected, In stock, Sent, Recovered dan Paid. Jingga untuk Unfulfilled, Low stock, Draft, Needs reply, At risk, Needs a decision, Needs attention, Not sent, Processing, Part refunded dan Partially refunded. Merah untuk Out of stock, Failed, Refunded, Returned dan Off. Aksen untuk Ready to ship, Packing, VIP, New dan Invoice sent. Label lain memakai warna sekunder.
- **Panel dan dialog.** Notifications memakai panel 422 px, Order summary 462 px. Panel samping berjarak 8 px dari tepi. Search dan Columns ditambatkan tanpa lapisan gelap, masing-masing 562 px dan 368 px. Dialog ringkas 482 px, pratinjau dokumen 568 px. Tinggi dialog mengikuti isi hingga 90% tinggi induk. Latar di luar dialog dan panel samping digelapkan 55%.
- **Susunan dialog.** Bilah judul 58 px, isi bergulir dengan padding 20 px, dan baris aksi terpisah dengan padding 20 px horizontal dan 12 px vertikal. Search memakai padding 8 px tanpa bilah judul. Identitas pelanggan memakai avatar 40 px, nama, email bila tersedia, dan status. Adjust stock memakai foto 52 px. Nilai total di detail draf dan checkout berukuran 24/28 px.
- **Formulir.** Label di atas input. Isian dialog terpisah dari draf produk dan toko. Pesan validasi berada di dialog. Tombol kirim pesanan yang belum lengkap dan Save untuk jumlah stok yang tidak valid memakai keadaan nonaktif bawaan GPUI Kit. Switch memiliki jalur 32 × 18 px, tombol 14 px dan jarak gerak 14 px.
- **Grafik.** Gunakan legenda yang mengikuti warna seri. Periode Overview dan Analytics memakai pilihan 7, 30 dan 90 hari. Garis pendapatan dan metrik berasal dari data contoh. Jangan menyimpulkan transaksi baru dari animasi atau angka ringkasan.

### Kartu profil gantung

Klik identitas di bawah sidebar untuk menampilkan lanyard di depan area sidebar 248 px. Tidak ada lapisan redup atau panel akun saat lanyard muncul. Tombol tiga titik membuka menu akun selebar 256 px, berjarak 4 px dari tepi kanan kartu dan rata bawah. Menu berisi identitas, tiga aksi setinggi 32 px dan baris Log out. Account membuka panel selebar 344 px dengan jarak 12 px dari sidebar. Saat panel ini terbuka, lapisan redup dimulai dari tepi kanan sidebar.

Kedua sisi kartu 212 × 292 px memakai [tekstur asli favicon](../app/assets/brand/eclipse.jpg). Kartu fisik memiliki sudut 16 px dan celah gantungan 46 × 10 px. Bagian atas muka kartu setinggi 90 px memakai Carbon 50, motif atom dan nama pengguna. Foto 84 px berada di antara bagian terang dan tekstur gelap. Nama, jabatan, email, logo dan petunjuk tarik berada di bawah foto. Sisi belakang hanya memuat [Mark](../app/assets/brand/mark.svg) berwarna Light Youth setinggi 120 px di tengah. Tali Carbon selebar 30 px memiliki tekstur tenun, motif atom terang dan pengait logam.

**Masuk demo.** Log out mengganti ruang kerja dengan kartu masuk selebar 344 px. Kartu memuat logo di atas tekstur favicon, keterangan demo lokal, identitas dan tombol Continue. Title Bar tetap menyediakan area seret, pemilih tema dan kontrol jendela.

Implementasi [kartu gantung](../app/src/shell/marlow/lanyard.rs) memakai GPUI dan mengambil [Lanyard dari React Bits](https://www.reactbits.dev/components/lanyard) sebagai acuan gerak. Kartu turun dan berayun saat dibuka. Setelah 160 ms, kilau diagonal menyapu kartu satu kali selama 720 ms. Saat dibalik, lebar muka mengikuti sudut putaran selama 380 ms. Tarikan pendek membuat kartu kembali ke posisi awal. Saat dilepas setelah tarikan ke bawah minimal 80 px, tali memendek dan kartu melesat keluar dari tepi atas area kerja dalam 280 ms. Saat animasi dikurangi, kilau dinonaktifkan dan kartu langsung mencapai posisi akhirnya. Gestur tarik tetap berfungsi.

### Dokumen transaksi

Receipt, Invoice, dan Payment record menggunakan data yang sama untuk pratinjau, unduhan, dan cetak. Pita tiga warna brand berada di atas [logo KEMXTRI](../app/assets/brand/logo.svg). Nama badan usaha PT Muda Jaya Vakansi ada di bawah logo. Jenis dokumen dan referensi berada di sisi kanan. Bagian berikutnya memuat pelanggan dan status, rincian transaksi, lalu total. Alamat perusahaan berada di kiri bawah, email dan telepon di kanan bawah. Pratinjau mengikuti tema aplikasi. Total menggunakan latar `highlight`.

PDF memakai kertas A4 potret, margin horizontal 18 mm, teks vektor Geist dan Geist Mono, serta blok total Moonlit Pool dengan teks putih. Logo dicetak sebagai vektor Moonlit Pool setinggi 8 mm. Setiap halaman memuat hingga delapan baris produk, atau tujuh bila ringkasan sebelum total melebihi empat baris. Identitas dokumen diulang di atas dan nomor halaman di bawah. Ringkasan harga dan total hanya muncul di halaman terakhir. Dokumen pembayaran tidak memakai tabel produk. Lihat [model dan pratinjau](../app/src/shell/marlow/receipt.rs) serta [template cetak](../app/src/shell/marlow/receipt/print.rs).

## 6. Papan Fulfilment

Lebar kolom adalah nilai terbesar antara 260 px dan `(lebar ruang kerja − 48 − 36) / 4`. Empat kolom berjarak 12 px. Setiap kolom memiliki garis 1 px, padding 10 px, radius 8 px, judul, jumlah, menu, kartu dan aksi Create order. Gunakan jingga untuk To pick, aksen untuk Packing, warna pembanding untuk Ready to ship dan hijau untuk Shipped.

Kartu memakai padding 12 px, radius 8 px dan jarak vertikal 8 px. Tinggi isi To pick 137,375 px dan kolom lain 139,375 px sebelum pembulatan renderer. Foto 28 px, nama pesanan dan pelanggan, jumlah, total, kanal, garis pemisah, tanggal dan avatar bila tersedia. Tanggal Yesterday di To pick memakai jingga.

Saat drag, render ulang isi kartu yang sama di lapisan drag GPUI. Gunakan bayangan besar, tepi kontras, lebar awal kolom dikurangi 22 px dan pembesaran lebar sampai 3%. Pertahankan titik pegang. Ruang sisip memakai garis putus-putus dan isi `fg` 5%. Sorot kolom tujuan memakai aksen sampai sekitar 9%. Lihat [aturan perpindahan](UI-UX.md#fulfilment).

## 7. Gerak dan umpan balik

Sumber fungsi gerak ada di [motion.rs](../app/src/shell/motion.rs). Gunakan ease-out kuintik untuk kemunculan, pegas untuk perubahan sasaran, dan pantulan pendek untuk pendaratan. GPUI `AnimationExt` menghormati `App::reduce_motion`. Tidak ada pengaturan durasi tersendiri di Settings.

| Peristiwa | Perilaku |
| --- | --- |
| Hover kontrol bersama Console | Lapisan warna teks utama menuju opasitas 8,5% dengan pegas. Tekan memakai opasitas 78%. Fokus keyboard memakai tepi aksen |
| Halaman Console, filter, paginasi, rentang, urutan tabel, tema dan tampilan produk | Opasitas konten 68% menuju penuh dalam 160 ms |
| Detail Returns | Opasitas 55% menuju penuh dalam 160 ms |
| Dialog dan popover | Ease 150 ms, perpindahan vertikal 6 px |
| Panel samping | Ease 210 ms dari offset kanan 28 px |
| Assistant dan jawaban | Panel 190 ms dari kiri 14 px. Jawaban masuk 175 ms dari bawah 6 px |
| Kartu diseret | Pengangkatan 150 ms. Posisi mengikuti pointer langsung. Ruang sisip masuk 115 ms |
| Kartu dipasang dan toast | Pantulan 220 ms. Kartu bergerak dari offset −4 px. Toast naik hingga 20 px dari bawah dan biasanya hilang setelah 3 detik |
| Susunan kartu, sorotan kolom, hover dan switch | Pegas dengan kekakuan 520, redaman 39 dan massa 1 |
| Halaman dan panel formulir Studio | Transisi opasitas 165 ms untuk pergantian konteks halaman dan 175 ms untuk panel |

Jangan menunda penerimaan input sampai animasi selesai. Input teks memakai caret bawaan GPUI. Pemilihan karakter, pergeseran kursor, pembaruan jumlah, penutupan overlay dan beberapa kontrol bawaan dapat berubah langsung. Pertahankan ketepatan posisi saat menggambar, menyeret dan mengukur materi cetak.

## 8. Pemeriksaan implementasi

1. Periksa tema Light, Dark dan System, warna pilihan, fokus keyboard, teks panjang dan gambar yang tidak tersedia.
2. Periksa viewport di kedua sisi ambang lebar dengan Assistant terbuka dan tertutup. Uji gulir sidebar, tabel, papan dan panel.
3. Uji klik biasa, drag silang kolom, susun ulang, Escape, pelepasan di luar papan serta pembatalan Ship order. Pastikan kartu melayang terbaca dan status sementara kembali ke nilai semula saat batal.
4. Periksa logo pada kedua mode serta favicon pada kartu toko dan resource Windows. Cocokkan kontur Mark terhadap aset sumber.
5. Jalankan pemeriksaan format, Clippy dan tes workspace sesuai [AGENTS.md](../AGENTS.md). Gunakan direktori data terisolasi untuk uji perubahan toko.

## 9. Studio dan produksi

Sidebar mengelompokkan `Projects`, `Code registry`, dan `History` di bawah `Production`. Bagian `Recently updated` menampilkan hingga lima proyek terbaru di luar arsip. Saat formulir proyek atau gelang terbuka, pintasan proyek dinonaktifkan agar operator tidak berpindah proyek saat mengisi formulir. Angka di Studio berasal dari proyek lokal dan riwayat cetak di PC ini.


### Projects

Letakkan kartu ringkasan produksi di atas grafik, lalu tampilkan tabel proyek. Gunakan tombol ukuran default dengan urutan `Columns` lalu menu `Add` di toolbar tabel. Varian primary dipakai untuk `Add`, dan menu itu berisi `New` dan `Import`. Pastikan aksi buat langsung terlihat dan impor tersedia dari menu `Add` pada ukuran minimum jendela, termasuk saat database kosong dan saat pilihan baris memunculkan perintah massal. Pertahankan lajur nama, jumlah, status, dan perintah baris agar proyek mudah ditemukan.

### Project dan wristband

Gunakan nama objek sebagai judul, dengan konteks acara atau material di bawahnya. Gunakan satu perintah tambah yang jelas. Pilihan baris, fokus keyboard, dan menu tindakan merujuk pada ID proyek atau gelang yang sama meski daftar diurutkan ulang. Toolbar tabel gelang memakai urutan `Columns`, `Export project`, `Add wristband`. Hapus gelang lewat menu baris. Menu baris gelang berisi `Edit`, `Archive`/`Restore`, dan `Delete`, sama seperti proyek. Gelang terarsip disembunyikan dari daftar dan statistik default, dengan pemicu `View archived` untuk menampilkannya. Jumlah dan status proyek hanya menghitung gelang yang tidak terarsip. Akses langsung ke gelang terarsip (halaman detail, cetak) tetap bekerja bila dibuka secara eksplisit.

### Artwork dan data

Tampilkan nama file, ukuran fisik, dan hasil pemeriksaan di dekat `Choose file`. Sediakan tombol untuk setiap alur drop. Saat mengimpor tabel, tampilkan contoh baris, deteksi header, jumlah rekaman, dan dampak penggantian sebelum commit. Bedakan koleksi kosong dari file yang gagal dibaca. Keadaan kosong artwork dan data memakai area drop sepenuh halaman langkah dengan ikon di tengah, judul, petunjuk format, dan tombol teks `Choose file` di bawahnya. Pada Data, `Choose file` dan `Create Data` berada dalam satu baris. Handler drop berada di akar halaman langkah sehingga file diterima di mana pun pada halaman. Pratinjau artwork tampil langsung di latar halaman sepenuh lebar konten (rasio 225:20, bayangan kertas saja) tanpa kartu atau kotak abu-abu, untuk PNG/JPEG maupun raster halaman pertama PDF. Di bawahnya terdapat nama file, metadata, lalu satu baris kontrol dengan label `Security cut` dengan segmen `Left`/`Right`, segmen placement `Exact`/`Fill`/`Fit` seukuran labelnya (tanpa meregang selebar halaman), dan aksi file di kanan. Memilih atau menjatuhkan file membuka pratinjau. `Exact` menyesuaikan lebar dan tinggi secara terpisah. `Fill` memenuhi bidang dengan memotong bagian yang berlebih, sedangkan `Fit` menampilkan gambar utuh. Dua pilihan terakhir mempertahankan proporsi. Pengguna memilih `Save` sebelum melanjutkan atau `Cancel` untuk membuang draf. Setelah tersimpan, tampilkan `Replace` dan `Delete`. Saat mengganti file, pertahankan artwork lama sampai penyimpanan berhasil.

Tabel data tersimpan menyediakan navigasi halaman di dekat header. Klik sel untuk mengedit nilainya, lalu pilih `Save` atau `Cancel`. Data terkunci hanya bisa dibaca dan tetap bisa ditelusuri per halaman.

Form `Create Data` tidak menampilkan `Choose file`. Form itu memuat tabel pratinjau data yang digenerate otomatis dari kolom draft dengan chrome sama seperti tabel proyek (`40 px`, header `secondary`, padding `px_4`), header berisi nama kolom draft dengan tombol hapus ikon di tiap sel headernya, badan kosong `No columns yet` sebelum ada kolom, dan baris contoh dibatasi 10 dengan ringkasan baris sisa. Label field membawa batasnya (`Prefix (Max. 4 characters)`, `Length (Max. 10 hexadecimal characters)`, `Sequence Number Prefix (Max. 4 characters)`, `Length (Max. 6-digit)`, `Start from Number`), jenis kolom bernama `UID`, `Sequence`, dan `Static`, dan konfirmasi membuat semua kolom draft sekaligus dengan syarat minimal satu kolom.

### Canvas

Beri area terbesar kepada desain gelang. Saat langkah ini dibuka, tampilkan panel khusus Canvas pada lebar minimum. Tombol panel kanan atau Ctrl+Shift+R menyembunyikan dan menampilkan panel tanpa mengubah posisi desain, zoom, seleksi, atau lebar panel. Saat objek dipilih, tampilkan kotak seleksi di sekelilingnya dan pengaturan objek di panel. Tombol menu di toolbar memakai label atau ikon tanpa chevron. Sediakan input mm dan pilihan objek melalui keyboard sebagai padanan drag. Tunjukkan perubahan yang belum disimpan. Navigasi langkah memakai pemilih langkah. Perpindahan ke Preview menyimpan layout yang berubah dan menolak sebelum menyimpan bila gagal.

Editor memakai seluruh halaman langkah. Toolbar tipografi dan Snap di atas dengan tombol `Add` ikon-saja di kiri sebelum dropdown `Font` (`Snap`, `Grid`, dan Eye Dropper juga ikon-saja dengan tooltip dan nama aksesibel. Label font terpilih dan swatch warna tetap tampil sebagai nilai), bidang gelang di tengah, inspector di panel kanan, dan bilah bawah berisi chip elemen, pill zoom, `Fit`, `100%`, lalu `Save layout`. Tidak ada tombol Pick/Pan: `V` memilih alat Select, `H` alat Hand, Space yang ditahan atau tombol tengah mouse melakukan pan sementara. Melepas Space langsung mengakhiri pan yang dimulai dengan Space.

Pintasan Canvas aktif di luar input teks. Panah menggeser objek 1 mm (Shift 10 mm), Delete/Backspace menghapus, Ctrl+D menduplikasi, Ctrl+C/X/V copy/cut/paste, Ctrl+B/I/U mengubah bold/italic/underline, Ctrl+Z undo, Ctrl+Shift+Z dan Ctrl+Y redo, Ctrl+=/+ zoom in, Ctrl+- zoom out, Ctrl+0 fit. Undo/redo menyimpan elemen, guideline, dan pemilihan dengan kapasitas 50. Seret elemen dapat menempel menurut kategori Snap. `Object` ke tepi/tengah elemen lain, `Guide` ke guideline pengguna, `Page` ke tepi dan garis tengah bidang halaman, dan `Grid` ke kelipatan 1, 2,5, 5, 10, atau 20 mm (default 5 mm) pada tepi kiri/atas dengan garis overlay 5 mm berwarna `muted-foreground` 50% agar terlihat di atas kertas pada kedua tema.

Guideline dibuat dengan menarik dari penggaris atas (horizontal) atau kiri (vertikal), dipindah dengan menyeret garisnya, dihapus dengan klik dua kali atau menyeret keluar bidang, dan tersimpan bersama layout. Roda mouse mengubah zoom di posisi kursor tanpa Ctrl. Shift dan roda mouse menggeser tampilan secara horizontal. Tahan Shift saat menyeret untuk mengunci sumbu horizontal atau vertikal sesuai arah gerakan awal. Ctrl+klik pada objek atau chip menambah atau melepas pilihan. Align meratakan satu objek terhadap gelang atau beberapa objek terhadap seleksi. Distribute menyamakan jarak antara sedikitnya tiga objek. Panel menyediakan palet warna objek dan pengaturan latar.

Kotak seleksi biru mencakup QR, teks di bawahnya, dan panel yang terlihat sebagai satu objek. Satu klik menampilkan delapan handle persegi untuk mengubah ukuran secara proporsional. Snap saat resize mengikuti Object, Guide, Page, dan Grid yang aktif, dengan handle berlawanan sebagai titik tetap. QR dan teks digambar sebagai vektor dari bentuk yang dipakai mesin cetak. Kotak dan handle mengikuti sudut serta ukuran teks dan latar yang dicetak pada baris pratinjau. Klik lagi pada objek yang sama tanpa batas waktu untuk menampilkan pusat rotasi, panah sudut untuk memutar, dan panah sisi untuk menggeser sepanjang satu sumbu. Klik lagi atau tekan Esc untuk kembali ke mode ukuran. Di atas objek, kursor empat arah menandakan geser. Di atas handle, kursor mengikuti arah resize atau menampilkan panah melingkar untuk rotasi. Sudut menempel ke kelipatan 15 derajat selama snap aktif. Penggaris tetap di depan artwork saat pan.

Kontrol tipografi mengubah wajah font Geist/Geist Mono termasuk bold dan italic, underline yang digambar motor cetak dari metrik underline font, ukuran (input bebas dan preset), perataan, dan warna CMYK elemen teks terpilih. Warna dapat dipilih dari preset RGB baku atau ColorPicker, dan Eye Dropper mengambil satu piksel dari gambar pratinjau yang sedang tampil. Menu konteks elemen berisi Edit, Cut, Copy, Paste, Duplicate, Bring to front, Forward, Backward, To back, Rotate, Delete. Menu area kosong juga menyediakan Paste, Fit, dan Actual size. Untuk menambah objek, pilih QR Code, Sequence, atau Static lalu pilih kolom sumber dari Data.

### Preview dan cetak ulang

Pisahkan *langkah saat ini* dari *prasyarat terpenuhi*. Centang Artwork setelah ada artwork, Data setelah sumber dan baris tersedia, Canvas setelah layout yang diperlukan tersimpan. Tampilkan kekurangan di dekat aksi Generate. Ringkas jumlah baris dan lembar, nama file, dan cakupan keluaran. Untuk cetak ulang, tampilkan nomor lembar asli, rentang valid, serta hasil PDF satu lembar.

Langkah ini menampilkan lembar imposisi selebar penuh konten dengan rasio 455:315 di atas latar halaman biasa, halaman langkah dapat di-scroll vertikal, dan paginasi `Page {current} of {total}` dengan tombol First/Previous/Next/Last berada tepat di bawah lembar seperti footer tabel data. Tanpa pratinjau, bidang kertas selebar penuh tetap menampilkan pesan kekurangan input. Memasuki langkah Preview membuka panel kanan berisi judul `Preview`, ringkasan Rows/Sheets/PDF/Data file, cetak ulang, problems, error, dan hasil, dengan tombol `Generate` teks-saja di bagian bawah panel. Panel Preview menutup saat pengguna meninggalkan langkah ini. Tombol panel kanan di bilah atas mengatur visibilitasnya.

### Keputusan destruktif

Gunakan judul seperti `Delete “Festival Merdeka”?`. Sebutkan jumlah gelang dan riwayat cetak yang terdampak. Sajikan `Cancel` dan `Delete project`, sediakan hasil untuk operasi yang gagal atau hanya berhasil sebagian.

### Settings

Tombol gerigi di title bar dan tombol di bagian bawah sidebar membuka halaman Settings. Bagian Theme menawarkan System, Light, dan Dark dengan tanda centang pada pilihan aktif. Pilihan langsung berlaku dan tersimpan.

### Ukuran dan posisi di Studio

| Bagian | Perilaku |
| --- | --- |
| Jendela | Ukuran pembukaan yang diminta 1440 × 900 px, minimum 1024 × 680 px. Satu bilah atas 56 px memuat navigasi, pencarian dan kontrol Windows. Seret area logo untuk memindahkan jendela. |
| Sidebar | Lebar 248 px. Di bawah logo ada pemilih Console dan Studio. Sidebar yang ditutup tidak menyisakan kolom ikon. Tombol di sebelah logo tetap tersedia. Baris navigasi produksi setinggi 28 px dengan jarak 4 px. |
| Navigasi | Kembali, maju, jalur proyek atau halaman, pencarian 16 × 2 rem. Pada detail gelang lebar pencarian dibatasi hingga 28% dari area navigasi. Jalur dimulai dari Projects untuk proyek dan gelang. Nama panjang dipotong agar kontrol tetap dapat dijangkau. |
| Konten | Inset 24 px di Projects, Code registry dan History. Judul 18/24 px dan subjudul 12/20 px. Jarak antarkelompok 16 px. Kartu memakai radius 8 px dan garis 1 px. |
| Panel | Formulir dan inspector menggunakan permukaan kartu. Lebar dapat diatur dari 256 hingga 512 px dengan batas tampilan 42% lebar jendela. Di bawah 1280 px sidebar memberi ruang bagi formulir dan Canvas. |
| Ringkasan | Tiga kartu dengan jarak 12 px. Tinggi minimum 118 px di Projects dan 96 px pada detail proyek. Angka memakai Bricolage Grotesque dan fitur angka tabular. |
| Tabel | Baris proyek dan gelang setinggi 40 px. Teks 13 px. Sorotan pilihan memakai `highlight`. Label status 11 px dilengkapi titik dan teks. |
| Status | Bilah bawah memuat koneksi, konteks kerja, dan versi. |

Tulis teks antarmuka dalam bahasa Inggris, sentence case, melalui `app/src/i18n_catalog.rs`. Gunakan verba untuk perintah dan nomina untuk destinasi. Label aksi (Button, item menu, pemicu dropdown, Toggle) tidak memakai elipsis, termasuk perintah yang membuka pemilih file atau dialog. Elipsis hanya tersisa pada teks status berjalan dan placeholder sebagai pengecualian yang disengaja. Toolbar Projects memakai menu `Add` dengan item `New` dan `Import`. `Create project` menyelesaikan formulir. Beri pesan kesalahan yang menyebut masalah dan cara melanjutkan.

### Pemeriksaan Studio

- Uji label panjang di proyek dan gelang pada skala Windows 100%, 125%, dan 150%. Periksa jalur navigasi, pencarian, tombol pengaturan, dan kontrol jendela.
- Uji pemilihan baris, urutan fokus, menu konteks, dan pembatalan formulir setelah berpindah tema.
- Periksa tampilan Canvas dan Preview pada lebar minimum dengan panel terbuka dan tertutup. Perubahan tema hanya memengaruhi antarmuka. Warna artwork, koordinat, dan ukuran keluaran tetap mengikuti data produksi.
- Rujuk [shell Studio](../app/src/shell.rs), [tema](../app/src/theme.rs), [Canvas](../app/src/shell/canvas.rs), [Preview](../app/src/shell/printing.rs) dan [uji interaksi](../app/src/shell/tests.rs) untuk implementasi.
