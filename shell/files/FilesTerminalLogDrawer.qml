pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

Rectangle {
    id: termDrawer

    property bool open: false
    property var entries: []
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal closeRequested()

    function copyText(val) {
        clipBox.text = String(val || "")
        clipBox.selectAll()
        clipBox.copy()
    }

    visible: termDrawer.open
    Layout.fillWidth: true
    implicitHeight: termDrawer.open ? Math.min(168, col.implicitHeight + 16) : 0
    radius: termDrawer.rowRadius
    color: AetherBridge.surfaceContainer
    border.width: 1
    border.color: Qt.rgba(termDrawer.safeAccent.r, termDrawer.safeAccent.g, termDrawer.safeAccent.b, 0.34)
    clip: true

    TextInput { id: clipBox; visible: false }

    ColumnLayout {
        id: col
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 8
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            AetherIconLabel {
                icon: "\uf120"
                text: AetherI18n.t("files_term_history_title")
                iconColor: termDrawer.safeAccent
                textColor: AetherBridge.onSurface
                iconSize: 11
                fontSize: 10
                bold: true
                fillText: true
                Layout.fillWidth: true
            }

            AetherButton {
                implicitWidth: 22; implicitHeight: 22; horizontalPadding: 2; fontSize: 9; variant: "ghost"
                icon: "\uf00d"
                onClicked: termDrawer.closeRequested()
            }
        }

        Text {
            visible: !Array.isArray(termDrawer.entries) || termDrawer.entries.length === 0
            text: AetherI18n.t("files_term_history_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
        }

        ListView {
            visible: Array.isArray(termDrawer.entries) && termDrawer.entries.length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(110, (Array.isArray(termDrawer.entries) ? termDrawer.entries.length : 0) * 24)
            clip: true
            spacing: 2
            model: Array.isArray(termDrawer.entries) ? termDrawer.entries : []

            delegate: RowLayout {
                id: cmdRow
                required property var modelData
                width: ListView.view.width
                height: 22
                spacing: 6

                Text {
                    text: String(cmdRow.modelData.label || "")
                    color: termDrawer.safeAccent
                    font.pixelSize: 9
                    font.bold: true
                    Layout.preferredWidth: 74
                    elide: Text.ElideRight
                }
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: String(cmdRow.modelData.command || "")
                    color: AetherBridge.onSurface
                    font.family: "monospace"
                    font.pixelSize: 9
                }
                AetherButton {
                    implicitWidth: 20; implicitHeight: 20; horizontalPadding: 2; fontSize: 9; variant: "ghost"
                    icon: "\uf0c5"
                    onClicked: termDrawer.copyText(String(cmdRow.modelData.command || ""))
                }
            }
        }
    }
}
