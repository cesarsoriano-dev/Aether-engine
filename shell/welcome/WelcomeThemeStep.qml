pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: themeStep

    spacing: 12

    property string modeFilter: "all"

    readonly property var filteredThemes: {
        const list = AetherBridge.availableThemes || []
        if (themeStep.modeFilter === "all") {
            return list
        }
        const out = []
        for (let i = 0; i < list.length; i++) {
            const entry = list[i]
            if (entry && String(entry.mode || "dark") === themeStep.modeFilter) {
                out.push(entry)
            }
        }
        return out
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Text {
                text: AetherI18n.t("welcome.theme_heading")
                font.pixelSize: 18
                font.bold: true
                color: AetherBridge.onSurface
            }

            Text {
                text: AetherI18n.t("welcome.theme_subtitle")
                font.pixelSize: 12
                color: AetherBridge.onSurfaceMuted
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
        }

        AetherButton {
            text: AetherI18n.t("welcome.filter_all")
            active: themeStep.modeFilter === "all"
            onClicked: themeStep.modeFilter = "all"
        }

        AetherButton {
            text: AetherI18n.t("welcome.filter_dark")
            active: themeStep.modeFilter === "dark"
            onClicked: themeStep.modeFilter = "dark"
        }

        AetherButton {
            text: AetherI18n.t("welcome.filter_light")
            active: themeStep.modeFilter === "light"
            onClicked: themeStep.modeFilter = "light"
        }

        AetherButton {
            variant: "secondary"
            text: AetherI18n.t("catalog_open_from_welcome")
            onClicked: AetherBridge.requestOpenSettingsSection("appearance")
        }
    }

    GridView {
        id: themeGrid
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        cellWidth: Math.max(210, Math.floor(width / 3))
        cellHeight: 132
        model: themeStep.filteredThemes

        delegate: Item {
            id: themeCardHost
            required property var modelData
            readonly property string themeId: String(modelData && modelData.id ? modelData.id : "")
            readonly property string themeName: String(modelData && modelData.name ? modelData.name : themeId)
            readonly property string themeMode: String(modelData && modelData.mode ? modelData.mode : "dark")
            readonly property string thumbPath: String(modelData && modelData.default_wallpaper_thumb ? modelData.default_wallpaper_thumb : "")
            readonly property string primaryHex: String(modelData && modelData.primary_color ? modelData.primary_color : "#4c9a6e")
            readonly property string secondaryHex: String(modelData && modelData.secondary_color ? modelData.secondary_color : primaryHex)
            readonly property string tertiaryHex: String(modelData && modelData.tertiary_color ? modelData.tertiary_color : primaryHex)
            readonly property bool selected: AetherBridge.activeTheme === themeId

            width: themeGrid.cellWidth
            height: themeGrid.cellHeight

            AetherGlassCard {
                anchors.fill: parent
                anchors.margins: 6
                interactive: true
                active: themeCardHost.selected
                padding: 8
                onClicked: {
                    if (themeCardHost.themeId.length > 0) {
                        AetherBridge.requestApplyTheme(themeCardHost.themeId)
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 6
                        clip: true
                        color: themeCardHost.themeMode === "light" ? "#e5e7eb" : "#11161b"

                        Image {
                            anchors.fill: parent
                            visible: themeCardHost.thumbPath.length > 0
                            source: themeCardHost.thumbPath.length > 0 ? ("file://" + themeCardHost.thumbPath) : ""
                            fillMode: Image.PreserveAspectCrop
                            sourceSize.width: 320
                            sourceSize.height: 180
                            asynchronous: true
                            cache: false
                            smooth: true
                            mipmap: true
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.margins: 6
                            spacing: 4

                            Rectangle {
                                width: 10
                                height: 10
                                radius: 5
                                color: themeCardHost.primaryHex
                                border.width: 1
                                border.color: "#ffffff"
                            }
                            Rectangle {
                                width: 10
                                height: 10
                                radius: 5
                                color: themeCardHost.secondaryHex
                                border.width: 1
                                border.color: "#ffffff"
                            }
                            Rectangle {
                                width: 10
                                height: 10
                                radius: 5
                                color: themeCardHost.tertiaryHex
                                border.width: 1
                                border.color: "#ffffff"
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: themeCardHost.themeName
                            font.pixelSize: 12
                            font.bold: themeCardHost.selected
                            color: AetherBridge.onSurface
                            elide: Text.ElideRight
                        }

                        Text {
                            text: themeCardHost.themeMode === "light"
                                ? AetherI18n.t("welcome.mode_light_tag")
                                : AetherI18n.t("welcome.mode_dark_tag")
                            font.pixelSize: 10
                            color: AetherBridge.onSurfaceMuted
                        }
                    }
                }
            }
        }
    }
}
