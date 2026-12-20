pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "../bridge"
import "../components"

// Lazy-loaded Luminous Glassmorphism Theme Picker Popover (0 MB RSS / 0 FPS when closed).
PopupWindow {
    id: themePopup

    signal closeRequested()

    property var parentBar: null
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
    implicitWidth: 376
    implicitHeight: 348
    visible: parentBar !== null
    color: "transparent"

    BackgroundEffect.blurRegion: Region {
        item: cardRoot
        radius: AetherBridge.geometryRounding
    }

    Component.onCompleted: themePopup.entered = true

    AetherGlassCard {
        id: cardRoot
        anchors.fill: parent
        cardRadius: AetherBridge.geometryRounding
        popoverSurface: true
        padding: 16
        opacity: themePopup.entered ? 1.0 : 0.0
        scale: themePopup.entered ? 1.0 : 0.96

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

                AetherIconLabel {
                    icon: "\uf53f"
                    text: AetherI18n.t("installed_themes")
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
                    icon: "\uf00d"
                    variant: "ghost"
                    implicitHeight: 28
                    horizontalPadding: 8
                    onClicked: themePopup.closeRequested()
                }
            }

            Text {
                visible: AetherBridge.availableThemes.length === 0
                text: "No themes discovered under themes/."
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 12
            }

            ListView {
                id: themesList
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 8
                model: AetherBridge.availableThemes

                delegate: AetherGlassCard {
                    id: themeCard
                    required property var modelData
                    readonly property bool isCurrent: themeCard.modelData
                        && String(themeCard.modelData.id) === AetherBridge.activeTheme

                    width: themesList.width
                    implicitHeight: 66
                    interactive: true
                    active: themeCard.isCurrent
                    padding: 8
                    onClicked: {
                        if (themeCard.modelData && themeCard.modelData.id) {
                            AetherBridge.requestApplyTheme(String(themeCard.modelData.id))
                            themePopup.closeRequested()
                        }
                    }

                    RowLayout {
                        anchors.fill: parent
                        spacing: 10

                        ClippingRectangle {
                            implicitWidth: 68
                            implicitHeight: 46
                            radius: 6
                            color: AetherBridge.glassPillBg

                            Image {
                                anchors.fill: parent
                                asynchronous: true
                                cache: false
                                fillMode: Image.PreserveAspectCrop
                                sourceSize.width: 68
                                sourceSize.height: 46
                                source: themeCard.modelData
                                    && themeCard.modelData.default_wallpaper_thumb
                                    ? "file://" + String(themeCard.modelData.default_wallpaper_thumb)
                                    : ""
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                text: themeCard.modelData && themeCard.modelData.name
                                    ? String(themeCard.modelData.name)
                                    : ""
                                color: AetherBridge.onSurface
                                font.pixelSize: 12
                                font.bold: true
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }

                            Text {
                                text: themeCard.modelData
                                    ? String(themeCard.modelData.author || "")
                                        + " · "
                                        + String(themeCard.modelData.mode || "dark")
                                    : ""
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }

                        Text {
                            visible: themeCard.isCurrent
                            text: "\uf00c"
                            color: AetherBridge.primary
                            font.pixelSize: 13
                            font.bold: true
                        }
                    }
                }
            }
        }
    }
}
