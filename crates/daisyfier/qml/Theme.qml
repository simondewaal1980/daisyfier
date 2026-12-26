pragma Singleton
import QtQuick

// Kleurenpalet voor het lichte en donkere thema van Daisyfier.
// Main.qml koppelt `mode` aan backend.theme. Bij "systeem" volgt het thema de
// kleurmodus van de desktop (Qt 6.5+); op oudere Qt-versies wordt licht gebruikt.
// Alle tekstkleuren halen in beide thema's minimaal WCAG AA-contrast.
QtObject {
    id: theme

    property string mode: "systeem"

    readonly property bool systemDark: {
        if (typeof Qt.styleHints === "undefined" || !Qt.styleHints)
            return false;
        return Qt.styleHints.colorScheme === Qt.ColorScheme.Dark;
    }
    readonly property bool dark: mode === "donker" || (mode === "systeem" && systemDark)

    // Oppervlakken en randen
    readonly property color window: dark ? "#0b1220" : "#eef2f7"
    readonly property color surface: dark ? "#131c2e" : "#ffffff"
    readonly property color surfaceSoft: dark ? "#1a2538" : "#f8fafc"
    readonly property color surfaceMuted: dark ? "#1f2b40" : "#f1f5f9"
    readonly property color inputBg: dark ? "#0f1728" : "#ffffff"
    readonly property color disabledBg: dark ? "#223047" : "#e2e8f0"
    readonly property color border: dark ? "#2e3d56" : "#cbd5e1"
    readonly property color borderSoft: dark ? "#243149" : "#dbe3ec"
    readonly property color borderStrong: dark ? "#475569" : "#94a3b8"
    readonly property color inputBorder: dark ? "#3f516b" : "#94a3b8"
    readonly property color inputBorderHover: dark ? "#6b809c" : "#64748b"

    // Tekst
    readonly property color ink: dark ? "#f1f5f9" : "#17212f"
    readonly property color inkSoft: dark ? "#cbd5e1" : "#334155"
    readonly property color muted: dark ? "#9fb0c7" : "#4b5b6e"
    readonly property color placeholder: dark ? "#8fa1b8" : "#64748b"
    readonly property color disabledFg: dark ? "#93a6bf" : "#64748b"

    // Accent en knoppen
    readonly property color accent: dark ? "#7db4ff" : "#1d4ed8"
    readonly property color accentDark: dark ? "#a8ccff" : "#1e3a8a"
    readonly property color accentBg: dark ? "#1d3a63" : "#e0ecff"
    readonly property color accentBgHover: dark ? "#244a7c" : "#eff6ff"
    readonly property color onAccent: dark ? "#0b1220" : "#ffffff"
    readonly property color primaryBg: "#1d4ed8"
    readonly property color primaryHover: dark ? "#2563eb" : "#1e40af"
    readonly property color primaryDown: dark ? "#1e40af" : "#1e3a8a"
    readonly property color onPrimary: "#ffffff"
    readonly property color secondaryBg: dark ? "#131c2e" : "#ffffff"
    readonly property color secondaryHoverBg: dark ? "#1e2c45" : "#eff6ff"
    readonly property color dangerBg: dark ? "#2a161b" : "#fff5f5"
    readonly property color dangerHoverBg: dark ? "#3a1c23" : "#fee2e2"
    readonly property color dangerBorder: dark ? "#f87171" : "#b91c1c"
    readonly property color dangerFg: dark ? "#fca5a5" : "#991b1b"
    readonly property color focusRing: dark ? "#fbbf24" : "#f59e0b"

    // Meldingen
    readonly property color successBg: dark ? "#123324" : "#dcfce7"
    readonly property color successFg: dark ? "#86efac" : "#166534"
    readonly property color errorBg: dark ? "#33141a" : "#fdecec"
    readonly property color errorBorder: dark ? "#7f2d35" : "#e7a3a3"
    readonly property color errorFg: dark ? "#fca5a5" : "#991b1b"
    readonly property color errorText: dark ? "#fecaca" : "#7f1d1d"
    readonly property color warningBg: dark ? "#33260c" : "#fef3c7"
    readonly property color warningBorder: dark ? "#8a6415" : "#e0b45a"
    readonly property color warningFg: dark ? "#fcd34d" : "#78350f"

    // Kop, dropzone en logvenster
    readonly property color headerBg: dark ? "#080e1a" : "#102a43"
    readonly property color headerFg: dark ? "#f8fafc" : "#ffffff"
    readonly property color headerSubtle: dark ? "#b6c7de" : "#dbeafe"
    readonly property color headerBorder: dark ? "#1c2a42" : "#0b1f33"
    readonly property color logoBg: dark ? "#2563eb" : "#3b82f6"
    readonly property color dropOverlay: dark ? "#337db4ff" : "#331d4ed8"
    readonly property color dropText: dark ? "#a8ccff" : "#1e3a8a"
    readonly property color logBg: dark ? "#070c16" : "#0f172a"
    readonly property color logBorder: dark ? "#2a3950" : "#334155"
    readonly property color logFg: dark ? "#dbe4f0" : "#e2e8f0"
    readonly property color logSelection: dark ? "#2563eb" : "#1d4ed8"
    readonly property color logSelectedFg: "#ffffff"

    // Voortgang, scrollbar en tooltip
    readonly property color progressTrack: dark ? "#263349" : "#e2e8f0"
    readonly property color progressFill: dark ? "#60a5fa" : "#1d4ed8"
    readonly property color scrollbar: dark ? "#4a5d7a" : "#94a3b8"
    readonly property color tooltipBg: "#1e293b"
    readonly property color tooltipFg: dark ? "#f1f5f9" : "#f8fafc"
    readonly property color tooltipBorder: dark ? "#475569" : "#334155"
}
