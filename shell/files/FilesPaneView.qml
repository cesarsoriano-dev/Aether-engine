pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"
import "FilesFormatHelper.js" as FormatHelper

Rectangle {
    id: pane

    property string panePath: ""
    property string parentPath: ""
    property var entries: []
    property var selectedPaths: []
    property var gitStatusMap: ({})
    property bool activePane: false
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal activated()
    signal navigateRequested(string targetPath)
    signal selectionChanged(var paths)
    signal entryActivated(var entry)
    signal copyToOppositeRequested()
    signal moveToOppositeRequested()
    signal quickLookRequested(string pathStr)
    signal contextMenuRequested(real px, real py, int idx, var entry)
    signal cursorChanged(int idx, int anchorIdx)

    property int anchorIndex: -1
    property int cursorIndex: 0

    function selectRange(anchorIdx, idx) {
        const start = Math.min(anchorIdx, idx)
        const end = Math.max(anchorIdx, idx)
        const out = []
        for (let i = start; i <= end; i++) {
            if (pane.entries[i] && pane.entries[i].path) {
                out.push(String(pane.entries[i].path))
            }
        }
        return out
    }

    function isSelected(pathStr) {
        return pane.selectedPaths.indexOf(String(pathStr || "")) !== -1
    }

    function iconFor(entry) {
        if (!entry) return "\uf15b"
        return FormatHelper.detectFormatInfo(entry.name, entry.kind === "directory", entry.kind === "symlink").icon
    }

    function formatSize(bytes) {
        const val = Math.max(0, Number(bytes || 0))
        if (val < 1024) return String(val) + " B"
        if (val < 1048576) return (val / 1024).toFixed(1) + " KiB"
        if (val < 1073741824) return (val / 1048576).toFixed(1) + " MiB"
        return (val / 1073741824).toFixed(2) + " GiB"
    }

    radius: pane.rowRadius
    color: AetherBridge.surfaceContainer
    border.width: pane.activePane ? 2 : 1
    border.color: pane.activePane
        ? Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.72)
        : AetherBridge.outline
    clip: true

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: function(mouse) {
            pane.activated()
            if (mouse.button === Qt.RightButton) {
                pane.contextMenuRequested(mouse.x, mouse.y, -1, null)
            } else {
                pane.selectionChanged([])
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 6
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            AetherButton {
                implicitWidth: 24
                implicitHeight: 24
                horizontalPadding: 3
                fontSize: 9
                variant: "ghost"
                icon: "\uf062"
                enabledState: pane.parentPath.length > 0
                onClicked: {
                    pane.activated()
                    if (pane.parentPath.length > 0) {
                        pane.navigateRequested(pane.parentPath)
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                elide: Text.ElideLeft
                text: pane.panePath.length > 0 ? pane.panePath : "/"
                color: pane.activePane ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: pane.activePane
            }

            AetherButton {
                visible: pane.selectedPaths.length > 0
                implicitHeight: 22
                horizontalPadding: 6
                fontSize: 9
                variant: "ghost"
                text: "F5"
                onClicked: pane.copyToOppositeRequested()
            }

            AetherButton {
                visible: pane.selectedPaths.length > 0
                implicitHeight: 22
                horizontalPadding: 6
                fontSize: 9
                variant: "ghost"
                text: "F6"
                onClicked: pane.moveToOppositeRequested()
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 3
            clip: true
            model: pane.entries

            delegate: Rectangle {
                id: rowItem
                required property var modelData
                required property int index
                readonly property bool rowSelected: pane.isSelected(String(rowItem.modelData.path || ""))

                width: ListView.view.width
                height: 32
                radius: Math.max(2, pane.rowRadius - 2)
                color: rowItem.rowSelected
                    ? Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.16)
                    : (rowMouse.containsMouse
                        ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.06)
                        : Qt.rgba(0, 0, 0, 0))
                border.width: rowItem.rowSelected ? 1 : 0
                border.color: Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.48)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    spacing: 8

                    Text {
                        text: pane.iconFor(rowItem.modelData)
                        color: rowItem.modelData.kind === "directory" ? pane.safeAccent : AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideMiddle
                        text: String(rowItem.modelData.name || "")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                    }

                    Rectangle {
                        readonly property string gCode: pane.gitStatusMap && pane.gitStatusMap[String(rowItem.modelData.name || "")]
                            ? String(pane.gitStatusMap[String(rowItem.modelData.name || "")])
                            : ""
                        visible: gCode.length > 0
                        implicitWidth: 18
                        implicitHeight: 16
                        radius: 3
                        color: gCode === "D"
                            ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.2)
                            : (gCode === "A"
                                ? Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.26)
                                : Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.14))
                        Text {
                            anchors.centerIn: parent
                            text: parent.gCode
                            color: parent.gCode === "D" ? AetherBridge.dangerColor : pane.safeAccent
                            font.pixelSize: 9
                            font.bold: true
                        }
                    }

                    Text {
                        visible: rowItem.modelData.kind !== "directory"
                        text: pane.formatSize(rowItem.modelData.size_bytes)
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 9
                        font.features: ({ "tnum": 1 })
                    }
                }

                MouseArea {
                    id: rowMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function(mouse) {
                        pane.activated()
                        const p = String(rowItem.modelData.path || "")
                        if (mouse.button === Qt.RightButton) {
                            if (!pane.isSelected(p)) {
                                pane.selectionChanged([p])
                                pane.cursorIndex = rowItem.index
                                pane.anchorIndex = rowItem.index
                                pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                            }
                            const pt = rowItem.mapToItem(pane, mouse.x, mouse.y)
                            pane.contextMenuRequested(pt.x, pt.y, rowItem.index, rowItem.modelData)
                            return
                        }
                        if ((mouse.modifiers & Qt.ShiftModifier) && pane.anchorIndex >= 0) {
                            pane.cursorIndex = rowItem.index
                            pane.selectionChanged(pane.selectRange(pane.anchorIndex, rowItem.index))
                            pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                        } else if (mouse.modifiers & Qt.ControlModifier) {
                            const copy = pane.selectedPaths.slice()
                            const pos = copy.indexOf(p)
                            if (pos === -1) copy.push(p)
                            else copy.splice(pos, 1)
                            pane.selectionChanged(copy)
                            pane.cursorIndex = rowItem.index
                            pane.anchorIndex = rowItem.index
                            pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                        } else {
                            pane.selectionChanged([p])
                            pane.cursorIndex = rowItem.index
                            pane.anchorIndex = rowItem.index
                            pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                        }
                    }
                    onDoubleClicked: {
                        pane.activated()
                        pane.entryActivated(rowItem.modelData)
                    }
                }
            }
        }

        Text {
            visible: pane.entries.length === 0
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: AetherI18n.t("files_empty_dir")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
        }
    }
}
