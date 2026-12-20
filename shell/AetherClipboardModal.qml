pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

// Zero-Idle Glassmorphism Clipboard History Modal (Super + V) backed by cliphist + wl-copy.
// Lazy-mounted via Loader in shell.qml -> 0 FPS and 0 MB RSS/VRAM when closed.
PanelWindow {
    id: clipboardWindow

    signal closeRequested()

    property string searchQuery: ""
    property var entries: []
    property int selectedIndex: 0
    property bool toolUnavailable: false
    property bool entered: false

    readonly property var filteredEntries: {
        const q = clipboardWindow.searchQuery.trim().toLowerCase()
        const all = Array.isArray(clipboardWindow.entries) ? clipboardWindow.entries : []
        if (q.length === 0) {
            return all
        }
        const matches = []
        for (let i = 0; i < all.length; i++) {
            const item = all[i]
            if (String(item.preview || "").toLowerCase().indexOf(q) !== -1
                || String(item.imageMeta || "").toLowerCase().indexOf(q) !== -1) {
                matches.push(item)
            }
        }
        return matches
    }

    readonly property var selectedEntry: {
        const list = clipboardWindow.filteredEntries
        if (list.length === 0) {
            return null
        }
        const safe = Math.max(0, Math.min(list.length - 1, clipboardWindow.selectedIndex))
        return list[safe]
    }

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:clipboard"
    BackgroundEffect.blurRegion: Region {
        item: modalCard
        radius: AetherBridge.geometryRounding
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    onFilteredEntriesChanged: {
        if (clipboardWindow.selectedIndex >= clipboardWindow.filteredEntries.length) {
            clipboardWindow.selectedIndex = Math.max(0, clipboardWindow.filteredEntries.length - 1)
        }
    }

    Component.onCompleted: {
        clipboardWindow.entered = true
        searchField.focusInput()
        AetherBridge.requestPlaySound("overlay_open")
        listClipProc.running = true
    }

    Component.onDestruction: {
        clipboardWindow.releaseGpuResources()
    }

    function releaseGpuResources() {
        const win = modalCard.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function closeModal() {
        clipboardWindow.releaseGpuResources()
        clipboardWindow.closeRequested()
    }

    function parseCliphistOutput(rawText) {
        const lines = String(rawText || "").split("\n")
        const parsed = []
        for (let i = 0; i < lines.length && parsed.length < 40; i++) {
            const line = lines[i]
            if (!line || line.trim().length === 0) {
                continue
            }
            const tabIdx = line.indexOf("\t")
            const entryId = tabIdx >= 0 ? line.slice(0, tabIdx).trim() : String(i)
            const preview = tabIdx >= 0 ? line.slice(tabIdx + 1).trim() : line.trim()
            const isBinaryImage = /^\[\[\s*binary data\b/i.test(preview)
            const meta = isBinaryImage
                ? preview.replace(/^\[\[\s*binary data\s*/i, "").replace(/\s*\]\]$/, "").trim()
                : ""
            parsed.push({
                id: entryId,
                rawLine: line,
                preview: preview,
                isImage: isBinaryImage,
                imageMeta: meta
            })
        }
        clipboardWindow.entries = parsed
        clipboardWindow.selectedIndex = 0
    }

    function copyEntry(entry) {
        if (!entry || !entry.id) {
            return
        }
        copyClipProc.command = ["sh", "-c", "cliphist decode \"$1\" | wl-copy", "_", String(entry.id)]
        copyClipProc.running = true
        clipboardWindow.closeModal()
    }

    function deleteEntry(entry) {
        if (!entry || !entry.rawLine) {
            return
        }
        deleteClipProc.command = ["sh", "-c", "printf '%s\\n' \"$1\" | cliphist delete", "_", String(entry.rawLine)]
        deleteClipProc.running = true
        clipboardWindow.entries = clipboardWindow.entries.filter(function (item) {
            return item.id !== entry.id
        })
    }

    function wipeHistory() {
        wipeClipProc.running = true
        clipboardWindow.entries = []
        clipboardWindow.selectedIndex = 0
    }

    function handleNavigationKey(key) {
        const total = clipboardWindow.filteredEntries.length
        if (key === Qt.Key_Delete) {
            clipboardWindow.deleteEntry(clipboardWindow.selectedEntry)
            return
        }
        if (total === 0) {
            return
        }
        let next = clipboardWindow.selectedIndex
        if (key === Qt.Key_Down) {
            next = Math.min(total - 1, next + 1)
        } else if (key === Qt.Key_Up) {
            next = Math.max(0, next - 1)
        }
        clipboardWindow.selectedIndex = next
        clipListView.positionViewAtIndex(next, ListView.Contain)
    }

    // One-shot cliphist list executed ONLY when modal opens (0% CPU when closed).
    Process {
        id: listClipProc
        running: false
        command: ["cliphist", "list"]
        onExited: function (exitCode, _exitStatus) {
            if (exitCode !== 0) {
                clipboardWindow.toolUnavailable = true
            }
        }
        stdout: StdioCollector {
            onStreamFinished: {
                clipboardWindow.parseCliphistOutput(text)
            }
        }
    }

    Process {
        id: copyClipProc
        running: false
        command: ["true"]
    }

    Process {
        id: deleteClipProc
        running: false
        command: ["true"]
    }

    Process {
        id: wipeClipProc
        running: false
        command: ["cliphist", "wipe"]
    }

    // Translucent backdrop dismissing modal on outside click.
    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.44)
        focus: true

        Keys.onEscapePressed: clipboardWindow.closeModal()
        Keys.onDeletePressed: clipboardWindow.deleteEntry(clipboardWindow.selectedEntry)

        MouseArea {
            anchors.fill: parent
            onClicked: clipboardWindow.closeModal()
        }

        // Static SDF luminous modal halo (0 FPS idle).
        RectangularShadow {
            anchors.fill: modalCard
            radius: AetherBridge.geometryRounding
            blur: 28
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: clipboardWindow.entered ? 0.9 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        ClippingRectangle {
            id: modalCard
            anchors.centerIn: parent
            width: Math.min(parent.width - 56, 680)
            height: Math.min(parent.height - 72, 560)
            radius: AetherBridge.geometryRounding
            color: "transparent"
            contentUnderBorder: true
            border.width: 1
            border.color: AetherBridge.outlineHover
            opacity: clipboardWindow.entered ? 1.0 : 0.0
            scale: clipboardWindow.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: AetherBridge.glassSurfaceTop }
                    GradientStop { position: 1.0; color: AetherBridge.glassSurfaceBottom }
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.leftMargin: 20
                anchors.rightMargin: 20
                anchors.topMargin: 1
                height: 1
                color: AetherBridge.specularHighlight
            }

            MouseArea {
                anchors.fill: parent
                onClicked: function (mouse) { mouse.accepted = true }
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 18
                spacing: 12

                // Header
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    AetherIconLabel {
                        icon: "\uf328"
                        text: AetherI18n.t("clipboard_title")
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.onSurface
                        iconSize: 16
                        fontSize: 15
                        bold: true
                        gap: 8
                    }

                    Rectangle {
                        implicitWidth: clipShortcut.implicitWidth + 16
                        implicitHeight: 24
                        radius: 12
                        color: AetherBridge.primarySubtle
                        border.width: 1
                        border.color: AetherBridge.outline

                        Text {
                            id: clipShortcut
                            anchors.centerIn: parent
                            text: "Super + V"
                            color: AetherBridge.primary
                            font.pixelSize: 10
                            font.bold: true
                        }
                    }

                    Item { Layout.fillWidth: true }

                    AetherButton {
                        visible: !clipboardWindow.toolUnavailable && clipboardWindow.entries.length > 0
                        icon: "\uf1f8"
                        text: AetherI18n.t("clipboard_clear")
                        variant: "ghost"
                        implicitHeight: 28
                        onClicked: clipboardWindow.wipeHistory()
                    }

                    AetherButton {
                        icon: "\uf00d"
                        variant: "ghost"
                        implicitHeight: 28
                        horizontalPadding: 8
                        onClicked: clipboardWindow.closeModal()
                    }
                }

                // Auto-focused search input
                AetherSearchField {
                    id: searchField
                    Layout.fillWidth: true
                    text: clipboardWindow.searchQuery
                    placeholderText: AetherI18n.t("clipboard_search")
                    onQueryEdited: function (newText) {
                        clipboardWindow.searchQuery = newText
                        clipboardWindow.selectedIndex = 0
                    }
                    onAccepted: clipboardWindow.copyEntry(clipboardWindow.selectedEntry)
                    onEscapePressed: clipboardWindow.closeModal()
                    onNavigationKeyPressed: function (key) {
                        clipboardWindow.handleNavigationKey(key)
                    }
                }

                // Graceful degradation or empty state
                AetherGlassCard {
                    visible: clipboardWindow.toolUnavailable || clipboardWindow.filteredEntries.length === 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    padding: 20

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 8

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: clipboardWindow.toolUnavailable ? "\uf071" : "\uf328"
                            color: clipboardWindow.toolUnavailable ? AetherBridge.warningColor : AetherBridge.primary
                            font.pixelSize: 28
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: clipboardWindow.toolUnavailable
                                ? AetherI18n.t("clipboard_unavailable")
                                : AetherI18n.t("clipboard_empty")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }
                    }
                }

                // Entries list
                ListView {
                    id: clipListView
                    visible: !clipboardWindow.toolUnavailable && clipboardWindow.filteredEntries.length > 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    boundsBehavior: Flickable.StopAtBounds
                    model: clipboardWindow.filteredEntries

                    Controls.ScrollBar.vertical: Controls.ScrollBar {
                        id: clipScrollBar
                        policy: Controls.ScrollBar.AsNeeded
                        width: 5
                        contentItem: Rectangle {
                            implicitWidth: 4
                            radius: 2
                            color: AetherBridge.primary
                            opacity: clipScrollBar.active ? 0.85 : 0.32
                        }
                        background: Rectangle { color: "transparent" }
                    }

                    delegate: AetherGlassCard {
                        id: clipRow
                        required property var modelData
                        required property int index
                        readonly property bool isSelected: clipRow.index === clipboardWindow.selectedIndex

                        width: clipListView.width - 8
                        implicitHeight: 48
                        interactive: true
                        active: clipRow.isSelected
                        showGlow: clipRow.isSelected
                        padding: 10
                        onClicked: {
                            clipboardWindow.selectedIndex = clipRow.index
                            clipboardWindow.copyEntry(clipRow.modelData)
                        }

                        RowLayout {
                            anchors.fill: parent
                            spacing: 10

                            Text {
                                text: clipRow.modelData.isImage ? "\uf03e" : "\uf0c5"
                                color: clipRow.isSelected ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                font.pixelSize: 13
                            }

                            Rectangle {
                                visible: Boolean(clipRow.modelData.isImage)
                                implicitWidth: imgBadgeText.implicitWidth + 12
                                implicitHeight: 20
                                radius: 10
                                color: AetherBridge.primarySubtle
                                border.width: 1
                                border.color: AetherBridge.primary

                                Text {
                                    id: imgBadgeText
                                    anchors.centerIn: parent
                                    text: AetherI18n.t("clipboard_image_badge")
                                    color: AetherBridge.primary
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: clipRow.modelData.isImage
                                    ? (String(clipRow.modelData.imageMeta || "").length > 0
                                        ? String(clipRow.modelData.imageMeta)
                                        : String(clipRow.modelData.preview || ""))
                                    : String(clipRow.modelData.preview || "")
                                color: AetherBridge.onSurface
                                font.pixelSize: 12
                                font.bold: clipRow.isSelected
                                elide: Text.ElideRight
                            }

                            AetherButton {
                                icon: "\uf1f8"
                                variant: "ghost"
                                implicitHeight: 24
                                horizontalPadding: 6
                                onClicked: clipboardWindow.deleteEntry(clipRow.modelData)
                            }
                        }
                    }
                }

                // Compact keyboard hint footer
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: AetherI18n.t("clipboard_hint")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }
            }
        }
    }
}
