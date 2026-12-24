pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: themeStep

    property string modeFilter: "all"
    property string selectedPreset: "daily"
    property string selectedActiveTheme: ""
    property var selectedThemeIds: []
    property color safeAccent: AetherBridge.accentLabel
    property color safeAccentSubtle: Qt.rgba(AetherBridge.accentLabel.r, AetherBridge.accentLabel.g, AetherBridge.accentLabel.b, 0.14)
    property color accentBadgeBg: AetherBridge.primary
    property color accentBadgeFg: AetherBridge.surfaceColor
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 10

    signal presetChosen(string preset)
    signal activeThemeChosen(string themeId, bool isInstalled)
    signal themePackToggled(string themeId)
    signal themeSelectionReplaced(var ids)

    readonly property string effectiveActiveId: themeStep.selectedActiveTheme.length > 0
        ? themeStep.selectedActiveTheme
        : String(AetherBridge.activeTheme || "")

    readonly property var profileCards: [
        { id: "eco", icon: "\uf06c", titleKey: "welcome.profile_eco", descKey: "welcome.profile_eco_desc" },
        { id: "daily", icon: "\uf108", titleKey: "welcome.profile_daily", descKey: "welcome.profile_daily_desc" },
        { id: "developer", icon: "\uf121", titleKey: "welcome.profile_dev", descKey: "welcome.profile_dev_desc" }
    ]

    readonly property var unifiedCatalog: {
        const capList = (AetherBridge.welcomeCapabilities && Array.isArray(AetherBridge.welcomeCapabilities.theme_catalog))
            ? AetherBridge.welcomeCapabilities.theme_catalog
            : []
        if (capList.length > 0) {
            return capList
        }
        const avail = Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : []
        const out = []
        for (let i = 0; i < avail.length; i++) {
            const item = avail[i]
            if (!item || !item.id) continue
            out.push({
                id: String(item.id),
                name: String(item.name || item.id),
                mode: String(item.mode || "dark"),
                installed: true,
                default_wallpaper_thumb: String(item.default_wallpaper_thumb || ""),
                primary_color: item.primary_color ? String(item.primary_color) : "",
                secondary_color: item.secondary_color ? String(item.secondary_color) : "",
                tertiary_color: item.tertiary_color ? String(item.tertiary_color) : ""
            })
        }
        return out
    }

    readonly property var selectedMap: {
        const map = ({})
        const list = Array.isArray(themeStep.selectedThemeIds) ? themeStep.selectedThemeIds : []
        for (let i = 0; i < list.length; i++) {
            map[String(list[i])] = true
        }
        return map
    }

    readonly property var selectionStats: {
        let selected = 0
        let pending = 0
        const catalog = themeStep.unifiedCatalog
        for (let i = 0; i < catalog.length; i++) {
            const entry = catalog[i]
            if (!entry || !themeStep.selectedMap[String(entry.id)]) continue
            selected += 1
            if (!entry.installed) {
                pending += 1
            }
        }
        return { selected: selected, pending: pending }
    }

    readonly property string selectionSummaryText: {
        const stats = themeStep.selectionStats
        if (stats.pending > 0) {
            return AetherI18n.t("welcome.themes_selected_pending")
                .replace("{selected}", String(stats.selected))
                .replace("{pending}", String(stats.pending))
        }
        return AetherI18n.t("welcome.themes_selected_ready")
            .replace("{selected}", String(stats.selected))
    }

    readonly property var filteredThemes: {
        const list = themeStep.unifiedCatalog
        if (themeStep.modeFilter === "all") {
            return list
        }
        const out = []
        for (let i = 0; i < list.length; i++) {
            const entry = list[i]
            if (!entry) continue
            if (themeStep.modeFilter === "installed") {
                if (entry.installed) out.push(entry)
            } else if (String(entry.mode || "dark") === themeStep.modeFilter) {
                out.push(entry)
            }
        }
        return out
    }

    function applyStarterPack() {
        const ids = []
        const seen = ({})
        const catalog = themeStep.unifiedCatalog
        if (themeStep.effectiveActiveId.length > 0) {
            seen[themeStep.effectiveActiveId] = true
            ids.push(themeStep.effectiveActiveId)
        }
        let darkCount = 0
        let lightCount = 0
        for (let i = 0; i < catalog.length && (darkCount < 4 || lightCount < 2); i++) {
            const item = catalog[i]
            if (!item || !item.id) continue
            const tid = String(item.id)
            if (seen[tid]) continue
            const isLight = String(item.mode || "dark") === "light"
            if (isLight && lightCount < 2) {
                seen[tid] = true
                ids.push(tid)
                lightCount += 1
            } else if (!isLight && darkCount < 4) {
                seen[tid] = true
                ids.push(tid)
                darkCount += 1
            }
        }
        if (ids.length > 0) {
            themeStep.themeSelectionReplaced(ids)
        }
    }

    function applyOnlyActive() {
        if (themeStep.effectiveActiveId.length > 0) {
            themeStep.themeSelectionReplaced([themeStep.effectiveActiveId])
        }
    }

    spacing: 10

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.theme_heading")
            font.pixelSize: 18
            font.bold: true
            color: AetherBridge.onSurface
        }

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.theme_subtitle")
            font.pixelSize: 12
            color: AetherBridge.onSurfaceMuted
            elide: Text.ElideRight
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        AetherButton {
            implicitHeight: 28; fontSize: 10; horizontalPadding: 10
            text: AetherI18n.t("welcome.filter_all")
            active: themeStep.modeFilter === "all"
            onClicked: themeStep.modeFilter = "all"
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10; horizontalPadding: 10
            text: AetherI18n.t("welcome.filter_dark")
            active: themeStep.modeFilter === "dark"
            onClicked: themeStep.modeFilter = "dark"
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10; horizontalPadding: 10
            text: AetherI18n.t("welcome.filter_light")
            active: themeStep.modeFilter === "light"
            onClicked: themeStep.modeFilter = "light"
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10; horizontalPadding: 10
            text: AetherI18n.t("welcome.filter_installed")
            active: themeStep.modeFilter === "installed"
            onClicked: themeStep.modeFilter = "installed"
        }

        Item {
            Layout.fillWidth: true
        }

        Text {
            text: themeStep.selectionSummaryText
            color: themeStep.safeAccent
            font.pixelSize: 11
            font.bold: true
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10; horizontalPadding: 9
            variant: "ghost"
            text: AetherI18n.t("welcome.quick_starter")
            onClicked: themeStep.applyStarterPack()
        }

        AetherButton {
            implicitHeight: 28; fontSize: 10; horizontalPadding: 9
            variant: "ghost"
            text: AetherI18n.t("welcome.quick_only_active")
            onClicked: themeStep.applyOnlyActive()
        }
    }

    GridView {
        id: themeGrid
        Layout.fillWidth: true
        Layout.preferredHeight: 236
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cellWidth: Math.max(200, Math.floor(width / 3))
        cellHeight: 118
        model: themeStep.filteredThemes

        delegate: Item {
            id: themeCardHost
            required property var modelData
            readonly property string themeId: String(modelData && modelData.id ? modelData.id : "")
            readonly property string themeName: String(modelData && modelData.name ? modelData.name : themeId)
            readonly property string themeMode: String(modelData && modelData.mode ? modelData.mode : "dark")
            readonly property bool isInstalled: modelData && modelData.installed !== undefined ? Boolean(modelData.installed) : true
            readonly property bool isActiveTheme: themeStep.effectiveActiveId === themeId
            readonly property bool isChecked: Boolean(themeStep.selectedMap[themeId])
            readonly property string thumbPath: String(modelData && modelData.default_wallpaper_thumb ? modelData.default_wallpaper_thumb : "")
            readonly property color swatchPrimary: (modelData && modelData.primary_color && String(modelData.primary_color).length > 0)
                ? String(modelData.primary_color)
                : AetherBridge.primary
            readonly property color swatchSecondary: (modelData && modelData.secondary_color && String(modelData.secondary_color).length > 0)
                ? String(modelData.secondary_color)
                : swatchPrimary
            readonly property color swatchTertiary: (modelData && modelData.tertiary_color && String(modelData.tertiary_color).length > 0)
                ? String(modelData.tertiary_color)
                : swatchPrimary

            width: themeGrid.cellWidth
            height: themeGrid.cellHeight

            AetherGlassCard {
                anchors.fill: parent
                anchors.margins: 5
                interactive: true
                active: themeCardHost.isActiveTheme
                cardRadius: themeStep.rowRadius
                padding: 7
                onClicked: {
                    if (themeCardHost.themeId.length > 0) {
                        themeStep.activeThemeChosen(themeCardHost.themeId, themeCardHost.isInstalled)
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Math.max(3, themeStep.rowRadius - 3)
                        clip: true
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: themeCardHost.swatchPrimary }
                            GradientStop { position: 0.55; color: themeCardHost.swatchSecondary }
                            GradientStop { position: 1.0; color: themeCardHost.swatchTertiary }
                        }

                        Image {
                            anchors.fill: parent
                            visible: themeCardHost.thumbPath.length > 0
                            source: themeCardHost.thumbPath.length > 0 ? ("file://" + themeCardHost.thumbPath) : ""
                            fillMode: Image.PreserveAspectCrop
                            sourceSize.width: 320
                            sourceSize.height: 180
                            asynchronous: true
                            cache: false
                            smooth: !AetherBridge.isPixelArtTheme
                            mipmap: !AetherBridge.isPixelArtTheme
                        }

                        Rectangle {
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.margins: 6
                            implicitHeight: 20
                            implicitWidth: statusPillRow.implicitWidth + 10
                            radius: Math.max(3, themeStep.rowRadius - 4)
                            color: themeCardHost.isActiveTheme
                                ? themeStep.accentBadgeBg
                                : Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.84)
                            border.width: themeCardHost.isActiveTheme ? 0 : 1
                            border.color: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.65)

                            Row {
                                id: statusPillRow
                                anchors.centerIn: parent
                                spacing: 4

                                Text {
                                    text: themeCardHost.isActiveTheme
                                        ? "\uf005"
                                        : (themeCardHost.isInstalled ? "\uf00c" : "\uf019")
                                    font.pixelSize: 8
                                    color: themeCardHost.isActiveTheme
                                        ? themeStep.accentBadgeFg
                                        : (themeCardHost.isInstalled ? themeStep.safeAccent : AetherBridge.onSurface)
                                }

                                Text {
                                    text: themeCardHost.isActiveTheme
                                        ? AetherI18n.t("welcome.theme_active_tag")
                                        : (themeCardHost.isInstalled
                                            ? AetherI18n.t("welcome.theme_installed_tag")
                                            : AetherI18n.t("welcome.theme_download_tag"))
                                    font.pixelSize: 9
                                    font.bold: true
                                    color: themeCardHost.isActiveTheme
                                        ? themeStep.accentBadgeFg
                                        : AetherBridge.onSurface
                                }
                            }
                        }

                        Rectangle {
                            id: checkToggle
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.margins: 6
                            width: 22
                            height: 22
                            radius: Math.max(3, themeStep.rowRadius - 4)
                            color: themeCardHost.isChecked
                                ? themeStep.accentBadgeBg
                                : Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.82)
                            border.width: 1
                            border.color: themeCardHost.isChecked
                                ? themeStep.accentBadgeBg
                                : Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.45)

                            Text {
                                anchors.centerIn: parent
                                visible: themeCardHost.isChecked
                                text: "\uf00c"
                                font.pixelSize: 10
                                font.bold: true
                                color: themeStep.accentBadgeFg
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: function (mouse) {
                                    mouse.accepted = true
                                    themeStep.themePackToggled(themeCardHost.themeId)
                                }
                            }
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.margins: 6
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
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: themeCardHost.themeName
                            font.pixelSize: 11
                            font.bold: themeCardHost.isActiveTheme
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

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Text {
            text: "\uf05a"
            color: themeStep.safeAccent
            font.pixelSize: 11
        }

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.community_themes_note")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
            elide: Text.ElideRight
        }
    }

    Text {
        Layout.fillWidth: true
        Layout.topMargin: 2
        text: AetherI18n.t("welcome.profile_heading")
        font.pixelSize: 13
        font.bold: true
        color: AetherBridge.onSurface
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        Repeater {
            model: themeStep.profileCards

            delegate: AetherGlassCard {
                id: profCard
                required property var modelData
                readonly property string pid: String(modelData.id)
                readonly property bool selected: themeStep.selectedPreset === pid

                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: profCol.implicitHeight + 22
                implicitHeight: profCol.implicitHeight + 22
                interactive: true
                active: profCard.selected
                cardRadius: themeStep.rowRadius
                padding: 11
                onClicked: themeStep.presetChosen(profCard.pid)

                ColumnLayout {
                    id: profCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 5

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 7

                        Rectangle {
                            Layout.preferredWidth: 24
                            Layout.preferredHeight: 24
                            radius: Math.max(4, themeStep.rowRadius - 3)
                            color: profCard.selected ? themeStep.accentBadgeBg : themeStep.safeAccentSubtle

                            Text {
                                anchors.centerIn: parent
                                text: String(profCard.modelData.icon)
                                color: profCard.selected ? themeStep.accentBadgeFg : themeStep.safeAccent
                                font.pixelSize: 11
                            }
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
