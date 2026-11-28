#!/usr/bin/env bash
# Stage the Publikasi Studio Nightly-only handoff for the Arch packager.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
source_tree="$1"
work="$2"
destination="$3"
basename="$4"
stage="$work/$basename"

mkdir -p "$work"
cp -R "$source_tree" "$stage"
mkdir "$stage/bin/.designcraft-nightly"
mv "$stage/bin/tataletak" "$stage/bin/.designcraft-nightly/tataletak"
cp "$here/nightly-arch-launch.sh" "$stage/bin/tataletak"
chmod 755 "$stage/bin/tataletak"
tar -C "$work" -czf "$destination/$basename.tar.gz" "$basename"
echo "wrote $destination/$basename.tar.gz"
