# Publikasi Studio

Aplikasi penyusun publikasi BPS — gabungan tata letak ala InDesign dan pengolah kata ala MS Word —
yang mengikuti **Pedoman Pembuatan Publikasi BPS Edisi 2023** (`Pedoman Pembuatan Publikasi 2023.pdf`).

- **Desktop**: Tauri 2 (backend Rust). Dokumen disimpan sebagai JSON di folder data aplikasi pengguna.
- **Web/online**: frontend yang sama sebagai situs statis; dokumen disimpan di IndexedDB peramban
  masing-masing pengguna (tidak diunggah ke server).

## Menjalankan

```bash
npm install
npm run dev          # versi web di http://localhost:1420
npm run tauri dev    # aplikasi desktop (butuh Rust)
npm run build        # build web statis ke dist/ (bisa di-hosting di mana saja)
npm run tauri build  # paket instalasi desktop
```

## Tahap 1 (sekarang)

1. **Pilih layout** — 9 preset: Buku Statistik B5, Buku Analisis A4, Buku Landscape A4, Buku Dwibahasa,
   Buklet A5, Buletin, Leaflet lipat tiga, Poster A3, Flyer A5. Ukuran kertas sesuai Tabel 1 pedoman,
   margin inside/outside, orientasi, posisi nomor halaman dan running title, dengan pemeriksaan pedoman langsung.
2. **Halaman awal** — buat baru dari layout, dokumen terbaru, buka/impor berkas `.pubs.json`.
3. **Editor ala Word** — ribbon Beranda/Sisipkan/Tata Letak/Tampilan: huruf, ukuran, tebal/miring/garis
   bawah/coret, sub/superskrip, warna, sorotan, perataan, spasi baris & paragraf, inden, penomoran
   (1. a. 1) a) • –), gaya Judul Bab/Subbab 1.1–1.1.1.1/Judul Tabel/Judul Gambar/Sumber, tabel, gambar,
   pemisah halaman, zoom.

Aturan pedoman yang sudah diterapkan otomatis: struktur buku (kover → pendahuluan → isi → penutup),
nomor romawi untuk pendahuluan dan arab untuk isi, halaman kosong setelah kover depan, jumlah halaman
pendahuluan & total genap, bab dimulai di halaman ganjil, running title (genap = judul buku,
ganjil = judul bab), penomoran bab/subbab/tabel/gambar, Daftar Isi/Tabel/Gambar otomatis, panel Cek Pedoman.

## Struktur kode

| Path | Isi |
|---|---|
| `src/model/` | model dokumen, preset layout, rencana halaman (`pageplan.ts`), cek pedoman |
| `src/editor/` | ekstensi Tiptap: format paragraf, daftar, pemisah halaman, paginasi |
| `src/components/` | halaman awal, dialog layout, ribbon, ruang kerja, lembar halaman, daftar isi |
| `src/storage/` | penyimpanan lokal (Tauri ↔ IndexedDB) |
| `src-tauri/` | backend Rust: simpan/muat/daftar/hapus dokumen |

## Batasan yang diketahui / tahap berikutnya

- Paginasi per blok: paragraf/tabel yang lebih panjang dari satu halaman belum dipecah antarhalaman.
- Kolom (2/3) baru berlaku untuk halaman bebas nonbuku; tata letak dwibahasa dua kolom per paragraf belum ada.
- Ekspor PDF/cetak, impor .docx, bingkai teks/gambar bebas ala InDesign, dan grafik data belum ada.
