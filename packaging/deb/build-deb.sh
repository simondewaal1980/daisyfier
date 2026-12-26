#!/usr/bin/env bash
# Bouwt dist/daisyfier_<versie>_amd64.deb in een Debian 12-container.
#
# De package bevat de GUI (daisyfier), de CLI (daisyfier-cli), het icoon,
# de desktop-entry, AppStream-metadata en documentatie. Qt 6 en ffmpeg komen
# uit de pakketbronnen van Debian/Ubuntu zelf.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
IMAGE="${DAISYFIER_BUILD_IMAGE:-daisyfier-build:debian-12}"

if ! command -v docker >/dev/null 2>&1; then
    echo "Docker is nodig om het .deb-pakket te bouwen." >&2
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
    -v "$ROOT/packaging/deb/package-in-container.sh":/package.sh:ro \
    "$IMAGE" bash /package.sh
