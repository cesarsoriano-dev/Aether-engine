pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "../bridge"
import "../components"

// Lazy-loaded Glassmorphism Wallpaper Gallery Popover showing cached BLAKE3 .webp thumbnails.
PopupWindow {
    id: pickerPopup

    signal closeRequested()

    property var parentBar: null
    property string monitorName: "DP-1"
    property bool entered: false

    anchor.window: parentBar
    anchor.rect.x: {
        const gap = Math.max(8, AetherBridge.geometryGapsOut)
        if (!parentBar) return gap
        if (AetherBridge.barPosition === "left") return parentBar.width + 6
        if (AetherBridge.barPosition === "right") return -implicitWidth - 6
        return Math.max(gap, Math.min(gap, parentBar.width - implicitWidth - gap))
    }
    anchor.rect.y: {
        const gap = Math.max(8, AetherBridge.geometryGapsOut)
        if (!parentBar) return 48
        if (AetherBridge.barPosition === "top") return parentBar.height + 6
        return Math.max(gap, Math.min(gap, parentBar.height - implicitHeight - gap))
    }
    implicitWidth: 432
    implicitHeight: 336
    visible: parentBar !== null
    color: "transparent"

    BackgroundEffect.blurRegion: Region {
        item: cardRoot
        radius: AetherBridge.geometryRounding
    }

    Component.onCompleted: pickerPopup.entered = true

    AetherGlassCard {
        id: cardRoot
        anchors.fill: parent
        cardRadius: AetherBridge.geometryRounding
        popoverSurface: true
        padding: 14
        opacity: pickerPopup.entered ? 1.0 : 0.0
        scale: pickerPopup.entered ? 1.0 : 0.96

        Behavior on opacity {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf03e"
                    text: AetherBridge.activeTheme
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 14
                    bold: true
                    gap: 8
                }

                Item {
                    Layout.fillWidth: true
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
                cellWidth: 198
                cellHeight: 120
                model: AetherBridge.availableWallpapers

                delegate: ClippingRectangle {
                    id: card
                    required property var modelData
                    width: galleryGrid.cellWidth - 8
                    height: galleryGrid.cellHeight - 8
                    radius: Math.max(8, AetherBridge.geometryRounding - 4)
                    color: AetherBridge.glassPillBg
                    contentUnderBorder: true
                    border.width: 1
                    border.color: tileMouse.containsMouse
                        ? AetherBridge.primary
                        : AetherBridge.outline

                    Image {
                        anchors.fill: parent
                        asynchronous: true
                        cache: false
                        fillMode: Image.PreserveAspectCrop
                        sourceSize.width: 190
                        sourceSize.height: 112
                        source: card.modelData && card.modelData.thumbnail_path
                            ? "file://" + String(card.modelData.thumbnail_path)
                            : ""
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: 26
                        color: Qt.rgba(0, 0, 0, 0.70)

                        Text {
                            anchors.centerIn: parent
                            width: parent.width - 12
                            text: card.modelData && card.modelData.path
                                ? String(card.modelData.path).replace(/^(wallpapers|animated)\//, "")
                                : ""
                            color: "#ffffff"
                            font.pixelSize: 11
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
}
