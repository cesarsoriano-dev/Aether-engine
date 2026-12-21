pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../bridge"
import "../components"

AetherPopoverHost {
    id: themePopup

    horizontalAlign: "start"
    verticalAlign: "start"
    cardWidth: 388
    cardHeight: 396
    cardPadding: 16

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
                    text: "\uf53f"
                    color: AetherBridge.primary
                    font.pixelSize: 13
                }
            }

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("installed_themes")
                color: AetherBridge.onSurface
                font.pixelSize: 14
                font.weight: Font.Bold
                elide: Text.ElideRight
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
                implicitHeight: 68
                cardRadius: 12
                interactive: true
                active: themeCard.isCurrent
                padding: 9
                onClicked: {
                    if (themeCard.modelData && themeCard.modelData.id) {
                        AetherBridge.requestApplyTheme(String(themeCard.modelData.id))
                        themePopup.closeRequested()
                    }
                }

                RowLayout {
                    anchors.fill: parent
                    spacing: 11

                    ClippingRectangle {
                        implicitWidth: 74
                        implicitHeight: 48
                        radius: 8
                        color: AetherBridge.glassPillBg
                        contentUnderBorder: true
                        border.width: 1
                        border.color: themeCard.isCurrent ? AetherBridge.primary : AetherBridge.outline

                        Image {
                            anchors.fill: parent
                            asynchronous: true
                            cache: false
                            smooth: true
                            mipmap: true
                            fillMode: Image.PreserveAspectCrop
                            sourceSize.width: 148
                            sourceSize.height: 96
                            source: themeCard.modelData
                                && themeCard.modelData.default_wallpaper_thumb
                                ? "file://" + String(themeCard.modelData.default_wallpaper_thumb)
                                : ""
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3

                        Text {
                            text: themeCard.modelData && themeCard.modelData.name
                                ? String(themeCard.modelData.name)
                                : ""
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Rectangle {
                                implicitWidth: modeLabel.implicitWidth + 10
                                implicitHeight: 16
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: AetherBridge.outline

                                Text {
                                    id: modeLabel
                                    anchors.centerIn: parent
                                    text: themeCard.modelData
                                        ? String(themeCard.modelData.mode || "dark")
                                        : "dark"
                                    color: AetherBridge.primary
                                    font.pixelSize: 9
                                    font.weight: Font.DemiBold
                                }
                            }

                            Text {
                                text: themeCard.modelData ? String(themeCard.modelData.author || "") : ""
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }

                    Rectangle {
                        visible: themeCard.isCurrent
                        implicitWidth: 24
                        implicitHeight: 24
                        radius: 12
                        color: AetherBridge.primary

                        Text {
                            anchors.centerIn: parent
                            text: "\uf00c"
                            color: AetherBridge.surfaceColor
                            font.pixelSize: 11
                            font.bold: true
                        }
                    }
                }
            }
        }
    }
}
