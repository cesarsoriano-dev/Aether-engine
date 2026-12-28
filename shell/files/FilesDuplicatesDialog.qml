pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: dupLayer

    property bool open: false
    property string rootDir: ""
    property bool busy: false
    property var result: null
    property var selectedPaths: []
    property color safeAccent: AetherBridge.accentLabel
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 7

    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property real textLum: 0.2126 * AetherBridge.onSurface.r + 0.7152 * AetherBridge.onSurface.g + 0.0722 * AetherBridge.onSurface.b
    readonly property color checkBg: Math.abs(dupLayer.primaryLum - dupLayer.surfaceLum) < 0.24 ? AetherBridge.onSurface : AetherBridge.primary
    readonly property real checkBgLum: 0.2126 * dupLayer.checkBg.r + 0.7152 * dupLayer.checkBg.g + 0.0722 * dupLayer.checkBg.b
    readonly property color checkFg: Math.abs(dupLayer.checkBgLum - dupLayer.textLum) >= Math.abs(dupLayer.checkBgLum - dupLayer.surfaceLum) ? AetherBridge.onSurface : AetherBridge.surfaceColor

    signal startRequested(string rootDir)
    signal cancelRequested()
    signal quickLookRequested(string pathStr)
    signal trashRequested(var paths)
    signal closed()

    function formatBytes(val) {
        const n = Math.max(0, Number(val || 0))
        if (n < 1024) return String(Math.round(n)) + " B"
        if (n < 1048576) return (n / 1024).toFixed(1) + " KiB"
        if (n < 1073741824) return (n / 1048576).toFixed(1) + " MiB"
        return (n / 1073741824).toFixed(2) + " GiB"
    }

    function isSelected(p) {
        return dupLayer.selectedPaths.indexOf(String(p || "")) !== -1
    }

    function togglePath(p) {
        const clean = String(p || "")
        const copy = dupLayer.selectedPaths.slice()
        const pos = copy.indexOf(clean)
        if (pos === -1) copy.push(clean)
        else copy.splice(pos, 1)
        dupLayer.selectedPaths = copy
    }

    onResultChanged: {
        const next = []
        if (dupLayer.result && Array.isArray(dupLayer.result.groups)) {
            for (let g = 0; g < dupLayer.result.groups.length; g++) {
                const grp = dupLayer.result.groups[g]
                if (grp && Array.isArray(grp.paths) && grp.paths.length > 1) {
                    for (let i = 1; i < grp.paths.length; i++) {
                        next.push(String(grp.paths[i]))
                    }
                }
            }
        }
        dupLayer.selectedPaths = next
    }

    visible: dupLayer.open
    anchors.fill: parent
    z: 56
    focus: dupLayer.open
    Keys.onEscapePressed: {
        if (dupLayer.busy) dupLayer.cancelRequested()
        dupLayer.closed()
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.56
        )
        MouseArea {
            anchors.fill: parent
            onClicked: {
                if (dupLayer.busy) dupLayer.cancelRequested()
                dupLayer.closed()
            }
        }
    }

    AetherGlassCard {
        width: Math.min(680, Math.max(400, dupLayer.width - 48))
        height: Math.min(540, Math.max(320, dupLayer.height - 64))
        anchors.centerIn: parent
        cardRadius: dupLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        ColumnLayout {
            anchors.fill: parent
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf24d"
                    text: AetherI18n.t("files_dup_title")
                    iconColor: dupLayer.safeAccent
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }

                AetherButton {
                    visible: !dupLayer.busy
                    implicitHeight: 26; horizontalPadding: 10; fontSize: 10; variant: "primary"
                    icon: "\uf002"; text: AetherI18n.t("files_search_go")
                    onClicked: dupLayer.startRequested(dupLayer.rootDir)
                }
                AetherButton {
                    visible: dupLayer.busy
                    implicitHeight: 26; horizontalPadding: 10; fontSize: 10; variant: "danger"
                    icon: "\uf00d"; text: AetherI18n.t("files_search_cancel")
                    onClicked: dupLayer.cancelRequested()
                }
                AetherButton {
                    implicitWidth: 26; implicitHeight: 26; horizontalPadding: 3; variant: "ghost"
                    icon: "\uf00d"
                    onClicked: {
                        if (dupLayer.busy) dupLayer.cancelRequested()
                        dupLayer.closed()
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideLeft
                    text: dupLayer.busy
                        ? AetherI18n.t("files_dup_scanning")
                        : (dupLayer.result
                            ? (String((dupLayer.result.groups || []).length) + " " + AetherI18n.t("files_dup_groups")
                                + " · " + AetherI18n.t("files_dup_recoverable") + " " + dupLayer.formatBytes(dupLayer.result.recoverable_bytes)
                                + (dupLayer.result.truncated ? " (+)" : ""))
                            : dupLayer.rootDir)
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.features: ({ "tnum": 1 })
                }
                AetherButton {
                    visible: !dupLayer.busy && dupLayer.result && Array.isArray(dupLayer.result.groups) && dupLayer.result.groups.length > 0
                    implicitHeight: 22; horizontalPadding: 6; fontSize: 9; variant: "ghost"
                    text: "Min path"
                    onClicked: {
                        const next = []
                        const groups = dupLayer.result.groups
                        for (let g = 0; g < groups.length; g++) {
                            const ps = groups[g] && Array.isArray(groups[g].paths) ? groups[g].paths.slice() : []
                            if (ps.length < 2) continue
                            let keepIdx = 0
                            for (let i = 1; i < ps.length; i++) {
                                if (String(ps[i]).length < String(ps[keepIdx]).length) keepIdx = i
                            }
                            for (let i = 0; i < ps.length; i++) {
                                if (i !== keepIdx) next.push(String(ps[i]))
                            }
                        }
                        dupLayer.selectedPaths = next
                    }
                }
                AetherButton {
                    visible: !dupLayer.busy && dupLayer.selectedPaths.length > 0
                    implicitHeight: 22; horizontalPadding: 6; fontSize: 9; variant: "ghost"
                    text: "0"
                    onClicked: dupLayer.selectedPaths = []
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: dupLayer.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline
                clip: true

                ListView {
                    anchors.fill: parent
                    anchors.margins: 6
                    spacing: 6
                    model: dupLayer.result && Array.isArray(dupLayer.result.groups) ? dupLayer.result.groups : []

                    delegate: Rectangle {
                        id: gCard
                        required property var modelData
                        readonly property var groupPaths: (gCard.modelData && gCard.modelData.paths) ? gCard.modelData.paths : []
                        width: ListView.view.width
                        height: gCol.implicitHeight + 12
                        implicitHeight: gCol.implicitHeight + 12
                        radius: Math.max(2, dupLayer.rowRadius - 2)
                        color: AetherBridge.surfaceColor
                        border.width: 1
                        border.color: AetherBridge.outline

                        ColumnLayout {
                            id: gCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 6
                            spacing: 4

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: dupLayer.formatBytes(gCard.modelData.size_bytes)
                                    + " × " + String(gCard.groupPaths.length)
                                    + "  ·  blake3: " + String(gCard.modelData.blake3 || "").slice(0, 16) + "…"
                                color: dupLayer.safeAccent
                                font.pixelSize: 10
                                font.bold: true
                                font.family: "monospace"
                            }

                            Repeater {
                                model: gCard.groupPaths
                                RowLayout {
                                    id: fRow
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 22
                                    spacing: 6

                                    Item {
                                        implicitWidth: 16; implicitHeight: 16
                                        Rectangle {
                                            anchors.centerIn: parent
                                            implicitWidth: 14; implicitHeight: 14
                                            radius: AetherBridge.isPixelArtTheme ? 2 : 3
                                            readonly property bool checked: dupLayer.isSelected(String(fRow.modelData))
                                            color: checked ? dupLayer.checkBg : Qt.rgba(0, 0, 0, 0)
                                            border.width: 1
                                            border.color: checked
                                                ? dupLayer.checkBg
                                                : Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.55)
                                            Text {
                                                anchors.centerIn: parent
                                                visible: parent.checked
                                                text: "\uf00c"
                                                font.pixelSize: 8
                                                color: dupLayer.checkFg
                                            }
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: dupLayer.togglePath(String(fRow.modelData))
                                        }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        elide: Text.ElideMiddle
                                        text: String(fRow.modelData)
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 10
                                    }

                                    AetherButton {
                                        implicitWidth: 22; implicitHeight: 20; horizontalPadding: 2; fontSize: 9; variant: "ghost"
                                        icon: "\uf06e"
                                        onClicked: dupLayer.quickLookRequested(String(fRow.modelData))
                                    }
                                }
                            }
                        }
                    }
                }

                Text {
                    visible: !dupLayer.busy && dupLayer.result !== null && (dupLayer.result.groups || []).length === 0
                    anchors.centerIn: parent
                    text: AetherI18n.t("files_dup_none")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: String(dupLayer.selectedPaths.length) + " " + AetherI18n.t("files_selected_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }
                AetherButton {
                    implicitHeight: 28; fontSize: 11; variant: "ghost"
                    text: AetherI18n.t("files_cancel")
                    onClicked: dupLayer.closed()
                }
                AetherButton {
                    implicitHeight: 28; fontSize: 11; variant: "danger"
                    icon: "\uf1f8"
                    text: AetherI18n.t("files_move_trash")
                    enabledState: dupLayer.selectedPaths.length > 0
                    onClicked: {
                        dupLayer.trashRequested(dupLayer.selectedPaths.slice())
                        dupLayer.selectedPaths = []
                        dupLayer.closed()
                    }
                }
            }
        }
    }
}
