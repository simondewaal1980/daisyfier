#!/usr/bin/env bash
# Bouwt alle drie de pakketformaten voor Daisyfier:
#   - dist/daisyfier_<versie>_amd64.deb
#   - dist/Daisyfier-<versie>-x86_64.AppImage
#   - dist/Daisyfier-<versie>-x86_64.flatpak
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

"$ROOT/packaging/deb/build-deb.sh"
"$ROOT/packaging/appimage/build-appimage.sh"
"$ROOT/packaging/flatpak/build-flatpak.sh"

echo
echo "Pakketten in $ROOT/dist:"
ls -lh "$ROOT/dist"
