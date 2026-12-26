#!/usr/bin/env bash
# Bouwt de Flatpak voor Daisyfier, installeert hem voor de huidige gebruiker
# en maakt een single-file bundle in dist/.
#
# De app wordt uit bron gebouwd in de KDE SDK (Qt 6.11) met de Rust-extensie
# van de Freedesktop SDK; de crates komen uit cargo-sources.json (vendored).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1)"
FLATPAK_DIR="$ROOT/packaging/flatpak"
MANIFEST="$FLATPAK_DIR/org.daisyfier.Daisyfier.yml"
APP_ID="org.daisyfier.Daisyfier"
BUILD_DIR="$FLATPAK_DIR/build"
REPO_DIR="$FLATPAK_DIR/repo"
STATE_DIR="$FLATPAK_DIR/.flatpak-builder"
TOOLS_DIR="$FLATPAK_DIR/.tools"
OUT="$ROOT/dist/Daisyfier-${VERSION}-x86_64.flatpak"

# flatpak-builder is nodig. Staat hij niet in PATH, dan proberen we het
# Ubuntu/Debian-pakket lokaal (zonder root) uit te pakken; dat werkt omdat
# flatpak-builder alleen bibliotheken gebruikt die flatpak zelf al meebrengt.
if command -v flatpak-builder >/dev/null 2>&1; then
    FB=(flatpak-builder)
else
    LOCAL_FB="$TOOLS_DIR/root/usr/bin/flatpak-builder"
    if [ ! -x "$LOCAL_FB" ] && command -v apt-get >/dev/null 2>&1; then
        mkdir -p "$TOOLS_DIR"
        (
            cd "$TOOLS_DIR"
            rm -f flatpak-builder_*.deb
            apt-get download flatpak-builder >/dev/null 2>&1 \
                && dpkg-deb -x flatpak-builder_*.deb root
        ) || true
    fi
    if [ -x "$LOCAL_FB" ]; then
        FB=("$LOCAL_FB")
    else
        echo "flatpak-builder ontbreekt. Installeer flatpak-builder (bijv. 'sudo apt install flatpak-builder')." >&2
        exit 1
    fi
fi

# flatpak-builder laat appstreamcli de AppStream-metadata samenstellen. Op
# Ubuntu/Debian zit de daarvoor benodigde appstreamcli-compose in het aparte
# pakket appstream-compose. Ontbreekt die systeembreed, dan pakken we hem
# lokaal uit en zetten we een dunne wrapper in PATH.
if [ ! -x /usr/libexec/appstreamcli-compose ] && [ ! -x "$TOOLS_DIR/appstream/root/usr/libexec/appstreamcli-compose" ] && command -v apt-get >/dev/null 2>&1; then
    mkdir -p "$TOOLS_DIR/appstream"
    (
        cd "$TOOLS_DIR/appstream"
        rm -f *.deb
        apt-get download appstream-compose libappstream-compose0 >/dev/null 2>&1
        mkdir -p root
        for deb in *.deb; do
            [ -f "$deb" ] && dpkg-deb -x "$deb" root
        done
    ) || true
fi
if [ ! -x /usr/libexec/appstreamcli-compose ] && [ -x "$TOOLS_DIR/appstream/root/usr/libexec/appstreamcli-compose" ]; then
    mkdir -p "$TOOLS_DIR/bin"
    cat > "$TOOLS_DIR/bin/appstreamcli" <<'WRAPPER'
#!/bin/sh
BASE="$(cd "$(dirname "$0")/../appstream/root" && pwd)"
if [ "${1:-}" = "compose" ]; then
    shift
    LD_LIBRARY_PATH="$BASE/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
        exec "$BASE/usr/libexec/appstreamcli-compose" "$@"
fi
if [ -x /usr/bin/appstreamcli ]; then
    exec /usr/bin/appstreamcli "$@"
fi
LD_LIBRARY_PATH="$BASE/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
    exec "$BASE/usr/libexec/appstreamcli-compose" "$@"
WRAPPER
    chmod +x "$TOOLS_DIR/bin/appstreamcli"
    export PATH="$TOOLS_DIR/bin:$PATH"
fi

rm -rf "$BUILD_DIR" "$REPO_DIR"
mkdir -p "$ROOT/dist" "$STATE_DIR"

"${FB[@]}" \
    --user \
    --force-clean \
    --disable-rofiles-fuse \
    --install \
    --default-branch=stable \
    --repo="$REPO_DIR" \
    --state-dir="$STATE_DIR" \
    "$BUILD_DIR" \
    "$MANIFEST"

flatpak build-bundle \
    --arch=x86_64 \
    --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$REPO_DIR" \
    "$OUT" \
    "$APP_ID" \
    stable

echo "Gebouwd: $OUT"
