#!/bin/sh
# Bungkus biner publikasi-studio menjadi "Pubstat Studio.app".
# Pemakaian: packaging/macos/bundle.sh [debug|release]
set -eu
profile="${1:-release}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$root/target/$profile/Pubstat Studio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/target/$profile/publikasi-studio" "$app/Contents/MacOS/publikasi-studio"
cp "$root/packaging/macos/Info.plist" "$app/Contents/Info.plist"
if [ -f "$root/packaging/macos/PubstatStudio.icns" ]; then
  cp "$root/packaging/macos/PubstatStudio.icns" "$app/Contents/Resources/"
fi
echo "$app"
