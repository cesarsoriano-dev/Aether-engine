pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: themeStep

    property string modeFilter: "all"
    property string selectedPreset: "daily"
    property color safeAccent: AetherBridge.accentLabel
    property color safeAccentSubtle: Qt.rgba(AetherBridge.accentLabel.r, AetherBridge.accentLabel.g, AetherBridge.accentLabel.b, 0.14)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal presetChosen(string preset)

    readonly property var profileCards: [
        { id: "eco", icon: "\uf06c", titleKey: "welcome.profile_eco", descKey: "welcome.profile_eco_desc" },
        { id: "daily", icon: "\uf108", titleKey: "welcome.profile_daily", descKey: "welcome.profile_daily_desc" },
        { id: "developer", icon: "\uf121", titleKey: "welcome.profile_dev", descKey: "welcome.profile_dev_desc" }
    ]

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

    spacing: 12

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Text {
                text: AetherI18n.t("welcome.theme_heading")
                font.pixelSize: 17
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
            implicitHeight: 28; fontSize: 10
            text: AetherI18n.t("welcome.filter_all")
            active: themeStep.modeFilter === "all"
            onClicked: themeStep.modeFilter = "all"
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10
            text: AetherI18n.t("welcome.filter_dark")
            active: themeStep.modeFilter === "dark"
            onClicked: themeStep.modeFilter = "dark"
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10
            text: AetherI18n.t("welcome.filter_light")
            active: themeStep.modeFilter === "light"
            onClicked: themeStep.modeFilter = "light"
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10
            variant: "ghost"
            text: AetherI18n.t("catalog_open_from_welcome")
            onClicked: AetherBridge.requestOpenSettingsSection("appearance")
        }
    }

    GridView {
        id: themeGrid
        Layout.fillWidth: true
        Layout.preferredHeight: 230
        clip: true
        cellWidth: Math.max(200, Math.floor(width / 3))
        cellHeight: 112
        model: themeStep.filteredThemes

        delegate: Item {
            id: themeCardHost
            required property var modelData
            readonly property string themeId: String(modelData && modelData.id ? modelData.id : "")
            readonly property string themeName: String(modelData && modelData.name ? modelData.name : themeId)
            readonly property string themeMode: String(modelData && modelData.mode ? modelData.mode : "dark")
            readonly property string thumbPath: String(modelData && modelData.default_wallpaper_thumb ? modelData.default_wallpaper_thumb : "")
            readonly property color swatchPrimary: (modelData && modelData.primary_color) ? String(modelData.primary_color) : AetherBridge.primary
            readonly property color swatchSecondary: (modelData && modelData.secondary_color) ? String(modelData.secondary_color) : swatchPrimary
            readonly property color swatchTertiary: (modelData && modelData.tertiary_color) ? String(modelData.tertiary_color) : swatchPrimary
            readonly property bool selected: AetherBridge.activeTheme === themeId

            width: themeGrid.cellWidth
            height: themeGrid.cellHeight

            AetherGlassCard {
                anchors.fill: parent
                anchors.margins: 4
                interactive: true
                active: themeCardHost.selected
                cardRadius: themeStep.rowRadius
                padding: 6
                onClicked: {
                    if (themeCardHost.themeId.length > 0) {
                        AetherBridge.requestApplyTheme(themeCardHost.themeId)
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 4

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Math.max(2, themeStep.rowRadius - 2)
                        clip: true
                        color: AetherBridge.surfaceContainer

                        Image {
                            anchors.fill: parent
                            visible: themeCardHost.thumbPath.length > 0
                            source: themeCardHost.thumbPath.length > 0 ? ("file://" + themeCardHost.thumbPath) : ""
                            fillMode: Image.PreserveAspectCrop
                            sourceSize.width: 280
                            sourceSize.height: 158
                            asynchronous: true
                            cache: false
                            smooth: !AetherBridge.isPixelArtTheme
                            mipmap: !AetherBridge.isPixelArtTheme
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.margins: 5
                            spacing: 3

                            Rectangle {
                                width: 9; height: 9; radius: 5
                                color: themeCardHost.swatchPrimary
                                border.width: 1
                                border.color: AetherBridge.surfaceColor
                            }
                            Rectangle {
                                width: 9; height: 9; radius: 5
                                color: themeCardHost.swatchSecondary
                                border.width: 1
                                border.color: AetherBridge.surfaceColor
                            }
                            Rectangle {
                                width: 9; height: 9; radius: 5
                                color: themeCardHost.swatchTertiary
                                border.width: 1
                                border.color: AetherBridge.surfaceColor
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        Text {
                            Layout.fillWidth: true
                            text: themeCardHost.themeName
                            font.pixelSize: 11
                            font.bold: themeCardHost.selected
                            color: AetherBridge.onSurface
                            elide: Text.ElideRight
                        }

                        Text {
                            text: themeCardHost.themeMode === "light"
                                ? AetherI18n.t("welcome.mode_light_tag")
                                : AetherI18n.t("welcome.mode_dark_tag")
                            font.pixelSize: 9
                            color: AetherBridge.onSurfaceMuted
                        }
                    }
                }
            }
        }
    }

    Text {
        Layout.fillWidth: true
        text: AetherI18n.t("welcome.profile_heading")
        font.pixelSize: 13
        font.bold: true
        color: AetherBridge.onSurface
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Repeater {
            model: themeStep.profileCards

            delegate: AetherGlassCard {
                id: profCard
                required property var modelData
                readonly property string pid: String(modelData.id)
                readonly property bool selected: themeStep.selectedPreset === pid

                Layout.fillWidth: true
                implicitHeight: profCol.implicitHeight + 20
                interactive: true
                active: profCard.selected
                cardRadius: themeStep.rowRadius
                padding: 10
                onClicked: themeStep.presetChosen(profCard.pid)

                ColumnLayout {
                    id: profCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            text: String(profCard.modelData.icon)
                            color: themeStep.safeAccent
                            font.pixelSize: 12
                        }

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t(String(profCard.modelData.titleKey))
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.bold: true
                            elide: Text.ElideRight
                        }

                        Text {
                            visible: profCard.selected
                            text: "\uf00c"
                            color: themeStep.safeAccent
                            font.pixelSize: 11
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t(String(profCard.modelData.descKey))
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }
}
