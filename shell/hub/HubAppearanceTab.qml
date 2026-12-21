pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Widgets
import "../bridge"
import "../components"

// Section 2: Appearance, Themes, Cursor & App Integrations (lazy-loaded).
ColumnLayout {
    id: appearanceTab

    signal openToolRequested(string toolUrl)

    spacing: 12

    property bool showUninstalledApps: false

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
            btop: "btop"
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

    Text {
        text: AetherI18n.t("installed_themes") + " (" + AetherBridge.availableThemes.length + ")"
        color: AetherBridge.primary
        font.pixelSize: 12
        font.bold: true
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 3
        columnSpacing: 10
        rowSpacing: 10

        Repeater {
            model: AetherBridge.availableThemes

            AetherGlassCard {
                id: themeCard
                required property var modelData
                readonly property bool isSelected: String(themeCard.modelData.id)
                    === AetherBridge.activeTheme

                Layout.fillWidth: true
                implicitHeight: 74
                interactive: true
                active: themeCard.isSelected
                padding: 12
                ambientImageSource: themeCard.modelData.default_wallpaper_thumb
                    ? "file://" + String(themeCard.modelData.default_wallpaper_thumb)
                    : ""
                ambientOpacity: 0.32
                onClicked: AetherBridge.requestApplyTheme(String(themeCard.modelData.id))

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 2

                    Text {
                        text: String(themeCard.modelData.name || themeCard.modelData.id)
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Text {
                        text: String(themeCard.modelData.mode || "dark")
                            + " · " + String(themeCard.modelData.author || "")
                        color: AetherBridge.primary
                        font.pixelSize: 10
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true

        Text {
            text: AetherI18n.t("theme_wallpapers") + " (" + AetherBridge.availableWallpapers.length + ")"
            color: AetherBridge.primary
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

    // Bar Visual Style & Screen Edge Position Selector (Top / Left / Right).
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
                textColor: AetherBridge.primary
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
        }
    }

    // Clean theme-coupled Mouse Cursor card (badge + live 16-64px size slider).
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
                    textColor: AetherBridge.primary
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
                        color: AetherBridge.primary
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

            // Wallpaper Transition Style toggle (Organic Dissolve vs Radial Mist).
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8

                Text {
                    text: AetherI18n.t("wp_transition_title")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 165
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("wp_transition_dissolve")
                    active: AetherBridge.wallpaperTransitionMode === "smooth_dissolve"
                    onClicked: AetherBridge.setWallpaperTransitionMode("smooth_dissolve")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("wp_transition_mist")
                    active: AetherBridge.wallpaperTransitionMode === "radial_mist"
                    onClicked: AetherBridge.setWallpaperTransitionMode("radial_mist")
                }
            }
        }
    }

    // Floating Mini Dock visibility mode selector.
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
                textColor: AetherBridge.primary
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

    // Universal & Auto-Detected Application Theme Integrations.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: appsIntegrationCol.implicitHeight + 28

        ColumnLayout {
            id: appsIntegrationCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf121"
                    text: AetherI18n.t("apps_integration_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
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

            // Layer 1: Universal System Standards (XDG Portal, Palette, GTK3/4, Qt5/6).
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
                            ? AetherBridge.primary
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
                                    ? AetherBridge.primary
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                font.bold: stdBadge.linked
                            }
                        }
                    }
                }
            }

            // Layer 2: Auto-Detected Apps installed on this host.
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
                            ? AetherBridge.primary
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
                                    : AetherI18n.t("apps_pending")
                                color: appBadge.linked
                                    ? AetherBridge.primary
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                font.bold: appBadge.linked
                            }
                        }
                    }
                }
            }

            // Discrete toggle for uninstalled apps.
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
