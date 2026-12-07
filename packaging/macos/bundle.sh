#!/bin/sh
# Bungkus biner publikasi-studio menjadi "Pusaka Studio.app".
# Pemakaian: packaging/macos/bundle.sh [debug|release]
set -eu
profile="${1:-release}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$root/target/$profile/Pusaka Studio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/target/$profile/publikasi-studio" "$app/Contents/MacOS/publikasi-studio"
cp "$root/packaging/macos/Info.plist" "$app/Contents/Info.plist"
if [ -f "$root/packaging/macos/PusakaStudio.icns" ]; then
  cp "$root/packaging/macos/PusakaStudio.icns" "$app/Contents/Resources/"
fi
# Preset publikasi (mis. Provinsi Jawa Timur Dalam Angka).
if [ -d "$root/packaging/templates" ]; then
  cp -R "$root/packaging/templates" "$app/Contents/Resources/templates"
fi
echo "$app"
