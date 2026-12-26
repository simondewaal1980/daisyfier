# Build-omgeving voor de .deb en de AppImage van Daisyfier.
#
# Debian 12 (Qt 6.4.2, glibc 2.36) is de oudste Debian/Ubuntu-release met Qt 6
# waarin alles wat Daisyfier gebruikt (o.a. FolderDialog) beschikbaar is.
# Een binary die hier tegen bouwt, draait op Debian 12+, Debian 13, Ubuntu
# 24.04 en Ubuntu 26.04 (x86_64). Ubuntu 22.04 heeft Qt 6.2 en wordt niet
# ondersteund.
FROM debian:12-slim

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8 \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/opt/appimage/bin:$PATH

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        cmake \
        curl \
        dpkg-dev \
        file \
        patchelf \
        pkg-config \
        python3 \
        squashfs-tools \
        xz-utils \
        qt6-base-dev \
        qt6-base-dev-tools \
        qt6-declarative-dev \
        qt6-declarative-dev-tools \
        qt6-qmltooling-plugins \
        qt6-wayland \
        qmake6 \
        qml6-module-qt-labs-folderlistmodel \
        qml6-module-qt-labs-qmlmodels \
        qml6-module-qtqml \
        qml6-module-qtqml-models \
        qml6-module-qtqml-workerscript \
        qml6-module-qtquick \
        qml6-module-qtquick-controls \
        qml6-module-qtquick-dialogs \
        qml6-module-qtquick-layouts \
        qml6-module-qtquick-templates \
        qml6-module-qtquick-window \
        ffmpeg \
    && rm -rf /var/lib/apt/lists/*

# Rust-toolchain (werkt prima met de glibc van Debian 12).
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path \
    && rustc --version \
    && cargo --version

# Hulpmiddelen voor de AppImage: linuxdeploy, de Qt-plugin, appimagetool en
# statische ffmpeg/ffprobe (johnvansickle.com, GPLv3) zodat de AppImage ook
# werkt op systemen zonder ffmpeg.
RUN mkdir -p /opt/appimage/bin /opt/appimage/ffmpeg \
    && curl -fsSL -o /opt/appimage/bin/linuxdeploy-x86_64.AppImage \
        https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage \
    && curl -fsSL -o /opt/appimage/bin/linuxdeploy-plugin-qt-x86_64.AppImage \
        https://github.com/linuxdeploy/linuxdeploy-plugin-qt/releases/download/continuous/linuxdeploy-plugin-qt-x86_64.AppImage \
    && curl -fsSL -o /opt/appimage/bin/appimagetool-x86_64.AppImage \
        https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage \
    && chmod +x /opt/appimage/bin/*.AppImage \
    && curl -fsSL -o /tmp/ffmpeg-static.tar.xz \
        https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz \
    && tar -xJf /tmp/ffmpeg-static.tar.xz -C /opt/appimage/ffmpeg --strip-components=1 \
    && rm -rf /tmp/ffmpeg-static.tar.xz /opt/appimage/ffmpeg/model /opt/appimage/ffmpeg/manpages /opt/appimage/ffmpeg/qt-faststart \
    && /opt/appimage/ffmpeg/ffmpeg -version | head -n 1

WORKDIR /work
