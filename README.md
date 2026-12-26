# Daisyfier

Daisyfier is een Linux-programma in Rust dat audiobestanden omzet naar **DAISY 2.02 audioNcc-boeken** (type 2: volledige audio met NCC-navigatie, zonder gesynchroniseerde tekst). Het bestaat uit:

- **`daisyfier-core`** — verwerkingskern zonder Qt: ffprobe-analyse, hoofdstukindeling, CBR-MP3-conversie via ffmpeg, DAISY 2.02-writer, ZIP-verpakking en een interne validator.
- **`daisyfier`** — Nederlandstalige Qt 6-GUI met CXX-Qt en QML.
- **`daisyfier-cli`** — dunne opdrachtregelversie rond dezelfde kern.

## Ondersteunde invoer

Alles wat ffmpeg kan decoderen: mp3, m4b, m4a, mp4 (alleen het audiospoor; video wordt genegeerd), aac, flac, ogg/opus, wav, wma, mkv/webm met audio, enz. Daarnaast kun je mappen en `.m3u`/`.m3u8`-playlists toevoegen.

- Ingebedde hoofdstukken (bijv. in m4b/mp4) worden automatisch secties. Gaten worden opgevuld, de eerste sectie start op 0, de laatste loopt tot het einde van het bestand en zeer korte secties worden samengevoegd.
- Meerdere bestanden worden natuurlijk gesorteerd op bestandsnaam; hebben alle bestanden een bruikbaar, uniek tracknummer, dan wordt daarop gesorteerd.
- Metadata wordt uit de tags gehaald (hoofdletterongevoelig): titel, auteur, album, albumartiest, verteller, taal, jaar/datum, genre, omschrijving, uitgever, rechten en bron/ISBN. Alles is in de GUI aan te passen.
- Standaardwaarden: uitgever `Onbekend`, taal `nl`, datum vandaag, identifier een UUID.
- Beveiligde bestanden met DRM (bijv. `.aax`, `.m4p`) worden geweigerd met een duidelijke melding. Daisyfier omzeilt geen DRM.

## Uitvoer: DAISY 2.02 audioNcc

Voor een boek met titel *Mijn Boek* en N secties ontstaat in de gekozen doelmap:

```
Mijn Boek-slug/
  ncc.html          XHTML 1.0 Transitional met alle NCC-metadata en kopjes
  master.smil       SMIL 1.0 met <ref> naar title.smil en alle chNNN.smil
  title.smil        titelsectie met alleen een tekstverwijzing naar ncc.html#titel
  ch001.smil        per sectie: tekstverwijzing + audio met clip-begin/clip-end
  ch001.mp3         CBR-MP3 zonder ID3-tags
  ch002.smil
  ch002.mp3
  ...
Mijn Boek-slug.zip  (optioneel; inhoud van de boekmap in de root, ncc.html bovenaan)
```

- `ncc:files` = 3 + 2×N, `ncc:tocItems` = 1 + N, `ncc:kByteSize` = som van alle boekbestanden in KiB (naar boven afgerond), `ncc:totalTime` = som van de hoofdstukduren in `uu:mm:ss`.
- De uitvoer wordt eerst in een verborgen stagingmap in de doelmap opgebouwd, gevalideerd en daarna atomair naar de definitieve map verplaatst. Bij een fout of annulering wordt de stagingmap altijd opgeruimd.
- Bestaande uitvoer wordt nooit stil overschreven: de GUI vraagt om te overschrijven, een unieke naam te kiezen (`slug-2`, `slug-3`, …) of te annuleren. De CLI kiest standaard een unieke naam; gebruik `--overwrite` om te overschrijven.
- Conversieprofiel: `-ss <start> -t <duur> -i <bron> -map 0:a:0 -vn -sn -dn -map_metadata -1 -ac <kanalen> -ar <samplerate> -c:a libmp3lame -b:a <bitrate>k -write_id3v1 0 -id3v2_version 0 -progress pipe:1 -nostats -loglevel error <out>.mp3`.
- Presets: **Spraak** (standaard: mono, 44,1 kHz, 64 kbps CBR), **Muziek** (stereo, 44,1 kHz, 128 kbps CBR) en **Aangepast** (1/2 kanalen, 22,05/44,1 kHz, bitrate 16–320 kbps).

## Bouwen

### Systeemvereisten

- Rust 1.85 of nieuwer (getest met 1.99.1) en Cargo
- C++17-compiler en `cmake` (`build-essential`, `cmake`)
- `ffmpeg` en `ffprobe` met `libmp3lame` (bijv. `sudo apt install ffmpeg`)
- Qt 6.4 of nieuwer (voor `FolderDialog`; Ubuntu 22.04 met Qt 6.2 wordt niet ondersteund) en QML-runtime:

```bash
sudo apt install qt6-base-dev qt6-base-dev-tools qt6-declarative-dev \
  qt6-declarative-dev-tools qmake6 qt6-qmltooling-plugins \
  qml6-module-qtquick-controls qml6-module-qtquick-dialogs \
  qml6-module-qtquick-layouts qml6-module-qtquick-window \
  qml6-module-qtquick-templates
```

Optioneel voor tests: `sudo apt install daisy-player`.

### Bouwen en testen

```bash
cargo build --workspace
cargo test --workspace
cargo build --release --workspace
```

De GUI zoekt Qt 6 via `qmake6` (of `qmake`). In `.cargo/config.toml` staat `QMAKE` ingesteld op `scripts/qmake-wrapper.sh`. Die wrapper gebruikt de gewone systeem-Qt als die geïnstalleerd is. Bestaat er geen systeem-Qt maar wel een lokaal uitgepakte Qt 6-ontwikkelomgeving in `~/.local/daisyfier-root` (of `DAISYFIER_QT_ROOT`), dan gebruikt de wrapper die automatisch. Zo kan het project ook zonder rootrechten worden gebouwd wanneer `apt` niet beschikbaar is.

### Installeren voor de huidige gebruiker (optioneel)

```bash
./scripts/install-desktop.sh
```

Dit kopieert `daisyfier` en `daisyfier-cli` naar `~/.local/bin`, installeert het icoon en maakt `~/.local/share/applications/org.daisyfier.Daisyfier.desktop` aan. Zorg dat `~/.local/bin` in je `PATH` staat.

### Pakketten bouwen (.deb, AppImage en Flatpak)

Er zijn drie pakketformaten, alle drie met de GUI (`daisyfier`), de CLI (`daisyfier-cli`), het icoon, de desktop-entry en AppStream-metadata. Ze komen in `dist/` terecht:

| Bestand | Platform | Inhoud |
| --- | --- | --- |
| `daisyfier_<versie>_amd64.deb` | Debian 12/13, Ubuntu 24.04/26.04 (x86_64) | Qt 6 (>= 6.4), QML-modules en ffmpeg komen uit de pakketbronnen van de distributie |
| `Daisyfier-<versie>-x86_64.AppImage` | Debian 12+, Ubuntu 24.04+ (x86_64) | Qt 6.4 (bibliotheken, plugins en QML-modules) en statische ffmpeg/ffprobe; gebruikt alleen de standaard desktopbibliotheken van het systeem (X11/Wayland, EGL/OpenGL, fontconfig) |
| `Daisyfier-<versie>-x86_64.flatpak` | Debian/Ubuntu met Flatpak | Gebouwd uit bron tegen `org.kde.Platform//6.11` (Qt 6.11 en ffmpeg/ffprobe zitten in de runtime) |

Alles in één keer bouwen (of per formaat met `packaging/deb/build-deb.sh`, `packaging/appimage/build-appimage.sh` en `packaging/flatpak/build-flatpak.sh`):

```bash
./packaging/build-all.sh
```

- **`.deb` en AppImage** worden gebouwd in een Debian 12-container (`packaging/docker/debian-12.Dockerfile`, Qt 6.4.2, glibc 2.36), zodat ze op Debian 12/13 en Ubuntu 24.04/26.04 werken. Er is Docker voor nodig; de eerste build bouwt de image en duurt enkele minuten, daarna wordt de cache in een Docker-volume hergebruikt. Ubuntu 22.04 (Qt 6.2) wordt niet ondersteund: daarin ontbreekt `FolderDialog`.
- **Flatpak** wordt uit bron gebouwd met de KDE SDK en de Rust-extensie van de Freedesktop SDK; de crates staan vendored in `packaging/flatpak/cargo-sources.json` (gemaakt met `flatpak-cargo-generator.py` uit `Cargo.lock`; bij wijziging van `Cargo.lock` opnieuw genereren met `python3 flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json`). Nodig zijn `flatpak`, de Flathub-remote en eenmalig:

  ```bash
  flatpak install --user flathub org.kde.Platform//6.11 org.kde.Sdk//6.11 \
    org.freedesktop.Sdk.Extension.rust-stable//25.08
  ```

  Het script gebruikt `flatpak-builder` uit `PATH`; ontbreekt die, dan wordt het Ubuntu/Debian-pakket lokaal in `packaging/flatpak/.tools` uitgepakt (net als `appstream-compose` als dat systeembreed ontbreekt). De Flatpak wordt na de build ook voor de huidige gebruiker geïnstalleerd.

Installeren en starten:

```bash
# .deb
sudo apt install ./dist/daisyfier_0.1.0_amd64.deb
daisyfier            # GUI
daisyfier-cli --help # CLI

# AppImage
chmod +x dist/Daisyfier-0.1.0-x86_64.AppImage
./dist/Daisyfier-0.1.0-x86_64.AppImage
./dist/Daisyfier-0.1.0-x86_64.AppImage --cli --help  # CLI via de AppImage

# Flatpak (single-file bundle)
flatpak install --user ./dist/Daisyfier-0.1.0-x86_64.flatpak
flatpak run org.daisyfier.Daisyfier
flatpak run --command=daisyfier-cli org.daisyfier.Daisyfier --help
```

De AppImage bundelt de statische ffmpeg/ffprobe-build van johnvansickle.com (GPLv3); de licentietekst staat in de AppImage onder `usr/share/doc/daisyfier/` en de AppImage gaat ervan uit dat de gebruikelijke desktopbibliotheken aanwezig zijn (op elke Debian/Ubuntu-desktop staan ze standaard aan). De Flatpak krijgt toegang tot `~`, `/media` en `/run/media`, omdat Daisyfier door de gebruiker gekozen audioboeken leest en DAISY-boeken schrijft.

## Starten

```bash
# GUI (development)
cargo run --release -p daisyfier

# of direct het release-binary
./target/release/daisyfier
```

De GUI is volledig Nederlandstalig. Werkwijze:

1. **Bestanden toevoegen**: kies bestanden (`Ctrl+O`), voeg een map toe, of sleep bestanden/mappen/playlists in het venster. De status per bestand en de sectielijst verschijnen direct.
2. **Hoofdstukken/secties**: titel inline bewerken, volgorde wijzigen met ↑/↓, secties verwijderen, of extra bestanden toevoegen.
3. **Boekgegevens**: titel, auteur, verteller, taal, uitgever, datum en identifier zijn direct bewerkbaar; via *Meer gegevens* klap je omschrijving, onderwerp/genre, rechten en bron/ISBN open. Velden met `*` zijn verplicht.
4. **Uitvoer**: kies de doelmap, preset (en bij *Aangepast* kanalen/frequentie/bitrate), en of er een ZIP-archief moet komen. Duur, geschatte grootte en de verwachte uitvoerlocatie worden live getoond.
5. **Omzetten**: klik *Omzetten naar DAISY* (of `Ctrl+Enter`). De voortgangsbalk toont fase en hoofdstuk X/Y; annuleren kan met de knop *Annuleren*. Het logvenster toont technische details.
6. **Afronding**: samenvatting met pad, duur en grootte; *Map openen* opent de boekmap met `xdg-open`; *Nieuw boek* begint opnieuw.

Een waarschuwingsbanner bovenaan verschijnt als `ffmpeg`, `ffprobe` of `libmp3lame` ontbreekt, met een `sudo apt install ffmpeg`-hint en een knop om opnieuw te controleren. De laatst gekozen doelmap, preset, aangepaste presetwaarden, ZIP-instelling en het thema worden opgeslagen in `~/.config/daisyfier/config.toml` (of `$XDG_CONFIG_HOME/daisyfier/config.toml`).

In de kop van het venster kies je het thema: **Systeem** (standaard; volgt de kleurmodus van de desktop op Qt 6.5+, anders licht), **Licht** of **Donker**. De keuze staat als `theme = "systeem" | "licht" | "donker"` in `config.toml`. Alle kleuren staan in `qml/Theme.qml`; de standaard Qt-besturingen (keuzelijsten, getalvelden, selectievakjes, schuifbalken, tooltips en de conflictmelding) gebruiken hetzelfde palet.

Toegankelijkheid: alle bediening kan met het toetsenbord (tabvolgorde, zichtbare focusrand), knoppen en invoervelden hebben Nederlandse toegankelijkheidsnamen, en de kleuren zijn in zowel het lichte als het donkere thema gekozen voor voldoende contrast.

## CLI

```bash
# Controleer ffmpeg/ffprobe/libmp3lame
./target/release/daisyfier-cli --check

# Converteer bestanden/mappen/playlist naar een DAISY-boek (met ZIP)
./target/release/daisyfier-cli \
  --output ~/Boeken --zip \
  --title "Mijn Luisterboek" --author "A. Auteur" --narrator "V. Verteller" \
  --preset speech \
  invoer.m4b

# Aangepaste preset
./target/release/daisyfier-cli -o ~/Boeken --preset custom \
  --channels 1 --sample-rate 22050 --bitrate 48 boek.mp3

# Bestaande uitvoer overschrijven in plaats van een unieke naam kiezen
./target/release/daisyfier-cli -o ~/Boeken --overwrite boek.m4b

# Valideer een bestaande DAISY-boekmap
./target/release/daisyfier-cli --validate ~/Boeken/mijn-luisterboek
```

Overige opties: `--narrator`, `--language`, `--publisher`, `--date`, `--identifier`, `--description`, `--subject`, `--rights`, `--source`, `--quiet`. Met `Ctrl+C` wordt ffmpeg gestopt en de stagingmap opgeruimd.

## Architectuur

```
Cargo.toml
crates/
  daisyfier-core/
    src/
      lib.rs
      model.rs           BookMetadata, BookPlan, Section, AudioPreset, OutputOptions, voortgang
      probe.rs           ffprobe-analyse, hoofdstukken, tags, toolcontrole
      planner.rs         invoerverzameling (mappen/m3u), metadata, hoofdstukindeling
      convert.rs         ffmpeg-aanroep, voortgangsparser, annulering, outputduur
      daisy202/
        mod.rs           orchestrator: staging, conversie, schrijven, valideren, zippen, atomaire plaatsing
        ncc.rs           ncc.html
        smil.rs          title.smil, chNNN.smil, master.smil
        package.rs       ZIP-archief en bestandsgroottes
      validate.rs        interne structurele validator
      error.rs           Nederlandstalige foutmeldingen
    tests/
      golden.rs          golden-tests voor ncc.html en SMIL-bestanden
      pipeline.rs        integratietests met gegenereerde mp3/m4b/mp4/flac/ogg/wav
  daisyfier/
    build.rs             CXX-Qt-build + QML-resources
    src/main.rs          Qt-applicatie starten
    src/backend.rs       CXX-Qt QObject: properties, invokables, pollEvents
    src/worker.rs        achtergrondthread voor analyse en conversie
    src/config.rs        configuratie in ~/.config/daisyfier/config.toml
    qml/Main.qml         Nederlandstalige Qt Quick-interface
    qml/Theme.qml        kleurenpalet voor licht, donker en systeemthema
  daisyfier-cli/
    src/main.rs          CLI rond de kern
scripts/
  qmake-wrapper.sh       qmake6 vinden (systeem of lokale Qt-ontwikkelomgeving)
  qt.conf                paden voor lokale Qt-ontwikkelomgeving
  install-desktop.sh     installatie in ~/.local
assets/daisyfier.svg     applicatie-icoon
packaging/
  build-all.sh           bouwt .deb, AppImage en Flatpak
  common/                gedeelde desktop-entry en AppStream-metainfo
  deb/                   .deb-builder (Debian 12-container, dpkg-shlibdeps)
  appimage/              AppImage-builder (linuxdeploy + Qt-plugin, ffmpeg, opschonen)
  flatpak/               Flatpak-manifest, cargo-sources.json en buildscript
  docker/                debian-12.Dockerfile voor .deb en AppImage
LICENSE                  MIT-licentie
```

De GUI-thread start analyse en conversie nooit zelf: de backend stuurt opdrachten naar `worker.rs`, die op een achtergrondthread de kern aanroept. Gebeurtenissen worden in een thread-safe wachtrij geplaatst en elke 80 ms door QML via `pollEvents()` op de Qt-hoofdthread verwerkt, waarna de QObject-properties met notify-signalen worden bijgewerkt.

## Tests

`cargo test --workspace` draait:

- unit-tests voor metadata-mapping, defaults, hoofdstukindeling, natuurlijke sortering, slugs, XML-escaping, tijdsformaat, ffmpeg-argumenten en configuratie (inclusief thema);
- golden-tests voor `ncc.html`, `title.smil`, `chNNN.smil` en `master.smil`;
- integratietests die met ffmpeg on-the-fly mp3 (met ID3-tags), m4b (met ingebedde hoofdstukken), mp4 (video + aac), flac, ogg en wav genereren en de volledige pipeline draaien: conversie, DAISY-bestanden, validator, ZIP-inhoud, presets, bestaande uitvoer (uniek/overschrijven), annulering, ontbrekende tools, DRM-detectie, Unicode-titels, playlists en een boek met 30 hoofdstukken;
- validator-tests die bewust kapotte boeken maken (ontbrekende SMIL, verkeerde kByteSize, dubbele id's, te lange clip-end, ontbrekend audiobestand, niet-welgevormde XML, ontbrekende metadata).

Handmatige GUI-rooktest (offscreen, zonder venster):

```bash
# Alleen laden en afsluiten
QT_QPA_PLATFORM=offscreen DAISYFIER_SMOKE_TEST=1 ./target/debug/daisyfier

# Volledige conversie via de echte QML/backend/worker-route
QT_QPA_PLATFORM=offscreen DAISYFIER_SMOKE_TEST=1 \
  DAISYFIER_SMOKE_INPUT=/pad/naar/boek.m4b \
  DAISYFIER_SMOKE_OUTPUT=/tmp/uit \
  ./target/debug/daisyfier
```

De afspeeltest met `daisy-player` kan als volgt:

```bash
daisy-player ~/Boeken/mijn-luisterboek
```

## Randvoorwaarden (versie 1)

- Geen volledige tekst of tekst-audiosynchronisatie: alleen audio + NCC-navigatie.
- Geen DRM-omzeiling.
- Geen spraakinslezing van titel/hoofdstukken (geen TTS-intro).
- Geen coverafbeelding in het DAISY 2.02-boek.
- Nog geen volumennormalisatie (loudnorm), willekeurige tijdsplit in de GUI of ID3-hoofdstukken via een extra parser.
