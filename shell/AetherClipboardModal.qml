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

PanelWindow {
    id: clipboardWindow

    signal closeRequested()

    property string searchQuery: ""
    property string activeTab: "all"
    property var entries: []
    property int selectedIndex: 0
    property bool toolUnavailable: false
    property bool entered: false
    property int secretExpiryRemaining: 0
    property string statusBanner: ""
    property bool statusIsError: false

    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(12, AetherBridge.geometryRounding)

    readonly property var combinedItems: {
        const q = clipboardWindow.searchQuery.trim().toLowerCase()
        const tab = clipboardWindow.activeTab
        const out = []

        const pins = Array.isArray(AetherBridge.clipboardPins) ? AetherBridge.clipboardPins : []
        if (tab === "all" || tab === "pinned") {
            for (let p = 0; p < pins.length; p++) {
                const pin = pins[p]
                if (!pin) continue
                const content = String(pin.content || "")
                const label = String(pin.label || "")
                if (q.length > 0
                    && content.toLowerCase().indexOf(q) === -1
                    && label.toLowerCase().indexOf(q) === -1) {
                    continue
                }
                out.push({
                    pinned: true,
                    pinId: Number(pin.id || 0),
                    id: "pin-" + String(pin.id || p),
                    rawLine: "",
                    preview: content.replace(/\s+/g, " ").trim(),
                    label: label,
                    isImage: false,
                    imageMeta: ""
                })
            }
        }

        if (tab === "all" || tab === "images") {
            const all = Array.isArray(clipboardWindow.entries) ? clipboardWindow.entries : []
            for (let i = 0; i < all.length; i++) {
                const item = all[i]
                if (!item) continue
                if (tab === "images" && !item.isImage) continue
                if (q.length > 0
                    && String(item.preview || "").toLowerCase().indexOf(q) === -1
                    && String(item.imageMeta || "").toLowerCase().indexOf(q) === -1) {
                    continue
                }
                out.push({
                    pinned: false,
                    pinId: 0,
                    id: String(item.id || ""),
                    rawLine: String(item.rawLine || ""),
                    preview: String(item.preview || ""),
                    label: "",
                    isImage: Boolean(item.isImage),
                    imageMeta: String(item.imageMeta || "")
                })
            }
        }
        return out
    }

    readonly property var selectedEntry: {
        const list = clipboardWindow.combinedItems
        if (list.length === 0) return null
        const safe = Math.max(0, Math.min(list.length - 1, clipboardWindow.selectedIndex))
        return list[safe]
    }

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:clipboard"
    BackgroundEffect.blurRegion: Region {
        item: modalCard
        radius: clipboardWindow.cardRadius
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    onCombinedItemsChanged: {
        if (clipboardWindow.selectedIndex >= clipboardWindow.combinedItems.length) {
            clipboardWindow.selectedIndex = Math.max(0, clipboardWindow.combinedItems.length - 1)
        }
    }

    Connections {
        target: AetherBridge
        function onClipboardOcrRevisionChanged() {
            if (AetherBridge.clipboardOcrError.length > 0) {
                clipboardWindow.statusIsError = true
                clipboardWindow.statusBanner = AetherBridge.clipboardOcrError
            } else if (AetherBridge.clipboardOcrMessage.length > 0) {
                const snippet = AetherBridge.clipboardOcrMessage.replace(/\s+/g, " ").trim().slice(0, 72)
                clipboardWindow.statusIsError = false
                clipboardWindow.statusBanner = AetherI18n.t("clipboard_ocr_copied") + ": " + snippet
            }
        }
        function onClipboardSecretExpiryRevisionChanged() {
            clipboardWindow.secretExpiryRemaining = AetherBridge.clipboardSecretExpirySecs
            if (AetherBridge.clipboardSecretExpirySecs > 0) {
                clipboardWindow.statusIsError = false
                clipboardWindow.statusBanner = AetherI18n.t("clipboard_secret_armed")
                    + " (" + AetherBridge.clipboardSecretExpirySecs + "s)"
            }
        }
    }

    Component.onCompleted: {
        clipboardWindow.entered = true
        clipboardWindow.secretExpiryRemaining = AetherBridge.clipboardSecretExpirySecs
        searchField.focusInput()
        AetherBridge.requestPlaySound("overlay_open")
        AetherBridge.requestGetClipboardPins()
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
            if (!line || line.trim().length === 0) continue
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
        if (!entry) return
        if (entry.pinned) {
            AetherBridge.requestCopyClipboardPin(entry.pinId)
            clipboardWindow.closeModal()
            return
        }
        if (!entry.id) return
        copyClipProc.command = ["sh", "-c", "cliphist decode \"$1\" | wl-copy", "_", String(entry.id)]
        copyClipProc.running = true
        clipboardWindow.closeModal()
    }

    function deleteEntry(entry) {
        if (!entry) return
        if (entry.pinned) {
            AetherBridge.requestUnpinClipboardItem(entry.pinId)
            return
        }
        if (!entry.rawLine) return
        deleteClipProc.command = ["sh", "-c", "printf '%s\\n' \"$1\" | cliphist delete", "_", String(entry.rawLine)]
        deleteClipProc.running = true
        clipboardWindow.entries = clipboardWindow.entries.filter(function (item) {
            return item.id !== entry.id
        })
    }

    function pinEntry(entry) {
        if (!entry || entry.pinned || entry.isImage || !entry.id) return
        AetherBridge.requestPinClipboardEntry(entry.id)
        clipboardWindow.statusIsError = false
        clipboardWindow.statusBanner = AetherI18n.t("clipboard_pinned_ok")
    }

    function runOcrOnEntry(entry) {
        if (!entry || !entry.isImage || !entry.id) return
        clipboardWindow.statusIsError = false
        clipboardWindow.statusBanner = AetherI18n.t("clipboard_ocr_running")
        AetherBridge.requestRunClipboardImageOcr(entry.id)
    }

    function armSecretGuard() {
        AetherBridge.requestScheduleClipboardSecretExpiry(30)
    }

    function wipeHistory() {
        wipeClipProc.running = true
        clipboardWindow.entries = []
        clipboardWindow.selectedIndex = 0
    }

    function handleNavigationKey(key) {
        const total = clipboardWindow.combinedItems.length
        if (key === Qt.Key_Delete) {
            clipboardWindow.deleteEntry(clipboardWindow.selectedEntry)
            return
        }
        if (total === 0) return
        let next = clipboardWindow.selectedIndex
        if (key === Qt.Key_Down) {
            next = Math.min(total - 1, next + 1)
        } else if (key === Qt.Key_Up) {
            next = Math.max(0, next - 1)
        }
        clipboardWindow.selectedIndex = next
        clipListView.positionViewAtIndex(next, ListView.Contain)
    }

    Timer {
        id: secretTickTimer
        interval: 1000
        repeat: true
        running: clipboardWindow.secretExpiryRemaining > 0
        onTriggered: {
            if (clipboardWindow.secretExpiryRemaining > 0) {
                clipboardWindow.secretExpiryRemaining = clipboardWindow.secretExpiryRemaining - 1
            }
        }
    }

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
            onStreamFinished: clipboardWindow.parseCliphistOutput(text)
        }
    }

    Process { id: copyClipProc; running: false; command: ["true"] }
    Process { id: deleteClipProc; running: false; command: ["true"] }
    Process { id: wipeClipProc; running: false; command: ["cliphist", "wipe"] }

    Rectangle {
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.44)
        focus: true

        Keys.onEscapePressed: clipboardWindow.closeModal()
        Keys.onDeletePressed: clipboardWindow.deleteEntry(clipboardWindow.selectedEntry)

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onPressed: function (mouse) {
                mouse.accepted = true
                clipboardWindow.closeModal()
            }
        }

        RectangularShadow {
            anchors.fill: modalCard
            radius: clipboardWindow.cardRadius
            blur: 28
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: clipboardWindow.entered ? 0.9 : 0.0
            Behavior on opacity { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        ClippingRectangle {
            id: modalCard
            anchors.centerIn: parent
            width: Math.min(parent.width - 56, 720)
            height: Math.min(parent.height - 72, 580)
            radius: clipboardWindow.cardRadius
            color: "transparent"
            contentUnderBorder: true
            border.width: 1
            border.color: AetherBridge.outlineHover
            opacity: clipboardWindow.entered ? 1.0 : 0.0
            scale: clipboardWindow.entered ? 1.0 : 0.96

            Behavior on opacity { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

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
                acceptedButtons: Qt.AllButtons
                onPressed: function (mouse) { mouse.accepted = true }
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 18
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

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
                        implicitWidth: clipShortcut.implicitWidth + 14
                        implicitHeight: 22
                        radius: AetherBridge.isPixelArtTheme ? 3 : 11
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
                        icon: "\uf3ed"
                        text: clipboardWindow.secretExpiryRemaining > 0
                            ? (clipboardWindow.secretExpiryRemaining + "s")
                            : AetherI18n.t("clipboard_secret_30s")
                        variant: clipboardWindow.secretExpiryRemaining > 0 ? "primary" : "ghost"
                        active: clipboardWindow.secretExpiryRemaining > 0
                        implicitHeight: 28
                        fontSize: 10
                        onClicked: clipboardWindow.armSecretGuard()
                    }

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

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: [
                            { id: "all", label: AetherI18n.t("clipboard_tab_all") },
                            { id: "pinned", label: AetherI18n.t("clipboard_tab_pinned") + " (" + AetherBridge.clipboardPins.length + ")" },
                            { id: "images", label: AetherI18n.t("clipboard_tab_images") }
                        ]

                        Rectangle {
                            id: tabChip
                            required property var modelData
                            readonly property bool selected: clipboardWindow.activeTab === String(tabChip.modelData.id)

                            implicitWidth: tabLabel.implicitWidth + 18
                            implicitHeight: 24
                            radius: AetherBridge.isPixelArtTheme ? 3 : 8
                            color: tabChip.selected ? AetherBridge.primary : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: tabChip.selected ? AetherBridge.primary : AetherBridge.outline

                            Text {
                                id: tabLabel
                                anchors.centerIn: parent
                                text: String(tabChip.modelData.label)
                                color: tabChip.selected ? AetherBridge.surfaceColor : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.bold: true
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    clipboardWindow.activeTab = String(tabChip.modelData.id)
                                    clipboardWindow.selectedIndex = 0
                                }
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        visible: clipboardWindow.statusBanner.length > 0
                        text: clipboardWindow.statusBanner
                        color: clipboardWindow.statusIsError ? AetherBridge.dangerColor : AetherBridge.primary
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                        Layout.maximumWidth: 320
                    }
                }

                AetherGlassCard {
                    visible: clipboardWindow.toolUnavailable && clipboardWindow.activeTab !== "pinned"
                        || clipboardWindow.combinedItems.length === 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    padding: 20

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 8

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: (clipboardWindow.toolUnavailable && clipboardWindow.activeTab !== "pinned") ? "\uf071" : "\uf328"
                            color: (clipboardWindow.toolUnavailable && clipboardWindow.activeTab !== "pinned") ? AetherBridge.warningColor : AetherBridge.primary
                            font.pixelSize: 28
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: (clipboardWindow.toolUnavailable && clipboardWindow.activeTab !== "pinned")
                                ? AetherI18n.t("clipboard_unavailable")
                                : (clipboardWindow.activeTab === "pinned"
                                    ? AetherI18n.t("clipboard_pins_empty")
                                    : AetherI18n.t("clipboard_empty"))
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }
                    }
                }

                ListView {
                    id: clipListView
                    visible: !(clipboardWindow.toolUnavailable && clipboardWindow.activeTab !== "pinned")
                        && clipboardWindow.combinedItems.length > 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    boundsBehavior: Flickable.StopAtBounds
                    model: clipboardWindow.combinedItems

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
                        readonly property bool isPinned: Boolean(clipRow.modelData.pinned)
                        readonly property bool isImage: Boolean(clipRow.modelData.isImage)
                        readonly property bool ocrBusy: isImage && AetherBridge.clipboardOcrBusyId === String(clipRow.modelData.id)

                        width: clipListView.width - 8
                        implicitHeight: 48
                        interactive: true
                        active: clipRow.isSelected || clipRow.isPinned
                        showGlow: clipRow.isSelected
                        padding: 10
                        onClicked: {
                            clipboardWindow.selectedIndex = clipRow.index
                            clipboardWindow.copyEntry(clipRow.modelData)
                        }

                        RowLayout {
                            anchors.fill: parent
                            spacing: 8

                            Text {
                                text: clipRow.isPinned ? "\uf08d" : (clipRow.isImage ? "\uf03e" : "\uf0c5")
                                color: (clipRow.isSelected || clipRow.isPinned) ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                font.pixelSize: 12
                            }

                            Rectangle {
                                visible: clipRow.isPinned || clipRow.isImage
                                implicitWidth: rowBadgeText.implicitWidth + 12
                                implicitHeight: 20
                                radius: AetherBridge.isPixelArtTheme ? 3 : 10
                                color: AetherBridge.primarySubtle
                                border.width: 1
                                border.color: AetherBridge.primary

                                Text {
                                    id: rowBadgeText
                                    anchors.centerIn: parent
                                    text: clipRow.isPinned
                                        ? AetherI18n.t("clipboard_pinned_badge")
                                        : AetherI18n.t("clipboard_image_badge")
                                    color: AetherBridge.primary
                                    font.pixelSize: 9
                                    font.bold: true
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: clipRow.isImage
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
                                visible: clipRow.isImage
                                icon: "\uf031"
                                text: clipRow.ocrBusy ? "..." : AetherI18n.t("clipboard_ocr_btn")
                                variant: "ghost"
                                implicitHeight: 24
                                fontSize: 10
                                horizontalPadding: 7
                                enabledState: !clipRow.ocrBusy
                                onClicked: clipboardWindow.runOcrOnEntry(clipRow.modelData)
                            }

                            AetherButton {
                                visible: !clipRow.isPinned && !clipRow.isImage
                                icon: "\uf08d"
                                variant: "ghost"
                                implicitHeight: 24
                                horizontalPadding: 6
                                onClicked: clipboardWindow.pinEntry(clipRow.modelData)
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

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: AetherI18n.t("clipboard_hint_v2")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }
            }
        }
    }
}
