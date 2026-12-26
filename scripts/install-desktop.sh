#!/bin/bash
# Installeert Daisyfier (GUI + CLI), icoon en desktop-entry voor de huidige gebruiker.
set -e
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
GUI_SRC="$ROOT/target/release/daisyfier"
CLI_SRC="$ROOT/target/release/daisyfier-cli"
if [ ! -x "$GUI_SRC" ]; then
  echo "Bouw eerst de release: cargo build --release --workspace" >&2
  exit 1
fi
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$GUI_SRC" "$BIN_DIR/daisyfier"
if [ -x "$CLI_SRC" ]; then
  install -m 755 "$CLI_SRC" "$BIN_DIR/daisyfier-cli"
fi
install -m 644 "$ROOT/assets/daisyfier.svg" "$ICON_DIR/org.daisyfier.Daisyfier.svg"
cat > "$APP_DIR/org.daisyfier.Daisyfier.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Daisyfier
Comment=Audioboeken omzetten naar DAISY 2.02
Exec=$BIN_DIR/daisyfier
Icon=org.daisyfier.Daisyfier
Terminal=false
Categories=AudioVideo;Audio;Utility;
Keywords=DAISY;audiobook;luisterboek;mp3;converteren;
StartupNotify=true
StartupWMClass=daisyfier
EOF
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi
echo "Daisyfier geïnstalleerd:"
echo "  GUI: $BIN_DIR/daisyfier"
echo "  CLI: $BIN_DIR/daisyfier-cli"
echo "  Desktop-entry: $APP_DIR/org.daisyfier.Daisyfier.desktop"
echo "Zorg dat $BIN_DIR in je PATH staat om 'daisyfier' en 'daisyfier-cli' direct te kunnen typen."
