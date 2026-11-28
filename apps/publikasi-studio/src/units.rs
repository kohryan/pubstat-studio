//! Satuan tampilan.

/// Poin → sentimeter dengan koma desimal ("17,6").
pub fn cm(points: f64) -> String {
    let v = (points / 72.0 * 2.54 * 10.0).round() / 10.0;
    format!("{v}").replace('.', ",")
}
