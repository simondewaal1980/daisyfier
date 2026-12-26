#!/usr/bin/env bash
# Draait binnen de Debian 12-buildcontainer (zie packaging/docker).
# Bouwt de release-binaries en verpakt ze als .deb voor Debian en Ubuntu.
set -euo pipefail

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' /src/Cargo.toml | head -n 1)"
MAINTAINER="Daisyfier <daisyfier@example.org>"

WORK=/work
rm -rf "$WORK"
mkdir -p "$WORK"
tar -C /src \
    --exclude=./target \
    --exclude=./dist \
    --exclude=./packaging/flatpak/.flatpak-builder \
    --exclude=./packaging/flatpak/repo \
    --exclude=./packaging/flatpak/build \
    -cf - . | tar -C "$WORK" -xf -
cd "$WORK"

export CARGO_HOME=/cache/cargo
export CARGO_TARGET_DIR=/cache/target
mkdir -p "$CARGO_HOME" "$CARGO_TARGET_DIR"
cargo build --release --locked --workspace

STAGE="$WORK/deb-root"
PKG="$STAGE/daisyfier_${VERSION}_amd64"

install -d \
    "$PKG/DEBIAN" \
    "$PKG/usr/bin" \
    "$PKG/usr/share/applications" \
    "$PKG/usr/share/icons/hicolor/scalable/apps" \
    "$PKG/usr/share/metainfo" \
    "$PKG/usr/share/doc/daisyfier"

install -m755 "$CARGO_TARGET_DIR/release/daisyfier" "$PKG/usr/bin/daisyfier"
install -m755 "$CARGO_TARGET_DIR/release/daisyfier-cli" "$PKG/usr/bin/daisyfier-cli"
# Symbolen strippen, zoals Debian-pakketten betaamt.
strip --strip-unneeded "$PKG/usr/bin/daisyfier" "$PKG/usr/bin/daisyfier-cli"
install -m644 assets/daisyfier.svg "$PKG/usr/share/icons/hicolor/scalable/apps/org.daisyfier.Daisyfier.svg"
install -m644 packaging/common/org.daisyfier.Daisyfier.desktop "$PKG/usr/share/applications/org.daisyfier.Daisyfier.desktop"
install -m644 packaging/common/org.daisyfier.Daisyfier.metainfo.xml "$PKG/usr/share/metainfo/org.daisyfier.Daisyfier.metainfo.xml"
install -m644 packaging/deb/copyright "$PKG/usr/share/doc/daisyfier/copyright"
install -m644 LICENSE "$PKG/usr/share/doc/daisyfier/LICENSE"
install -m644 README.md "$PKG/usr/share/doc/daisyfier/README.md"

# Changelog (verplicht volgens Debian-beleid, gecomprimeerd). Omdat de versie
# geen Debian-revisie heeft (0.1.0 in plaats van 0.1.0-1) is dit een "native"
# pakket en heet het bestand changelog.gz.
cat > "$PKG/usr/share/doc/daisyfier/changelog" <<EOF
daisyfier (${VERSION}) unstable; urgency=medium

  * Eerste release van Daisyfier ${VERSION}.

 -- ${MAINTAINER}  $(date -R -u)
EOF
gzip -9n "$PKG/usr/share/doc/daisyfier/changelog"

# md5sums van alle geïnstalleerde bestanden.
(
    cd "$PKG"
    find . -path ./DEBIAN -prune -o -type f -print0 \
        | sort -z \
        | xargs -0 md5sum \
        | sed 's#  \./#  #'
) > "$PKG/DEBIAN/md5sums"

# Bibliotheekafhankelijkheden laten berekenen door dpkg-shlibdeps.
mkdir -p "$STAGE/debian"
cat > "$STAGE/debian/control" <<EOF
Source: daisyfier
Section: sound
Priority: optional
Maintainer: ${MAINTAINER}
Standards-Version: 4.6.2

Package: daisyfier
Architecture: amd64
Depends: \${shlibs:Depends}, \${misc:Depends}
Description: audioboeken omzetten naar DAISY 2.02 (audioNcc)
EOF

SHLIBS="$(cd "$STAGE" && dpkg-shlibdeps -O \
    -e"$PKG/usr/bin/daisyfier" \
    -e"$PKG/usr/bin/daisyfier-cli" \
    | sed -n 's/^shlibs:Depends=//p')"

# QML-runtimepakketten, platformplugins en ffmpeg. Deze pakketnamen bestaan in
# Debian 12/13 en Ubuntu 24.04/26.04; de t64-pakketten van nieuwere releases
# voorzien in de oude bibliotheeknamen (libqt6core6 enz.). De Qt-bibliotheken
# zelf (>= 6.4) komen via dpkg-shlibdeps uit de shlibs van de buildomgeving.
# qt6-qpa-plugins bevat de platformplugins (xcb, offscreen, enz.) en is in
# sommige releases alleen een Recommends van libqt6gui6.
APP_DEPS="qml6-module-qt-labs-folderlistmodel, qml6-module-qt-labs-qmlmodels, qml6-module-qtqml, qml6-module-qtqml-models, qml6-module-qtqml-workerscript, qml6-module-qtquick, qml6-module-qtquick-controls, qml6-module-qtquick-dialogs, qml6-module-qtquick-layouts, qml6-module-qtquick-templates, qml6-module-qtquick-window"
DEPENDS="${SHLIBS}, ffmpeg, qt6-qpa-plugins, ${APP_DEPS}"

INSTALLED_SIZE="$(du -sk --exclude=DEBIAN "$PKG" | cut -f1)"

cat > "$PKG/DEBIAN/control" <<EOF
Package: daisyfier
Version: ${VERSION}
Architecture: amd64
Maintainer: ${MAINTAINER}
Installed-Size: ${INSTALLED_SIZE}
Section: sound
Priority: optional
Depends: ${DEPENDS}
Recommends: xdg-utils
Suggests: daisy-player
Description: audioboeken omzetten naar DAISY 2.02 (audioNcc)
 Daisyfier is een Linux-programma dat audioboeken omzet naar DAISY 2.02
 audioNcc-boeken (type 2: volledige audio met NCC-navigatie, zonder
 gesynchroniseerde tekst). Het bestaat uit een Nederlandstalige Qt 6-GUI
 en het opdrachtregelprogramma daisyfier-cli.
 .
 Het accepteert alles wat ffmpeg kan decoderen: mp3, m4b, m4a, mp4, aac,
 flac, ogg/opus, wav, wma en mkv/webm, evenals mappen en m3u/m3u8-playlists.
 Ingebedde hoofdstukken worden automatisch secties en het gegenereerde boek
 wordt gevalideerd voordat het wordt weggeschreven.
EOF

mkdir -p /out
OUT_DEB="/out/daisyfier_${VERSION}_amd64.deb"
dpkg-deb --root-owner-group --build "$PKG" "$OUT_DEB"
if [ -n "${HOST_UID:-}" ] && [ -n "${HOST_GID:-}" ]; then
    chown "$HOST_UID:$HOST_GID" "$OUT_DEB"
fi
echo "Gebouwd: $OUT_DEB"
