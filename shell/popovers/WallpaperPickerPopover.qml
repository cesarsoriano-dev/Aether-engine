pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../bridge"
import "../components"

AetherPopoverHost {
    id: pickerPopup

    panelShaderEnabled: true
    property string monitorName: "DP-1"

    horizontalAlign: "start"
    verticalAlign: "start"
    cardWidth: 452
    cardHeight: 372
    cardPadding: 14

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                implicitWidth: 28
                implicitHeight: 28
                radius: 9
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf03e"
                    color: AetherBridge.primary
                    font.pixelSize: 13
                }
            }

            Text {
                Layout.fillWidth: true
                text: AetherBridge.activeTheme
                color: AetherBridge.onSurface
                font.pixelSize: 14
                font.weight: Font.Bold
                elide: Text.ElideRight
            }

            AetherButton {
                icon: "\uf074"
                text: AetherI18n.t("next_wallpaper")
                variant: "primary"
                implicitHeight: 28
                onClicked: AetherBridge.requestNextWallpaper(pickerPopup.monitorName)
            }

            AetherButton {
                icon: "\uf00d"
                variant: "ghost"
                implicitHeight: 28
                horizontalPadding: 8
                onClicked: pickerPopup.closeRequested()
            }
        }

        Text {
            visible: AetherBridge.availableWallpapers.length === 0
            text: "No wallpapers discovered for active theme."
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 12
        }

        GridView {
            id: galleryGrid
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            cellWidth: Math.floor(width / 2)
            cellHeight: 126
            model: AetherBridge.availableWallpapers

            delegate: ClippingRectangle {
                id: card
                required property var modelData
                width: galleryGrid.cellWidth - 8
                height: galleryGrid.cellHeight - 8
                radius: 11
                color: AetherBridge.glassPillBg
                contentUnderBorder: true
                border.width: tileMouse.containsMouse ? 1.5 : 1
                border.color: tileMouse.containsMouse
                    ? AetherBridge.primary
                    : AetherBridge.outline

                Behavior on border.color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                Image {
                    anchors.fill: parent
                    asynchronous: true
                    cache: false
                    smooth: true
                    mipmap: true
                    fillMode: Image.PreserveAspectCrop
                    sourceSize.width: 380
                    sourceSize.height: 224
                    source: card.modelData && card.modelData.thumbnail_path
                        ? "file://" + String(card.modelData.thumbnail_path)
                        : ""
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 30
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: "transparent" }
                        GradientStop { position: 1.0; color: Qt.rgba(0.0, 0.0, 0.0, 0.78) }
                    }

                    Text {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        anchors.bottomMargin: 5
                        text: card.modelData && card.modelData.path
                            ? String(card.modelData.path).replace(/^(wallpapers|animated)\//, "")
                            : ""
                        color: "#f8fafc"
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    id: tileMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (card.modelData && card.modelData.path) {
                            AetherBridge.requestSetWallpaper(
                                pickerPopup.monitorName,
                                String(card.modelData.path)
                            )
                            pickerPopup.closeRequested()
                        }
                    }
                }
            }
        }
    }
}
