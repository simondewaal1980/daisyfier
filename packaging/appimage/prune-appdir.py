#!/usr/bin/env python3
"""Kleint de AppDir van Daisyfier in en zet RPATHs goed.

linuxdeploy-plugin-qt neemt alle plugins uit de Qt-pluginmap over, inclusief
KDE-imageformats, de virtueel-toetsenbordmodule en alle stijlen van Qt Quick
Controls. Die heeft Daisyfier niet nodig. Daarna worden bibliotheken in
usr/lib verwijderd die door geen enkel overgebleven bestand meer nodig zijn.

Bestanden die vóór linuxdeploy in de AppDir zijn geplaatst (de Wayland- en
offscreen-platformplugins) hebben nog geen RPATH; die wordt hier met patchelf
ingesteld, zodat LD_LIBRARY_PATH niet nodig is en systeemtools zoals xdg-open
gewoon de bibliotheken van het systeem blijven gebruiken.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

appdir = Path(sys.argv[1]).resolve()
libdir = appdir / "usr/lib"


def remove(path: Path) -> None:
    if not path.exists() and not path.is_symlink():
        return
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink()


# 1. Overbodige plugins en QML-modules. De stijlen Basic en Fusion blijven:
#    Fusion is op Linux de standaardstijl van Qt Quick Controls.
unwanted = [
    "usr/plugins/imageformats/kimg_*.so",
    "usr/plugins/platforminputcontexts/libqtvirtualkeyboardplugin.so",
    "usr/qml/QtQuick/VirtualKeyboard",
    "usr/qml/QtQuick/Controls/designer",
    "usr/qml/QtQuick/Controls/Imagine",
    "usr/qml/QtQuick/Controls/Material",
    "usr/qml/QtQuick/Controls/Universal",
    "usr/qml/QtQuick/tooling",
]
for pattern in unwanted:
    for match in appdir.glob(pattern):
        remove(match)

# 2. Alleen de Nederlandse Qt-vertalingen bewaren.
translations = appdir / "usr/translations"
if translations.is_dir():
    for entry in translations.iterdir():
        if entry.is_file() and not entry.name.endswith("_nl.qm"):
            entry.unlink()


# 3. Bibliotheekafhankelijkheden sluiten vanaf alle overgebleven ELF-bestanden.
def is_elf(path: Path) -> bool:
    try:
        with path.open("rb") as handle:
            return handle.read(4) == b"\x7fELF"
    except OSError:
        return False


def dynamic_info(path: Path) -> tuple[list[str], bool]:
    """Geeft de DT_NEEDED-namen en of het bestand al een RPATH/RUNPATH heeft."""
    try:
        result = subprocess.run(
            ["readelf", "-d", str(path)],
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError:
        return [], True
    if result.returncode != 0:
        return [], True
    names = []
    has_rpath = False
    for line in result.stdout.splitlines():
        if "(NEEDED)" in line and "[" in line and "]" in line:
            names.append(line.split("[", 1)[1].rsplit("]", 1)[0])
        if "(RUNPATH)" in line or "(RPATH)" in line:
            has_rpath = True
    return names, has_rpath


available = {
    entry.name: entry
    for entry in libdir.iterdir()
    if entry.is_file() and not entry.is_symlink()
}

queue: list[str] = []
for path in appdir.rglob("*"):
    if not path.is_file() or path.is_symlink():
        continue
    if libdir in path.parents:
        continue
    if is_elf(path):
        queue.extend(dynamic_info(path)[0])

keep: set[str] = set()
while queue:
    name = Path(queue.pop()).name
    if name in keep:
        continue
    library = available.get(name)
    if library is None:
        continue
    keep.add(name)
    queue.extend(dynamic_info(library)[0])

removed = 0
for name, path in available.items():
    if name not in keep:
        path.unlink()
        removed += 1

for entry in libdir.iterdir():
    if entry.is_symlink() and not entry.exists():
        entry.unlink()

# 4. RPATH instellen voor dynamische ELF-bestanden die er nog geen hebben.
#    Bibliotheken in usr/lib krijgen $ORIGIN (elkaar in dezelfde map vinden),
#    plugins en QML-modules krijgen het relatieve pad naar usr/lib.
patched = 0
for path in sorted(appdir.rglob("*")):
    if not path.is_file() or path.is_symlink() or not is_elf(path):
        continue
    needed, has_rpath = dynamic_info(path)
    if has_rpath or not needed:
        continue
    if libdir in path.parents:
        rpath = "$ORIGIN"
    else:
        relative = os.path.relpath(libdir, path.parent)
        rpath = f"$ORIGIN/{relative}:$ORIGIN"
    subprocess.run(
        ["patchelf", "--set-rpath", rpath, str(path)],
        check=True,
    )
    patched += 1

print(
    f"AppDir opgeschoond: {len(keep)} bibliotheken behouden, "
    f"{removed} verwijderd, {patched} RPATHs ingesteld"
)
