pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Widgets
import "../bridge"
import "../components"
import "appearance"

ColumnLayout {
    id: appearanceTab

    signal openToolRequested(string toolUrl)

    spacing: 12

    property bool showUninstalledApps: false
    property bool showThemeCatalog: false
    property string themeSearchQuery: ""
    property string themeModeFilter: "all"

    readonly property var filteredThemes: {
        const list = Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : []
        const q = appearanceTab.themeSearchQuery.trim().toLowerCase()
        const modeFilter = appearanceTab.themeModeFilter
        const out = []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (!item) continue
            const mode = String(item.mode || "dark").toLowerCase()
            if (modeFilter === "dark" && mode === "light") continue
            if (modeFilter === "light" && mode !== "light") continue
            if (q.length > 0) {
                const hay = (
                    String(item.name || "") + " "
                    + String(item.id || "") + " "
                    + String(item.author || "") + " "
                    + String(item.family || "") + " "
                    + mode
                ).toLowerCase()
                if (hay.indexOf(q) === -1) continue
            }
            out.push(item)
        }
        return out
    }

    readonly property int themePageCount: Math.max(1, Math.ceil(appearanceTab.filteredThemes.length / 4))
    readonly property int currentThemePage: {
        if (themesGrid.width <= 0) return 1
        const maxX = Math.max(0, themesGrid.contentWidth - themesGrid.width)
        if (maxX <= 1) return 1
        return Math.max(1, Math.min(appearanceTab.themePageCount, Math.round(themesGrid.contentX / themesGrid.width) + 1))
    }

    function scrollThemesTo(targetX) {
        const maxX = Math.max(0, themesGrid.contentWidth - themesGrid.width)
        const clamped = Math.max(0, Math.min(maxX, Math.round(targetX)))
        if (AetherBridge.effectiveMotionMs > 0) {
            carouselScrollAnim.stop()
            carouselScrollAnim.to = clamped
            carouselScrollAnim.start()
        } else {
            themesGrid.contentX = clamped
        }
    }

    function stepThemePage(delta) {
        const pageW = Math.max(themesGrid.cellWidth * 2, themesGrid.width)
        appearanceTab.scrollThemesTo(themesGrid.contentX + delta * pageW)
    }

    onFilteredThemesChanged: {
        carouselScrollAnim.stop()
        themesGrid.contentX = 0
    }

    readonly property string primaryMonitor: Quickshell.screens.length > 0 && Quickshell.screens[0]
        ? String(Quickshell.screens[0].name)
        : "DP-1"

    readonly property var systemStandardIntegrations: {
        const out = []
        const list = AetherBridge.appIntegrations
        if (!Array.isArray(list)) return out
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (item && String(item.tier) === "system_standard" && String(item.presence) !== "not_installed") {
                out.push(item)
            }
        }
        return out
    }

    readonly property var detectedAppIntegrations: {
        const out = []
        const list = AetherBridge.appIntegrations
        if (!Array.isArray(list)) return out
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (item && String(item.tier) === "detected_app" && String(item.presence) !== "not_installed") {
                out.push(item)
            }
        }
        return out
    }

    readonly property var uninstalledIntegrations: {
        const out = []
        const list = AetherBridge.appIntegrations
        if (!Array.isArray(list)) return out
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (item && String(item.presence) === "not_installed") {
                out.push(item)
            }
        }
        return out
    }

    function formatIntegrationName(targetId) {
        const key = String(targetId || "")
        const names = {
            xdg_portal: "XDG Portal",
            universal_palette: "Universal Palette",
            gtk3: "GTK3",
            gtk4: "GTK4",
            qt5ct: "Qt5ct",
            qt6ct: "Qt6ct",
            ghostty: "Ghostty",
            kitty: "Kitty",
            alacritty: "Alacritty",
            foot: "Foot",
            wezterm: "WezTerm",
            neovim: "Neovim",
            zed: "Zed",
            helix: "Helix",
            vscode: "VS Code",
            btop: "btop",
            firefox: "Firefox",
            zen: "Zen Browser",
            spicetify: "Spicetify",
            vesktop: "Vesktop",
            obsidian: "Obsidian",
            zellij: "Zellij",
            tmux: "tmux",
            starship: "Starship"
        }
        return names[key] || key.toUpperCase()
    }

    Component.onCompleted: AetherBridge.requestRefreshAppIntegrations()

    RowLayout {
        Layout.fillWidth: true

        Text {
            text: AetherI18n.t("nav_appearance")
            color: AetherBridge.onSurface
            font.pixelSize: 16
            font.bold: true
        }

        Item { Layout.fillWidth: true }

        AetherButton {
            icon: "\uf53f"
            text: AetherI18n.t("open_studio")
            onClicked: appearanceTab.openToolRequested("tools/ThemeStudio.qml")
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: themesCarouselCol.implicitHeight + 28
        padding: 14

        ColumnLayout {
            id: themesCarouselCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                AetherIconLabel {
                    icon: "\uf53f"
                    text: AetherI18n.t("installed_themes")
                        + " (" + appearanceTab.filteredThemes.length + "/" + AetherBridge.availableThemes.length + ")"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.accentLabel
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Rectangle {
                    visible: AetherBridge.isPixelArtTheme
                    implicitWidth: pixelBadgeLabel.implicitWidth + 14
                    implicitHeight: 22
                    radius: 4
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.primary

                    Text {
                        id: pixelBadgeLabel
                        anchors.centerIn: parent
                        text: AetherI18n.t("pixel_art_native_badge")
                        color: AetherBridge.accentLabel
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    icon: "\uf019"
                    text: appearanceTab.showThemeCatalog
                        ? AetherI18n.t("catalog_toggle_close")
                        : AetherI18n.t("catalog_toggle_open")
                    variant: "secondary"
                    implicitHeight: 26
                    horizontalPadding: 10
                    fontSize: 11
                    active: appearanceTab.showThemeCatalog
                    onClicked: appearanceTab.showThemeCatalog = !appearanceTab.showThemeCatalog
                }

                AetherSearchField {
                    Layout.preferredWidth: 230
                    text: appearanceTab.themeSearchQuery
                    placeholderText: AetherI18n.t("themes_search_ph")
                    onQueryEdited: function (newText) {
                        appearanceTab.themeSearchQuery = newText
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                AetherButton {
                    text: AetherI18n.t("themes_filter_all")
                    implicitHeight: 26
                    horizontalPadding: 10
                    fontSize: 11
                    active: appearanceTab.themeModeFilter === "all"
                    onClicked: appearanceTab.themeModeFilter = "all"
                }

                AetherButton {
                    icon: "\uf186"
                    text: AetherI18n.t("themes_filter_dark")
                    implicitHeight: 26
                    horizontalPadding: 10
                    fontSize: 11
                    active: appearanceTab.themeModeFilter === "dark"
                    onClicked: appearanceTab.themeModeFilter = "dark"
                }

                AetherButton {
                    icon: "\uf185"
                    text: AetherI18n.t("themes_filter_light")
                    implicitHeight: 26
                    horizontalPadding: 10
                    fontSize: 11
                    active: appearanceTab.themeModeFilter === "light"
                    onClicked: appearanceTab.themeModeFilter = "light"
                }

                Item { Layout.fillWidth: true }

                Text {
                    visible: appearanceTab.filteredThemes.length > 0
                    text: appearanceTab.currentThemePage + " / " + appearanceTab.themePageCount
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    font.features: ({ "tnum": 1 })
                }

                AetherButton {
                    icon: "\uf053"
                    directionalIcon: true
                    variant: "secondary"
                    implicitHeight: 26
                    horizontalPadding: 9
                    enabledState: themesGrid.contentX > 2
                    onClicked: appearanceTab.stepThemePage(-1)
                }

                AetherButton {
                    icon: "\uf054"
                    directionalIcon: true
                    variant: "secondary"
                    implicitHeight: 26
                    horizontalPadding: 9
                    enabledState: themesGrid.contentX < Math.max(0, themesGrid.contentWidth - themesGrid.width - 2)
                    onClicked: appearanceTab.stepThemePage(1)
                }
            }

            Loader {
                id: catalogSectionLoader
                Layout.fillWidth: true
                visible: appearanceTab.showThemeCatalog
                active: appearanceTab.showThemeCatalog
                asynchronous: true
                source: appearanceTab.showThemeCatalog ? Qt.resolvedUrl("HubThemeCatalogSection.qml") : ""
            }

            Text {
                visible: appearanceTab.filteredThemes.length === 0
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                padding: 18
                text: AetherI18n.t("no_results")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 12
            }

            Item {
                visible: appearanceTab.filteredThemes.length > 0
                Layout.fillWidth: true
                implicitHeight: 176

                NumberAnimation {
                    id: carouselScrollAnim
                    target: themesGrid
                    property: "contentX"
                    duration: Math.max(120, AetherBridge.effectiveMotionMs)
                    easing.type: Easing.OutCubic
                }

                WheelHandler {
                    target: null
                    onWheel: function (event) {
                        const delta = event.angleDelta.x !== 0 ? event.angleDelta.x : event.angleDelta.y
                        if (delta === 0) return
                        const step = Math.max(140, Math.round(themesGrid.cellWidth * 0.72))
                        appearanceTab.scrollThemesTo(themesGrid.contentX + (delta > 0 ? -step : step))
                        event.accepted = true
                    }
                }

                GridView {
                    id: themesGrid
                    anchors.fill: parent
                    clip: true
                    flow: GridView.TopToBottom
                    flickableDirection: Flickable.HorizontalFlick
                    boundsBehavior: Flickable.StopAtBounds
                    cellWidth: Math.max(220, Math.floor(width / 2))
                    cellHeight: 88
                    model: appearanceTab.filteredThemes

                    delegate: Item {
                        id: themeSlot
                        required property var modelData
                        readonly property bool isSelected: String(themeSlot.modelData.id) === AetherBridge.activeTheme
                        readonly property string modeStr: String(themeSlot.modelData.mode || "dark")
                        readonly property bool cardIsPixelArt: String(themeSlot.modelData.rendering_style || "") === "pixel_art"
                            || String(themeSlot.modelData.id || "").startsWith("pixel-")
                            || String(themeSlot.modelData.id || "") === "gameboy-sage"
                            || String(themeSlot.modelData.id || "") === "cyber-bit"

                        width: themesGrid.cellWidth
                        height: themesGrid.cellHeight

                        AetherGlassCard {
                            anchors.fill: parent
                            anchors.rightMargin: 8
                            anchors.bottomMargin: 8
                            cardRadius: themeSlot.cardIsPixelArt ? 4 : 12
                            interactive: true
                            active: themeSlot.isSelected
                            padding: 9
                            ambientImageSource: themeSlot.modelData.default_wallpaper_thumb
                                ? "file://" + String(themeSlot.modelData.default_wallpaper_thumb)
                                : ""
                            ambientOpacity: 0.22
                            onClicked: AetherBridge.requestApplyTheme(String(themeSlot.modelData.id))

                            RowLayout {
                                anchors.fill: parent
                                spacing: 10

                                ClippingRectangle {
                                    implicitWidth: 74
                                    implicitHeight: 54
                                    radius: themeSlot.cardIsPixelArt ? 3 : 8
                                    color: AetherBridge.glassPillBg
                                    contentUnderBorder: true
                                    border.width: 1
                                    border.color: themeSlot.isSelected ? AetherBridge.primary : AetherBridge.outline

                                    Image {
                                        anchors.fill: parent
                                        asynchronous: true
                                        cache: false
                                        smooth: !themeSlot.cardIsPixelArt
                                        mipmap: !themeSlot.cardIsPixelArt
                                        fillMode: Image.PreserveAspectCrop
                                        sourceSize.width: 148
                                        sourceSize.height: 108
                                        source: themeSlot.modelData.default_wallpaper_thumb
                                            ? "file://" + String(themeSlot.modelData.default_wallpaper_thumb)
                                            : ""
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 4

                                    Text {
                                        text: String(themeSlot.modelData.name || themeSlot.modelData.id)
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 12
                                        font.weight: Font.Bold
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6

                                        Rectangle {
                                            implicitWidth: modeChipLbl.implicitWidth + 10
                                            implicitHeight: 16
                                            radius: 8
                                            color: themeSlot.isSelected ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                                            border.width: 1
                                            border.color: themeSlot.isSelected ? AetherBridge.primary : AetherBridge.outline

                                            Text {
                                                id: modeChipLbl
                                                anchors.centerIn: parent
                                                text: themeSlot.modeStr
                                                color: AetherBridge.accentLabel
                                                font.pixelSize: 9
                                                font.weight: Font.DemiBold
                                            }
                                        }

                                        Text {
                                            text: String(themeSlot.modelData.author || "")
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 10
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                    }
                                }

                                Rectangle {
                                    visible: themeSlot.isSelected
                                    implicitWidth: 22
                                    implicitHeight: 22
                                    radius: 11
                                    color: AetherBridge.primary

                                    Text {
                                        anchors.centerIn: parent
                                        text: "\uf00c"
                                        color: AetherBridge.surfaceColor
                                        font.pixelSize: 10
                                        font.bold: true
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                visible: appearanceTab.themePageCount > 1
                Layout.fillWidth: true
                implicitHeight: 3
                radius: 2
                color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.16)

                Rectangle {
                    readonly property real maxScroll: Math.max(1, themesGrid.contentWidth - themesGrid.width)
                    readonly property real thumbFrac: Math.max(0.12, Math.min(1.0, themesGrid.width / Math.max(1, themesGrid.contentWidth)))
                    readonly property real posFrac: Math.max(0.0, Math.min(1.0, themesGrid.contentX / maxScroll))
                    y: 0
                    height: parent.height
                    radius: 2
                    width: Math.max(24, Math.round(parent.width * thumbFrac))
                    x: Math.round((parent.width - width) * posFrac)
                    color: AetherBridge.primary
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true

        Text {
            text: AetherI18n.t("theme_wallpapers") + " (" + AetherBridge.availableWallpapers.length + ")"
            color: AetherBridge.accentLabel
            font.pixelSize: 12
            font.bold: true
        }

        Item { Layout.fillWidth: true }

        AetherButton {
            icon: "\uf074"
            text: AetherI18n.t("next_wallpaper")
            variant: "primary"
            onClicked: AetherBridge.requestNextWallpaper(appearanceTab.primaryMonitor)
        }
    }

    Flickable {
        Layout.fillWidth: true
        implicitHeight: 122
        clip: true
        contentWidth: wpRow.implicitWidth
        contentHeight: 122

        RowLayout {
            id: wpRow
            spacing: 10

            Repeater {
                model: AetherBridge.availableWallpapers

                ClippingRectangle {
                    id: wpTile
                    required property var modelData
                    implicitWidth: 164
                    implicitHeight: 110
                    radius: Math.max(8, AetherBridge.geometryRounding - 4)
                    color: AetherBridge.glassPillBg
                    contentUnderBorder: true
                    border.width: 1
                    border.color: wpMouse.containsMouse
                        ? AetherBridge.primary
                        : AetherBridge.outline

                    Image {
                        anchors.fill: parent
                        asynchronous: true
                        cache: false
                        fillMode: Image.PreserveAspectCrop
                        source: wpTile.modelData.thumbnail_path
                            ? "file://" + String(wpTile.modelData.thumbnail_path)
                            : ""
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: 26
                        color: Qt.rgba(0, 0, 0, 0.68)

                        Text {
                            anchors.centerIn: parent
                            width: parent.width - 12
                            text: String(wpTile.modelData.path || "").split("/").pop()
                            color: "#ffffff"
                            font.pixelSize: 10
                            elide: Text.ElideRight
                        }
                    }

                        MouseArea {
                            id: wpMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.requestSetWallpaper(
                                appearanceTab.primaryMonitor,
                                String(wpTile.modelData.path)
                            )
                        }
                    }
                }
            }
        }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: barCfgCol.implicitHeight + 28

        ColumnLayout {
            id: barCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf2d0"
                text: AetherI18n.t("bar_layout_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.accentLabel
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("bar_style_islands")
                    active: AetherBridge.barStyle === "floating_islands"
                    onClicked: AetherBridge.requestSetBarStyle("floating_islands")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("bar_style_full")
                    active: AetherBridge.barStyle === "full_glass"
                    onClicked: AetherBridge.requestSetBarStyle("full_glass")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("bar_style_minimal")
                    active: AetherBridge.barStyle === "minimal_pill"
                    onClicked: AetherBridge.requestSetBarStyle("minimal_pill")
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf077"
                    text: AetherI18n.t("bar_pos_top")
                    active: AetherBridge.barPosition === "top"
                    onClicked: AetherBridge.requestSetBarPosition("top")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf053"
                    text: AetherI18n.t("bar_pos_left")
                    active: AetherBridge.barPosition === "left"
                    onClicked: AetherBridge.requestSetBarPosition("left")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf054"
                    text: AetherI18n.t("bar_pos_right")
                    active: AetherBridge.barPosition === "right"
                    onClicked: AetherBridge.requestSetBarPosition("right")
                }
            }

            HubBarSurfaceSection {
                Layout.fillWidth: true
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: grainCfgCol.implicitHeight + 28

        ColumnLayout {
            id: grainCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            readonly property int displayedOpacityMilli: Math.max(
                0,
                Math.min(60, Math.round(AetherBridge.theme.resolvedSurfaceGrainOpacity * 1000))
            )
            readonly property bool grainNoneActive: AetherBridge.surfaceGrainOverride === "none"
                || (AetherBridge.surfaceGrainOverride === "auto"
                    && String(AetherBridge.theme.resolvedSurfaceGrain || "").toLowerCase() === "none")

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    Layout.fillWidth: true
                    icon: "\uf00a"
                    text: AetherI18n.t("surface_grain_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.accentLabel
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Text {
                    text: (grainCfgCol.displayedOpacityMilli / 10).toFixed(1) + "%"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }

            Flow {
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: [
                        { id: "auto", key: "surface_grain_auto" },
                        { id: "none", key: "surface_grain_none" },
                        { id: "bayer_dither", key: "surface_grain_bayer_dither" },
                        { id: "paper_fiber", key: "surface_grain_paper_fiber" },
                        { id: "film_subtle", key: "surface_grain_film_subtle" }
                    ]

                    delegate: AetherButton {
                        required property var modelData
                        text: AetherI18n.t(modelData.key)
                        active: AetherBridge.surfaceGrainOverride === modelData.id
                        onClicked: {
                            const nextOpacity = modelData.id === "auto"
                                ? null
                                : (AetherBridge.surfaceGrainOpacityOverrideMilli >= 0
                                    ? AetherBridge.surfaceGrainOpacityOverrideMilli
                                    : null)
                            AetherBridge.requestSetSurfaceGrain(modelData.id, nextOpacity)
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                opacity: grainCfgCol.grainNoneActive ? 0.5 : 1.0

                Text {
                    text: AetherI18n.t("surface_grain_opacity")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                AetherSlider {
                    Layout.fillWidth: true
                    enabled: !grainCfgCol.grainNoneActive
                    from: 0
                    to: 60
                    stepSize: 5
                    value: grainCfgCol.displayedOpacityMilli
                    onMoved: function (newValue) {
                        AetherBridge.requestSetSurfaceGrain(
                            AetherBridge.surfaceGrainOverride,
                            Math.round(newValue)
                        )
                    }
                }
            }
        }
    }

    LauncherStyleGallery {
        Layout.fillWidth: true
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: cursorCfgCol.implicitHeight + 28

        ColumnLayout {
            id: cursorCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf245"
                    text: AetherI18n.t("cursor_card_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.accentLabel
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                    Layout.fillWidth: true
                }

                Rectangle {
                    implicitWidth: cursorBadgeText.implicitWidth + 16
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: cursorBadgeText
                        anchors.centerIn: parent
                        text: AetherBridge.resolvedCursorTheme + " · SVG"
                        color: AetherBridge.accentLabel
                        font.pixelSize: 10
                        font.bold: true
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Text {
                    text: AetherI18n.t("cursor_size_label") + " (" + AetherBridge.cursorSize + " px)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 165
                }

                AetherSlider {
                    Layout.fillWidth: true
                    from: 16
                    to: 64
                    stepSize: 2
                    value: AetherBridge.cursorSize
                    onMoved: function (val) {
                        AetherBridge.requestSetCursorSize(Math.round(val))
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: AetherI18n.t("wp_transition_title")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        Layout.fillWidth: true
                    }

                    AetherButton {
                        icon: "\uf04b"
                        text: AetherI18n.t("wp_transition_preview")
                        variant: "secondary"
                        implicitHeight: 26
                        horizontalPadding: 10
                        fontSize: 11
                        onClicked: AetherBridge.requestPreviewWallpaperTransition()
                    }
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: [
                            { id: "auto", key: "wp_transition_auto" },
                            { id: "crossfade_organic", key: "wp_transition_dissolve" },
                            { id: "radial_mist", key: "wp_transition_mist" },
                            { id: "prismatic_wipe", key: "wp_transition_prismatic" },
                            { id: "glacial_fracture", key: "wp_transition_glacial" },
                            { id: "pixel_dissolve", key: "wp_transition_pixel" },
                            { id: "eclipse_iris", key: "wp_transition_eclipse" }
                        ]

                        delegate: AetherButton {
                            id: shaderBtn
                            required property var modelData
                            text: AetherI18n.t(shaderBtn.modelData.key)
                            implicitHeight: 28
                            horizontalPadding: 10
                            fontSize: 11
                            active: AetherBridge.wallpaperTransitionMode === shaderBtn.modelData.id
                            onClicked: AetherBridge.setWallpaperTransitionMode(shaderBtn.modelData.id)
                        }
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 96

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            AetherIconLabel {
                icon: "\uf00a"
                text: AetherI18n.t("dock_settings_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.accentLabel
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf06e"
                    text: AetherI18n.t("dock_always")
                    active: AetherBridge.dockMode === "always_visible"
                    onClicked: AetherBridge.requestSetDockMode("always_visible")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf0d0"
                    text: AetherI18n.t("dock_intellihide")
                    active: AetherBridge.dockMode === "intelli_hide"
                    onClicked: AetherBridge.requestSetDockMode("intelli_hide")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf070"
                    text: AetherI18n.t("dock_disabled")
                    active: AetherBridge.dockMode === "disabled"
                    onClicked: AetherBridge.requestSetDockMode("disabled")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: appsIntegrationCol.implicitHeight + 28

        ColumnLayout {
            id: appsIntegrationCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            readonly property real accentLum: 0.2126 * AetherBridge.accentLabel.r + 0.7152 * AetherBridge.accentLabel.g + 0.0722 * AetherBridge.accentLabel.b
            readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
            readonly property color safeAccent: Math.abs(appsIntegrationCol.accentLum - appsIntegrationCol.surfaceLum) < 0.24
                ? AetherBridge.onSurface
                : AetherBridge.accentLabel

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf121"
                    text: AetherI18n.t("apps_integration_title")
                    iconColor: appsIntegrationCol.safeAccent
                    textColor: appsIntegrationCol.safeAccent
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    icon: "\uf021"
                    text: AetherI18n.t("apps_sync_button")
                    variant: "primary"
                    implicitHeight: 28
                    onClicked: AetherBridge.requestSyncAppIntegrations()
                }
            }

            Text {
                text: AetherI18n.t("apps_tier_standards")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                font.bold: true
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 4
                columnSpacing: 8
                rowSpacing: 8

                Repeater {
                    model: appearanceTab.systemStandardIntegrations

                    Rectangle {
                        id: stdBadge
                        required property var modelData
                        readonly property bool linked: String(stdBadge.modelData.presence) === "installed_and_linked"

                        Layout.fillWidth: true
                        implicitHeight: 42
                        radius: 8
                        color: stdBadge.linked
                            ? AetherBridge.primarySubtle
                            : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: stdBadge.linked
                            ? appsIntegrationCol.safeAccent
                            : AetherBridge.outline

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 1

                            Text {
                                text: appearanceTab.formatIntegrationName(stdBadge.modelData.target)
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                                font.bold: true
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }

                            Text {
                                text: stdBadge.linked
                                    ? AetherI18n.t("apps_linked")
                                    : AetherI18n.t("apps_pending")
                                color: stdBadge.linked
                                    ? appsIntegrationCol.safeAccent
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                font.bold: stdBadge.linked
                            }
                        }
                    }
                }
            }

            Text {
                text: AetherI18n.t("apps_tier_detected")
                    + " (" + appearanceTab.detectedAppIntegrations.length + ")"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                font.bold: true
            }

            Text {
                visible: appearanceTab.detectedAppIntegrations.length === 0
                text: AetherI18n.t("apps_none_detected")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
            }

            GridLayout {
                visible: appearanceTab.detectedAppIntegrations.length > 0
                Layout.fillWidth: true
                columns: 4
                columnSpacing: 8
                rowSpacing: 8

                Repeater {
                    model: appearanceTab.detectedAppIntegrations

                    Rectangle {
                        id: appBadge
                        required property var modelData
                        readonly property bool linked: String(appBadge.modelData.presence) === "installed_and_linked"

                        Layout.fillWidth: true
                        implicitHeight: 42
                        radius: 8
                        color: appBadge.linked
                            ? AetherBridge.primarySubtle
                            : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: appBadge.linked
                            ? appsIntegrationCol.safeAccent
                            : AetherBridge.outline

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 1

                            Text {
                                text: appearanceTab.formatIntegrationName(appBadge.modelData.target)
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                                font.bold: true
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }

                            Text {
                                text: appBadge.linked
                                    ? AetherI18n.t("apps_linked")
                                    : (Boolean(appBadge.modelData.opt_in_only)
                                        ? AetherI18n.t("apps_opt_in")
                                        : AetherI18n.t("apps_pending"))
                                color: appBadge.linked
                                    ? appsIntegrationCol.safeAccent
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                font.bold: appBadge.linked
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }
                }
            }

            RowLayout {
                visible: appearanceTab.uninstalledIntegrations.length > 0
                Layout.fillWidth: true

                AetherButton {
                    variant: "ghost"
                    implicitHeight: 26
                    icon: appearanceTab.showUninstalledApps ? "\uf070" : "\uf06e"
                    text: (appearanceTab.showUninstalledApps
                        ? AetherI18n.t("apps_hide_uninstalled")
                        : AetherI18n.t("apps_show_uninstalled"))
                        + " (" + appearanceTab.uninstalledIntegrations.length + ")"
                    onClicked: appearanceTab.showUninstalledApps = !appearanceTab.showUninstalledApps
                }

                Item { Layout.fillWidth: true }
            }

            GridLayout {
                visible: appearanceTab.showUninstalledApps && appearanceTab.uninstalledIntegrations.length > 0
                Layout.fillWidth: true
                columns: 4
                columnSpacing: 8
                rowSpacing: 8

                Repeater {
                    model: appearanceTab.uninstalledIntegrations

                    Rectangle {
                        id: missingBadge
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 40
                        radius: 8
                        opacity: 0.65
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 1

                            Text {
                                text: appearanceTab.formatIntegrationName(missingBadge.modelData.target)
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.bold: true
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }

                            Text {
                                text: AetherI18n.t("apps_not_installed")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                            }
                        }
                    }
                }
            }
        }
    }
}
