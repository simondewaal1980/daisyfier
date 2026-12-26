#!/usr/bin/env bash
# Draait binnen de Debian 12-buildcontainer (zie packaging/docker).
# Bouwt de release-binaries, stelt de AppDir samen en maakt de AppImage.
set -euo pipefail

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' /src/Cargo.toml | head -n 1)"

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
cargo build --release --locked -p daisyfier -p daisyfier-cli

APPDIR="$WORK/AppDir"
rm -rf "$APPDIR"
install -d "$APPDIR/usr/bin"
install -m755 "$CARGO_TARGET_DIR/release/daisyfier" "$APPDIR/usr/bin/daisyfier"
install -m755 "$CARGO_TARGET_DIR/release/daisyfier-cli" "$APPDIR/usr/bin/daisyfier-cli"

# Statische ffmpeg/ffprobe meebundelen zodat de AppImage overal kan omzetten.
install -m755 /opt/appimage/ffmpeg/ffmpeg "$APPDIR/usr/bin/ffmpeg"
install -m755 /opt/appimage/ffmpeg/ffprobe "$APPDIR/usr/bin/ffprobe"
install -d "$APPDIR/usr/share/doc/daisyfier"
install -m644 /opt/appimage/ffmpeg/GPLv3.txt "$APPDIR/usr/share/doc/daisyfier/ffmpeg-GPLv3.txt"
install -m644 /opt/appimage/ffmpeg/readme.txt "$APPDIR/usr/share/doc/daisyfier/ffmpeg-readme.txt"
install -m644 LICENSE "$APPDIR/usr/share/doc/daisyfier/LICENSE"
install -m644 packaging/deb/copyright "$APPDIR/usr/share/doc/daisyfier/copyright"

install -m644 assets/daisyfier.svg "$APPDIR/org.daisyfier.Daisyfier.svg"
install -m644 packaging/common/org.daisyfier.Daisyfier.desktop "$APPDIR/org.daisyfier.Daisyfier.desktop"

# Platformplugins: xcb (via linuxdeploy-plugin-qt) plus offscreen (voor
# headless tests) en Wayland (voor Wayland-sessies zonder XWayland).
QT_PLUGINS=/usr/lib/x86_64-linux-gnu/qt6/plugins
install -d "$APPDIR/usr/plugins/platforms"
for plugin in libqoffscreen.so libqwayland-egl.so libqwayland-generic.so; do
    if [ -f "$QT_PLUGINS/platforms/$plugin" ]; then
        install -m755 "$QT_PLUGINS/platforms/$plugin" "$APPDIR/usr/plugins/platforms/$plugin"
    fi
done
for dir in wayland-shell-integration wayland-decoration-client wayland-graphics-integration-client; do
    if [ -d "$QT_PLUGINS/$dir" ]; then
        install -d "$APPDIR/usr/plugins/$dir"
        for plugin in "$QT_PLUGINS/$dir"/*.so; do
            [ -f "$plugin" ] && install -m755 "$plugin" "$APPDIR/usr/plugins/$dir/"
        done
    fi
done

# linuxdeploy + Qt-plugin: verzamelt Qt-bibliotheken, plugins, QML-modules en
# zet RPATHs om naar $ORIGIN/../lib.
export APPIMAGE_EXTRACT_AND_RUN=1
export DISABLE_COPYRIGHT_FILES_DEPLOYMENT=1
export QMAKE=/usr/bin/qmake6
export QML_SOURCES_PATHS="$WORK/crates/daisyfier/qml"
export LD_LIBRARY_PATH="/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
/opt/appimage/bin/linuxdeploy-x86_64.AppImage \
    --appdir "$APPDIR" \
    --executable "$APPDIR/usr/bin/daisyfier" \
    --executable "$APPDIR/usr/bin/daisyfier-cli" \
    --desktop-file "$APPDIR/org.daisyfier.Daisyfier.desktop" \
    --icon-file "$APPDIR/org.daisyfier.Daisyfier.svg" \
    --plugin qt

# Aanvullende bibliotheken die linuxdeploy standaard niet meeneemt:
#  - Wayland-clientbibliotheken voor de Wayland-platformplugins (linuxdeploy
#    neemt de afhankelijkheden van vóóraf gekopieerde plugins niet mee);
#  - libcom_err en libgpg-error staan op de zwarte lijst van linuxdeploy, maar
#    worden wel door de meegebundelde libkrb5/libgcrypt gebruikt. Op sommige
#    (minimale) systemen ontbreken ze, dus bundelen we ze zelf.
# prune-appdir.py stelt hun RPATH in en ruimt ongebruikte bibliotheken op.
for lib in libQt6WaylandClient.so.6 libQt6WaylandEglClientHwIntegration.so.6 \
           libQt6WlShellIntegration.so.6 libwayland-client.so.0 \
           libwayland-egl.so.1 libwayland-cursor.so.0 \
           libcom_err.so.2 libgpg-error.so.0; do
    if [ -e "/usr/lib/x86_64-linux-gnu/$lib" ]; then
        install -m644 "/usr/lib/x86_64-linux-gnu/$lib" "$APPDIR/usr/lib/$lib"
    fi
done

python3 packaging/appimage/prune-appdir.py "$APPDIR"

# Eigen AppRun (linuxdeploy maakt er een symlink naar de binary van).
rm -f "$APPDIR/AppRun"
install -m755 packaging/appimage/AppRun "$APPDIR/AppRun"

OUT_APPIMAGE="$WORK/Daisyfier-${VERSION}-x86_64.AppImage"
ARCH=x86_64 /opt/appimage/bin/appimagetool-x86_64.AppImage \
    --no-appstream "$APPDIR" "$OUT_APPIMAGE"

mkdir -p /out
install -m755 "$OUT_APPIMAGE" "/out/Daisyfier-${VERSION}-x86_64.AppImage"
if [ -n "${HOST_UID:-}" ] && [ -n "${HOST_GID:-}" ]; then
    chown "$HOST_UID:$HOST_GID" "/out/Daisyfier-${VERSION}-x86_64.AppImage"
fi
echo "Gebouwd: /out/Daisyfier-${VERSION}-x86_64.AppImage"
