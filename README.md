# Pusaka Studio

**Publikasi Statistik in One App Studio**

Aplikasi tata letak publikasi BPS — satu aplikasi Rust dengan antarmuka sendiri bergaya aplikasi
desktop publishing, mengikuti **Pedoman Pembuatan Publikasi BPS Edisi 2023**.

## Identitas dan ruang kerja 0.3.0

Pusaka Studio memakai antarmuka dominan hitam dengan aksen biru, kontrol bersudut tegas,
serta Helvetica Neue (macOS), Segoe UI (Windows), dan Lato sebagai cadangan. Font isi publikasi
berdiri sendiri dari font antarmuka. Inspector memakai dock ikon fitur, judul panel yang jelas, dan grid properti dua kolom.

Hover dan fokus memakai transisi warna 120 ms; tombol aksi dokumen muncul sebagai overlay agar
baris tidak bergeser. Preset publikasi memakai tahun yang dipilih pengguna.

Popup pembuka mengenalkan aplikasi, fitur, dan catatan rilis; buka kembali melalui
**Berkas → Tentang Pusaka Studio & yang baru…**. Daftar dokumen dan preset dimuat di latar
belakang agar folder yang lambat tidak menahan pembukaan jendela.

Logo gunungan-buku emas berlatar biru dibuat dengan ImageGen bawaan. Master ada di
`packaging/icon/pusaka-studio-imagegen.png`, beserta prompt yang dipakai di
`packaging/icon/pusaka-studio-imagegen-prompt.txt`. Ikon PNG/RGBA, ICO Windows, dan ICNS macOS
diturunkan dari master yang sama. Folder dokumen dan pemulihan Pubstat/Publikasi Studio lama
tetap dikenali; ekstensi dokumen `.pubstat` tetap kompatibel.

## Antarmuka

| Area | Isi |
|---|---|
| Bilah menu | Berkas · Edit · Teks · Objek · Tabel · Tata Letak · Tampilan · Publikasi |
| Bilah kontrol | Berubah sesuai pilihan: kontrol teks (huruf, ukuran, spasi, perataan, inden) atau objek (posisi, ukuran, isi/garis, penyesuaian gambar) |
| Ikon | [Phosphor Icons](https://phosphoricons.com) (MIT) — garis untuk keadaan biasa, terisi untuk alat aktif |
| Kotak alat | Pilih, Pilih Langsung, Halaman, Teks, Garis, Pena, Bingkai Gambar, Persegi, Elips, Geser, Perbesar, Tabel, Tempatkan Gambar |
| Kanvas | Spread halaman (format bolak-balik), panduan margin, tepi bingkai, seleksi, kursor teks |
| Panel per fungsi | **Halaman** (halaman induk, penomoran bagian) · **Teks** (karakter + paragraf jadi satu) · **Gaya** · **Tabel** · **Objek** · **Warna** · **Publikasi BPS** |

Fitur pengolah kata dan tata letak digabung per fungsi: satu fitur Tabel, satu Teks
(karakter & paragraf), satu Gaya, dan seterusnya.

## Alur publikasi BPS

1. **Beranda → Publikasi baru**: pilih layout (Buku B5/A4/Landscape/Dwibahasa, Buklet, Buletin,
   Leaflet, Poster, Flyer), isi identitas, atur kertas & margin; cek pedoman tampil langsung.
2. Aplikasi menyusun halaman sesuai pedoman: halaman kosong setelah kover, pendahuluan bernomor
   romawi, isi bernomor arab, bab di halaman ganjil, total halaman genap; halaman induk **A**
   (isi: nomor + running title — genap judul buku, ganjil judul bab otomatis dari gaya
   "Judul Bab") dan **B** (pendahuluan: nomor saja); halaman judul utama, katalog, tim penyusun,
   pembatas, dan halaman kosong tanpa nomor; ISSN di pojok kanan atas tim penyusun & daftar isi.
3. **Kover dan pembatas bab dibuat di luar aplikasi lalu diimpor** (menu/panel Publikasi):
   kover depan, kover dalam, kover belakang, pembatas bab — gambar penuh halaman sampai bleed.
4. Identitas (judul, edisi, nomor katalog, ISSN, nomor publikasi) disimpan sebagai variabel teks:
   mengubahnya memperbarui katalog, ISSN, dan running title di seluruh dokumen.
5. Ekspor PDF (⌘E). Preflight dan cek pedoman di panel Publikasi.

## Menjalankan

```bash
cargo run -p publikasi-studio
```

Bundel macOS: `packaging/macos/bundle.sh release` → `target/release/Pusaka Studio.app`.
Dokumen disimpan lokal di `~/Documents/Pusaka Studio` (folder Pubstat/Publikasi Studio lama tetap dikenali) dalam format **`.pubstat`** (paket Publikasi Studio; berkas `.designcraft` lama tetap bisa dibuka). Ekspor ke PDF dan IDML.

Tanpa jendela (otomasi/uji): `publikasi-studio --buat buku-b5 "Judul" keluaran.pdf`.

Bab Word `.docx` di Buku tetap merujuk berkas Word sumber. **Simpan (⌘S)** menulis perubahan
kembali ke `.docx` tersebut, termasuk saat Book menyimpan bab sebelum pembaruan atau ekspor.
Penyimpanan pertama membuat cadangan asli `<nama>.docx.bak`; cadangan ini tidak ditimpa pada
penyimpanan berikutnya. **Simpan Sebagai** tetap menyediakan Word, Pubstat, dan IDML.
Kotak teks mandiri dan tertambat diekspor sebagai textbox Word yang bisa diedit, dengan posisi,
ukuran, rotasi, margin dalam, dan format teksnya. Alur naskah utama tetap berupa paragraf Word.

## Keutuhan format pertukaran

| Format | Buka dan edit di Pubstat | Simpan kembali |
|---|---|---|
| `.indd` | Impor IDML pendamping, pembaca biner, atau konversi Adobe InDesign | `.pubstat` / ekspor `.idml`; belum menulis INDD asli |
| `.indb` | Membaca urutan bab lalu membuat buku `.pubbook` beserta bab hasil konversi | Tidak menulis INDB asli; folder konversi lama tidak ditimpa |
| `.idml` | Impor tata letak, gaya, teks, tabel, dan aset yang didukung | Paket IDML; penyimpanan ditolak jika catatan editorial/endnote akan hilang, kecuali kehilangan diizinkan secara eksplisit |
| `.docx` | Impor ke model tata letak; snapshot Pubstat dipulihkan bila isi Word belum berubah | DOCX dengan isi Word yang dapat diedit dan metadata tata letak Pubstat |
| `.pdf` | Grafik sebagai latar, teks yang dapat diinterpretasikan sebagai bingkai edit; ukuran setiap halaman dipertahankan | Ekspor PDF baru dari tata letak Pubstat |

**Batas keutuhan:** hasil konversi belum dijamin identik secara visual maupun struktur dengan
aplikasi asal. Fitur Word yang tidak terwakili oleh model editor, pergantian font, serta
struktur PDF seperti formulir, tanda tangan, tag aksesibilitas, dan anotasi perlu diperiksa
di aplikasi asal. IDML pendamping berisi kondisi saat diekspor, sehingga perubahan INDD yang
lebih baru belum tentu ikut. Peringatan impor ditampilkan di status editor.

Sebelum menimpa DOCX, IDML, atau PDF yang sudah ada, jalur tulis mesin membuat cadangan
`<nama lengkap>.bak`. Cadangan pertama tidak ditimpa; kegagalan membuat cadangan membatalkan
penulisan. File ditulis melalui penggantian atomik. Jalur simpan native menolak menulis paket
Pubstat ke sumber `.docx`, `.pdf`, `.indd`, atau `.indb` tanpa pengekspor format yang sesuai.

Uji regresi interoperabilitas: `cargo test -p publikasi-studio interchange_tests`.
Uji dengan contoh lokal InDesign/Word di `template/` dijalankan bila contoh tersedia;
uji PDF ukuran campuran menggunakan dokumen sintetis dan selalu dijalankan.

## Struktur

| Path | Isi |
|---|---|
| `apps/publikasi-studio/` | aplikasi: antarmuka (tema, ikon, menu, kanvas, panel), modul BPS |
| `crates/bps-pedoman/` | aturan pedoman tanpa UI (ukuran kertas, preset, penomoran, cek) |
| `engine/tata-letak/` | mesin tata letak di balik layar: model dokumen, penyusun teks, render, PDF/IDML/DOCX (berasal dari DesignCraft, MIT/Apache) |
| `engine/naskah/` | mesin pengolah kata (berasal dari WordCraft, MIT/Apache) — sumber fitur yang dipindahkan bertahap (lacak perubahan, sitasi, mail merge, .docx penuh); belum ditautkan ke aplikasi |
| `packaging/macos/` | Info.plist, ikon, skrip bundel |

Lisensi dan atribusi mesin: berkas `LICENSE-*`, `NOTICE`, `ATTRIBUTION.md`/`ASSETS.md` di tiap folder `engine/`.

## Desain, huruf, dan identitas (pembaruan)

- **Volume** menggantikan Edisi: `Volume 1, 2026` di halaman katalog (variabel `Volume`).
- **Validasi tahun**: nomor publikasi `xxxx.YYzz` harus memakai dua digit tahun berjalan (2027 → `xxxx.27zz`), dan tahun volume harus sama dengan tahun pada nomor publikasi. Kesalahan menahan tombol *Buat publikasi* dan tampil di *Cek pedoman*.
- **Huruf default Lato** (SIL OFL, dibundel di `apps/publikasi-studio/assets/fonts/lato`).
- **Salin/potong/tempel** ⌘C/⌘X/⌘V untuk teks berformat dan objek; SVG yang ditempel menjadi objek vektor.
- **Menu & panel Desain**: 9 motif vektor (gelombang, pita miring, segitiga, titik halftone, garis aksen, lengkung sudut, chevron, bar statistik, organik) dengan palet 3 warna, dipasang di halaman induk A/B (header/footer) dan halaman induk C untuk halaman kosong; elemen grafis siap sisip; impor SVG sendiri.

## Fitur dasar & tabel BPS (pembaruan)

- **Seret pegangan** untuk mengubah ukuran, **seret tepat di luar sudut** untuk memutar (muncul ikon putar), kolom sudut ∠ dan tombol putar 90°/balik di bilah kontrol, **Delete/⌫** untuk menghapus, **klik kanan** untuk menu cepat (potong, salin, tempel, hapus, putar, lilit teks, susunan, baris/kolom tabel).
- **Gambar**: ditempatkan di tengah halaman yang tampil (atau ke bingkai terpilih) dengan lilit teks Kotak; pilihan lilit Tanpa/Kotak/Kontur/Atas-bawah + jarak teks.
- **⌘B/⌘I/⌘U** untuk tebal/miring/garis bawah saat mengetik, **⌘A** pilih semua.
- **Tabel BPS** (pedoman 4.4.2): nomor tabel otomatis per bab (Tabel 2.3), judul tabel, judul stub, judul kolom 1 atau 2 tingkat (garis pemisah judul–subjudul), nomor kolom (1)(2)…, baris isi, catatan opsional, sumber. Warna judul kolom, subjudul, nomor kolom, baris selang, dan garis memakai swatch `Tabel …` yang bisa diganti di panel Tabel atau panel Warna; warna satu sel lewat panel Warna.
- **Desain yang sudah diterapkan bisa diedit**: warnanya merujuk swatch `Desain Utama/Aksen/Pendamping` (ganti palet → semua ikut), *Edit header/footer* membuka halaman induk A/B/C, *Edit di halaman ini saja* menyalin elemen ke satu halaman; elemen bisa dihapus, diwarnai, diubah bentuk (alat Pilih Langsung).

## Komponen, halaman induk, dan daftar otomatis (pembaruan)

- **Tabel & gambar sebagai komponen** terpisah dari bingkai naskah (bisa diseret; naskah melilit atas-bawah). Keterangan bawaan "Tabel 1.1 ⇥ Judul" rata kiri dengan indent gantung (contoh 2 pedoman).
- **Port masuk/keluar** pada bingkai teks terpilih (+ merah = teks berlebih) untuk menyambung bingkai seperti InDesign.
- **Alat Kotak teks** (⇧T): seret di mana saja untuk membuat textbox baru.
- **Halaman induk per bagian**: A Isi Bab, B Pendahuluan (romawi), C Halaman Kosong, D Pembuka Bab, E Penutup, F Tanpa Nomor — dipasang otomatis; panel Halaman menampilkan jumlah halaman pemakai, tombol edit, dan terapkan.
- **Daftar Isi, Daftar Tabel, Daftar Gambar otomatis** dengan titik pengisi, nomor halaman, dan tautan ke halaman; halaman Daftar Tabel/Gambar ditambahkan sendiri (mulai halaman ganjil). Diperbarui saat menyisipkan tabel/gambar, menyimpan, dan mengekspor PDF.

## Periksa (proofing) & folio (pembaruan)

Diturunkan dari catatan pemeriksaan ARC 2026 (26 publikasi BPS Provinsi Jawa Timur) dan dua publikasi hasil perbaikan:

- **Panel Periksa** (menu Publikasi › Periksa…): EYD judul (kata tugas kecil, "Menurut" kapital, "Rata-Rata", "Buah-buahan", tanpa "Tahun", "dan" untuk dua tahun, tanpa titik akhir, satuan huruf kecil), en dash rentang, spasi, koma desimal, "non" serangkai, istilah asing miring (gaya karakter "Istilah Asing"), bahasa Inggris untuk dwibahasa (ejaan, a/an, Title Case, BPS-Statistics), isi tabel ("–", "~0", rata kanan), standar katalog/catatan/sumber. Perbaikan satu per satu atau "Perbaiki semua".
- **Nomor halaman & running title** memakai gaya karakter "Nomor Halaman", "Running Title", "Pemisah Folio" dan swatch "Warna Folio"; preset di menu/panel Desain: Sederhana, Garis tegak, Nomor besar berwarna, Kapital berspasi, Nomor dalam kotak.
- **Katalog baku** otomatis: Katalog, ISSN (bila ada), Nomor Publikasi, Ukuran Buku "a cm x b cm", Jumlah Halaman dihitung otomatis ("xvi+102 halaman"), Penyusun Naskah/Penyunting/Pembuat Kover/Penerbit "©BPS Provinsi …", pernyataan hak cipta.
- ISSN pojok kanan atas juga di Daftar Pustaka; "BAB I" di awal bab; pencegahan widow/orphan; tabel Lampiran ("Lampiran 1", "Lanjutan Lampiran 1", Daftar Lampiran); stub kab/kota bernama administratif ("Kabupaten Pacitan", "Provinsi Jawa Timur").

## Lampiran & Kata Pengantar (pembaruan)

- **Menu Lampiran**: lampiran tabel (formulir tabel BPS) atau lampiran gambar (judul di atas, tanpa sumber), bernomor urut bersama "Lampiran 1, 2, …", "Lanjutan Lampiran", otomatis masuk **Daftar Lampiran**.
- **Daftar Isi** memuat Daftar Tabel, Daftar Gambar, dan Daftar Lampiran (halaman romawi) lengkap dengan tautan.
- **Kata Pengantar** otomatis (pedoman 4.3.5): judul, isi berparagraf menjorok satu tab (gaya "Isi Kata Pengantar"), kota & bulan penandatanganan, jabatan, ruang tanda tangan, nama jelas tebal (gaya karakter "Nama Penanda Tangan"), tanpa NIP. Kota, penanda tangan, dan jabatan diisi di dialog publikasi baru atau panel Publikasi BPS.

## Objek impor Word

Gambar dan kotak teks mengambang di Word diimpor sebagai objek halaman mandiri pada posisi
yang sama. Gambar sebaris tetap mengikuti alur teks; pilih melalui **Objek → Objek pada spread**,
lalu **Jadikan objek halaman** bila ingin melepasnya dari paragraf. **⌘/Ctrl + klik** dengan alat
Pilih menelusuri objek yang bertumpuk, sehingga gambar di belakang bingkai teks tetap dapat
dipilih. Ekspor DOCX mempertahankan lilit teks dan posisi objek mengambang.
