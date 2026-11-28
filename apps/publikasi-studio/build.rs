//! Windows: ikon Pubstat Studio dan info versi di dalam .exe.
//! Bila pengompilasi resource tidak tersedia (mis. kompilasi silang dari macOS), hanya peringatan.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../packaging/windows/PubstatStudio.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../packaging/windows/PubstatStudio.ico");
    res.set("ProductName", "Pubstat Studio");
    res.set("FileDescription", "Pubstat Studio — tata letak publikasi BPS");
    res.set("CompanyName", "BPS");
    if let Err(e) = res.compile() {
        println!("cargo:warning=resource Windows (ikon) tidak dipasang: {e}");
    }
}
