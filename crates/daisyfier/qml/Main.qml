import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import QtQuick.Window
import org.daisyfier 1.0

ApplicationWindow {
    id: root
    visible: true
    width: 1240
    height: 900
    minimumWidth: 960
    minimumHeight: 680
    title: "Daisyfier — audioboeken naar DAISY 2.02"
    color: Theme.window

    // Alle kleuren komen uit de Theme-singleton (licht, donker of systeem).
    // Het vensterpalet zorgt dat standaard Qt-controls en popups meebewegen.
    palette.window: Theme.window
    palette.windowText: Theme.ink
    palette.base: Theme.inputBg
    palette.alternateBase: Theme.surfaceSoft
    palette.text: Theme.ink
    palette.button: Theme.inputBg
    palette.buttonText: Theme.ink
    palette.light: Theme.surfaceSoft
    palette.midlight: Theme.surfaceSoft
    palette.mid: Theme.border
    palette.dark: Theme.inkSoft
    palette.shadow: "#000000"
    palette.highlight: Theme.accent
    palette.highlightedText: Theme.onAccent
    palette.toolTipBase: Theme.tooltipBg
    palette.toolTipText: Theme.tooltipFg
    palette.placeholderText: Theme.placeholder
    palette.link: Theme.accent
    palette.linkVisited: Theme.accent

    Binding {
        target: Theme
        property: "mode"
        value: backend.theme
    }

    property var filesModel: []
    property var sectionsModel: []
    property bool showMore: false
    property bool closeRequested: false
    property bool smokeAdded: false
    property bool smokeConvertStarted: false

    Backend {
        id: backend
    }

    readonly property var themeModel: [
        { text: "Systeem", value: "systeem" },
        { text: "Licht", value: "licht" },
        { text: "Donker", value: "donker" }
    ]

    readonly property var presetModel: [
        { text: "Spraak (aanbevolen) — mono, 44,1 kHz, 64 kbps", value: "spraak" },
        { text: "Muziek — stereo, 44,1 kHz, 128 kbps", value: "muziek" },
        { text: "Aangepast — eigen kanalen, frequentie en bitrate", value: "aangepast" }
    ]

    function reloadFiles() {
        try {
            var parsed = JSON.parse(backend.filesJson || "[]");
            root.filesModel = Array.isArray(parsed) ? parsed : [];
        } catch (e) {
            root.filesModel = [];
        }
    }

    function reloadSections() {
        try {
            var parsed = JSON.parse(backend.sectionsJson || "[]");
            root.sectionsModel = Array.isArray(parsed) ? parsed : [];
        } catch (e) {
            root.sectionsModel = [];
        }
    }

    function urlToLocalPath(url) {
        var s = String(url);
        if (s.indexOf("file://") === 0) {
            s = s.substring(7);
            try {
                s = decodeURIComponent(s);
            } catch (e) {
            }
        }
        return s;
    }

    function collectUrlStrings(urlList) {
        var result = [];
        for (var i = 0; i < urlList.length; i++) {
            result.push(String(urlList[i]));
        }
        return result;
    }

    function syncTextField(field, value) {
        if (!field.activeFocus && field.text !== value) {
            field.text = value;
        }
    }

    function syncTextArea(field, value) {
        if (!field.activeFocus && field.text !== value) {
            field.text = value;
        }
    }

    // ------------------------------------------------------------------
    // Inline componenten (kleuren via de Theme-singleton)
    // ------------------------------------------------------------------

    component ActionButton: Button {
        id: ctrl
        property bool primary: false
        property bool danger: false
        padding: 12
        leftPadding: 16
        rightPadding: 16
        font.pixelSize: 14
        font.bold: primary
        focusPolicy: Qt.StrongFocus
        activeFocusOnTab: true
        hoverEnabled: true
        background: Rectangle {
            radius: 8
            color: !ctrl.enabled
                   ? Theme.disabledBg
                   : ctrl.primary
                     ? (ctrl.down ? Theme.primaryDown : (ctrl.hovered ? Theme.primaryHover : Theme.primaryBg))
                     : ctrl.danger
                       ? (ctrl.hovered ? Theme.dangerHoverBg : Theme.dangerBg)
                       : (ctrl.hovered ? Theme.secondaryHoverBg : Theme.secondaryBg)
            border.width: ctrl.activeFocus ? 3 : (ctrl.primary ? 0 : 1)
            border.color: ctrl.activeFocus
                          ? Theme.focusRing
                          : ctrl.danger
                            ? Theme.dangerBorder
                            : (ctrl.enabled ? Theme.accent : Theme.border)
        }
        contentItem: Text {
            text: ctrl.text
            color: !ctrl.enabled
                   ? Theme.disabledFg
                   : ctrl.primary
                     ? Theme.onPrimary
                     : ctrl.danger
                       ? Theme.dangerFg
                       : Theme.accent
            font: ctrl.font
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            Accessible.ignored: true
        }
    }

    component AppTextField: TextField {
        id: field
        implicitHeight: 42
        font.pixelSize: 14
        color: Theme.ink
        placeholderTextColor: Theme.placeholder
        selectionColor: Theme.accent
        selectedTextColor: Theme.onAccent
        selectByMouse: true
        activeFocusOnTab: true
        verticalAlignment: TextInput.AlignVCenter
        leftPadding: 10
        rightPadding: 10
        topPadding: 6
        bottomPadding: 6
        background: Rectangle {
            radius: 8
            color: field.enabled ? Theme.inputBg : Theme.surfaceMuted
            border.width: field.activeFocus ? 2 : 1
            border.color: !field.enabled
                          ? Theme.border
                          : field.activeFocus
                            ? Theme.accent
                            : (field.hovered ? Theme.inputBorderHover : Theme.inputBorder)
        }
    }

    component AppComboBox: ComboBox {
        id: combo
        implicitHeight: 42
        font.pixelSize: 14
        focusPolicy: Qt.StrongFocus
        activeFocusOnTab: true
        hoverEnabled: true

        contentItem: Text {
            leftPadding: 12
            rightPadding: combo.indicator.width + 16
            text: combo.displayText
            font: combo.font
            color: combo.enabled ? Theme.ink : Theme.disabledFg
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        indicator: Text {
            x: combo.mirrored ? 12 : combo.width - width - 12
            y: combo.topPadding + (combo.availableHeight - height) / 2
            text: "▾"
            color: combo.enabled ? Theme.muted : Theme.disabledFg
            font.pixelSize: 15
            Accessible.ignored: true
        }
        background: Rectangle {
            radius: 8
            color: combo.enabled ? Theme.inputBg : Theme.surfaceMuted
            border.width: combo.activeFocus || combo.popup.visible ? 2 : 1
            border.color: !combo.enabled
                          ? Theme.border
                          : (combo.activeFocus || combo.popup.visible)
                            ? Theme.accent
                            : (combo.hovered ? Theme.inputBorderHover : Theme.inputBorder)
        }
        delegate: ItemDelegate {
            id: comboItem
            required property var modelData
            required property int index
            width: ListView.view ? ListView.view.width : combo.width
            height: 38
            padding: 10
            hoverEnabled: true
            highlighted: combo.highlightedIndex === index
            text: combo.textRole ? String(modelData[combo.textRole]) : String(modelData)
            contentItem: Text {
                text: comboItem.text
                font: comboItem.font
                color: comboItem.highlighted ? Theme.accentDark : Theme.ink
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
            background: Rectangle {
                radius: 6
                color: comboItem.highlighted ? Theme.accentBg
                     : comboItem.hovered ? Theme.surfaceSoft
                     : "transparent"
            }
        }
        popup: Popup {
            y: combo.height + 4
            width: combo.width
            height: Math.min(contentItem.implicitHeight + topPadding + bottomPadding,
                             combo.Window.height - topMargin - bottomMargin)
            topMargin: 6
            bottomMargin: 6
            padding: 4
            palette: combo.palette
            contentItem: ListView {
                clip: true
                implicitHeight: contentHeight
                model: combo.popup.visible ? combo.delegateModel : null
                currentIndex: combo.highlightedIndex
                boundsBehavior: Flickable.StopAtBounds
                ScrollIndicator.vertical: ScrollIndicator { }
            }
            background: Rectangle {
                color: Theme.surface
                border.color: Theme.border
                border.width: 1
                radius: 8
            }
        }
    }

    component AppSpinBox: SpinBox {
        id: spin
        implicitHeight: 40
        font.pixelSize: 14
        focusPolicy: Qt.StrongFocus
        activeFocusOnTab: true
        hoverEnabled: true

        contentItem: TextInput {
            z: 2
            text: spin.displayText
            font: spin.font
            color: spin.enabled ? Theme.ink : Theme.disabledFg
            selectionColor: Theme.accent
            selectedTextColor: Theme.onAccent
            horizontalAlignment: Qt.AlignHCenter
            verticalAlignment: Qt.AlignVCenter
            readOnly: !spin.editable
            validator: spin.validator
            inputMethodHints: spin.inputMethodHints
            clip: width < implicitWidth
            leftPadding: 6
            rightPadding: 6
            topPadding: 4
            bottomPadding: 4
        }
        up.indicator: Rectangle {
            x: spin.mirrored ? 0 : spin.width - width
            height: spin.height
            implicitWidth: 34
            implicitHeight: 34
            radius: 8
            color: spin.up.pressed ? Theme.accentBg
                 : spin.up.hovered ? Theme.accentBgHover
                 : "transparent"
            Text {
                anchors.centerIn: parent
                text: "+"
                font.pixelSize: 18
                font.bold: true
                color: spin.enabled ? Theme.accent : Theme.disabledFg
                Accessible.ignored: true
            }
        }
        down.indicator: Rectangle {
            x: spin.mirrored ? spin.width - width : 0
            height: spin.height
            implicitWidth: 34
            implicitHeight: 34
            radius: 8
            color: spin.down.pressed ? Theme.accentBg
                 : spin.down.hovered ? Theme.accentBgHover
                 : "transparent"
            Text {
                anchors.centerIn: parent
                text: "−"
                font.pixelSize: 18
                font.bold: true
                color: spin.enabled ? Theme.accent : Theme.disabledFg
                Accessible.ignored: true
            }
        }
        background: Rectangle {
            radius: 8
            color: spin.enabled ? Theme.inputBg : Theme.surfaceMuted
            border.width: spin.activeFocus ? 2 : 1
            border.color: !spin.enabled
                          ? Theme.border
                          : spin.activeFocus
                            ? Theme.accent
                            : (spin.hovered ? Theme.inputBorderHover : Theme.inputBorder)
        }
    }

    component AppCheckBox: CheckBox {
        id: check
        font.pixelSize: 14
        focusPolicy: Qt.StrongFocus
        activeFocusOnTab: true
        spacing: 8
        hoverEnabled: true
        contentItem: Text {
            leftPadding: check.indicator ? check.indicator.width + check.spacing : 0
            text: check.text
            font: check.font
            color: check.enabled ? Theme.ink : Theme.disabledFg
            verticalAlignment: Text.AlignVCenter
        }
        indicator: Rectangle {
            implicitWidth: 22
            implicitHeight: 22
            x: check.leftPadding
            y: check.topPadding + (check.availableHeight - height) / 2
            radius: 5
            color: check.checked ? Theme.primaryBg
                 : (check.enabled ? Theme.inputBg : Theme.surfaceMuted)
            border.width: check.activeFocus ? 2 : 1
            border.color: check.activeFocus ? Theme.focusRing
                          : check.checked ? Theme.primaryBg
                          : check.hovered ? Theme.inputBorderHover
                          : Theme.inputBorder
            Text {
                anchors.centerIn: parent
                visible: check.checkState === Qt.Checked
                text: "✓"
                color: Theme.onPrimary
                font.pixelSize: 15
                font.bold: true
                Accessible.ignored: true
            }
        }
    }

    component AppScrollBar: ScrollBar {
        id: sb
        padding: 2
        contentItem: Rectangle {
            implicitWidth: sb.interactive ? 8 : 4
            implicitHeight: sb.interactive ? 8 : 4
            radius: width / 2
            color: sb.pressed ? Theme.accent : Theme.scrollbar
            opacity: (sb.policy === ScrollBar.AlwaysOn || sb.size < 1.0)
                     ? (sb.pressed || sb.active ? 0.95 : 0.55)
                     : 0.0
        }
        background: Rectangle {
            color: "transparent"
        }
    }

    component AppToolTip: ToolTip {
        id: tip
        padding: 8
        delay: 400
        timeout: 5000
        contentItem: Text {
            text: tip.text
            color: Theme.tooltipFg
            font.pixelSize: 12
            wrapMode: Text.Wrap
        }
        background: Rectangle {
            color: Theme.tooltipBg
            border.color: Theme.tooltipBorder
            border.width: 1
            radius: 6
        }
    }

    component FieldLabel: Label {
        color: Theme.inkSoft
        font.pixelSize: 13
        font.bold: true
    }

    component Panel: Rectangle {
        id: panel
        default property alias content: inner.data
        property alias spacing: inner.spacing
        property int padding: 20
        Layout.fillWidth: true
        color: Theme.surface
        radius: 12
        border.width: 1
        border.color: Theme.borderSoft
        implicitHeight: inner.implicitHeight + padding * 2
        ColumnLayout {
            id: inner
            x: panel.padding
            y: panel.padding
            width: parent.width - panel.padding * 2
            spacing: 12
        }
    }

    // ------------------------------------------------------------------
    // Dialogen
    // ------------------------------------------------------------------

    FileDialog {
        id: fileDialog
        title: "Audiobestanden kiezen"
        fileMode: FileDialog.OpenFiles
        nameFilters: [
            "Audiobestanden (*.mp3 *.m4b *.m4a *.mp4 *.aac *.flac *.ogg *.oga *.opus *.wav *.wma *.mkv *.webm *.mka *.m3u *.m3u8)",
            "Alle bestanden (*)"
        ]
        onAccepted: {
            backend.addUrls(root.collectUrlStrings(selectedFiles));
        }
    }

    FolderDialog {
        id: inputFolderDialog
        title: "Map met audioboeken kiezen"
        onAccepted: {
            backend.addUrls([selectedFolder.toString()]);
        }
    }

    FolderDialog {
        id: outputFolderDialog
        title: "Doelmap kiezen"
        onAccepted: {
            backend.outputDir = root.urlToLocalPath(selectedFolder.toString());
            backend.saveConfig();
        }
    }

    Dialog {
        id: conflictDialog
        modal: true
        title: "Bestaande uitvoer"
        visible: backend.conflictVisible
        closePolicy: Popup.NoAutoClose
        anchors.centerIn: Overlay.overlay
        width: Math.min(root.width - 80, 600)
        padding: 24
        palette.window: Theme.surface
        palette.windowText: Theme.ink
        palette.base: Theme.inputBg
        palette.text: Theme.ink
        palette.button: Theme.inputBg
        palette.buttonText: Theme.ink
        palette.mid: Theme.border
        palette.dark: Theme.borderStrong
        palette.highlight: Theme.accent
        palette.highlightedText: Theme.onAccent
        header: Label {
            text: conflictDialog.title
            visible: conflictDialog.title.length > 0
            color: Theme.inkSoft
            font.pixelSize: 14
            font.bold: true
            padding: 12
            leftPadding: 24
            topPadding: 16
            bottomPadding: 0
            elide: Label.ElideRight
            background: Rectangle {
                color: "transparent"
            }
        }
        background: Rectangle {
            color: Theme.surface
            radius: 14
            border.color: Theme.borderStrong
            border.width: 1
        }
        contentItem: ColumnLayout {
            spacing: 14
            Label {
                text: "Bestaande uitvoer gevonden"
                color: Theme.ink
                font.pixelSize: 21
                font.bold: true
                Layout.fillWidth: true
            }
            Label {
                text: backend.conflictMessage
                color: Theme.ink
                font.pixelSize: 15
                wrapMode: Text.Wrap
                Layout.fillWidth: true
                Accessible.name: backend.conflictMessage
            }
            Label {
                text: "Overschrijven verwijdert de bestaande boekmap en het ZIP-archief. Kies 'Unieke naam' om niets te verliezen."
                color: Theme.muted
                font.pixelSize: 13
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 6
                spacing: 10
                Item { Layout.fillWidth: true }
                ActionButton {
                    id: cancelConflictButton
                    text: "Annuleren"
                    onClicked: backend.cancelConflict()
                    Accessible.name: "Annuleren; er wordt niets overschreven"
                }
                ActionButton {
                    id: uniqueConflictButton
                    text: "Unieke naam"
                    primary: true
                    onClicked: backend.confirmUnique()
                    Accessible.name: "Unieke naam gebruiken"
                }
                ActionButton {
                    text: "Overschrijven"
                    danger: true
                    onClicked: backend.confirmOverwrite()
                    Accessible.name: "Bestaande uitvoer overschrijven"
                }
            }
        }
        onOpened: {
            cancelConflictButton.forceActiveFocus();
        }
    }

    // ------------------------------------------------------------------
    // Verbindingen met de backend
    // ------------------------------------------------------------------

    Connections {
        target: backend
        function onFilesJsonChanged() { root.reloadFiles(); }
        function onSectionsJsonChanged() { root.reloadSections(); }

        function onTitleChanged() { root.syncTextField(titleField, backend.title); }
        function onCreatorChanged() { root.syncTextField(creatorField, backend.creator); }
        function onNarratorChanged() { root.syncTextField(narratorField, backend.narrator); }
        function onLanguageChanged() { root.syncTextField(languageField, backend.language); }
        function onPublisherChanged() { root.syncTextField(publisherField, backend.publisher); }
        function onDateChanged() { root.syncTextField(dateField, backend.date); }
        function onIdentifierChanged() { root.syncTextField(identifierField, backend.identifier); }
        function onDescriptionChanged() { root.syncTextArea(descriptionEdit, backend.description); }
        function onSubjectChanged() { root.syncTextField(subjectField, backend.subject); }
        function onRightsChanged() { root.syncTextField(rightsField, backend.rights); }
        function onSourceChanged() { root.syncTextField(sourceField, backend.source); }
        function onOutputDirChanged() { root.syncTextField(outputDirField, backend.outputDir); }
        function onLogTextChanged() {
            logArea.cursorPosition = logArea.length;
        }
    }

    // ------------------------------------------------------------------
    // Sneltoetsen
    // ------------------------------------------------------------------

    Shortcut {
        sequences: [StandardKey.Open]
        enabled: !backend.busy && !backend.hasResult
        onActivated: fileDialog.open()
    }
    Shortcut {
        sequences: ["Ctrl+Return", "Ctrl+Enter"]
        enabled: !backend.busy && backend.hasSections && backend.toolsOk && !backend.hasResult
        onActivated: backend.requestConvert()
    }

    // ------------------------------------------------------------------
    // DropArea voor slepen-en-neerzetten
    // ------------------------------------------------------------------

    DropArea {
        id: dropArea
        anchors.fill: parent
        enabled: !backend.busy && !backend.hasResult
        onDropped: function(drop) {
            if (drop.hasUrls) {
                backend.addUrls(root.collectUrlStrings(drop.urls));
                drop.accept(Qt.CopyAction);
            }
        }
        Rectangle {
            anchors.fill: parent
            z: 200
            visible: dropArea.containsDrag
            color: Theme.dropOverlay
            border.color: Theme.accent
            border.width: 4
            radius: 8
            Label {
                anchors.centerIn: parent
                text: "Sleep audiobestanden of mappen hierheen"
                color: Theme.dropText
                font.pixelSize: 24
                font.bold: true
            }
        }
    }

    // ------------------------------------------------------------------
    // Hoofdindeling
    // ------------------------------------------------------------------

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Header
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 82
            color: Theme.headerBg
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: Theme.headerBorder
                Accessible.ignored: true
            }
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 24
                anchors.rightMargin: 24
                spacing: 14
                Rectangle {
                    Layout.preferredWidth: 46
                    Layout.preferredHeight: 46
                    radius: 12
                    color: Theme.logoBg
                    Label {
                        anchors.centerIn: parent
                        text: "D"
                        color: Theme.headerFg
                        font.pixelSize: 28
                        font.bold: true
                        Accessible.ignored: true
                    }
                    Accessible.name: "Daisyfier-logo"
                    Accessible.role: Accessible.Graphic
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Label {
                        text: "Daisyfier"
                        color: Theme.headerFg
                        font.pixelSize: 26
                        font.bold: true
                        Accessible.role: Accessible.Heading
                    }
                    Label {
                        text: "Audioboeken omzetten naar DAISY 2.02 (audioNcc)"
                        color: Theme.headerSubtle
                        font.pixelSize: 14
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
                RowLayout {
                    spacing: 8
                    Label {
                        text: "Thema"
                        color: Theme.headerSubtle
                        font.pixelSize: 13
                        Accessible.ignored: true
                    }
                    AppComboBox {
                        id: themeCombo
                        Layout.preferredWidth: 150
                        implicitHeight: 38
                        model: root.themeModel
                        textRole: "text"
                        valueRole: "value"
                        currentIndex: backend.theme === "licht" ? 1 : (backend.theme === "donker" ? 2 : 0)
                        onActivated: function(index) {
                            backend.theme = root.themeModel[index].value;
                            backend.saveConfig();
                        }
                        Accessible.name: "Thema"
                        Accessible.description: "Kies licht, donker of volg het systeemthema"
                    }
                }
                Label {
                    text: backend.appVersion
                    color: Theme.headerSubtle
                    font.pixelSize: 13
                    Accessible.name: "Versie " + backend.appVersion
                }
            }
        }

        // Toolwaarschuwing
        Rectangle {
            visible: !backend.toolsOk
            Layout.fillWidth: true
            implicitHeight: toolsRow.implicitHeight + 24
            color: Theme.warningBg
            border.color: Theme.warningBorder
            border.width: 1
            RowLayout {
                id: toolsRow
                anchors.fill: parent
                anchors.leftMargin: 24
                anchors.rightMargin: 24
                anchors.topMargin: 12
                anchors.bottomMargin: 12
                spacing: 12
                Label {
                    text: "!"
                    color: Theme.warningFg
                    font.pixelSize: 24
                    font.bold: true
                    Accessible.ignored: true
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Label {
                        text: "Benodigde programma's ontbreken of zijn onvolledig"
                        color: Theme.warningFg
                        font.pixelSize: 15
                        font.bold: true
                    }
                    Label {
                        text: backend.toolsMessage
                        color: Theme.warningFg
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        Accessible.name: "Toolstatus: " + backend.toolsMessage
                    }
                }
                ActionButton {
                    text: "Opnieuw controleren"
                    onClicked: backend.recheckTools()
                    Accessible.name: "Beschikbaarheid van ffmpeg opnieuw controleren"
                }
            }
        }

        // Foutbalk
        Rectangle {
            visible: backend.lastError.length > 0
            Layout.fillWidth: true
            implicitHeight: errorRow.implicitHeight + 24
            color: Theme.errorBg
            border.color: Theme.errorBorder
            border.width: 1
            RowLayout {
                id: errorRow
                anchors.fill: parent
                anchors.leftMargin: 24
                anchors.rightMargin: 24
                anchors.topMargin: 12
                anchors.bottomMargin: 12
                spacing: 12
                Label {
                    text: "⚠"
                    color: Theme.errorFg
                    font.pixelSize: 22
                    Accessible.ignored: true
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Label {
                        text: "Er is iets misgegaan"
                        color: Theme.errorFg
                        font.pixelSize: 15
                        font.bold: true
                    }
                    Label {
                        text: backend.lastError
                        color: Theme.errorText
                        font.pixelSize: 14
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        Accessible.name: "Foutmelding: " + backend.lastError
                    }
                }
                ActionButton {
                    text: "Sluiten"
                    onClicked: backend.clearError()
                    Accessible.name: "Foutmelding sluiten"
                }
            }
        }

        // Inhoud: setup of afronding
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // ==========================================================
            // Setup-weergave
            // ==========================================================
            ScrollView {
                id: setupScroll
                anchors.fill: parent
                visible: !backend.hasResult
                clip: true
                contentWidth: availableWidth
                ScrollBar.horizontal: AppScrollBar {
                    policy: ScrollBar.AlwaysOff
                    parent: setupScroll
                    x: setupScroll.leftPadding
                    y: setupScroll.height - height
                    width: setupScroll.availableWidth
                }
                ScrollBar.vertical: AppScrollBar {
                    policy: ScrollBar.AsNeeded
                    parent: setupScroll
                    x: setupScroll.mirrored ? 0 : setupScroll.width - width
                    y: setupScroll.topPadding
                    height: setupScroll.availableHeight
                }

                Item {
                    width: setupScroll.availableWidth
                    implicitHeight: setupColumn.implicitHeight + 48

                    ColumnLayout {
                        id: setupColumn
                        x: 24
                        y: 20
                        width: Math.max(setupScroll.availableWidth - 48, 880)
                        spacing: 16

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 16
                            Layout.alignment: Qt.AlignTop

                            // ---------------- Linkerkolom ----------------
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 680
                                Layout.minimumWidth: 480
                                Layout.alignment: Qt.AlignTop
                                spacing: 16

                                // Bestanden
                                Panel {
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Label {
                                            text: "Bestanden"
                                            color: Theme.ink
                                            font.pixelSize: 21
                                            font.bold: true
                                            Accessible.role: Accessible.Heading
                                        }
                                        Rectangle {
                                            visible: root.filesModel.length > 0
                                            implicitWidth: countLabel.implicitWidth + 16
                                            implicitHeight: 24
                                            radius: 12
                                            color: Theme.accentBg
                                            Label {
                                                id: countLabel
                                                anchors.centerIn: parent
                                                text: String(root.filesModel.length)
                                                color: Theme.accentDark
                                                font.pixelSize: 12
                                                font.bold: true
                                            }
                                        }
                                        Item { Layout.fillWidth: true }
                                        Label {
                                            visible: root.filesModel.length > 0
                                            text: "Totaal " + backend.totalDurationText
                                            color: Theme.muted
                                            font.pixelSize: 13
                                        }
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 10
                                        ActionButton {
                                            text: "Bestanden toevoegen"
                                            primary: true
                                            enabled: !backend.busy
                                            onClicked: fileDialog.open()
                                            Accessible.name: "Audiobestanden toevoegen"
                                            Accessible.description: "Opent een dialoogvenster om een of meer audiobestanden te kiezen"
                                        }
                                        ActionButton {
                                            text: "Map toevoegen"
                                            enabled: !backend.busy
                                            onClicked: inputFolderDialog.open()
                                            Accessible.name: "Map met audiobestanden toevoegen"
                                        }
                                        Item { Layout.fillWidth: true }
                                        ActionButton {
                                            text: "Wissen"
                                            danger: true
                                            enabled: !backend.busy && backend.hasSections
                                            onClicked: backend.clearFiles()
                                            Accessible.name: "Alle bestanden en secties wissen"
                                        }
                                    }

                                    Label {
                                        text: "Sleep audiobestanden, mappen of .m3u-playlists hierheen, of voeg ze toe met de knoppen. Ondersteund: mp3, m4b, m4a, mp4, aac, flac, ogg, opus, wav, wma, mkv en meer."
                                        color: Theme.muted
                                        font.pixelSize: 13
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }

                                    Rectangle {
                                        visible: root.filesModel.length === 0
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 72
                                        color: Theme.surfaceSoft
                                        radius: 8
                                        border.color: Theme.border
                                        border.width: 1
                                        Label {
                                            anchors.centerIn: parent
                                            width: parent.width - 32
                                            horizontalAlignment: Text.AlignHCenter
                                            wrapMode: Text.Wrap
                                            text: (backend.busy && backend.analyzing)
                                                  ? "Bestanden worden geanalyseerd..."
                                                  : "Nog geen bestanden toegevoegd"
                                            color: Theme.muted
                                            font.pixelSize: 14
                                        }
                                    }

                                    ListView {
                                        id: filesList
                                        visible: count > 0
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: Math.min(contentHeight, 150)
                                        clip: true
                                        model: root.filesModel
                                        boundsBehavior: Flickable.StopAtBounds
                                        ScrollBar.vertical: AppScrollBar { policy: ScrollBar.AsNeeded }
                                        delegate: Rectangle {
                                            required property var modelData
                                            required property int index
                                            width: filesList.width
                                            height: 48
                                            color: index % 2 === 0 ? Theme.surface : Theme.surfaceSoft
                                            radius: 6
                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 10
                                                anchors.rightMargin: 10
                                                spacing: 10
                                                Label {
                                                    text: "♪"
                                                    color: Theme.accent
                                                    font.pixelSize: 18
                                                    Accessible.ignored: true
                                                }
                                                ColumnLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 1
                                                    Label {
                                                        text: modelData.name
                                                        color: Theme.ink
                                                        font.pixelSize: 14
                                                        font.bold: true
                                                        elide: Text.ElideRight
                                                        Layout.fillWidth: true
                                                        Accessible.name: "Bestand " + modelData.name
                                                    }
                                                    Label {
                                                        text: modelData.path
                                                        color: Theme.muted
                                                        font.pixelSize: 12
                                                        elide: Text.ElideMiddle
                                                        Layout.fillWidth: true
                                                        Accessible.ignored: true
                                                    }
                                                }
                                                Label {
                                                    text: modelData.count + (modelData.count === 1 ? " sectie" : " secties")
                                                    color: Theme.accentDark
                                                    font.pixelSize: 12
                                                    font.bold: true
                                                }
                                                Label {
                                                    text: modelData.durationText
                                                    color: Theme.muted
                                                    font.pixelSize: 12
                                                    Layout.preferredWidth: 72
                                                    horizontalAlignment: Text.AlignRight
                                                }
                                            }
                                        }
                                    }
                                }

                                // Hoofdstukken / secties
                                Panel {
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Label {
                                            text: "Hoofdstukken / secties"
                                            color: Theme.ink
                                            font.pixelSize: 21
                                            font.bold: true
                                            Accessible.role: Accessible.Heading
                                        }
                                        Rectangle {
                                            visible: backend.hasSections
                                            implicitWidth: sectionCountLabel.implicitWidth + 16
                                            implicitHeight: 24
                                            radius: 12
                                            color: Theme.accentBg
                                            Label {
                                                id: sectionCountLabel
                                                anchors.centerIn: parent
                                                text: String(backend.sectionCount)
                                                color: Theme.accentDark
                                                font.pixelSize: 12
                                                font.bold: true
                                            }
                                        }
                                    }
                                    Label {
                                        text: "Elke sectie wordt één DAISY-hoofdstuk met eigen SMIL- en MP3-bestand. Bewerk titels direct; wijzig de volgorde met de pijlen."
                                        color: Theme.muted
                                        font.pixelSize: 13
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                    Rectangle {
                                        visible: !backend.hasSections
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 86
                                        color: Theme.surfaceSoft
                                        radius: 8
                                        border.color: Theme.border
                                        border.width: 1
                                        Label {
                                            anchors.centerIn: parent
                                            width: parent.width - 32
                                            horizontalAlignment: Text.AlignHCenter
                                            wrapMode: Text.Wrap
                                            text: "Voeg audiobestanden of een map toe. Ingebedde hoofdstukken (zoals in m4b) worden automatisch als secties overgenomen."
                                            color: Theme.muted
                                            font.pixelSize: 14
                                        }
                                    }
                                    ListView {
                                        id: sectionsList
                                        visible: backend.hasSections
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: Math.min(contentHeight, 430)
                                        clip: true
                                        model: root.sectionsModel
                                        spacing: 6
                                        boundsBehavior: Flickable.StopAtBounds
                                        ScrollBar.vertical: AppScrollBar { policy: ScrollBar.AsNeeded }
                                        delegate: Rectangle {
                                            id: sectionRow
                                            required property var modelData
                                            required property int index
                                            width: sectionsList.width
                                            height: 76
                                            color: Theme.surfaceSoft
                                            radius: 8
                                            border.color: Theme.borderSoft
                                            border.width: 1
                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.margins: 8
                                                spacing: 8
                                                Rectangle {
                                                    Layout.preferredWidth: 36
                                                    Layout.preferredHeight: 36
                                                    radius: 18
                                                    color: Theme.accentBg
                                                    Label {
                                                        anchors.centerIn: parent
                                                        text: (modelData.index + 1) < 10 ? "0" + (modelData.index + 1) : String(modelData.index + 1)
                                                        color: Theme.accentDark
                                                        font.pixelSize: 13
                                                        font.bold: true
                                                        Accessible.ignored: true
                                                    }
                                                }
                                                ColumnLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 2
                                                    AppTextField {
                                                        id: sectionTitleField
                                                        Layout.fillWidth: true
                                                        implicitHeight: 34
                                                        text: modelData.title
                                                        enabled: !backend.busy
                                                        font.pixelSize: 14
                                                        font.bold: true
                                                        topPadding: 3
                                                        bottomPadding: 3
                                                        Accessible.name: "Titel van sectie " + (modelData.index + 1)
                                                        onEditingFinished: backend.renameSection(modelData.index, text)
                                                        onAccepted: backend.renameSection(modelData.index, text)
                                                        Keys.onEscapePressed: function(event) {
                                                            text = modelData.title;
                                                            focus = false;
                                                            event.accepted = true;
                                                        }
                                                    }
                                                    RowLayout {
                                                        spacing: 6
                                                        Label {
                                                            text: "Duur " + modelData.durationText
                                                            color: Theme.muted
                                                            font.pixelSize: 12
                                                        }
                                                        Label {
                                                            text: "·"
                                                            color: Theme.muted
                                                            font.pixelSize: 12
                                                            Accessible.ignored: true
                                                        }
                                                        Label {
                                                            text: modelData.sourceName
                                                            color: Theme.muted
                                                            font.pixelSize: 12
                                                            elide: Text.ElideMiddle
                                                            Layout.fillWidth: true
                                                            Accessible.name: "Bron: " + modelData.sourcePath
                                                        }
                                                    }
                                                }
                                                ActionButton {
                                                    id: moveUpButton
                                                    text: "↑"
                                                    enabled: !backend.busy && index > 0
                                                    implicitWidth: 40
                                                    implicitHeight: 40
                                                    padding: 4
                                                    leftPadding: 4
                                                    rightPadding: 4
                                                    onClicked: backend.moveSection(modelData.index, -1)
                                                    Accessible.name: "Sectie " + (modelData.index + 1) + " omhoog verplaatsen"
                                                    AppToolTip {
                                                        visible: moveUpButton.hovered
                                                        text: "Omhoog verplaatsen"
                                                    }
                                                }
                                                ActionButton {
                                                    id: moveDownButton
                                                    text: "↓"
                                                    enabled: !backend.busy && index < root.sectionsModel.length - 1
                                                    implicitWidth: 40
                                                    implicitHeight: 40
                                                    padding: 4
                                                    leftPadding: 4
                                                    rightPadding: 4
                                                    onClicked: backend.moveSection(modelData.index, 1)
                                                    Accessible.name: "Sectie " + (modelData.index + 1) + " omlaag verplaatsen"
                                                    AppToolTip {
                                                        visible: moveDownButton.hovered
                                                        text: "Omlaag verplaatsen"
                                                    }
                                                }
                                                ActionButton {
                                                    id: removeSectionButton
                                                    text: "✕"
                                                    danger: true
                                                    enabled: !backend.busy
                                                    implicitWidth: 40
                                                    implicitHeight: 40
                                                    padding: 4
                                                    leftPadding: 4
                                                    rightPadding: 4
                                                    onClicked: backend.removeSection(modelData.index)
                                                    Accessible.name: "Sectie " + (modelData.index + 1) + " verwijderen"
                                                    AppToolTip {
                                                        visible: removeSectionButton.hovered
                                                        text: "Sectie verwijderen"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // ---------------- Rechterkolom ----------------
                            ColumnLayout {
                                Layout.preferredWidth: 420
                                Layout.minimumWidth: 360
                                Layout.maximumWidth: 460
                                Layout.alignment: Qt.AlignTop
                                spacing: 16

                                // Boekgegevens
                                Panel {
                                    spacing: 10
                                    Label {
                                        text: "Boekgegevens"
                                        color: Theme.ink
                                        font.pixelSize: 21
                                        font.bold: true
                                        Accessible.role: Accessible.Heading
                                    }
                                    Label {
                                        text: "Velden met * zijn verplicht. Gegevens worden zoveel mogelijk uit de tags van je bestanden gehaald."
                                        color: Theme.muted
                                        font.pixelSize: 12
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }

                                    FieldLabel { text: "Titel *" }
                                    AppTextField {
                                        id: titleField
                                        Layout.fillWidth: true
                                        text: backend.title
                                        enabled: !backend.busy
                                        placeholderText: "Titel van het boek"
                                        onTextEdited: backend.title = text
                                        Accessible.name: "Boektitel (verplicht)"
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 10
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 3
                                            FieldLabel { text: "Auteur" }
                                            AppTextField {
                                                id: creatorField
                                                Layout.fillWidth: true
                                                text: backend.creator
                                                enabled: !backend.busy
                                                placeholderText: "Auteur"
                                                onTextEdited: backend.creator = text
                                                Accessible.name: "Auteur"
                                            }
                                        }
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 3
                                            FieldLabel { text: "Verteller" }
                                            AppTextField {
                                                id: narratorField
                                                Layout.fillWidth: true
                                                text: backend.narrator
                                                enabled: !backend.busy
                                                placeholderText: "Verteller"
                                                onTextEdited: backend.narrator = text
                                                Accessible.name: "Verteller"
                                            }
                                        }
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 10
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            Layout.preferredWidth: 120
                                            spacing: 3
                                            FieldLabel { text: "Taal *" }
                                            AppTextField {
                                                id: languageField
                                                Layout.fillWidth: true
                                                text: backend.language
                                                enabled: !backend.busy
                                                placeholderText: "nl"
                                                onTextEdited: backend.language = text
                                                Accessible.name: "Taalcode (verplicht), bijvoorbeeld nl"
                                            }
                                        }
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            Layout.preferredWidth: 250
                                            spacing: 3
                                            FieldLabel { text: "Uitgever *" }
                                            AppTextField {
                                                id: publisherField
                                                Layout.fillWidth: true
                                                text: backend.publisher
                                                enabled: !backend.busy
                                                placeholderText: "Uitgever"
                                                onTextEdited: backend.publisher = text
                                                Accessible.name: "Uitgever (verplicht)"
                                            }
                                        }
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 10
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 3
                                            FieldLabel { text: "Datum *" }
                                            AppTextField {
                                                id: dateField
                                                Layout.fillWidth: true
                                                text: backend.date
                                                enabled: !backend.busy
                                                placeholderText: "JJJJ-MM-DD"
                                                onTextEdited: backend.date = text
                                                Accessible.name: "Datum (verplicht), formaat jaar-maand-dag"
                                            }
                                        }
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 3
                                            FieldLabel { text: "Identifier *" }
                                            AppTextField {
                                                id: identifierField
                                                Layout.fillWidth: true
                                                text: backend.identifier
                                                enabled: !backend.busy
                                                font.pixelSize: 12
                                                placeholderText: "urn:uuid:..."
                                                onTextEdited: backend.identifier = text
                                                Accessible.name: "Identifier (verplicht)"
                                            }
                                        }
                                    }

                                    ActionButton {
                                        text: root.showMore ? "Minder gegevens" : "Meer gegevens (omschrijving, rechten, bron)"
                                        enabled: !backend.busy
                                        Layout.fillWidth: true
                                        onClicked: root.showMore = !root.showMore
                                        Accessible.name: root.showMore ? "Minder boekgegevens tonen" : "Meer boekgegevens tonen"
                                        Accessible.description: "Toont optionele velden zoals omschrijving, rechten, onderwerp en bron"
                                    }

                                    ColumnLayout {
                                        visible: root.showMore
                                        Layout.fillWidth: true
                                        spacing: 8

                                        FieldLabel { text: "Omschrijving" }
                                        Rectangle {
                                            Layout.fillWidth: true
                                            implicitHeight: 92
                                            radius: 8
                                            color: backend.busy ? Theme.surfaceMuted : Theme.inputBg
                                            border.width: descriptionEdit.activeFocus ? 2 : 1
                                            border.color: descriptionEdit.activeFocus ? Theme.accent : Theme.inputBorder
                                            Label {
                                                visible: descriptionEdit.text.length === 0
                                                anchors.fill: parent
                                                anchors.margins: 10
                                                text: "Korte omschrijving van het boek"
                                                color: Theme.placeholder
                                                font.pixelSize: 14
                                                wrapMode: Text.Wrap
                                                Accessible.ignored: true
                                            }
                                            TextEdit {
                                                id: descriptionEdit
                                                anchors.fill: parent
                                                anchors.margins: 10
                                                text: backend.description
                                                enabled: !backend.busy
                                                color: Theme.ink
                                                selectionColor: Theme.accent
                                                selectedTextColor: Theme.onAccent
                                                font.pixelSize: 14
                                                wrapMode: TextEdit.Wrap
                                                selectByMouse: true
                                                activeFocusOnTab: true
                                                clip: true
                                                onTextChanged: {
                                                    if (activeFocus && text !== backend.description) {
                                                        backend.description = text;
                                                    }
                                                }
                                                Accessible.name: "Omschrijving"
                                            }
                                        }

                                        FieldLabel { text: "Onderwerp / genre" }
                                        AppTextField {
                                            id: subjectField
                                            Layout.fillWidth: true
                                            text: backend.subject
                                            enabled: !backend.busy
                                            onTextEdited: backend.subject = text
                                            Accessible.name: "Onderwerp of genre"
                                        }

                                        FieldLabel { text: "Rechten" }
                                        AppTextField {
                                            id: rightsField
                                            Layout.fillWidth: true
                                            text: backend.rights
                                            enabled: !backend.busy
                                            onTextEdited: backend.rights = text
                                            Accessible.name: "Rechten"
                                        }

                                        FieldLabel { text: "Bron / ISBN" }
                                        AppTextField {
                                            id: sourceField
                                            Layout.fillWidth: true
                                            text: backend.source
                                            enabled: !backend.busy
                                            onTextEdited: backend.source = text
                                            Accessible.name: "Bron of ISBN"
                                        }
                                    }
                                }

                                // Uitvoer
                                Panel {
                                    spacing: 10
                                    Label {
                                        text: "Uitvoer"
                                        color: Theme.ink
                                        font.pixelSize: 21
                                        font.bold: true
                                        Accessible.role: Accessible.Heading
                                    }
                                    FieldLabel { text: "Doelmap" }
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        AppTextField {
                                            id: outputDirField
                                            Layout.fillWidth: true
                                            text: backend.outputDir
                                            enabled: !backend.busy
                                            onTextEdited: backend.outputDir = text
                                            onEditingFinished: backend.saveConfig()
                                            Accessible.name: "Doelmap voor het DAISY-boek"
                                        }
                                        ActionButton {
                                            text: "Kies map..."
                                            enabled: !backend.busy
                                            onClicked: outputFolderDialog.open()
                                            Accessible.name: "Doelmap kiezen"
                                        }
                                    }
                                    Label {
                                        text: backend.destinationPreview
                                        color: Theme.muted
                                        font.pixelSize: 12
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                        Accessible.name: "Verwachte uitvoerlocatie: " + backend.destinationPreview
                                    }

                                    FieldLabel { text: "Kwaliteitspreset" }
                                    AppComboBox {
                                        id: presetCombo
                                        Layout.fillWidth: true
                                        implicitHeight: 42
                                        enabled: !backend.busy
                                        model: root.presetModel
                                        textRole: "text"
                                        valueRole: "value"
                                        currentIndex: backend.preset === "muziek" ? 1 : (backend.preset === "aangepast" ? 2 : 0)
                                        onActivated: function(index) {
                                            backend.preset = root.presetModel[index].value;
                                            backend.saveConfig();
                                        }
                                        Accessible.name: "Kwaliteitspreset"
                                        Accessible.description: "Spraak: mono 44,1 kHz 64 kbps; Muziek: stereo 44,1 kHz 128 kbps; of aangepast"
                                    }

                                    ColumnLayout {
                                        visible: backend.preset === "aangepast"
                                        Layout.fillWidth: true
                                        spacing: 8

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            FieldLabel {
                                                text: "Kanalen"
                                                Layout.preferredWidth: 150
                                            }
                                            AppComboBox {
                                                Layout.fillWidth: true
                                                implicitHeight: 40
                                                enabled: !backend.busy
                                                model: ["Mono (1 kanaal)", "Stereo (2 kanalen)"]
                                                currentIndex: backend.customChannels === 2 ? 1 : 0
                                                onActivated: function(index) {
                                                    backend.customChannels = index + 1;
                                                    backend.saveConfig();
                                                }
                                                Accessible.name: "Aantal kanalen"
                                            }
                                        }
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            FieldLabel {
                                                text: "Frequentie"
                                                Layout.preferredWidth: 150
                                            }
                                            AppComboBox {
                                                Layout.fillWidth: true
                                                implicitHeight: 40
                                                enabled: !backend.busy
                                                model: ["22.050 Hz", "44.100 Hz"]
                                                currentIndex: backend.customSampleRate === 22050 ? 0 : 1
                                                onActivated: function(index) {
                                                    backend.customSampleRate = index === 0 ? 22050 : 44100;
                                                    backend.saveConfig();
                                                }
                                                Accessible.name: "Bemonsteringsfrequentie"
                                            }
                                        }
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            FieldLabel {
                                                text: "Bitrate (kbps)"
                                                Layout.preferredWidth: 150
                                            }
                                            AppSpinBox {
                                                id: bitrateSpin
                                                Layout.fillWidth: true
                                                implicitHeight: 40
                                                enabled: !backend.busy
                                                from: 16
                                                to: 320
                                                stepSize: 8
                                                editable: true
                                                value: backend.customBitrate
                                                onValueModified: {
                                                    backend.customBitrate = value;
                                                    backend.saveConfig();
                                                }
                                                Accessible.name: "Bitrate in kilobits per seconde"
                                            }
                                        }
                                    }

                                    AppCheckBox {
                                        id: zipCheck
                                        text: "Ook een ZIP-archief maken"
                                        checked: backend.createZip
                                        enabled: !backend.busy
                                        onToggled: {
                                            if (backend.createZip !== checked) {
                                                backend.createZip = checked;
                                                backend.saveConfig();
                                            }
                                        }
                                        Accessible.name: "Ook een ZIP-archief maken"
                                        Accessible.description: "Verpakt de inhoud van de boekmap in een ZIP-bestand met ncc.html bovenaan"
                                    }

                                    Rectangle {
                                        Layout.fillWidth: true
                                        implicitHeight: summaryColumn.implicitHeight + 20
                                        color: Theme.surfaceSoft
                                        radius: 8
                                        border.color: Theme.borderSoft
                                        border.width: 1
                                        ColumnLayout {
                                            id: summaryColumn
                                            x: 10
                                            y: 10
                                            width: parent.width - 20
                                            spacing: 4
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Label { text: "Totale duur"; color: Theme.muted; font.pixelSize: 13 }
                                                Item { Layout.fillWidth: true }
                                                Label { text: backend.totalDurationText; color: Theme.ink; font.pixelSize: 13; font.bold: true }
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Label { text: "Geschatte grootte"; color: Theme.muted; font.pixelSize: 13 }
                                                Item { Layout.fillWidth: true }
                                                Label { text: backend.estimatedSizeText; color: Theme.ink; font.pixelSize: 13; font.bold: true }
                                            }
                                            Label {
                                                text: "Bestandsnaam: " + backend.slugPreview
                                                color: Theme.muted
                                                font.pixelSize: 12
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }
                                        }
                                    }

                                    ActionButton {
                                        id: convertButton
                                        text: backend.busy ? "Bezig..." : "Omzetten naar DAISY"
                                        primary: true
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 52
                                        font.pixelSize: 16
                                        enabled: !backend.busy && backend.hasSections && backend.toolsOk
                                        onClicked: backend.requestConvert()
                                        Accessible.name: "Omzetten naar DAISY 2.02"
                                        Accessible.description: backend.hasSections
                                                              ? "Start de conversie van " + backend.sectionCount + " secties"
                                                              : "Voeg eerst bestanden toe voordat je kunt omzetten"
                                    }
                                }
                            }
                        }

                        // Voortgang en log
                        Panel {
                            spacing: 10
                            RowLayout {
                                Layout.fillWidth: true
                                Label {
                                    text: "Voortgang en log"
                                    color: Theme.ink
                                    font.pixelSize: 21
                                    font.bold: true
                                    Accessible.role: Accessible.Heading
                                }
                                Item { Layout.fillWidth: true }
                                Label {
                                    text: backend.phase
                                    color: Theme.accentDark
                                    font.pixelSize: 14
                                    font.bold: true
                                    Accessible.name: "Huidige fase: " + backend.phase
                                }
                            }
                            Label {
                                text: backend.statusMessage
                                color: Theme.ink
                                font.pixelSize: 14
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                                Accessible.name: backend.statusMessage
                            }
                            ProgressBar {
                                id: progressBar
                                Layout.fillWidth: true
                                implicitHeight: 12
                                visible: backend.busy || backend.converting
                                from: 0
                                to: 1
                                value: backend.progress
                                background: Rectangle {
                                    color: Theme.progressTrack
                                    radius: 6
                                }
                                contentItem: Item {
                                    Rectangle {
                                        width: Math.max(progressBar.visualPosition * parent.width, progressBar.value > 0 ? 12 : 0)
                                        height: parent.height
                                        radius: 6
                                        color: Theme.progressFill
                                    }
                                }
                                Accessible.name: "Voortgangsbalk"
                                Accessible.description: Math.round(backend.progress * 100) + " procent voltooid"
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                Label {
                                    text: backend.sectionProgressText
                                    visible: backend.sectionProgressText.length > 0
                                    color: Theme.muted
                                    font.pixelSize: 13
                                }
                                Item { Layout.fillWidth: true }
                                Label {
                                    visible: backend.busy
                                    text: Math.round(backend.progress * 100) + " %"
                                    color: Theme.muted
                                    font.pixelSize: 13
                                }
                                ActionButton {
                                    text: "Annuleren"
                                    danger: true
                                    visible: backend.busy
                                    enabled: backend.busy
                                    onClicked: backend.cancelOperation()
                                    Accessible.name: "Lopende bewerking annuleren"
                                }
                            }
                            Label {
                                text: "Log"
                                color: Theme.inkSoft
                                font.pixelSize: 13
                                font.bold: true
                            }
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 150
                                color: Theme.logBg
                                radius: 8
                                border.color: Theme.logBorder
                                border.width: 1
                                ScrollView {
                                    id: logScroll
                                    anchors.fill: parent
                                    anchors.margins: 4
                                    clip: true
                                    ScrollBar.horizontal: AppScrollBar {
                                        policy: ScrollBar.AsNeeded
                                        parent: logScroll
                                        x: logScroll.leftPadding
                                        y: logScroll.height - height
                                        width: logScroll.availableWidth
                                    }
                                    ScrollBar.vertical: AppScrollBar {
                                        policy: ScrollBar.AsNeeded
                                        parent: logScroll
                                        x: logScroll.mirrored ? 0 : logScroll.width - width
                                        y: logScroll.topPadding
                                        height: logScroll.availableHeight
                                    }
                                    TextEdit {
                                        id: logArea
                                        width: logScroll.availableWidth
                                        text: backend.logText
                                        readOnly: true
                                        color: Theme.logFg
                                        selectionColor: Theme.logSelection
                                        selectedTextColor: Theme.logSelectedFg
                                        font.family: "monospace"
                                        font.pixelSize: 12
                                        wrapMode: TextEdit.Wrap
                                        selectByMouse: true
                                        leftPadding: 8
                                        rightPadding: 8
                                        topPadding: 6
                                        bottomPadding: 6
                                        onTextChanged: cursorPosition = length
                                        Accessible.name: "Logvenster met technische meldingen"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ==========================================================
            // Afrondingsweergave
            // ==========================================================
            ScrollView {
                id: doneScroll
                anchors.fill: parent
                visible: backend.hasResult
                clip: true
                contentWidth: availableWidth
                ScrollBar.horizontal: AppScrollBar {
                    policy: ScrollBar.AlwaysOff
                    parent: doneScroll
                    x: doneScroll.leftPadding
                    y: doneScroll.height - height
                    width: doneScroll.availableWidth
                }
                ScrollBar.vertical: AppScrollBar {
                    policy: ScrollBar.AsNeeded
                    parent: doneScroll
                    x: doneScroll.mirrored ? 0 : doneScroll.width - width
                    y: doneScroll.topPadding
                    height: doneScroll.availableHeight
                }

                Item {
                    width: doneScroll.availableWidth
                    implicitHeight: doneColumn.implicitHeight + 80

                    ColumnLayout {
                        id: doneColumn
                        width: Math.min(doneScroll.availableWidth - 48, 760)
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 40
                        spacing: 18

                        Rectangle {
                            Layout.alignment: Qt.AlignHCenter
                            width: 88
                            height: 88
                            radius: 44
                            color: Theme.successBg
                            Label {
                                anchors.centerIn: parent
                                text: "✓"
                                color: Theme.successFg
                                font.pixelSize: 48
                                font.bold: true
                                Accessible.ignored: true
                            }
                            Accessible.name: "Voltooid"
                            Accessible.role: Accessible.Graphic
                        }
                        Label {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            text: "Je DAISY-boek is klaar!"
                            color: Theme.ink
                            font.pixelSize: 30
                            font.bold: true
                            wrapMode: Text.Wrap
                            Accessible.role: Accessible.Heading
                        }
                        Label {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            text: backend.resultTitle
                            color: Theme.accentDark
                            font.pixelSize: 20
                            wrapMode: Text.Wrap
                            Accessible.name: "Boektitel: " + backend.resultTitle
                        }

                        Panel {
                            Label {
                                text: "Samenvatting"
                                color: Theme.ink
                                font.pixelSize: 16
                                font.bold: true
                            }
                            Label {
                                text: backend.resultSummary
                                color: Theme.inkSoft
                                font.pixelSize: 15
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                                Accessible.name: "Samenvatting: " + backend.resultSummary
                            }
                            Label {
                                text: "Boekmap"
                                color: Theme.muted
                                font.pixelSize: 12
                                font.bold: true
                                Layout.topMargin: 4
                            }
                            TextEdit {
                                text: backend.resultBookDir
                                readOnly: true
                                selectByMouse: true
                                wrapMode: TextEdit.WrapAnywhere
                                color: Theme.ink
                                font.pixelSize: 14
                                Layout.fillWidth: true
                                Accessible.name: "Pad naar de boekmap: " + backend.resultBookDir
                            }
                            Label {
                                visible: backend.resultZipPath.length > 0
                                text: "ZIP-archief"
                                color: Theme.muted
                                font.pixelSize: 12
                                font.bold: true
                                Layout.topMargin: 4
                            }
                            TextEdit {
                                visible: backend.resultZipPath.length > 0
                                text: backend.resultZipPath
                                readOnly: true
                                selectByMouse: true
                                wrapMode: TextEdit.WrapAnywhere
                                color: Theme.ink
                                font.pixelSize: 14
                                Layout.fillWidth: true
                                Accessible.name: "Pad naar het ZIP-archief: " + backend.resultZipPath
                            }
                        }

                        RowLayout {
                            Layout.alignment: Qt.AlignHCenter
                            spacing: 12
                            ActionButton {
                                id: openFolderButton
                                text: "Map openen"
                                primary: true
                                Layout.preferredHeight: 48
                                onClicked: backend.openFolder()
                                Accessible.name: "Boekmap openen"
                                Accessible.description: "Opent de map met het DAISY-boek in de bestandsbeheerder"
                            }
                            ActionButton {
                                text: "Nieuw boek"
                                Layout.preferredHeight: 48
                                onClicked: backend.newBook()
                                Accessible.name: "Nieuw boek beginnen"
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            text: "De boekmap bevat ncc.html, master.smil, title.smil en per hoofdstuk een SMIL- en MP3-bestand. Je kunt het boek direct openen in een DAISY-speler."
                            color: Theme.muted
                            font.pixelSize: 13
                            wrapMode: Text.Wrap
                        }
                    }
                }
            }
        }
    }

    // Sluit pas nadat een lopende bewerking netjes is geannuleerd en opgeruimd.
    onClosing: function(close) {
        if (backend.busy) {
            backend.cancelOperation();
            root.closeRequested = true;
            close.accepted = false;
        } else {
            close.accepted = true;
        }
    }

    Timer {
        id: closeTimer
        interval: 250
        repeat: true
        running: root.closeRequested
        onTriggered: {
            if (!backend.busy) {
                root.closeRequested = false;
                root.close();
            }
        }
    }

    // Pollt de achtergrondthread; gebeurtenissen worden op de Qt-hoofdthread verwerkt.
    Timer {
        interval: 80
        repeat: true
        running: true
        onTriggered: backend.pollEvents()
    }

    // Rooktestmodus: automatisch afsluiten of een volledige conversie uitvoeren.
    Timer {
        id: smokeLoadTimer
        interval: 1500
        repeat: false
        running: backend.smokeTest && backend.smokeInput.length === 0
        onTriggered: {
            console.log("SMOKE_LOAD_OK");
            Qt.exit(0);
        }
    }

    Timer {
        id: smokePoll
        interval: 200
        repeat: true
        running: backend.smokeTest && backend.smokeInput.length > 0
        onTriggered: root.smokeStep()
    }

    Timer {
        id: smokeTimeout
        interval: 60000
        repeat: false
        running: backend.smokeTest
        onTriggered: {
            console.log("SMOKE_TIMEOUT");
            Qt.exit(2);
        }
    }

    function smokeStep() {
        if (!backend.smokeTest) {
            return;
        }
        if (backend.lastError.length > 0 && !backend.busy) {
            console.log("SMOKE_ERROR " + backend.lastError);
            smokePoll.stop();
            smokeTimeout.stop();
            Qt.exit(1);
            return;
        }
        if (backend.hasResult) {
            console.log("SMOKE_OK " + backend.resultBookDir + " " + backend.resultZipPath);
            smokePoll.stop();
            smokeTimeout.stop();
            Qt.exit(0);
            return;
        }
        if (backend.conflictVisible) {
            backend.confirmUnique();
            return;
        }
        if (backend.busy) {
            return;
        }
        if (backend.smokeInput.length > 0 && !root.smokeAdded) {
            root.smokeAdded = true;
            if (backend.smokeOutput.length > 0) {
                backend.outputDir = backend.smokeOutput;
            }
            backend.addUrls([backend.smokeInput]);
            return;
        }
        if (root.smokeAdded && backend.hasSections && !root.smokeConvertStarted) {
            root.smokeConvertStarted = true;
            backend.requestConvert();
            return;
        }
    }
}
