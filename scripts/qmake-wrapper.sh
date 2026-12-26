#!/bin/bash
# qmake-wrapper dat een lokaal uitgepakte Qt 6-ontwikkelomgeving gebruikt wanneer
# de systeempakketten niet via apt geïnstalleerd konden worden. Op systemen waar
# qmake6 en de Qt 6-headers gewoon aanwezig zijn, gebruikt deze wrapper die.
set -e
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="${DAISYFIER_QT_ROOT:-}"
if [ -z "$ROOT" ] && [ -n "${HOME:-}" ] && [ -f "$HOME/.local/daisyfier-root/usr/include/x86_64-linux-gnu/qt6/QtCore/qglobal.h" ]; then
  ROOT="$HOME/.local/daisyfier-root"
fi
QMAKE="$ROOT/usr/lib/qt6/bin/qmake"
if [ -n "$ROOT" ] && [ -x "$QMAKE" ] && [ -f "$ROOT/usr/include/x86_64-linux-gnu/qt6/QtCore/qglobal.h" ]; then
  export LD_LIBRARY_PATH="$ROOT/usr/lib/x86_64-linux-gnu:$ROOT/usr/lib/x86_64-linux-gnu/qt6/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  export QML_IMPORT_PATH="$ROOT/usr/lib/x86_64-linux-gnu/qt6/qml${QML_IMPORT_PATH:+:$QML_IMPORT_PATH}"
  CONF="$(mktemp "${TMPDIR:-/tmp}/daisyfier-qt-XXXXXX.conf")"
  trap 'rm -f "$CONF"' EXIT
  sed "s#@QT_ROOT@#$ROOT#g" "$SCRIPT_DIR/qt.conf" > "$CONF"
  "$QMAKE" -qtconf "$CONF" "$@"
  exit $?
fi
if [ -x /usr/bin/qmake6 ]; then
  exec /usr/bin/qmake6 "$@"
fi
if [ -x /usr/lib/qt6/bin/qmake6 ]; then
  exec /usr/lib/qt6/bin/qmake6 "$@"
fi
echo "qmake6 niet gevonden. Installeer Qt 6-ontwikkelpakketten (zie README.md)." >&2
exit 1
