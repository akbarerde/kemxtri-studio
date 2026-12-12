# KEMXTRI Console dan Studio — antarmuka dan alur kerja

Panduan ini mendeskripsikan build desktop Windows saat ini. Nama tombol memakai bahasa Inggris seperti di layar. Lihat [sistem desain](DESIGN.md) untuk palet, tipografi, dimensi, animasi dan aturan visual.

## Mulai bekerja

Pada instalasi baru aplikasi membuka **Console**. Setelah itu aplikasi mengingat mode terakhir pada PC tersebut. Console memakai toko contoh. Studio memakai proyek produksi di PC ini.

| Tujuan | Jalur | Data dan hasil |
| --- | --- | --- |
| Menjelajahi toko contoh | Overview dan menu di sidebar | Katalog, pesanan dan pelanggan contoh yang dapat diubah secara lokal |
| Menyiapkan lembar cetak | Kartu profil di bawah sidebar → tombol tiga titik → Account → Studio | Proyek produksi, artwork, kode dan PDF lokal. Kembali lewat Console di bagian atas sidebar Studio |

**Batas operasional.** Toko memakai data contoh. Belum ada koneksi ke situs pemesanan Organizer atau sinkronisasi produksi. Label Live, waktu toko, aktivitas, pembayaran, pengembalian dana, pengiriman, undangan, langganan dan payout di toko merupakan simulasi. Visit membuka situs eksternal bila tersedia. Ekspor, salinan clipboard dan penulisan data lokal benar-benar dilakukan.

## Navigasi dan fokus

- Title Bar memuat logo KEMXTRI di kiri. Klik logo untuk kembali ke Overview. Seret bagian kosong untuk memindahkan jendela. Di kanan ada notifikasi, pemilih tema, Settings, Minimize, Maximize atau Restore, dan Close. Tombol gerigi membuka Settings di Console.
- Pilih **Hide sidebar** di kanan logo pada Title Bar untuk menyembunyikan sidebar. Tombol **Show sidebar** tetap di posisi yang sama. Sidebar berisi Overview, Store, Channels, More dan kartu profil. Settings, Get Help dan Search berada tepat di atas kartu. Kanal pada sidebar membuka Orders dengan penyaring kanal.
- Nav Bar membentang selebar jendela di bawah Title Bar. **Back** dan **Forward** mengikuti riwayat halaman dan nonaktif bila tidak ada tujuan. Membuka tujuan baru setelah Back menghapus riwayat Forward. Klik induk pada breadcrumb untuk membuka daftar asal, misalnya Orders dari Draft orders, atau Products dari New product. Ikon Home kembali ke Overview. **Refresh** membaca ulang data lokal tanpa menyimpan atau menghapus isian formulir. Jika data tidak dapat dibaca, Console mempertahankan data yang sedang ditampilkan. Pencarian di kanan tetap bersifat global meski placeholder menyebut halaman aktif.
- Status Bar menampilkan **Console · Demo data** di kiri dan versi aplikasi di kanan. Arahkan penunjuk ke ikon penyimpanan untuk melihat keterangan Local workspace. Sidebar, halaman, dan panel berada di antara Nav Bar dan Status Bar.
- Pindah halaman mengatur ulang pilihan baris, kolom tersembunyi, pengurutan, halaman tabel dan filter lokal. Riwayat menyimpan lokasi halaman, detail dan kanal. Jangan mengandalkan riwayat untuk memulihkan draf formulir.
- Klik foto, nama atau email pada kartu profil di bawah sidebar. Lanyard turun dan berkilau sekali. Sidebar dan halaman tetap terlihat. Klik identitas yang sama atau tekan Escape untuk menutup lanyard.
- Klik tiga titik vertikal di kanan kartu profil untuk membuka menu akun. Pilih **Account** untuk mengakses Appearance, Ask Assistant atau Close assistant, Store settings, Team, Integrations dan Studio. **Billing** langsung membuka pengaturan paket. **Notifications** menampilkan pemberitahuan.
- **Log out** menutup ruang kerja Console, membersihkan riwayat navigasi dan percakapan Assistant, lalu menampilkan layar masuk demo. **Continue** membuka Overview tanpa kata sandi. Layar ini hanya berlaku selama sesi aplikasi dan tidak membatasi akses ke data. Data toko yang tersimpan dan proyek Studio tetap ada.

| Masukan | Respons Console |
| --- | --- |
| Klik kartu gantung atau tekan Enter maupun Space saat kartu berfokus | Balik kartu untuk melihat Mark KEMXTRI. Ulangi untuk kembali ke identitas anggota tim |
| Tarik kartu ke bawah | Tarik minimal 80 px dari sisi mana pun lalu lepaskan. Kartu melesat ke atas dan menghilang. Pada sisi depan, petunjuk berubah menjadi Release to close. Tarikan lebih pendek mengembalikan kartu ke posisi awal |
| Ctrl + Shift + E | Tampilkan atau sembunyikan sidebar |
| Ctrl + K | Fokus ke pencarian global dan buka hasil |
| / | Buka pencarian saat tidak ada overlay dan fokus di luar input yang dipantau |
| ↑ atau ↓ | Pindah sorotan hasil pencarian sampai batas awal atau akhir |
| Enter | Pilih hasil pencarian atau kirim pertanyaan saat input Assistant berfokus |
| Tab, Shift + Tab | Pindah antar kontrol yang dapat menerima fokus |
| Enter atau Space | Aktifkan tombol khusus Console yang berfokus |
| Alt + ← atau Alt + → | Kembali atau maju jika riwayat tersedia |
| Alt + ↑ | Naik ke halaman induk. Up nonaktif di Overview |
| F5 | Muat ulang data lokal dan hitung ulang koleksi otomatis |
| J atau K | Pilih retur berikutnya atau sebelumnya di Returns, selama tidak ada overlay dan input Assistant tidak aktif |
| Esc | Batalkan drag aktif terlebih dahulu. Jika tidak ada drag, tutup overlay atau Assistant dan lepaskan fokus |

Dialog memiliki tombol tutup. Klik area penutup di luar panel untuk menutupnya. Formulir dengan Cancel dapat dibatalkan sebelum dikirim. Dialog pesanan memakai input terpisah sehingga membuka dan membatalkannya dari editor produk mempertahankan isi editor.

### Pencarian, notifikasi dan Assistant

**Pencarian global.** Tanpa kata kunci pada lingkup umum, pilihan awal mencakup Orders, Products, Inventory, Customers, Reviews, Create order, New product dan Export data. Saat mengetik, pencarian mencocokkan judul navigasi serta isi rekaman Orders, Products dan Customers tanpa membedakan kapitalisasi. Lingkup umum mengambil hingga empat hasil per kelompok data, sedangkan lingkup khusus mengambil hingga sepuluh. Klik hasil atau tekan Enter. Kotak pencarian di dalam tabel hanya menyaring daftar halaman tersebut.

**Notifikasi.** Lonceng membuka delapan aktivitas contoh. Indikator menunjukkan jumlah yang belum dibaca. Klik aktivitas untuk membuka konteks terkait. Mark all read menyimpan status baca. Notification settings menuju bagian Notifications di Settings. Aktivitas ini merupakan daftar contoh tetap.

**Assistant.** Buka menu profil lalu pilih Account → Ask Assistant untuk membuka panel dan memfokuskan kolom pertanyaan. Pilih saran atau ketik lalu tekan Enter. Jawaban tampil dari yang terbaru. Pencocokan lokal mengenali nomor pesanan, nama pelanggan atau produk, stok, retur, penjualan dan permintaan diskon tertentu. Jawaban penjualan mingguan memakai angka contoh. Review discount membuka formulir berisi WELCOME15 dan diskon 15%. Periksa dan kirim formulir untuk membuat kode. New chat membersihkan percakapan. Panel dapat ditutup tanpa menghapus percakapan sesi.

## Overview

Summary menampilkan Revenue, Orders, Average order value, ringkasan Fulfilment, grafik Revenue, Stock coverage, Sales by channel, Best sellers dan aktivitas. Pilih 7 days, 30 days atau 90 days untuk mengganti rangkaian contoh. Klik kelompok status pemenuhan untuk membuka papan. Tab Orders, Products dan Customers mengarah ke halaman terkait. Activity menampilkan daftar yang dapat disaring lewat All, Orders, Stock dan Returns.

Kartu toko di sisi kanan menampilkan KEMXTRI atau nama yang tersimpan, domain, status, waktu toko, target dan agenda. **Visit** membuka [kemxtri.com](https://kemxtri.com), **Add** membuka editor produk baru, dan **Copy link** menyalin URL. Agenda menyediakan pintasan ke halaman terkait. Pada jendela yang lebih sempit, kartu toko disembunyikan.

## Pola daftar dan ekspor

Tabel berbagi pencarian, pilihan Columns, klik judul kolom untuk mengubah urutan, Previous, Next dan nomor halaman. Halaman memuat hingga 12 baris. Pencarian memeriksa data rekaman, termasuk sel yang tidak sedang ditampilkan. Tabel kosong menampilkan No matches found. Tabel lebar dapat digulir horizontal. Pilihan melalui checkbox tersedia di tabel yang memiliki kolom pilihan. Header checkbox berlaku untuk baris yang terlihat pada halaman tersebut.

| Halaman | Penyaring atau kolom penting | Tindakan utama |
| --- | --- | --- |
| Orders | Unfulfilled, Packing, Ready to ship, Shipped, Delivered, Returned | Create order, detail pesanan dan ekspor |
| Draft orders | Nomor draf, pelanggan, item, status, waktu, total | New draft, View invoice dan Send invoice |
| Abandoned checkouts | Pembeli, keranjang, langkah terakhir, waktu, pengingat, nilai | Send reminder atau Remind shoppers |
| Inventory | Low stock dan Out of stock | Adjust stock |
| Customers | VIP, Returning, New dan At risk | Buka profil pelanggan |
| Discounts | Kode, diskon, pemakaian, kedaluwarsa, status | Create code atau ubah On dan Off |
| Payments | Succeeded, Processing, Failed, Refunded | Payment details, Print, Download PDF dan kartu contoh |
| Team | Nama, email, peran, status dan aktivitas terakhir | Team member dan Invite someone |

**Ekspor global.** Buka Search → Export data, lalu pilih Orders, Products and stock atau Customers. Pilih Last 7 days, Last 30 days atau All time dan Download CSV. Pilih lokasi melalui dialog Windows. Periode memakai label tanggal dalam data contoh. Last 7 days menyertakan tanggal Desember dan label relatif seperti Yesterday atau Just now. Last 30 days juga mencakup label November mulai tanggal 8. Ekspor produk tidak dibatasi tanggal.

**Ekspor Orders.** Export di toolbar tabel mengikuti filter dan pengurutan saat ini, mencakup semua halaman yang cocok. Bila ada pilihan, hanya baris terpilih yang juga cocok yang ikut diekspor. Menyembunyikan kolom di layar tidak mengubah skema ekspor. Penulisan file memberi pesan berhasil atau gagal. Membatalkan pemilih lokasi tidak menulis file.

## Orders

### Membuat pesanan dan draf

1. Buka Create order dari Orders, Search atau papan Fulfilment. Untuk draf, buka Draft orders → New draft.
2. Pilih Customer, satu Product aktif, Size, Quantity dan Channel. Mengubah produk mengosongkan pilihan ukuran. Kuantitas dapat diketik atau diubah dengan tombol pengurang dan penambah.
3. Periksa total harga satuan dikali jumlah. Kanal yang tersedia adalah Online store, Instagram, Facebook, Point of sale dan Wholesale.
4. Kirim Create order. Jumlah harus berupa bilangan bulat positif dan stok ukuran harus cukup. Pesanan masuk sebagai Paid dan Unfulfilled, stok berkurang, lalu pesanan muncul di Orders dan To pick.
5. Save draft menyimpan draf tanpa mengurangi stok. Draf dapat memuat ukuran yang stoknya nol. Send invoice mengubah status menjadi Invoice sent. Pengiriman email tidak dilakukan.

Formulir toko ini menangani satu produk dan ukuran per pesanan baru.

### Detail, pengiriman dan tanda terima

Klik pesanan untuk melihat item, total, timeline, pelanggan, kanal, pengiriman dan status pembayaran. Bila tersedia, View customer membuka pelanggan. Sebagian pesanan awal hanya memiliki ringkasan. UI menampilkan Item details unavailable jika uraian baris barang tidak tersedia.

| Status awal | Aksi | Hasil |
| --- | --- | --- |
| Unfulfilled | Start packing | Packing |
| Packing | Mark packed | Ready to ship |
| Ready to ship | Ship order | Isi Carrier serta Tracking number lalu konfirmasi untuk menjadi Shipped |
| Shipped | Mark delivered | Delivered, keluar dari empat kolom papan |
| Shipped atau tahap akhir dengan aksi Refund | Refund | Catat kredit sebagian atau penuh sesuai sisa yang dapat dikembalikan |

### Receipt, Invoice dan Payment record

| Jalur | Isi dokumen |
| --- | --- |
| Orders → pilih pesanan → View receipt | Tanda terima dengan status pembayaran, item, biaya yang tersedia, dan nilai bersih bila ada pengembalian dana |
| Orders → pilih pesanan → View invoice | Invoice untuk pesanan yang sama. Status tetap mengikuti pembayaran yang tercatat |
| Draft orders → pilih draf → View invoice | Invoice dengan nomor dan status draf. Tombol Draft order kembali ke detail tanpa mengubah status |
| Payments → pilih transaksi | Bukti status transaksi dengan nama pelanggan, waktu, metode pembayaran tersamarkan dan nominal. Status Processing atau Failed tetap terlihat |

Ketiga dokumen menampilkan logo KEMXTRI dan PT Muda Jaya Vakansi. Jika nama toko di Settings berbeda, nama itu muncul di samping nama perusahaan. Kontak penerbit pada pratinjau dan setiap halaman PDF tetap sama.

- Jl. Pluto Raya No.B4, Margasari, Kec. Buahbatu, Kota Bandung, Jawa Barat 40286
- hi@kemxtri.com
- +62 87777 230 552

Draf baru menyimpan produk, ukuran, kuantitas, dan nilai saat draf dibuat. Bila data lama hanya berisi jumlah dan total, dokumen menampilkan nilai tersebut. Pengembalian dana pada data contoh bisa sudah tercermin dalam nilai bersih. Kredit lokal dikurangkan sekali dari nilai tersebut.

**Download PDF** membuka pemilih lokasi. **Print** membuka PDF sementara di penampil bawaan untuk dicetak. Dokumen bertanda Demo document. Melihat, mengunduh, atau mencetak invoice tidak mengirim email dan tidak mengubah stok. Send invoice hanya memperbarui status simulasi.

**Refund.** Masukkan nilai minimal 0,01 sampai sisa saldo, maksimal dua angka desimal, lalu pilih alasan. Pilihan Return the items to stock mencoba mengembalikan item yang diketahui, maksimal satu kali per pesanan. Pilihan ini berlaku untuk item pesanan, termasuk saat nominal kredit hanya sebagian. Kredit dicatat tersendiri. Status pembayaran menjadi Partially refunded atau Refunded. Tombol Refund di detail tidak muncul lagi setelah pengembalian penuh.

## Fulfilment

Buka Fulfilment dari sidebar. **To pick** adalah label untuk status Unfulfilled. Angka di judul menjumlahkan To pick, Packing dan Ready to ship. Shipped memiliki hitungan terpisah.

1. Klik singkat kartu untuk membuka Order summary. Open full order menuju detail. Tombol utama pada ringkasan mengikuti tahap saat ini.
2. Tahan tombol kiri lalu gerakkan mouse melewati ambang drag GPUI. Kartu lengkap mengikuti kursor. Posisi asal dilepas dari daftar sementara dan kartu tetangga bergeser.
3. Arahkan pointer ke kolom tujuan. Latar kolom berubah, kotak bergaris putus-putus menunjukkan letak sisip dan jumlah kedua kolom diperbarui sementara. Lewati titik tengah kartu tetangga untuk memindahkan ruang sisip.
4. Dekati tepi area gulir untuk menggeser papan. Kolom keempat bisa hanya tampak sebagian pada jendela sempit. Lepaskan di bagian kolom yang terlihat.
5. Lepaskan di kolom yang sama untuk menyimpan urutan tanpa menambah peristiwa perubahan status. Lepaskan di kolom lain untuk mengubah tahap dan mencatat peristiwa. Papan mengizinkan perpindahan kembali ke tahap sebelumnya.
6. Saat masuk ke Shipped lewat drag, Ship order meminta data pengiriman. Nomor pelacakan harus terisi. Cancel mempertahankan tahap dan urutan sebelumnya.
7. Tekan Esc saat menyeret atau lepaskan di luar sasaran yang valid untuk membatalkan. Membuka ringkasan tidak diperlukan untuk drag.

Menu elipsis kolom menyediakan **Move all**, pembalikan urutan waktu dan **See these in Orders**. Move all memindahkan pesanan ke tahap berikutnya secara massal. Dari Shipped, hasilnya Delivered. Aksi massal berjalan langsung dan tidak meminta nomor pelacakan satu per satu. Peralihan ke Show newest first atau Show oldest first menghapus urutan manual kolom tersebut. Create order di dasar kolom membuka formulir biasa. Pesanan baru tetap dimulai dari To pick.

## Returns

Daftar retur ada di kiri dan detail aktif di kanan. Klik entri atau gunakan J dan K. Periksa alasan, produk, informasi refund, pelanggan dan riwayat yang tersedia. Open order menuju pesanan terkait bila cocok.

Status awal entri tanpa keputusan adalah Needs a decision. Approve return mengubahnya menjadi Approved. Decline mengubahnya menjadi Declined. Keputusan dicatat pada timeline bila pesanan ditemukan. Setelah diputuskan, tombol keputusan tidak tampil pada entri tersebut. Persetujuan retur tidak membuat kredit secara otomatis. Gunakan Refund pada pesanan secara terpisah.

## Products, Collections dan Inventory

### Katalog dan editor

Products memiliki tampilan grid dan daftar. Pilih All, Active, Draft atau Archived. Pencarian mencocokkan data produk serta SKU yang tersedia di Inventory. Klik kartu untuk menyunting atau pilih New product untuk membuat produk.

- Isi Name, Category, Status, warna, harga dan biaya. Editor menampilkan estimasi margin bila nilai yang diperlukan tersedia.
- Masukkan stok per ukuran XS, S, M, L dan XL serta ambang Reorder at. Total adalah jumlah seluruh ukuran. Produk baru dimulai sebagai Draft dengan ambang 10.
- Upload photo atau Replace photo menerima PNG atau JPEG sampai 16 MB. Aplikasi menyalin foto ke penyimpanan lokal saat produk disimpan.
- Nama tidak boleh kosong atau sama dengan produk lain tanpa membedakan kapitalisasi. Status harus Draft, Active atau Archived. Harga harus angka terbatas dan tidak negatif. Stok per ukuran dan ambang harus berupa bilangan bulat tidak negatif.
- Menyimpan memperbarui katalog, Inventory dan hitungan koleksi otomatis, lalu kembali ke Products. Produk aktif masuk ke Inventory. Produk yang menjadi draf atau arsip tidak lagi tampil di daftar stok aktif.

### Koleksi

Buka Collections → New collection atau klik koleksi untuk menyunting. Isi nama dan pilih jenisnya.

| Jenis | Cara mengatur isi |
| --- | --- |
| Manual | Cari produk lalu pilih atau lepaskan centang. Pencarian tidak menghapus pilihan sebelumnya |
| Automatic | Pilih Category is dan kategori yang tersedia, atau Price up to dan batas harga tidak negatif. Daftar menampilkan hasil yang sesuai |

Create collection atau Save changes menyimpan isi dan jumlah. Cancel membuang perubahan formulir. Klik indikator In the shop atau Hidden di baris untuk mengganti visibilitas lokal tanpa membuka editor.

### Stok

Klik rekaman Inventory untuk membuka Adjust stock. Periksa foto, SKU, warna dan Current stock. Ketik jumlah akhir di New stock atau gunakan tombol minus dan plus. Change menunjukkan selisih dan After saving memperlihatkan status setelah penyimpanan. Save aktif untuk bilangan bulat dari 0 sampai 4.294.967.295. Cancel atau Esc membatalkan perubahan. Pengurangan mempertahankan unit dari XS ke XL sepanjang jumlahnya masih mencukupi. Penambahan di atas total lama dialokasikan ke M. Gunakan editor produk untuk menentukan jumlah setiap ukuran secara eksplisit.

Stok nol ditandai Out of stock. Stok positif sampai ambang Reorder at ditandai Low stock. Di atas ambang, status menjadi In stock. Ringkasan stok statis di Overview dapat berbeda dari Inventory setelah pengeditan.

## Pelanggan dan pemasaran

**Customers.** Detail memuat kontak, lokasi, segmen, waktu pesanan terakhir dan riwayat berdasarkan nama pelanggan. Klik entri riwayat untuk membuka pesanan. Create order mengisi pelanggan tersebut sebagai awal formulir. Angka belanja seumur hidup berasal dari data pelanggan contoh.

**Reviews.** Pilih All, Needs reply, 4 to 5 stars atau 1 to 3 stars. Reply menampilkan foto produk, nama pelanggan dan ulasan di atas formulir balasan. Edit membuka balasan yang sudah ada. Balasan disimpan lokal. Nilai bintang pada fixture disimpulkan dari teks contoh dan tidak dapat dipakai sebagai ulasan terverifikasi.

**Discounts.** Create code meminta Code, Discount dan Ends. Kode disimpan dalam huruf kapital. Klik baris untuk mengubah On atau Off. Pembuatan dan aktivasi kode tidak mengubah pembayaran atau transaksi web.

**Abandoned checkouts.** Buka detail keranjang untuk menandai pengingat individu. Remind shoppers meminta konfirmasi sebelum menandai pengingat yang berstatus Not sent. Angka ringkasan memakai data contoh.

## Analitik, pembayaran dan tim

| Halaman | Perilaku |
| --- | --- |
| Analytics → Sales | Pilih periode untuk melihat metrik contoh. Rincian kategori dan komposisi kanal menggunakan angka contoh tersendiri |
| Analytics → Customers | Hingga 12 pelanggan teratas, diurutkan berdasarkan nilai belanja seumur hidup |
| Payments | Lihat distribusi metode, contoh payout dan tabel pembayaran. Klik transaksi untuk membuka detail. Add a card menambahkan kartu Visa contoh. Remove menghapusnya dari simulasi lokal |
| Sales channels | Your website, Instagram Shopping, Facebook Shop dan Google Shopping. Connect atau Disconnect mengubah status lokal. Tersedia pengaturan publikasi, impor, Sync now, Sync all dan tautan pesanan sesuai kondisi kanal |
| Team | Buka profil anggota atau pilih Invite someone. Isi nama, alamat email dan peran. Formulir memeriksa adanya karakter @ pada email. Hasil berstatus Invited |
| Help | Kartu panduan membuka halaman terkait. Klik pertanyaan untuk membuka atau menutup jawaban. Contact support → Copy message menyalin pesan ke clipboard |

Tautan kanal di sidebar menyaring lima sumber pesanan. Daftar koneksi Sales channels memodelkan empat integrasi contoh yang berbeda. Status koneksi dan Sync tidak memicu permintaan ke penyedia eksternal.

## Settings

Gunakan kolom pencarian untuk menyaring bagian berdasarkan kata kunci yang tersedia. Klik nama bagian di kiri untuk menggulir ke pengaturan terkait. Bila tidak cocok, halaman menampilkan No matching settings.

| Bagian | Isi dan dampak |
| --- | --- |
| Store | Nama toko dan Currency. Pilihan mata uang USD, EUR, GBP serta IDR |
| Shipping & tax | Free shipping over, Default carrier dan Prices include tax. Pilihan kurir UPS, DHL, USPS dan FedEx |
| Notifications | New orders, Low stock, Returns serta Weekly digest. Switch menyimpan preferensi simulasi |
| Appearance | Light, Dark atau System, pilihan aksen, serta Preview an empty store |
| Billing | Paket contoh dan Upgrade dengan konfirmasi |
| Danger zone | Reset demo data meminta konfirmasi sebelum mengembalikan isi toko contoh |

Edit nama, mata uang, ambang pengiriman atau kurir lalu pilih Save changes. Nama harus terisi dan ambang harus angka terbatas yang tidak negatif. Perubahan switch berlaku langsung. Nilai awal mata uang, ambang dan kurir adalah USD, 150.00 dan UPS. Preferensi demo tidak menjalankan konversi harga, perhitungan pajak atau pengiriman nyata. Formulir Ship order memiliki isian awal UPS sendiri.

Preview an empty store menampilkan keadaan kosong tanpa menghapus rekaman. Settings dan Help tetap dapat dibuka. Matikan kembali switch untuk melihat isi toko.

## Studio

Masuk lewat **kartu profil di bawah sidebar → tombol tiga titik → Account → Studio** di Console. Untuk kembali, pilih **Console** di atas kelompok Production. Jika sidebar tertutup, gunakan tombol di kanan logo atau Ctrl + Shift + E. Saat kembali ke Studio, proyek yang sedang dibuka tetap tersedia selama sesi. Pergantian mode menyimpan pilihan mode di PC ini.

### Navigasi dan proyek

- Status Bar menampilkan Studio dan konteks aktif di kiri, serta versi aplikasi di kanan. Formulir dan panel pratinjau tetap di atas bilah ini.
- Title Bar menampung logo, tombol sidebar, Kembali, Maju, jalur proyek, pencarian lokal, pengaturan tampilan, dan kontrol Windows. Klik nama induk pada jalur untuk kembali ke daftar atau proyek. Pencarian menampilkan proyek dan gelang yang cocok. Enter membuka hasil pertama.
- Pilih **Projects** untuk melihat jumlah proyek, gelang, dan lembar cetak. Rentang pada grafik mengatur periode yang ditampilkan. Daftar **Recently updated** menyediakan hingga lima pintasan proyek di luar arsip. Selama formulir terbuka, pintasan itu dinonaktifkan.
- Pilih **Add → New** untuk membuat proyek atau **Add → Import** untuk mengimpor berkas `.kemxtri`. Impor menggabungkan kode dengan registri lokal. Buka proyek lalu pilih **Add wristband**. Gunakan **Columns** untuk menyesuaikan tabel dan **Export project** untuk bertukar berkas proyek.
- Menu baris menyediakan Edit, Archive atau Restore, dan Delete. **View archived** menampilkan arsip. Periksa nama objek dan dampaknya sebelum menyetujui penghapusan.
- **Code registry** mencari kode pada PC ini. Ketik nilai lalu pilih Search atau tekan Enter. Hasil menampilkan status dan konteks kode yang tersedia. **History** menampilkan riwayat cetak dengan jumlah baris dan lembar, cakupan cetak, serta navigasi halaman.
- **Settings** dapat dibuka dari sidebar atau tombol gerigi. System mengikuti Windows. Light dan Dark langsung berlaku pada kedua mode.

### Produksi gelang

| Langkah | Tindakan dan hasil |
| --- | --- |
| Artwork | Seret PDF, PNG atau JPEG ke area langkah atau pilih Choose file. Periksa ukuran, Security cut dan penempatan Exact, Fill atau Fit. Save menyimpan draf. Cancel membatalkan perubahan. |
| Data | Impor tabel atau pilih Create Data untuk menyusun kolom UID, Sequence dan Static. Periksa pratinjau sebelum menyimpan. Data yang dikunci tetap dapat ditelusuri. |
| Canvas | Tambah QR Code, Sequence atau Static dari kolom sumber. Pilih elemen untuk mengatur posisi dan tampilan di panel kanan. Save layout menyimpan perubahan. Beralih ke Preview menyimpan perubahan tata letak terlebih dahulu. Jika gagal, perbaiki masalah sebelum melanjutkan. |
| Preview | Periksa lembar, jumlah baris dan jumlah lembar. Gunakan navigasi halaman di bawah lembar. Atasi masalah yang dilaporkan panel sebelum memilih Generate. Untuk mencetak ulang, masukkan nomor lembar asli lalu pilih Reprint this sheet. |

Langkah terpilih dan tanda selesai memiliki arti berbeda. Tanda selesai muncul pada langkah lain bila prasyaratnya terpenuhi. Ctrl + Shift + R mengatur panel kanan bila tersedia. Pada jendela sempit, formulir dan Canvas dapat menyembunyikan sidebar sementara. Arahkan penunjuk ke tepi kiri selama sekitar satu detik untuk membuka panel sementara.

### Pintasan Canvas

Saat fokus berada di luar input teks, V memilih alat seleksi dan H memilih alat geser. Tahan Space atau tombol tengah mouse untuk menggeser sementara. Putar roda untuk memperbesar atau memperkecil tampilan. Ctrl + 0 menyesuaikan desain ke area kerja. Panah memindahkan objek 1 mm, Shift + panah 10 mm. Ctrl + D menggandakan pilihan. Ctrl + Z membatalkan perubahan, Ctrl + Y atau Ctrl + Shift + Z mengulanginya. Lihat [panduan Canvas](DESIGN.md#9-studio-dan-produksi) untuk panduan, rotasi, perataan, dan batas riwayat perubahan.

## Penyimpanan dan pemulihan

Data berada di direktori aplikasi lokal. Lokasi bawaan adalah `%APPDATA%\KEMXTRI Studio`. Variabel `KEMXTRI_DATA_DIR` dapat mengarahkannya ke direktori lain untuk pengujian.

| Lokasi | Isi |
| --- | --- |
| `settings.json` | Mode dan preferensi aplikasi, termasuk tema |
| `marlow-console.json` | Rekaman toko contoh, nama toko, preferensi demo, keputusan retur, bacaan notifikasi, urutan papan dan perubahan yang disimpan |
| `marlow-covers/` | Salinan foto produk yang disimpan |
| Memori sesi | Percakapan Assistant, riwayat navigasi, pilihan sementara |
| `kemxtri.db` dan aset Studio | Data pekerjaan produksi yang terpisah dari toko |

**Reset demo data** pada Settings mengembalikan data toko, nama, pilihan demo dan kartu contoh, membersihkan percakapan, lalu kembali ke Overview. Salinan foto produk tetap ada di disk. Reset ini tidak menghapus proyek Studio. Jika file toko tidak terbaca atau tidak lolos pemeriksaan struktur, Console memakai data awal saat dibuka. Perubahan yang disimpan berikutnya dapat menulis ulang file toko tersebut.

### Cakupan data awal

Angka di bawah merujuk pada [data toko bawaan](../app/assets/marlow/store.json) sebelum pengeditan. Satu baris Orders dapat mewakili lebih dari satu item.

| Kelompok | Jumlah |
| --- | ---: |
| Orders | 404 |
| Draft orders | 4 |
| Abandoned checkouts | 9 |
| Products | 34 |
| Inventory | 32 |
| Collections | 7 |
| Customers | 140 |
| Returns | 23 |
| Reviews | 52 |
| Discounts | 6 |
| Payments | 120 |
| Team | 5 |

[Detail tambahan](../app/assets/marlow/details.json) tersedia untuk 54 nomor pesanan awal. Pesanan baru menyimpan item secara lokal. Gambar papan, informasi retur dan seri grafik memakai [packing.json](../app/assets/marlow/packing.json), [returns.json](../app/assets/marlow/returns.json) dan [series.json](../app/assets/marlow/series.json). ID MS dan nama file lama tetap digunakan agar data contoh yang sudah tersimpan dapat dibaca.

## Skenario verifikasi

| Tindakan | Hasil yang diperiksa |
| --- | --- |
| Pilih pesanan dari pencarian, kembali lalu maju | Detail yang sesuai terbuka dan riwayat lokasi berfungsi |
| Buka Search → Create order dari editor produk lalu Cancel | Nilai produk sebelumnya tetap tersedia |
| Seret MS-1399 dari To pick ke Packing | Kartu lengkap mengikuti kursor. Indikator sisip terlihat. Drop mencatat satu perubahan status |
| Tekan Escape saat drag atau lepas di luar papan | Kartu kembali dan status tidak berubah |
| Ubah urutan dalam satu kolom, lalu batalkan Ship order | Urutan manual dipertahankan dan status semula tetap berlaku |
| Buka Collections, ubah pilihan, batalkan lalu buka kembali | Perubahan yang dibatalkan tidak masuk ke koleksi |
| Tandai semua notifikasi dibaca dan buka Notification settings | Status baca tersimpan dan Settings menampilkan bagian yang tepat |
| Klik identitas di sidebar lalu balik kartu | Lanyard muncul tanpa panel akun. Hanya Mark terlihat di belakang kartu |
| Tarik sebentar lalu lepaskan | Sisi kartu tetap sama dan kartu kembali ke tengah sidebar |
| Tarik kartu ke bawah hingga muncul Release to close, lalu lepaskan | Kartu melesat ke atas dan halaman aktif tetap terbuka |
| Pilih Log out lalu Continue | Layar masuk lokal tampil dan Overview terbuka kembali tanpa kata sandi |
| Pindah dari Account ke Studio lalu kembali | Console baru terbuka tanpa daftar pemeriksaan gelang. Proyek Studio tetap lokal. |
| Buka gelang bernama panjang dalam jendela minimum | Pencarian dan jalur proyek tetap dapat dipakai. Sidebar dan panel kanan bisa ditampilkan kembali. |

Sumber perilaku utama ada di [shell Console](../app/src/shell/marlow.rs), [papan](../app/src/shell/marlow/board.rs), [aksi](../app/src/shell/marlow/actions.rs), [halaman](../app/src/shell/marlow/pages.rs), [tabel](../app/src/shell/marlow/tables.rs), [Studio](../app/src/shell.rs) dan [tes antarmuka](../app/src/shell/tests.rs).
