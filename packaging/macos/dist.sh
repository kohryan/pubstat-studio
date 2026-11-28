#!/bin/sh
# Buat paket instal macOS: "Pubstat Studio.app" (rilis) + DMG terkompresi.
# Pemakaian: packaging/macos/dist.sh   (jalankan setelah: cargo build --release -p publikasi-studio)
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$("$root/packaging/macos/bundle.sh" release)"
# Tanda tangan ad-hoc agar macOS mau membuka aplikasi di Mac lain (tanpa sertifikat Apple).
codesign --force --deep --sign - "$app" >/dev/null 2>&1 || true
out="$root/target/dist"
mkdir -p "$out"
stage="$out/stage"
rm -rf "$stage" "$out/PubstatStudio.dmg"
mkdir -p "$stage"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname "Pubstat Studio" -srcfolder "$stage" -fs HFS+ -format ULMO "$out/PubstatStudio.dmg"
rm -rf "$stage"
du -sh "$app" "$out/PubstatStudio.dmg"
