//! Font bawaan aplikasi. Lato (SIL OFL 1.1, lihat `assets/fonts/lato/OFL.txt`) adalah huruf
//! default publikasi; dibundel agar dokumen tampil dan tercetak sama di komputer tanpa Lato.

/// Huruf default untuk dokumen baru.
pub const DEFAULT_FAMILY: &str = "Lato";

const LATO: [&[u8]; 8] = [
    include_bytes!("../assets/fonts/lato/Lato-Regular.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-Italic.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-Bold.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-Light.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-LightItalic.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-Black.ttf"),
    include_bytes!("../assets/fonts/lato/Lato-BlackItalic.ttf"),
];

/// Daftarkan font bawaan ke basis data font mesin tata letak (sekali, saat aplikasi mulai).
pub fn register() {
    let db = tataletak_fonts::FontDb::global();
    for bytes in LATO {
        db.add_font(bytes.to_vec());
    }
}
