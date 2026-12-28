pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

Rectangle {
    id: shelf

    property bool open: false
    property var paths: []
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal removePath(string pathStr)
    signal requestExternalDrag(real px, real py, var paths, bool copyMode)
    signal dryRunRequested()
    signal copyHereRequested()
    signal moveHereRequested()
    signal compressRequested()
    signal trashRequested()
    signal clearRequested()
    signal closeRequested()

    function baseName(p) {
        const clean = String(p || "")
        const idx = clean.lastIndexOf("/")
        return idx >= 0 ? clean.slice(idx + 1) : clean
    }

    function dirName(p) {
        const clean = String(p || "")
        const idx = clean.lastIndexOf("/")
        return idx > 0 ? clean.slice(0, idx) : "/"
    }

    visible: shelf.open
    Layout.fillWidth: true
    implicitHeight: shelf.open ? Math.min(180, shelfCol.implicitHeight + 16) : 0
    radius: shelf.rowRadius
    color: AetherBridge.surfaceContainer
    border.width: 1
    border.color: Qt.rgba(shelf.safeAccent.r, shelf.safeAccent.g, shelf.safeAccent.b, 0.36)
    clip: true

    ColumnLayout {
        id: shelfCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 8
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            AetherIconLabel {
                icon: "\uf291"
                text: AetherI18n.t("files_shelf_title") + " (" + String(shelf.paths.length) + ")"
                iconColor: shelf.safeAccent
                textColor: AetherBridge.onSurface
                iconSize: 12
                fontSize: 11
                bold: true
            }

            Item { Layout.fillWidth: true }

            AetherButton {
                visible: shelf.paths.length > 0
                implicitHeight: 24; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                icon: "\uf0e7"; text: AetherI18n.t("files_dryrun_btn")
                onClicked: shelf.dryRunRequested()
            }
            Rectangle {
                visible: shelf.paths.length > 0
                implicitWidth: 26
                implicitHeight: 24
                radius: Math.max(2, shelf.rowRadius - 2)
                color: shelfDragMouse.containsMouse ? AetherBridge.primarySubtle : Qt.rgba(0, 0, 0, 0)
                border.width: 1
                border.color: AetherBridge.outline
                Text {
                    anchors.centerIn: parent
                    text: "\uf0b2"
                    color: shelf.safeAccent
                    font.pixelSize: 10
                }
                MouseArea {
                    id: shelfDragMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.OpenHandCursor
                    property real startX: 0
                    property real startY: 0
                    property bool launched: false
                    onPressed: function(mouse) {
                        shelfDragMouse.startX = mouse.x
                        shelfDragMouse.startY = mouse.y
                        shelfDragMouse.launched = false
                    }
                    onPositionChanged: function(mouse) {
                        if (!(mouse.buttons & Qt.LeftButton) || shelfDragMouse.launched) return
                        if (Math.abs(mouse.x - shelfDragMouse.startX) >= 6 || Math.abs(mouse.y - shelfDragMouse.startY) >= 6) {
                            shelfDragMouse.launched = true
                            const pt = shelfDragMouse.mapToItem(shelf, mouse.x, mouse.y)
                            shelf.requestExternalDrag(pt.x, pt.y, shelf.paths.slice(), Boolean(mouse.modifiers & Qt.ControlModifier))
                        }
                    }
                }
            }
            AetherButton {
                visible: shelf.paths.length > 0
                implicitHeight: 24; horizontalPadding: 8; fontSize: 10; variant: "primary"
                icon: "\uf0c5"; text: AetherI18n.t("files_shelf_copy_here")
                onClicked: shelf.copyHereRequested()
            }
            AetherButton {
                visible: shelf.paths.length > 0
                implicitHeight: 24; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                icon: "\uf0c4"; text: AetherI18n.t("files_shelf_move_here")
                onClicked: shelf.moveHereRequested()
            }
            AetherButton {
                visible: shelf.paths.length > 0
                implicitHeight: 24; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                icon: "\uf1c6"; text: AetherI18n.t("files_compress")
                onClicked: shelf.compressRequested()
            }
            AetherButton {
                visible: shelf.paths.length > 0
                implicitHeight: 24; horizontalPadding: 8; fontSize: 10; variant: "danger"
                icon: "\uf1f8"; text: AetherI18n.t("files_move_trash")
                onClicked: shelf.trashRequested()
            }
            AetherButton {
                visible: shelf.paths.length > 0
                implicitHeight: 24; horizontalPadding: 6; fontSize: 10; variant: "ghost"
                icon: "\uf12d"; text: AetherI18n.t("files_shelf_clear")
                onClicked: shelf.clearRequested()
            }
            AetherButton {
                implicitWidth: 24; implicitHeight: 24; horizontalPadding: 3; fontSize: 9; variant: "ghost"
                icon: "\uf00d"
                onClicked: shelf.closeRequested()
            }
        }

        Text {
            visible: shelf.paths.length === 0
            text: AetherI18n.t("files_shelf_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
        }

        ListView {
            visible: shelf.paths.length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(92, shelf.paths.length * 24)
            clip: true
            spacing: 2
            model: shelf.paths

            delegate: RowLayout {
                id: sItem
                required property var modelData
                width: ListView.view.width
                height: 22
                spacing: 6

                Text {
                    text: "\uf15b"
                    color: shelf.safeAccent
                    font.pixelSize: 9
                }
                Text {
                    Layout.preferredWidth: 160
                    elide: Text.ElideMiddle
                    text: shelf.baseName(sItem.modelData)
                    color: AetherBridge.onSurface
                    font.pixelSize: 10
                    font.bold: true
                }
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideLeft
                    text: shelf.dirName(sItem.modelData)
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                }
                AetherButton {
                    implicitWidth: 20; implicitHeight: 20; horizontalPadding: 2; fontSize: 9; variant: "ghost"
                    icon: "\uf00d"
                    onClicked: shelf.removePath(String(sItem.modelData))
                }
            }
        }
    }
}
