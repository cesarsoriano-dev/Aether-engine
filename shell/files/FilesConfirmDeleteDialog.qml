pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: confirmLayer

    property var targetPaths: []
    property string totalSizeLabel: ""
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)

    signal cancelled()
    signal confirmed(var paths)

    visible: confirmLayer.targetPaths.length > 0
    anchors.fill: parent
    z: 50
    focus: confirmLayer.visible
    Keys.onEscapePressed: confirmLayer.cancelled()

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.55
        )
        MouseArea {
            anchors.fill: parent
            onClicked: confirmLayer.cancelled()
        }
    }

    AetherGlassCard {
        width: Math.min(460, Math.max(300, confirmLayer.width - 48))
        implicitHeight: dialogCol.implicitHeight + 28
        anchors.centerIn: parent
        cardRadius: confirmLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true
        customBorderColor: AetherBridge.dangerColor

        ColumnLayout {
            id: dialogCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf071"
                text: AetherI18n.t("files_confirm_delete_title")
                iconColor: AetherBridge.dangerColor
                textColor: AetherBridge.onSurface
                iconSize: 15
                fontSize: 13
                bold: true
            }

            Text {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: AetherI18n.t("files_confirm_delete_body")
                    + " (" + String(confirmLayer.targetPaths.length)
                    + (confirmLayer.totalSizeLabel.length > 0 ? (" · " + confirmLayer.totalSizeLabel) : "")
                    + ")"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: Math.min(96, pathsCol.implicitHeight + 12)
                radius: AetherBridge.isPixelArtTheme ? 2 : 6
                color: Qt.rgba(
                    AetherBridge.dangerColor.r,
                    AetherBridge.dangerColor.g,
                    AetherBridge.dangerColor.b,
                    0.10
                )
                border.width: 1
                border.color: Qt.rgba(
                    AetherBridge.dangerColor.r,
                    AetherBridge.dangerColor.g,
                    AetherBridge.dangerColor.b,
                    0.42
                )
                clip: true

                ColumnLayout {
                    id: pathsCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 6
                    spacing: 2

                    Repeater {
                        model: confirmLayer.targetPaths.slice(0, 4)
                        Text {
                            required property var modelData
                            Layout.fillWidth: true
                            elide: Text.ElideMiddle
                            text: String(modelData)
                            color: AetherBridge.dangerColor
                            font.pixelSize: 10
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Item { Layout.fillWidth: true }

                AetherButton {
                    implicitHeight: 30
                    horizontalPadding: 12
                    fontSize: 11
                    variant: "ghost"
                    text: AetherI18n.t("files_cancel")
                    onClicked: confirmLayer.cancelled()
                }

                AetherButton {
                    implicitHeight: 30
                    horizontalPadding: 12
                    fontSize: 11
                    variant: "danger"
                    icon: "\uf12d"
                    text: AetherI18n.t("files_delete_perm")
                    onClicked: confirmLayer.confirmed(confirmLayer.targetPaths.slice())
                }
            }
        }
    }
}
