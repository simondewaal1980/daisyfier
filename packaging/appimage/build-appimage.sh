#!/usr/bin/env bash
# Bouwt dist/Daisyfier-<versie>-x86_64.AppImage in een Debian 12-container.
#
# De AppImage bevat de GUI, de CLI, Qt 6.4 (bibliotheken, plugins en
# QML-modules) en statische ffmpeg/ffprobe. Hij draait op x86_64-systemen met
# glibc 2.36 of nieuwer (Debian 12+, Ubuntu 24.04+) met de gebruikelijke
# desktopbibliotheken (X11/Wayland, EGL/OpenGL, fontconfig).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
IMAGE="${DAISYFIER_BUILD_IMAGE:-daisyfier-build:debian-12}"

if ! command -v docker >/dev/null 2>&1; then
    echo "Docker is nodig om de AppImage te bouwen." >&2
    exit 1
fi

# Docker bouwt alleen gewijzigde lagen opnieuw; een tweede aanroep is dus
# vrijwel direct klaar, maar zo blijven wijzigingen in de Dockerfile wel
# meegenomen worden.
docker build \
    -f "$ROOT/packaging/docker/debian-12.Dockerfile" \
    -t "$IMAGE" \
    "$ROOT/packaging/docker" >/dev/null

mkdir -p "$ROOT/dist"
docker run --rm \
    -e HOST_UID="$(id -u)" \
    -e HOST_GID="$(id -g)" \
    -v "$ROOT":/src:ro \
    -v "$ROOT/dist":/out \
    -v daisyfier-build-cache-debian12:/cache \
    -v "$ROOT/packaging/appimage/package-in-container.sh":/package.sh:ro \
    "$IMAGE" bash /package.sh
