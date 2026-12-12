# Design System KEMXTRI Studio

Gunakan panduan ini saat membuat atau meninjau antarmuka desktop KEMXTRI Studio. Sumber visualnya adalah **shadcn/ui Nova dengan preset `bcivVNCa`**. GPUI Kit 0.13 menangani kontrol, fokus, keyboard, overlay, dan jendela Windows. Aplikasi memuat font dan ikon dari aset lokal. [Preset resmi](https://ui.shadcn.com/create?preset=bcivVNCa) · [GPUI Kit Design Guides](https://gpui-kit.com/docs/design-guides)

## 1. Identitas preset

Snapshot ini diverifikasi menggunakan shadcn CLI **4.24.1**. Tabel warna berasal dari CSS yang dihasilkan CLI, dan ukuran komponen berasal dari resep `base-nova`. `base` adalah pilihan pustaka primitif untuk membaca referensi web. Kode preset menentukan sepuluh pilihan berikut. [shadcn CLI](https://ui.shadcn.com/docs/cli#preset) · [Paket CLI 4.24.1](https://registry.npmjs.org/shadcn/4.24.1)

```json
{
  "style": "nova",
  "baseColor": "zinc",
  "theme": "zinc",
  "chartColor": "zinc",
  "font": "geist",
  "fontHeading": "inherit",
  "iconLibrary": "lucide",
  "radius": "default",
  "menuColor": "default",
  "menuAccent": "subtle"
}
```

Untuk memeriksa asal nilai, jalankan `npx --yes shadcn@4.24.1 preset decode bcivVNCa --json`. Untuk menghasilkan pembanding komponen, jalankan perintah berikut di direktori referensi kosong di luar workspace Rust. CSS yang dihasilkan ada di `nova-reference/src/index.css`. Komponen yang ditambahkan dengan CLI memakai preset pada `nova-reference/components.json`.

```sh
npx --yes shadcn@4.24.1 init --preset bcivVNCa --base base --template vite --name nova-reference --no-monorepo --yes
```

## 2. Warna semantik

Setiap sel warna berisi argumen CSS `oklch(L C h / alpha)`. Kolom terakhir menunjuk field pada tema GPUI Kit 0.13. Di lapisan tema Rust, `gpui_kit::component::theme::oklch(l, c, h)` menerima lightness 0–1, chroma, dan hue dalam derajat. Pertahankan alpha saat menggambar di atas permukaan yang berbeda. Contohnya, `oklch(1.0, 0.0, 0.0).opacity(0.10)` adalah garis batas mode gelap. [Theming shadcn/ui](https://ui.shadcn.com/docs/theming) · [API warna GPUI Kit](https://docs.rs/gpui-component/0.13.0/gpui_component/theme/fn.oklch.html)

| Token preset | Terang | Gelap | Field GPUI |
| --- | --- | --- | --- |
| `--background` | `1 0 0` | `0.141 0.005 285.823` | `background` |
| `--foreground` | `0.141 0.005 285.823` | `0.985 0 0` | `foreground` |
| `--card` | `1 0 0` | `0.21 0.006 285.885` | `group_box` |
| `--card-foreground` | `0.141 0.005 285.823` | `0.985 0 0` | `group_box_foreground` |
| `--popover` | `1 0 0` | `0.21 0.006 285.885` | `popover` |
| `--popover-foreground` | `0.141 0.005 285.823` | `0.985 0 0` | `popover_foreground` |
| `--primary` | `0.21 0.006 285.885` | `0.92 0.004 286.32` | `primary` |
| `--primary-foreground` | `0.985 0 0` | `0.21 0.006 285.885` | `primary_foreground` |
| `--secondary` | `0.967 0.001 286.375` | `0.274 0.006 286.033` | `secondary` |
| `--secondary-foreground` | `0.21 0.006 285.885` | `0.985 0 0` | `secondary_foreground` |
| `--muted` | `0.967 0.001 286.375` | `0.274 0.006 286.033` | `muted` |
| `--muted-foreground` | `0.552 0.016 285.938` | `0.705 0.015 286.067` | `muted_foreground` |
| `--accent` | `0.967 0.001 286.375` | `0.274 0.006 286.033` | `accent` |
| `--accent-foreground` | `0.21 0.006 285.885` | `0.985 0 0` | `accent_foreground` |
| `--destructive` | `0.577 0.245 27.325` | `0.704 0.191 22.216` | `danger` |
| `--border` | `0.92 0.004 286.32` | `1 0 0 / 10%` | `border` |
| `--input` | `0.92 0.004 286.32` | `1 0 0 / 15%` | `input` |
| `--ring` | `0.705 0.015 286.067` | `0.552 0.016 285.938` | `ring` |
| `--chart-1` | `0.871 0.006 286.286` | `0.871 0.006 286.286` | `chart_1` |
| `--chart-2` | `0.552 0.016 285.938` | `0.552 0.016 285.938` | `chart_2` |
| `--chart-3` | `0.442 0.017 285.786` | `0.442 0.017 285.786` | `chart_3` |
| `--chart-4` | `0.37 0.013 285.805` | `0.37 0.013 285.805` | `chart_4` |
| `--chart-5` | `0.274 0.006 286.033` | `0.274 0.006 286.033` | `chart_5` |
| `--sidebar` | `0.985 0 0` | `0.21 0.006 285.885` | `sidebar` |
| `--sidebar-foreground` | `0.141 0.005 285.823` | `0.985 0 0` | `sidebar_foreground` |
| `--sidebar-primary` | `0.21 0.006 285.885` | `0.488 0.243 264.376` | `sidebar_primary` |
| `--sidebar-primary-foreground` | `0.985 0 0` | `0.985 0 0` | `sidebar_primary_foreground` |
| `--sidebar-accent` | `0.967 0.001 286.375` | `0.274 0.006 286.033` | `sidebar_accent` |
| `--sidebar-accent-foreground` | `0.21 0.006 285.885` | `0.985 0 0` | `sidebar_accent_foreground` |
| `--sidebar-border` | `0.92 0.004 286.32` | `1 0 0 / 10%` | `sidebar_border` |
| `--sidebar-ring` | `0.705 0.015 286.067` | `0.552 0.016 285.938` | `ring` |

- **Permukaan.** `background` untuk ruang kerja, `card` untuk kelompok konten, `popover` untuk permukaan mengambang. Selalu ambil foreground pasangannya. Pemisah biasa memakai `border`. Garis luar card dan menu pada resep Nova memakai `foreground` dengan alpha 10%.
- **Navigasi.** Latar sidebar mengikuti `background` dalam kedua tema. Semua label destinasi memakai bobot 400. Destinasi aktif memakai latar transparan saat diam, warna teks yang lebih kuat, dan status terpilih untuk teknologi bantu. Destinasi lain memakai tint `sidebar-accent` saat hover. Jarak menu dari tepi dalam kiri, kanan, dan atas adalah 0.75 rem. Baris setinggi 1.75 rem dengan jarak 0.25 rem. Pertahankan nilai biru `sidebar-primary` pada tema gelap khusus untuk peran tersebut. `sidebar-ring` sama dengan `ring` di kedua mode, sehingga GPUI dapat memakai field `ring`.
- **Bilah navigasi.** Tombol back/forward, breadcrumb, dan Search memakai ukuran default 2 rem dan sejajar pada satu garis tengah di dalam bilah 48 px. Permukaan field breadcrumb dan Search memakai radius token tema. Inset breadcrumb diukur dari tepi luar bingkai sebesar 0.25 rem pada keempat sisi. Jarak antarsegmen juga 0.25 rem. Nama yang terpotong tetap tersedia pada tooltip.
- **Status produksi.** Tampilkan status seperti `Ready to print`, `Locked`, atau `Loading` dengan teks dan, bila membantu, ikon. Gunakan `secondary` atau `muted` untuk status biasa dan `destructive` untuk kegagalan atau keputusan merusak. Preset mendefinisikan satu token `destructive`. Resep tombol memakai warna tersebut sebagai teks di atas tint transparan. Pesan informasi, sukses, dan peringatan dapat memakai permukaan netral dengan ikon dan pesan spesifik.
- **Grafik.** Urutan `chart-1` sampai `chart-5` identik di kedua tema. Pertahankan hubungan antara seri dan token. Sediakan label langsung, simbol, pola garis, atau tabel nilai agar seri gelap yang berdekatan tetap dapat dibedakan. Gunakan `foreground` untuk angka dan `muted-foreground` untuk keterangan sumbu.
- **Materi cetak.** Tema mengatur bingkai canvas, penggaris, handle, pilihan, dan panel. Pertahankan warna sumber artwork, kode, geometri fisik, dan isi PDF saat tampilan beralih tema atau zoom.

## 3. Tipografi dan ikon

Gunakan **Geist Variable** untuk isi, label, angka, dan judul. `fontHeading: inherit` menjadikan judul bagian dari keluarga yang sama. Pakai bobot 400 untuk bacaan dan 500 untuk label, tombol, dan judul komponen. Untuk kode yang harus dibandingkan karakter demi karakter, gunakan stack monospace sistem, dengan Consolas sebagai pilihan Windows. Preset hanya memilih font sans. Gunakan angka tabular pada kolom jumlah, ukuran, dan nomor lembar.

| Pemakaian | Ukuran pada basis 16 px | Tinggi baris | Bobot |
| --- | --- | --- | --- |
| Keterangan kecil, shortcut, badge | 0.75 rem / 12 px | 1 rem / 16 px | 400 atau 500 |
| Data tabel, isi menu, tombol, isi form desktop | 0.875 rem / 14 px | 1.25 rem / 20 px | 400 atau 500 |
| Judul card standar | 1 rem / 16 px | 1.375 rem / 22 px | 500 |
| Judul dialog | 1 rem / 16 px | 1 rem / 16 px | 500 |
| Judul bagian atau workspace | 1.125 atau 1.25 rem / 18 atau 20 px | 1.75 rem / 28 px | 500 atau 600 |

Ukuran judul workspace adalah pilihan komposisi desktop dari skala tipe. Gunakan satu judul utama per halaman. Ratakan angka pembanding ke kanan dan nama proyek ke kiri. Simpan kode sebagai teks agar nol di depan tetap terbaca. [Resep Card Nova](https://ui.shadcn.com/r/styles/base-nova/card.json) · [Resep Dialog Nova](https://ui.shadcn.com/r/styles/base-nova/dialog.json)

Gunakan **Lucide** dari `gpui_kit::assets::IconName` melalui `Icon` atau slot ikon komponen. Ikon mengikuti warna teks dan ukuran varian kontrol. Sediakan nama aksesibel pada tombol ikon. Tooltip berguna untuk shortcut atau fungsi yang perlu dijelaskan. Gunakan kursor tangan pada target klik aktif, panah pada area statis dan kontrol nonaktif, dan kursor teks pada input yang dapat disunting. Gunakan kursor resize atau grab untuk manipulasi langsung. Di Windows, gunakan kursor tangan untuk pan dan drag canvas karena backend GPUI memetakan kursor grab ke panah.

## 4. Spasi, radius, dan elevasi

Unit spasi Nova adalah **0.25 rem**. Pada basis 16 px, setengah unit bernilai 2 px. Nyatakan geometri produk dalam rem atau helper skala GPUI. Ukuran di bawah adalah nilai acuan 100%. Garis raster dan batas platform dapat membutuhkan penyesuaian ke piksel perangkat.

| Hubungan | Contoh dari resep Nova |
| --- | --- |
| Bagian dalam satu kontrol | Ikon dan label tombol standar berjarak 0.375 rem. Padding horizontal tombol standar 0.625 rem. |
| Label, deskripsi, dan field | Jarak antarbagian field 0.5 rem. Jarak antarfield dalam `FieldGroup` 1.25 rem. Pesan validasi menempati kelompok field yang sama. |
| Menu | Padding permukaan 0.25 rem. Item biasa memakai padding horizontal 0.375 rem dan vertikal 0.25 rem. Sediakan lajur tersendiri bagi centang atau shortcut. |
| Panel dan card | Padding dan jarak bagian card standar 1 rem, varian kecil 0.75 rem. Dialog standar menggunakan padding dan jarak kelompok 1 rem. Empty state memakai padding 1.5 rem. |

Radius dasar `--radius` adalah **0.625 rem**. Gunakan pengali dari CSS hasil preset. Tetapkan tier milik aplikasi agar perbedaannya dengan rumus radius bawaan GPUI 0.13 terjaga saat zoom.

| Tier | Pengali dasar | rem | Pada basis 16 px |
| --- | ---: | ---: | ---: |
| `sm` | 0.6 | 0.375 | 6 px |
| `md` | 0.8 | 0.5 | 8 px |
| `lg` | 1 | 0.625 | 10 px |
| `xl` | 1.4 | 0.875 | 14 px |
| `2xl` | 1.8 | 1.125 | 18 px |
| `3xl` | 2.2 | 1.375 | 22 px |
| `4xl` | 2.6 | 1.625 | 26 px |

Pakai `lg` untuk input, tombol standar, dan permukaan menu. Item menu dan tombol kecil menggunakan `md`. Card dan dialog menggunakan `xl`. Dalam kelompok tombol, ujung luar mengikuti siluet grup dan setiap sambungan mempunyai satu garis. Klip isi yang menyentuh sudut, sambil menyediakan ruang bagi cincin fokus.

| Lapisan | Perlakuan visual Nova |
| --- | --- |
| Halaman, card | Halaman datar. Card memakai ring tipis `foreground/10`. Footer card dapat memakai `muted/50` dengan garis di atas. |
| Menu dan popover | `popover`, ring `foreground/10`, `shadow-md`. Dua bayangan dengan offset Y / blur / spread sebesar `4 / 6 / −1` dan `2 / 4 / −2` px, hitam 10%. |
| Dialog | `popover` dengan ring `foreground/10`. Backdrop hitam 10%. Blur latar 4 px bersifat opsional sesuai kemampuan renderer. |
| Sheet | `popover`, pemisah pada tepi yang menempel ke workspace, `shadow-lg`. Dua bayangan dengan Y / blur / spread `10 / 15 / −3` dan `4 / 6 / −4` px, hitam 10%. |
| Tooltip | `foreground` sebagai permukaan, `background` sebagai teks, radius `md`, tipe 12 px. |

Cocokkan elevasi menurut jenis permukaan. Simpan definisi shadow bersama token tema. [Menu Nova](https://ui.shadcn.com/r/styles/base-nova/dropdown-menu.json) · [Popover Nova](https://ui.shadcn.com/r/styles/base-nova/popover.json) · [Sheet Nova](https://ui.shadcn.com/r/styles/base-nova/sheet.json)

## 5. Kontrol dan keadaan interaksi

### Tombol

`default` pada **resep web** adalah tombol berisi `primary`. Dalam **hierarki desktop**, gunakan presentasi ini untuk keputusan utama yang jelas, seperti `Create project` atau `Generate`. Perintah toolbar yang membuka alat atau menambah entri dapat memakai outline atau ghost. Pilih ukuran dalam satu kelompok, lalu sesuaikan tinggi, teks, ikon, padding, dan radius bersama. [Resep Button Nova](https://ui.shadcn.com/r/styles/base-nova/button.json)

| Ukuran Nova | Tinggi | Teks | Ikon pada tombol berlabel | Jarak ikon–label |
| --- | ---: | ---: | ---: | ---: |
| `xs` | 1.5 rem / 24 px | 0.75 rem | 0.75 rem | 0.25 rem |
| `sm` | 1.75 rem / 28 px | 0.8 rem | 0.875 rem | 0.25 rem |
| `default` | 2 rem / 32 px | 0.875 rem | 1 rem | 0.375 rem |
| `lg` | 2.25 rem / 36 px | 0.875 rem | 1 rem | 0.375 rem |

Tombol ikon berbentuk persegi dengan sisi setinggi varian yang dipilih. Batasi `xs` pada utilitas padat. Ukuran native `.small()` atau `.medium()` perlu diukur terhadap target Nova pada basis rem yang sama.

Ukuran default aplikasi adalah ukuran medium bawaan kit untuk tombol, input, select, dan toggle aksi di halaman utama, panel, dialog, toolbar, serta panel detail gelang. Pengecualian yang disengaja hanya bila preseden halaman utama memakai ukuran itu untuk konteks yang sama: checkbox dan tombol pagination footer tabel small, pemicu menu baris dan pemicu tampil-arsip small, baris sidebar setinggi 1.75 rem, ikon indikator status bar xsmall, tombol pada menu kustom sepadat menu kit, serta kontrol jendela dan ikon title bar yang berbagi satu kotak 32 px selebar tinggi konten bilah judul. Warna permukaan kustom memakai token: hover `muted/50`, terpilih persisten `muted`, fokus memakai `ring`, dan hover bawaan varian kit tidak ditimpa.

| Varian | Diam | Hover atau terbuka |
| --- | --- | --- |
| Primary | `primary` / `primary-foreground` | Latar `primary/80` saat hover. |
| Secondary | `secondary` / `secondary-foreground` | Hover mencampur 5% `foreground` ke `secondary` dalam OKLCH. Saat terbuka, pertahankan pasangan warna secondary. |
| Outline | Terang memakai `background` dan `border`. Gelap memakai `input/30` dan garis `input`. | Terang memakai `muted`. Hover gelap memakai `input/50`. Saat terbuka, pertahankan penanda pada pemicu. |
| Ghost | Permukaan transparan | `muted` ketika hover atau terbuka. Hover gelap memakai `muted/50`. |
| Destruktif | Teks `destructive`, isi `destructive/10` pada terang dan `/20` pada gelap | Isi meningkat ke `/20` dan `/30`. Cantumkan objek dan konsekuensi dalam konfirmasi. |
| Link | Teks `primary` dengan garis bawah saat hover | Gunakan untuk URL atau alamat email. Navigasi lokal memakai komponen navigasi atau Button. |

### Fokus, validasi, dan umpan balik

- **Fokus keyboard.** Pada Button, Input, dan Select, gunakan garis `ring` dengan cincin luar 3 px berwarna `ring/50` pada skala acuan. Item sidebar menggunakan cincin 2 px dari `sidebar-ring`. Pastikan klip, scroll, dan panel tetangga menyisakan ruang. Fokus, pilihan persisten, dan hover harus dapat dibedakan ketika bersamaan.
- **Ditekan atau terbuka.** Resep tombol memberi perpindahan sesaat 1 px pada aktivasi biasa. Pemicu menu menunjukkan keadaan terbuka selama popup aktif. Sampaikan keadaan ini ke teknologi bantu.
- **Disabled, readonly, dan sibuk.** Kontrol disabled memakai opacity 50% dan menolak aktivasi. Nilai readonly tetap dapat dibaca, difokuskan, atau disalin sesuai tugas. Selama ekspor, cegah pengiriman ganda dan gunakan Spinner atau Progress untuk pekerjaan yang sedang berlangsung. Tampilkan hasil beserta lokasi file ketika selesai.
- **Invalid.** Gunakan garis `destructive` dan cincin `destructive/20` pada terang. Pada gelap gunakan garis `destructive/50` dan cincin `destructive/40`. Pertahankan isi, tautkan pesan ke field, dan arahkan fokus ke field bermasalah pertama. Contoh pesan untuk cetak ulang adalah `Enter a sheet number from 1 to 3.`
- **Gerak.** Animasi memakai default GPUI Kit 0.13: dialog memakai entrance fade bawaan kit, sidebar memakai animasi collapse bawaan komponen `Sidebar`, dan komponen kit lain (menu, toggle, picker, grafik) mempertahankan animasi bawaannya. Jangan membungkus elemen dengan animasi buatan aplikasi (fade, slide, easing, atau interpolasi lebar); halaman, panel, peek, dan menu kustom muncul pada geometri akhirnya. Hormati preferensi reduced motion Windows dengan perpindahan langsung. Munculkan indikator progres sesuai pekerjaan yang benar-benar berlangsung. [Input Nova](https://ui.shadcn.com/r/styles/base-nova/input.json) · [Select Nova](https://ui.shadcn.com/r/styles/base-nova/select.json)

### Pola komponen

| Kebutuhan | Komposisi GPUI Kit dan perlakuan Nova |
| --- | --- |
| Masukan | `Form` dan `Field` dengan label terlihat. `Input` dan pemicu `Select` standar setinggi 2 rem, radius `lg`, garis `input`, placeholder `muted-foreground`. `Textarea` mulai dari tinggi 4 rem. Gunakan `NumberInput` untuk jumlah dan ukuran yang bisa dinaik-turunkan. |
| Pilihan | `Checkbox` untuk pilihan independen. Simbol centang berisi `primary` dengan ikon `primary-foreground`. `RadioGroup` untuk satu pilihan terlihat, `Select` untuk daftar, `Combobox` untuk opsi yang perlu dicari, `Switch` untuk pengaturan yang langsung berlaku. Label memperluas area klik. |
| Navigasi dan pilihan tampilan | `Sidebar` untuk destinasi, `Breadcrumb` untuk leluhur objek, `TabBar` / `Tab` untuk tampilan setara. Track tab Nova memakai `muted`, tinggi 2 rem dan inset 3 px. Tab aktif terang memakai `background`, tab aktif gelap `input/30` dengan garis `input`. |
| Tabel dan daftar | `DataTable` + `TableState` untuk data yang dibandingkan lintas kolom. `List` atau daftar virtual untuk hasil pencarian. Tabel Nova memakai teks 0.875 rem, header 2.5 rem, padding sel 0.5 rem dan satu garis antarbaris. Hover memakai `muted/50`, pilihan persisten memakai `muted`. |
| Ringkasan | `GroupBox` atau komposisi semantik card untuk satu kelompok bermakna. `Badge` untuk status singkat, teks 0.75 rem, tinggi 1.25 rem. Grafik menyertakan satuan, cakupan waktu, legenda, serta keadaan data kosong. |
| Menu dan overlay | `DropdownMenu` atau `PopupMenu` untuk perintah, `Popover` untuk input kontekstual. Pilihan daftar memakai Select. `Dialog` untuk keputusan singkat, `AlertDialog` untuk tindakan berkonsekuensi, `Sheet` untuk formulir pendamping. Beri judul, pilih fokus awal yang aman, batasi fokus pada modal dan pulihkan saat ditutup. |
| Umpan balik | `Empty` berisi nama objek yang belum ada dan aksi pertama. `Alert` untuk kondisi yang memerlukan perhatian. `Notification` untuk hasil asinkron, `Progress` bila kemajuan dapat diukur, `Skeleton` bila struktur sudah diketahui. Kegagalan baca data mendapat pesan dan tindakan pemulihan. |

Untuk membandingkan hasil render, buka resep keluarga komponen yang bersangkutan. Periksa padding baris dan permukaan tab aktif pada kedua tema. [Tabel Nova](https://ui.shadcn.com/r/styles/base-nova/table.json) · [Tabs Nova](https://ui.shadcn.com/r/styles/base-nova/tabs.json)

## 6. Komposisi alur KEMXTRI

1. **Projects.** Letakkan kartu ringkasan produksi di atas grafik, lalu tampilkan tabel proyek. Gunakan tombol ukuran default dengan urutan `Columns` lalu menu `Add` di toolbar tabel. Varian primary dipakai untuk `Add`, dan menu itu berisi `New` dan `Import`. Pastikan aksi buat langsung terlihat dan impor tersedia dari menu `Add` pada ukuran minimum jendela, termasuk saat database kosong dan saat pilihan baris memunculkan perintah massal. Pertahankan lajur nama, jumlah, status, dan perintah baris agar proyek mudah ditemukan.
2. **Project dan wristband.** Gunakan nama objek sebagai judul, dengan konteks acara atau material di bawahnya. Gunakan satu perintah tambah yang jelas. Pilihan baris, fokus keyboard, dan menu tindakan merujuk pada ID proyek atau gelang yang sama meski daftar diurutkan ulang. Toolbar tabel gelang memakai urutan `Columns`, `Export project`, `Add wristband` tanpa tombol delete massal; penghapusan gelang lewat menu baris. Menu baris gelang berisi `Edit`, `Archive`/`Restore`, dan `Delete`, sama seperti proyek. Gelang terarsip disembunyikan dari daftar dan statistik default, dengan pemicu `View archived` untuk menampilkannya; jumlah dan status proyek hanya menghitung gelang yang tidak terarsip. Akses langsung ke gelang terarsip (halaman detail, cetak) tetap bekerja bila dibuka secara eksplisit.
3. **Artwork dan data.** Tampilkan nama file, ukuran fisik, dan hasil pemeriksaan di dekat `Choose file`. Sediakan tombol untuk setiap alur drop. Saat mengimpor tabel, tampilkan contoh baris, deteksi header, jumlah rekaman, dan dampak penggantian sebelum commit. Bedakan koleksi kosong dari file yang gagal dibaca. Keadaan kosong artwork dan data memakai area drop sepenuh halaman langkah tanpa kartu, bingkai, atau perubahan latar saat hover, dengan ikon dekoratif di tengah, judul, hint format, dan tombol teks `Choose file` di bawahnya; pada Data, `Choose file` dan `Create Data` berdiri seb baris. Handler drop berada di akar halaman langkah sehingga file diterima di mana pun pada halaman. Pratinjau artwork tampil langsung di latar halaman sepenuh lebar konten (rasio 225:20, bayangan kertas saja) tanpa kartu atau kotak abu-abu, untuk PNG/JPEG maupun raster halaman pertama PDF; di bawahnya nama file, meta, lalu satu baris kontrol: label `Security cut` dengan segmen `Left`/`Right`, segmen placement `Exact`/`Fill`/`Fit` seukuran labelnya (tanpa meregang selebar halaman), dan aksi file di kanan. Memilih atau menjatuhkan file membuka pratinjau. `Exact` menyesuaikan lebar dan tinggi secara terpisah. `Fill` memenuhi bidang dengan memotong bagian yang berlebih, sedangkan `Fit` menampilkan gambar utuh. Dua pilihan terakhir mempertahankan proporsi. Pengguna memilih `Save` sebelum melanjutkan atau `Cancel` untuk membuang draf. Setelah tersimpan, tampilkan `Replace` dan `Delete`. Saat mengganti file, pertahankan artwork lama sampai penyimpanan berhasil. Tabel data tersimpan menyediakan navigasi halaman di dekat header. Klik sel untuk mengedit nilainya, lalu pilih `Save` atau `Cancel`. Data terkunci hanya bisa dibaca dan tetap bisa ditelusuri per halaman. Form `Create Data` tidak menampilkan `Choose file`; form itu memuat tabel pratinjau data yang digenerate otomatis dari kolom draft dengan chrome sama seperti tabel proyek (`40 px`, header `secondary`, padding `px_4`), header berisi nama kolom draft dengan tombol hapus ikon di tiap sel headernya, badan kosong `No columns yet` sebelum ada kolom, dan baris contoh dibatasi 10 dengan ringkasan baris sisa. Label field membawa batasnya (`Prefix (Max. 4 characters)`, `Length (Max. 10 hexadecimal characters)`, `Sequence Number Prefix (Max. 4 characters)`, `Length (Max. 6-digit)`, `Start from Number`), jenis kolom bernama `UID`, `Sequence`, dan `Static`, dan konfirmasi membuat semua kolom draft sekaligus dengan syarat minimal satu kolom.
4. **Canvas.** Beri area terbesar kepada desain gelang. Saat langkah ini dibuka, tampilkan panel khusus Canvas pada lebar minimum. Tombol panel kanan atau Ctrl+Shift+R menyembunyikan dan menampilkan panel tanpa mengubah posisi desain, zoom, seleksi, atau lebar panel. Saat objek dipilih, tampilkan kotak seleksi di sekelilingnya dan pengaturan objek di panel. Tombol menu di toolbar memakai label atau ikon tanpa chevron. Sediakan input mm dan pilihan objek melalui keyboard sebagai padanan drag. Tunjukkan perubahan yang belum disimpan. Navigasi langkah hanya lewat segmented control langkah; perpindahan ke Preview menyimpan layout yang berubah dan menolak sebelum menyimpan bila gagal. Editor memakai seluruh halaman langkah: toolbar tipografi dan Snap di atas dengan tombol `Add` ikon-saja di kiri sebelum dropdown `Font` (`Snap`, `Grid`, dan Eye Dropper juga ikon-saja dengan tooltip dan nama aksesibel; label font terpilih dan swatch warna tetap tampil sebagai nilai), bidang gelang di tengah, inspector di panel kanan, dan bilah bawah berisi chip elemen, pill zoom, `Fit`, `100%`, lalu `Save layout`. Tidak ada tombol Pick/Pan: `V` memilih alat Select, `H` alat Hand, Space yang ditahan atau tombol tengah mouse melakukan pan sementara. Melepas Space langsung mengakhiri pan yang dimulai dengan Space. Keybind Canvas (hanya saat fokus di luar input teks): panah nudge 1 mm (Shift 10 mm), Delete/Backspace menghapus, Ctrl+D menduplikasi, Ctrl+C/X/V copy/cut/paste, Ctrl+B/I/U mengubah bold/italic/underline, Ctrl+Z undo, Ctrl+Shift+Z dan Ctrl+Y redo, Ctrl+=/+ zoom in, Ctrl+- zoom out, Ctrl+0 fit. Undo/redo menyimpan elemen, guideline, dan pemilihan dengan kapasitas 50. Seret elemen dapat menempel menurut kategori Snap: `Object` ke tepi/tengah elemen lain, `Guide` ke guideline pengguna, `Page` ke tepi dan garis tengah bidang halaman, dan `Grid` ke kelipatan 1, 2,5, 5, 10, atau 20 mm (default 5 mm) pada tepi kiri/atas dengan garis overlay 5 mm berwarna `muted-foreground` 50% agar terlihat di atas kertas pada kedua tema. Guideline dibuat dengan menarik dari penggaris atas (horizontal) atau kiri (vertikal), dipindah dengan menyeret garisnya, dihapus dengan klik dua kali atau menyeret keluar bidang, dan tersimpan bersama layout. Roda mouse mengubah zoom di posisi kursor tanpa Ctrl. Shift dan roda mouse menggeser tampilan secara horizontal. Tahan Shift saat menyeret untuk mengunci sumbu horizontal atau vertikal sesuai arah gerakan awal. Ctrl+klik pada objek atau chip menambah atau melepas pilihan. Align meratakan satu objek terhadap gelang atau beberapa objek terhadap seleksi. Distribute menyamakan jarak antara sedikitnya tiga objek. Panel menyediakan palet warna objek dan pengaturan latar. Kotak seleksi biru mencakup QR, teks di bawahnya, dan panel yang terlihat sebagai satu objek. Satu klik menampilkan delapan handle persegi untuk mengubah ukuran secara proporsional. Snap saat resize mengikuti Object, Guide, Page, dan Grid yang aktif, dengan handle berlawanan sebagai titik tetap. QR dan teks digambar sebagai vektor dari bentuk yang dipakai mesin cetak. Kotak dan handle mengikuti sudut serta ukuran teks dan latar yang dicetak pada baris pratinjau. Klik lagi pada objek yang sama tanpa batas waktu untuk menampilkan pusat rotasi, panah sudut untuk memutar, dan panah sisi untuk menggeser sepanjang satu sumbu. Klik lagi atau tekan Esc untuk kembali ke mode ukuran. Di atas objek, kursor empat arah menandakan geser. Di atas handle, kursor mengikuti arah resize atau menampilkan panah melingkar untuk rotasi. Sudut menempel ke kelipatan 15 derajat selama snap aktif. Penggaris tetap di depan artwork saat pan. Kontrol tipografi mengubah wajah font Geist/Geist Mono termasuk bold dan italic, underline yang digambar motor cetak dari metrik underline font, ukuran (input bebas dan preset), perataan, dan warna CMYK elemen teks terpilih. Warna dapat dipilih dari preset RGB baku atau ColorPicker, dan Eye Dropper mengambil satu piksel dari gambar pratinjau yang sedang tampil. Menu konteks elemen berisi Edit, Cut, Copy, Paste, Duplicate, Bring to front, Forward, Backward, To back, Rotate, Delete; menu area kosong juga menyediakan Paste, Fit, dan Actual size. Untuk menambah objek, pilih QR Code, Sequence, atau Static lalu pilih kolom sumber dari Data.
5. **Preview dan cetak ulang.** Pisahkan *langkah saat ini* dari *prasyarat terpenuhi*. Centang Artwork setelah ada artwork, Data setelah sumber dan baris tersedia, Canvas setelah layout yang diperlukan tersimpan. Tampilkan kekurangan di dekat aksi Generate. Ringkas jumlah baris dan lembar, nama file, dan cakupan keluaran. Untuk cetak ulang, tampilkan nomor lembar asli, rentang valid, serta hasil PDF satu lembar. Langkah ini menampilkan lembar imposisi selebar penuh konten dengan rasio 455:315 di atas latar halaman biasa, halaman langkah dapat di-scroll vertikal, dan paginasi `Page {current} of {total}` dengan tombol First/Previous/Next/Last berada tepat di bawah lembar seperti footer tabel data. Tanpa pratinjau, bidang kertas selebar penuh tetap menampilkan pesan kekurangan input. Memasuki langkah Preview membuka panel kanan berisi judul `Preview`, ringkasan Rows/Sheets/PDF/Data file, cetak ulang, problems, error, dan hasil, dengan tombol `Generate` teks-saja di bar aksi footer panel; meninggalkan langkah menutup panel yang dibuka untuk Preview, dan toggle panel di title bar tetap menyembunyikan atau menampilkan panel ini.
6. **Keputusan destruktif.** Gunakan judul seperti `Delete “Festival Merdeka”?`. Sebutkan jumlah gelang dan riwayat cetak yang terdampak. Sajikan `Cancel` dan `Delete project`, sediakan hasil untuk operasi yang gagal atau hanya berhasil sebagian.
7. **Settings.** Tombol gerigi di title bar, di samping ikon tema, membuka halaman Settings. Sidebar tidak memiliki kartu profil. Bagian Theme menawarkan System, Light, dan Dark dengan tanda centang pada pilihan aktif. Pilihan langsung berlaku dan tersimpan.

Pertahankan title bar Windows, area drag, dan kontrol jendela. Sidebar Nova memiliki lebar nyaman 16 rem dan mode ikon 3 rem. Area kerja mengambil sisa ruang dengan `flex_1()`, `min_w_0()`, dan `min_h_0()` pada panel yang perlu menyusut. Saat ruang menyempit, ringkas sidebar atau inspector dan pindahkan perintah sekunder ke menu yang terlihat. Berikan scroll kepada tabel, formulir atau canvas yang membutuhkannya. Sejajarkan judul, toolbar, baris, dan empty state pada inset yang sama. [Sidebar Nova](https://ui.shadcn.com/r/styles/base-nova/sidebar.json) · [Layout desktop GPUI Kit](https://gpui-kit.com/docs/design-guides#layout-patterns)

Tulis copy UI dalam bahasa Inggris, sentence case, melalui `app/src/i18n_catalog.rs`. Gunakan verba untuk perintah dan nomina untuk destinasi. Label aksi (Button, item menu, pemicu dropdown, Toggle) tidak memakai elipsis, termasuk perintah yang membuka pemilih file atau dialog; elipsis hanya tersisa pada teks status berjalan dan placeholder sebagai pengecualian yang disengaja. Toolbar Projects memakai menu `Add` dengan item `New` dan `Import`. `Create project` menyelesaikan formulir. Beri pesan kesalahan yang menyebut masalah dan cara melanjutkan.

## 7. Implementasi GPUI Kit 0.13

- **Tema.** Tempatkan konversi OKLCH, pasangan warna, font, radius, dan resep state di satu lapisan tema aplikasi. View meminta warna melalui `cx.theme()`. Gunakan `Theme::update(cx, …)` untuk menyinkronkan field warna, background token, dan GPUI Base. Bila beralih mode memakai `Theme::change`, lakukan pergantian mode dahulu, lalu terapkan snapshot mode tujuan. Perubahan mode dapat memuat ulang tema terdaftar.
- **Skala.** Basis 16 px menghubungkan 1 rem dengan contoh ukuran di dokumen ini. Root memakai `Theme::font_size` sebagai ukuran rem jendela. Hitung ulang tier radius, ukuran kontrol dan geometri yang disimpan di cache saat rem berubah. `Theme::apply_semantic_tokens` hanya menyimpan sebagian skala. Simpan tier Nova yang dibutuhkan aplikasi bersama tema dan pakai ulang di seluruh layar.
- **Perilaku kontrol.** Gunakan komponen dari `gpui_kit::component` dan mekanik GPUI Base untuk menggambar presentasi Nova. Tentukan satu pemilik perintah untuk klik, shortcut, dan menu. Pertahankan `Entity<InputState>`, state pilihan, serta fokus selama masa hidup view. Gunakan `ElementId` dari ID domain pada koleksi yang berubah.
- **Keyboard.** Tab dan Shift+Tab mengikuti urutan kerja, Space memilih checkbox, panah menavigasi menu atau pilihan, dan Enter mengaktifkan aksi terfokus atau commit yang ditentukan. Escape menutup lapisan teratas dan mengembalikan fokus ke pemicunya. Jika objek sudah dihapus, fokus pindah ke baris terdekat atau judul daftar.
- **Aset dan pekerjaan latar.** Daftarkan Geist dan aset Lucide secara lokal. Preview raster, pembacaan file, dan ekspor berjalan di luar render. Ketika hasil kembali, cocokkan ID gelang serta revisi permintaan sebelum memperbarui UI. [GPUI Kit Coding Guides](https://gpui-kit.com/docs/coding-guides)

## 8. Kriteria penerimaan

| Uji agen | Bukti yang dicari |
| --- | --- |
| Terang → gelap → terang | Periksa background, card, popover, sidebar, seri grafik, garis input transparan dan cincin fokus di masing-masing mode. Artwork dan isi PDF mempertahankan warna serta ukuran fisiknya. |
| Ukuran dan zoom | Uji 1024 × 680 serta 1440 × 900, lalu perbesar teks dan DPI Windows. Aksi buat atau impor tetap terjangkau, label panjang dapat dibaca, dialog berada dalam jendela, fokus terlihat. Ukur lajur tabel, inset dan tinggi kontrol dari hasil layout. |
| Keyboard tanpa mouse | Dari tampilan awal, buat atau buka proyek, pilih gelang, masukkan data, buka menu, batalkan dialog, dan capai Preview. Periksa nama aksesibel, urutan fokus, pilihan saat ini, dan pemulihan fokus. |
| Keadaan nyata | Uji database kosong, banyak baris, input tidak valid, file gagal dibaca, proses sibuk, pembatalan, dan data terkunci setelah cetak. Periksa bahwa centang, disabled, pesan, dan hasil cocok dengan model. |
| Aksesibilitas | Teks biasa menargetkan kontras minimum 4.5∶1, teks besar dan penanda visual penting 3∶1 pada latarnya. Ukur hasil komposit yang benar-benar tergambar, sertakan teks atau bentuk untuk status, dan periksa reduced motion. [Kontras teks](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) · [Kontras nonteks](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) |
| Regresi | Gunakan `#[gpui_kit::test]` pada view produksi untuk fokus, aksi, state, dan navigasi. Periksa hasil visual di jendela Windows dan uji satu cetak ulang terhadap lembar aslinya. Jalankan fmt, Clippy, dan tes workspace sesuai `AGENTS.md`. |
