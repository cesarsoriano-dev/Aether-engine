pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

// Premium Adaptive Glassmorphism Settings Hub (Super + Enter).
// Mounted lazily via Loader in shell.qml; consumes 0 FPS and 0 MB when closed.
PanelWindow {
    id: hubWindow

    signal closeRequested()
    signal openToolRequested(string toolUrl)

    property string activeSection: "dashboard"
    property string hubFocusZone: "sidebar"
    property string selectedMonitorName: ""
    property int selectedMonW: 0
    property int selectedMonH: 0
    property real selectedMonHz: 0
    property real selectedMonScale: 1.0
    property string selectedMonVrr: "off"
    property string searchQuery: ""
    property real screenBrightness: 80
    property bool surgicalGameMode: true
    property bool gamingVrrEnabled: true
    property bool gamingAllowTearing: false
    property string customLayoutInput: ""
    property string petAssetDraft: AetherBridge.petCustomPath
    property string clockQuoteDraft: AetherBridge.clockWidgetQuote
    property string weatherCityDraft: AetherBridge.weatherLocation
    property string newNoteDraft: ""
    property bool showUninstalledApps: false

    readonly property var languageChoices: [
        { code: "es-419", label: "Español (LatAm)" },
        { code: "es-ES", label: "Español (ES)" },
        { code: "qu", label: "Runasimi (QU)" },
        { code: "en", label: "English (EN)" },
        { code: "de", label: "Deutsch (DE)" },
        { code: "pt", label: "Português (PT)" },
        { code: "fr", label: "Français (FR)" },
        { code: "it", label: "Italiano (IT)" }
    ]

    readonly property var xkbPresets: ["latam", "es", "us", "de", "br", "fr"]
    property string pendingPowerAction: ""
    property bool entered: false

    readonly property var anchorChoices: [
        { id: "top_left", label: "TL" },
        { id: "top_center", label: "TC" },
        { id: "top_right", label: "TR" },
        { id: "center", label: "C" },
        { id: "bottom_left", label: "BL" },
        { id: "bottom_center", label: "BC" },
        { id: "bottom_right", label: "BR" }
    ]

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

    function desktopWidgetsStatusText() {
        const st = AetherBridge.desktopWidgetsState
        if (st === "suspended_by_game_mode") return AetherI18n.t("widgets_status_gaming")
        if (st === "suspended_by_eco_mode") return AetherI18n.t("widgets_status_eco")
        if (st === "suspended_by_fullscreen") return AetherI18n.t("widgets_status_fullscreen")
        if (st === "disabled_by_user" || !AetherBridge.desktopWidgetsEnabled) return AetherI18n.t("widgets_status_disabled")
        return AetherI18n.t("widgets_status_active")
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

    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging
    readonly property string primaryMonitor: Quickshell.screens.length > 0 && Quickshell.screens[0]
        ? String(Quickshell.screens[0].name)
        : "DP-1"

    readonly property var sections: [
        { id: "dashboard", tag: "HUB", icon: "\uf0e4", titleKey: "nav_dashboard" },
        { id: "appearance", tag: "UI", icon: "\uf53f", titleKey: "nav_appearance" },
        { id: "widgets", tag: "WGT", icon: "\uf2d2", titleKey: "nav_widgets" },
        { id: "display", tag: "DISP", icon: "\uf185", titleKey: "nav_display" },
        { id: "gaming", tag: "PERF", icon: "\uf11b", titleKey: "nav_gaming" },
        { id: "input_dev", tag: "DEV", icon: "\uf11c", titleKey: "nav_input_dev" },
        { id: "power", tag: "PWR", icon: "\uf011", titleKey: "nav_power" }
    ]

    readonly property var searchCatalog: [
        {
            titleKey: "night_light",
            section: "display",
            keywords: "luz nocturna night light lumiere noturna kelvin hyprsunset wlsunset 3400 4200 6500"
        },
        {
            titleKey: "dnd",
            section: "dashboard",
            keywords: "no molestar dnd do not disturb notificaciones notifications mute silence"
        },
        {
            titleKey: "caffeine",
            section: "dashboard",
            keywords: "cafeina caffeine sleep suspend awake screen inhibitor"
        },
        {
            titleKey: "eco_mode",
            section: "gaming",
            keywords: "eco ahorro power saver battery bateria energia"
        },
        {
            titleKey: "power_profile",
            section: "gaming",
            keywords: "rendimiento performance balanced equilibrado power profile cpu"
        },
        {
            titleKey: "pointer_accel",
            section: "gaming",
            keywords: "raton mouse flat adaptive fps accel pointer gaming"
        },
        {
            titleKey: "keyboard_layout",
            section: "input_dev",
            keywords: "teclado keyboard clavier layout latam es us br xkb"
        },
        {
            titleKey: "ui_language",
            section: "input_dev",
            keywords: "idioma language langue espanol english portugues francais i18n"
        },
        {
            titleKey: "installed_themes",
            section: "appearance",
            keywords: "temas themes wallpaper fondos galeria theme studio"
        },
        {
            titleKey: "bar_layout_title",
            section: "appearance",
            keywords: "barra bar panel top left right superior izquierda derecha islas full glass minimal pill dock"
        },
        {
            titleKey: "apps_integration_title",
            section: "appearance",
            keywords: "apps aplicaciones gtk qt btop neovim zed helix kitty alacritty ghostty vscode sync"
        },
        {
            titleKey: "sound_title",
            section: "dashboard",
            keywords: "sonido sound audio efectos pipewire pw-play mute chime"
        },
        {
            titleKey: "widgets_title",
            section: "widgets",
            keywords: "widgets escritorio desktop reloj clock pet mascota gif webp patrol patrulla cpu gpu"
        },
        {
            titleKey: "widget_style_title",
            section: "widgets",
            keywords: "estilo style superficie surface medidores gauge radial linear halo glow tema theme"
        },
        {
            titleKey: "weather_widget_title",
            section: "widgets",
            keywords: "clima weather tiempo pronostico ciudad temperatura"
        },
        {
            titleKey: "notes_widget_title",
            section: "widgets",
            keywords: "notas notes checklist tareas todo recordatorio"
        },
        {
            titleKey: "brightness",
            section: "display",
            keywords: "brillo brightness luminosite monitor resolucion display"
        },
        {
            titleKey: "session_actions",
            section: "power",
            keywords: "energia power bloquear lock suspender reiniciar apagar reboot poweroff atajos shortcuts"
        }
    ]

    readonly property var filteredSearchResults: {
        const q = hubWindow.searchQuery.trim().toLowerCase()
        if (q.length === 0) {
            return []
        }
        const results = []
        for (let i = 0; i < hubWindow.searchCatalog.length; i++) {
            const item = hubWindow.searchCatalog[i]
            const localized = AetherI18n.t(item.titleKey)
            const haystack = (localized + " " + item.keywords).toLowerCase()
            if (haystack.indexOf(q) !== -1) {
                results.push({
                    title: localized,
                    section: item.section
                })
            }
        }
        return results
    }

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:hub"
    BackgroundEffect.blurRegion: Region {
        item: modalCard
        radius: AetherBridge.geometryRounding
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        hubWindow.entered = true
        if (AetherBridge.requestedHubSection.length > 0) {
            hubWindow.activeSection = AetherBridge.requestedHubSection
            AetherBridge.requestedHubSection = ""
        }
        AetherBridge.requestFullSnapshot()
        AetherBridge.requestRefreshAppIntegrations()
        if (hubWindow.activeSection === "display") {
            AetherBridge.requestRefreshMonitors()
        }
        brightnessReadProc.running = true
        searchField.focusInput()
        AetherBridge.requestPlaySound("overlay_open")
    }

    Connections {
        target: AetherBridge
        function onRequestedHubSectionChanged() {
            if (AetherBridge.requestedHubSection.length > 0) {
                hubWindow.selectSection(AetherBridge.requestedHubSection)
                AetherBridge.requestedHubSection = ""
            }
        }
        function onMonitorListChanged() {
            hubWindow.syncSelectedMonitorFromBridge()
        }
        function onMonitorVrrModeChanged() {
            hubWindow.selectedMonVrr = AetherBridge.monitorVrrMode
        }
    }

    Component.onDestruction: {
        hubWindow.releaseGpuResources()
    }

    function releaseGpuResources() {
        const win = modalCard.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function closeHub() {
        hubWindow.pendingPowerAction = ""
        hubWindow.releaseGpuResources()
        hubWindow.closeRequested()
    }

    function selectSection(sectionId) {
        hubWindow.activeSection = sectionId
        hubWindow.searchQuery = ""
        hubWindow.pendingPowerAction = ""
        rightFlickable.contentY = 0
        if (sectionId === "display") {
            AetherBridge.requestRefreshMonitors()
        }
    }

    function currentMonitorObj() {
        const list = AetherBridge.monitorList || []
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].name) === hubWindow.selectedMonitorName) {
                return list[i]
            }
        }
        return list.length > 0 ? list[0] : null
    }

    function syncSelectedMonitorFromBridge() {
        const list = AetherBridge.monitorList || []
        if (list.length === 0) {
            return
        }
        let mon = null
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].name) === hubWindow.selectedMonitorName) {
                mon = list[i]
                break
            }
        }
        if (!mon) {
            mon = list[0]
            hubWindow.selectedMonitorName = String(mon.name)
        }
        hubWindow.selectedMonW = Number(mon.width || 0)
        hubWindow.selectedMonH = Number(mon.height || 0)
        hubWindow.selectedMonHz = Number(mon.refresh_rate || 60)
        hubWindow.selectedMonScale = Number(mon.scale || 1.0)
        hubWindow.selectedMonVrr = String(AetherBridge.monitorVrrMode || "off")
    }

    function ratesForSelectedResolution() {
        const mon = hubWindow.currentMonitorObj()
        if (!mon || !Array.isArray(mon.modes)) {
            return []
        }
        for (let i = 0; i < mon.modes.length; i++) {
            const g = mon.modes[i]
            if (Number(g.width) === hubWindow.selectedMonW && Number(g.height) === hubWindow.selectedMonH) {
                return Array.isArray(g.refresh_rates) ? g.refresh_rates : []
            }
        }
        return []
    }

    function formatHzLabel(hzValue) {
        const v = Number(hzValue || 0)
        if (Math.abs(v - Math.round(v)) < 0.05) {
            return Math.round(v) + " Hz"
        }
        return v.toFixed(2) + " Hz"
    }

    function launchTool(toolUrl) {
        hubWindow.releaseGpuResources()
        hubWindow.openToolRequested(toolUrl)
    }

    function executePowerAction(verb) {
        powerProc.command = ["systemctl", verb]
        powerProc.running = true
        hubWindow.closeHub()
    }

    function stepSection(delta) {
        const list = hubWindow.sections
        if (!Array.isArray(list) || list.length === 0) {
            return
        }
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].id) === hubWindow.activeSection) {
                idx = i
                break
            }
        }
        const nextIdx = ((idx + delta) % list.length + list.length) % list.length
        hubWindow.selectSection(String(list[nextIdx].id))
    }

    function cycleHubFocusBackward() {
        if (searchField.inputActiveFocus || hubWindow.hubFocusZone === "search") {
            searchField.blurInput()
            hubWindow.hubFocusZone = "content"
            backdrop.forceActiveFocus()
        } else if (hubWindow.hubFocusZone === "content") {
            hubWindow.hubFocusZone = "sidebar"
            backdrop.forceActiveFocus()
        } else {
            hubWindow.hubFocusZone = "search"
            searchField.focusInput()
        }
    }

    function handleHubShiftKey(key) {
        if (key === Qt.Key_Up || key === Qt.Key_K) {
            hubWindow.hubFocusZone = "sidebar"
            hubWindow.stepSection(-1)
            return true
        }
        if (key === Qt.Key_Down || key === Qt.Key_J) {
            hubWindow.hubFocusZone = "sidebar"
            hubWindow.stepSection(1)
            return true
        }
        if (key === Qt.Key_Left || key === Qt.Key_H) {
            searchField.blurInput()
            hubWindow.hubFocusZone = "sidebar"
            backdrop.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Right || key === Qt.Key_L) {
            searchField.blurInput()
            hubWindow.hubFocusZone = "content"
            backdrop.forceActiveFocus()
            return true
        }
        if (key === Qt.Key_Backtab) {
            hubWindow.cycleHubFocusBackward()
            return true
        }
        return false
    }

    Process {
        id: brightnessProc
        running: false
        command: ["true"]
    }

    Process {
        id: brightnessReadProc
        running: false
        command: ["brightnessctl", "-m"]
        stdout: StdioCollector {
            onStreamFinished: {
                const m = text.match(/,([0-9]+)%,/)
                if (m) {
                    hubWindow.screenBrightness = Math.max(10, Math.min(100, parseInt(m[1], 10)))
                }
            }
        }
    }

    Process {
        id: powerProc
        running: false
        command: ["true"]
    }

    // Translucent backdrop dismissing the hub when clicked outside.
    Rectangle {
        id: backdrop
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.48)
        focus: true

        Keys.onEscapePressed: hubWindow.closeHub()
        Keys.onPressed: function (event) {
            const hasShift = Boolean(event.modifiers & Qt.ShiftModifier)
            if (event.key === Qt.Key_Backtab) {
                hubWindow.cycleHubFocusBackward()
                event.accepted = true
                return
            }
            if (hasShift && !searchField.inputActiveFocus) {
                if (hubWindow.handleHubShiftKey(event.key)) {
                    event.accepted = true
                    return
                }
            }
            if (!searchField.inputActiveFocus && hubWindow.hubFocusZone === "content") {
                if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
                    rightFlickable.contentY = Math.min(
                        Math.max(0, rightFlickable.contentHeight - rightFlickable.height),
                        rightFlickable.contentY + 96
                    )
                    event.accepted = true
                } else if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
                    rightFlickable.contentY = Math.max(0, rightFlickable.contentY - 96)
                    event.accepted = true
                }
            } else if (!searchField.inputActiveFocus && hubWindow.hubFocusZone === "sidebar") {
                if (event.key === Qt.Key_Down) {
                    hubWindow.stepSection(1)
                    event.accepted = true
                } else if (event.key === Qt.Key_Up) {
                    hubWindow.stepSection(-1)
                    event.accepted = true
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            onClicked: hubWindow.closeHub()
        }

        // Static SDF luminous modal halo (0 FPS idle).
        RectangularShadow {
            anchors.fill: modalCard
            radius: AetherBridge.geometryRounding
            blur: 28
            spread: 2
            color: AetherBridge.luminousHalo
            opacity: hubWindow.entered ? 0.9 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
        }

        // Main Floating Adaptive Glassmorphism Shell Container with Specular Rim Light.
        Item {
            id: modalCard
            anchors.centerIn: parent
            width: Math.min(parent.width - 56, 1020)
            height: Math.min(parent.height - 56, 668)
            opacity: hubWindow.entered ? 1.0 : 0.0
            scale: hubWindow.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            // Subtle diagonal outer rim gradient (primary -> secondary/mono -> transparent).
            Rectangle {
                anchors.fill: parent
                radius: AetherBridge.geometryRounding
                opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.62 : 0.42
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.primary }
                    GradientStop { position: 0.58; color: AetherBridge.borderEndAccent }
                    GradientStop { position: 1.0; color: "transparent" }
                }

                Rectangle {
                    anchors.fill: parent
                    radius: parent.radius
                    opacity: 0.52
                    gradient: Gradient {
                        orientation: Gradient.Vertical
                        GradientStop { position: 0.0; color: AetherBridge.primary }
                        GradientStop { position: 0.58; color: AetherBridge.borderEndAccent }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }
            }

            ClippingRectangle {
                id: modalInnerFrame
                anchors.fill: parent
                anchors.margins: 1
                radius: Math.max(0, AetherBridge.geometryRounding - 1)
                color: "transparent"
                contentUnderBorder: true

                // Dark translucent glass background gradient.
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassSurfaceTop }
                        GradientStop { position: 1.0; color: AetherBridge.glassSurfaceBottom }
                    }
                }

                // Specular 1px top crystal sheen (#ffffff at 15% opacity in dark mode).
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 18
                    anchors.rightMargin: 18
                    height: 1
                    color: AetherBridge.themeMode === "light"
                        ? Qt.rgba(1.0, 1.0, 1.0, 0.35)
                        : Qt.rgba(1.0, 1.0, 1.0, 0.15)
                }

                // Prevent clicks inside modal from dismissing via backdrop.
                MouseArea {
                    anchors.fill: parent
                    onClicked: function (mouse) {
                        mouse.accepted = true
                    }
                }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 18
                spacing: 14

                // Minimalist Header: Logo + Title | Search Field + Esc Chip + Close.
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    AetherLogo {
                        size: 34
                    }

                    ColumnLayout {
                        spacing: 1

                        Text {
                            text: AetherI18n.t("hub_title")
                            color: AetherBridge.onSurface
                            font.pixelSize: 16
                            font.bold: true
                        }

                        Text {
                            text: AetherBridge.activeTheme
                                + "  ·  " + AetherBridge.keyboardLayout.toUpperCase()
                                + "  ·  " + AetherBridge.performanceProfile
                            color: AetherBridge.primary
                            font.pixelSize: 11
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                    }

                    AetherSearchField {
                        id: searchField
                        Layout.preferredWidth: 330
                        text: hubWindow.searchQuery
                        placeholderText: AetherI18n.t("search_placeholder")
                        onQueryEdited: function (newText) {
                            hubWindow.searchQuery = newText
                        }
                        onEscapePressed: hubWindow.closeHub()
                        onShiftNavigationKeyPressed: function (key) {
                            hubWindow.handleHubShiftKey(key)
                        }
                        onAccepted: {
                            if (hubWindow.filteredSearchResults.length > 0) {
                                hubWindow.selectSection(hubWindow.filteredSearchResults[0].section)
                            }
                        }
                    }

                    AetherButton {
                        text: "Esc"
                        variant: "secondary"
                        horizontalPadding: 10
                        onClicked: hubWindow.closeHub()
                    }

                    AetherButton {
                        icon: "\uf00d"
                        variant: "ghost"
                        horizontalPadding: 10
                        onClicked: hubWindow.closeHub()
                    }
                }

                // Inline non-fatal IPC error banner.
                AetherGlassCard {
                    visible: AetherBridge.lastErrorMessage.length > 0
                    Layout.fillWidth: true
                    implicitHeight: 44
                    padding: 10
                    customBorderColor: AetherBridge.warningColor

                    RowLayout {
                        anchors.fill: parent
                        spacing: 10

                        AetherIconLabel {
                            icon: "\uf071"
                            text: AetherBridge.lastErrorMessage
                            iconColor: AetherBridge.warningColor
                            textColor: AetherBridge.warningColor
                            fontSize: 12
                            fillText: true
                            Layout.fillWidth: true
                        }

                        AetherButton {
                            text: "OK"
                            variant: "ghost"
                            implicitHeight: 26
                            onClicked: AetherBridge.lastErrorMessage = ""
                        }
                    }
                }

                // Split Body: Expressive Sidebar + Scrollable Viewport.
                RowLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 16

                    // Left Navigation Sidebar with Bottom Ambient Wallpaper Vignette.
                    ClippingRectangle {
                        Layout.preferredWidth: 238
                        Layout.fillHeight: true
                        radius: Math.max(8, AetherBridge.geometryRounding - 4)
                        color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.52)
                        contentUnderBorder: true
                        border.width: 1
                        border.color: AetherBridge.outline

                        // Bottom ambient wallpaper vignette fading smoothly upwards (0 FPS static).
                        Item {
                            visible: AetherBridge.activeWallpaperThumb.length > 0
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: 128

                            Image {
                                anchors.fill: parent
                                source: AetherBridge.activeWallpaperThumb
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                                cache: false
                                opacity: 0.34
                            }

                            Rectangle {
                                anchors.fill: parent
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: AetherBridge.glassSurfaceBottom }
                                    GradientStop { position: 0.55; color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.55) }
                                    GradientStop { position: 1.0; color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.85) }
                                }
                            }
                        }

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 6

                            Repeater {
                                model: hubWindow.sections

                                Rectangle {
                                    id: navItem
                                    required property var modelData
                                    readonly property bool selected: hubWindow.activeSection === navItem.modelData.id
                                        && hubWindow.searchQuery.trim().length === 0

                                    Layout.fillWidth: true
                                    implicitHeight: 46
                                    radius: Math.max(6, AetherBridge.geometryRounding - 6)
                                    color: "transparent"

                                    // Horizontal luminous primary gradient when active.
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: parent.radius
                                        opacity: navItem.selected ? 1.0 : (navHover.containsMouse ? 0.45 : 0.0)
                                        gradient: Gradient {
                                            orientation: Gradient.Horizontal
                                            GradientStop { position: 0.0; color: AetherBridge.primaryGlow }
                                            GradientStop { position: 1.0; color: "transparent" }
                                        }

                                        Behavior on opacity {
                                            NumberAnimation { duration: 160 }
                                        }
                                    }

                                    // Bright 3px left indicator bar on active section.
                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 3
                                        height: navItem.selected ? 26 : 0
                                        radius: 2
                                        color: AetherBridge.primary

                                        Behavior on height {
                                            NumberAnimation { duration: 160; easing.type: Easing.OutCubic }
                                        }
                                    }

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 10
                                        spacing: 10

                                        Text {
                                            text: String(navItem.modelData.icon)
                                            color: navItem.selected
                                                ? AetherBridge.primary
                                                : AetherBridge.onSurfaceMuted
                                            font.pixelSize: 15
                                            Layout.preferredWidth: 20
                                            horizontalAlignment: Text.AlignHCenter
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 0

                                            Text {
                                                text: String(navItem.modelData.tag)
                                                color: AetherBridge.primary
                                                font.pixelSize: 9
                                                font.bold: true
                                                opacity: navItem.selected ? 1.0 : 0.72
                                            }

                                            Text {
                                                text: AetherI18n.t(String(navItem.modelData.titleKey))
                                                color: navItem.selected
                                                    ? AetherBridge.onSurface
                                                    : AetherBridge.onSurfaceMuted
                                                font.pixelSize: 12
                                                font.bold: navItem.selected
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }
                                        }
                                    }

                                    MouseArea {
                                        id: navHover
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: hubWindow.selectSection(String(navItem.modelData.id))
                                    }
                                }
                            }

                            // Lower-Left Integrated Mascot Showcase Card (dark_glass + 1px diagonal rim + radial glow + ambient particles).
                            Item {
                                id: sidebarMascotCard
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.minimumHeight: 132
                                Layout.maximumHeight: 168
                                Layout.topMargin: 4
                                Layout.bottomMargin: 2

                                readonly property string fetchAssetUrl: AetherBridge.toFileUrl(
                                    AetherBridge.resolvedFetchAsset.length > 0
                                        ? AetherBridge.resolvedFetchAsset
                                        : AetherBridge.resolvedPetAsset
                                )

                                function reloadSidebarPet() {
                                    sidebarPetImage.source = ""
                                    const nextUrl = sidebarMascotCard.fetchAssetUrl
                                    if (nextUrl.length > 0) {
                                        Qt.callLater(function () {
                                            if (sidebarMascotCard.fetchAssetUrl === nextUrl) {
                                                sidebarPetImage.source = nextUrl
                                            }
                                        })
                                    }
                                }

                                Component.onCompleted: sidebarMascotCard.reloadSidebarPet()
                                Connections {
                                    target: AetherBridge
                                    function onResolvedFetchAssetChanged() {
                                        sidebarMascotCard.reloadSidebarPet()
                                    }
                                    function onResolvedPetAssetChanged() {
                                        sidebarMascotCard.reloadSidebarPet()
                                    }
                                }

                                // 1px diagonal gradient rim (primary -> secondary/mono -> transparent).
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 16
                                    opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.68 : 0.46
                                    gradient: Gradient {
                                        orientation: Gradient.Horizontal
                                        GradientStop { position: 0.0; color: AetherBridge.primary }
                                        GradientStop { position: 0.62; color: AetherBridge.borderEndAccent }
                                        GradientStop { position: 1.0; color: "transparent" }
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 16
                                        opacity: 0.55
                                        gradient: Gradient {
                                            orientation: Gradient.Vertical
                                            GradientStop { position: 0.0; color: AetherBridge.primary }
                                            GradientStop { position: 0.62; color: AetherBridge.borderEndAccent }
                                            GradientStop { position: 1.0; color: "transparent" }
                                        }
                                    }
                                }

                                // Hyper-translucent dark_glass body (radius 16).
                                ClippingRectangle {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    radius: 15
                                    color: Qt.rgba(
                                        AetherBridge.surfaceColor.r * 0.42,
                                        AetherBridge.surfaceColor.g * 0.42,
                                        AetherBridge.surfaceColor.b * 0.50,
                                        0.72
                                    )
                                    contentUnderBorder: true

                                    // 1px Specular Rim Light at top internal edge (#ffffff 15%).
                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        height: 1
                                        color: Qt.rgba(1.0, 1.0, 1.0, 0.15)
                                    }

                                    // Soft radial glow mixing primary & secondary at ~15% opacity behind mascot.
                                    Shape {
                                        id: mascotRadialAura
                                        width: Math.min(parent.width, parent.height) * 1.05
                                        height: width
                                        anchors.centerIn: parent
                                        preferredRendererType: Shape.CurveRenderer

                                        ShapePath {
                                            strokeWidth: 0
                                            strokeColor: "transparent"
                                            fillGradient: RadialGradient {
                                                centerX: mascotRadialAura.width * 0.5
                                                centerY: mascotRadialAura.height * 0.5
                                                centerRadius: mascotRadialAura.width * 0.5
                                                focalX: centerX
                                                focalY: centerY

                                                GradientStop {
                                                    position: 0.0
                                                    color: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.17)
                                                }
                                                GradientStop {
                                                    position: 0.55
                                                    color: Qt.rgba(AetherBridge.gradientMidAccent.r, AetherBridge.gradientMidAccent.g, AetherBridge.gradientMidAccent.b, 0.12)
                                                }
                                                GradientStop {
                                                    position: 1.0
                                                    color: "transparent"
                                                }
                                            }

                                            PathAngleArc {
                                                centerX: mascotRadialAura.width * 0.5
                                                centerY: mascotRadialAura.height * 0.5
                                                radiusX: mascotRadialAura.width * 0.5
                                                radiusY: mascotRadialAura.height * 0.5
                                                startAngle: 0
                                                sweepAngle: 360
                                            }
                                        }
                                    }

                                    // Subtle theme-coupled rising embers / spores / astral motes (active only while Hub open).
                                    Repeater {
                                        model: [
                                            { xFrac: 0.22, size: 3, dur: 3400, delay: 0, tone: 0 },
                                            { xFrac: 0.38, size: 2, dur: 4100, delay: 700, tone: 1 },
                                            { xFrac: 0.52, size: 3, dur: 3700, delay: 1300, tone: 2 },
                                            { xFrac: 0.68, size: 2, dur: 4300, delay: 400, tone: 0 },
                                            { xFrac: 0.78, size: 3, dur: 3600, delay: 1700, tone: 1 },
                                            { xFrac: 0.30, size: 2, dur: 3900, delay: 2100, tone: 2 }
                                        ]

                                        Rectangle {
                                            id: petMote
                                            required property var modelData
                                            width: modelData.size
                                            height: modelData.size
                                            radius: width / 2
                                            x: Math.round(parent.width * modelData.xFrac)
                                            y: parent.height - 8
                                            opacity: 0.0
                                            color: modelData.tone === 0
                                                ? AetherBridge.primary
                                                : (modelData.tone === 1 ? AetherBridge.gradientMidAccent : AetherBridge.gradientEndAccent)

                                            SequentialAnimation {
                                                running: hubWindow.visible && AetherBridge.effectiveMotionMs > 0
                                                loops: Animation.Infinite

                                                PauseAnimation { duration: petMote.modelData.delay }
                                                ParallelAnimation {
                                                    NumberAnimation {
                                                        target: petMote
                                                        property: "y"
                                                        from: sidebarMascotCard.height - 14
                                                        to: 10
                                                        duration: petMote.modelData.dur
                                                        easing.type: Easing.InOutSine
                                                    }
                                                    SequentialAnimation {
                                                        NumberAnimation {
                                                            target: petMote
                                                            property: "opacity"
                                                            from: 0.0
                                                            to: 0.62
                                                            duration: Math.round(petMote.modelData.dur * 0.35)
                                                        }
                                                        NumberAnimation {
                                                            target: petMote
                                                            property: "opacity"
                                                            from: 0.62
                                                            to: 0.0
                                                            duration: Math.round(petMote.modelData.dur * 0.65)
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Centered terminal fetch mascot (~88% of card, PreserveAspectFit, idle in-place).
                                    AnimatedImage {
                                        id: sidebarPetImage
                                        anchors.fill: parent
                                        anchors.margins: Math.max(4, Math.round(Math.min(parent.width, parent.height) * 0.06))
                                        visible: sidebarMascotCard.fetchAssetUrl.length > 0 && status !== Image.Error
                                        playing: hubWindow.visible && status === Image.Ready && String(source).length > 0
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                        cache: false
                                        smooth: true
                                    }

                                    // Fallback emblem when active theme has no mascot asset.
                                    AetherLogo {
                                        visible: !sidebarPetImage.visible || sidebarPetImage.status !== Image.Ready
                                        anchors.centerIn: parent
                                        size: 54
                                    }
                                }
                            }

                            // Daemon status footer sitting cleanly at base below mascot card.
                            RowLayout {
                                Layout.fillWidth: true
                                Layout.leftMargin: 6
                                Layout.rightMargin: 6
                                spacing: 6

                                Rectangle {
                                    implicitWidth: 7
                                    implicitHeight: 7
                                    radius: 4
                                    color: AetherBridge.connected
                                        ? AetherBridge.primary
                                        : AetherBridge.warningColor
                                }

                                Text {
                                    text: "aetherd | "
                                        + (AetherBridge.connected
                                            ? AetherI18n.t("connected") + " (rev " + AetherBridge.stateRevision + ")"
                                            : AetherI18n.t("disconnected"))
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                        }
                    }

                    // Right Scrollable Content Pane with soft top/bottom fade edges & subtle scrollbar.
                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        Flickable {
                            id: rightFlickable
                            anchors.fill: parent
                            clip: true
                            bottomMargin: 44
                            boundsBehavior: Flickable.StopAtBounds
                            flickableDirection: Flickable.VerticalFlick
                            contentWidth: width
                            contentHeight: contentColumn.implicitHeight + 56

                        Controls.ScrollBar.vertical: Controls.ScrollBar {
                            id: hubScrollBar
                            policy: Controls.ScrollBar.AsNeeded
                            width: 5
                            contentItem: Rectangle {
                                implicitWidth: 4
                                radius: 2
                                color: AetherBridge.primary
                                opacity: hubScrollBar.active ? 0.85 : 0.30
                            }
                            background: Rectangle {
                                color: "transparent"
                            }
                        }

                        ColumnLayout {
                            id: contentColumn
                            width: parent.width - 10
                            spacing: 14

                            // Instant Multilingual Search Results.
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length > 0
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    text: AetherI18n.t("results") + " (" + hubWindow.filteredSearchResults.length + ")"
                                    color: AetherBridge.primary
                                    font.pixelSize: 14
                                    font.bold: true
                                }

                                Repeater {
                                    model: hubWindow.filteredSearchResults

                                    AetherGlassCard {
                                        id: resultCard
                                        required property var modelData
                                        Layout.fillWidth: true
                                        implicitHeight: 54
                                        interactive: true
                                        padding: 12
                                        onClicked: hubWindow.selectSection(String(resultCard.modelData.section))

                                        RowLayout {
                                            anchors.fill: parent

                                            Text {
                                                text: String(resultCard.modelData.title)
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 13
                                                font.bold: true
                                                Layout.fillWidth: true
                                            }

                                            Text {
                                                text: "\uf054"
                                                color: AetherBridge.primary
                                                font.pixelSize: 12
                                            }
                                        }
                                    }
                                }

                                Text {
                                    visible: hubWindow.filteredSearchResults.length === 0
                                    text: AetherI18n.t("no_results") + " \"" + hubWindow.searchQuery + "\""
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 12
                                }
                            }

                            // =================================================================
                            // SECTION 1: Inicio Rápido (Flagship Dashboard)
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "dashboard"
                                Layout.fillWidth: true
                                spacing: 14

                                // Panoramic Hero Banner with Active Wallpaper Ambient Fade.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 112
                                    ambientImageSource: AetherBridge.activeWallpaperThumb
                                    ambientOpacity: 0.56
                                    padding: 18

                                    RowLayout {
                                        anchors.fill: parent
                                        spacing: 16

                                        AetherLogo {
                                            size: 48
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 3

                                            Text {
                                                text: AetherI18n.t("nav_dashboard")
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 20
                                                font.bold: true
                                            }

                                            Text {
                                                text: AetherI18n.t("hero_subtitle")
                                                    + " · " + AetherBridge.activeTheme
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 12
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }
                                        }
                                    }
                                }

                                // 2x2 Interactive Glass Cards (Night Light, DND, Caffeine, Eco).
                                GridLayout {
                                    Layout.fillWidth: true
                                    columns: 2
                                    columnSpacing: 12
                                    rowSpacing: 12

                                    // Card 1: Night Light.
                                    AetherGlassCard {
                                        Layout.fillWidth: true
                                        implicitHeight: 82
                                        interactive: true
                                        active: AetherBridge.nightLightEnabled
                                        padding: 14
                                        onClicked: AetherBridge.requestSetNightLight(
                                            !AetherBridge.nightLightEnabled,
                                            AetherBridge.nightLightKelvin
                                        )

                                        RowLayout {
                                            anchors.fill: parent
                                            spacing: 12

                                            Rectangle {
                                                implicitWidth: 40
                                                implicitHeight: 40
                                                radius: 20
                                                color: AetherBridge.nightLightEnabled
                                                    ? AetherBridge.primary
                                                    : AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.outline

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: "\uf186"
                                                    color: AetherBridge.nightLightEnabled
                                                        ? AetherBridge.surfaceColor
                                                        : AetherBridge.primary
                                                    font.pixelSize: 16
                                                }
                                            }

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 2

                                                Text {
                                                    text: AetherI18n.t("night_light")
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 13
                                                    font.bold: true
                                                }

                                                Text {
                                                    text: AetherBridge.nightLightEnabled
                                                        ? AetherI18n.t("night_light_on") + " (" + AetherBridge.nightLightKelvin + "K)"
                                                        : AetherI18n.t("night_light_off")
                                                    color: AetherBridge.nightLightEnabled
                                                        ? AetherBridge.primary
                                                        : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 11
                                                }
                                            }

                                            Text {
                                                text: "\uf054"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                            }
                                        }
                                    }

                                    // Card 2: Do Not Disturb.
                                    AetherGlassCard {
                                        Layout.fillWidth: true
                                        implicitHeight: 82
                                        interactive: true
                                        active: AetherBridge.doNotDisturb
                                        padding: 14
                                        onClicked: AetherBridge.requestSetNotificationMode(!AetherBridge.doNotDisturb)

                                        RowLayout {
                                            anchors.fill: parent
                                            spacing: 12

                                            Rectangle {
                                                implicitWidth: 40
                                                implicitHeight: 40
                                                radius: 20
                                                color: AetherBridge.doNotDisturb
                                                    ? AetherBridge.primary
                                                    : AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.outline

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: "\uf1f6"
                                                    color: AetherBridge.doNotDisturb
                                                        ? AetherBridge.surfaceColor
                                                        : AetherBridge.primary
                                                    font.pixelSize: 16
                                                }
                                            }

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 2

                                                Text {
                                                    text: AetherI18n.t("dnd")
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 13
                                                    font.bold: true
                                                }

                                                Text {
                                                    text: AetherBridge.doNotDisturb
                                                        ? AetherI18n.t("dnd_on")
                                                        : AetherI18n.t("dnd_off")
                                                    color: AetherBridge.doNotDisturb
                                                        ? AetherBridge.primary
                                                        : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 11
                                                }
                                            }

                                            Text {
                                                text: "\uf054"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                            }
                                        }
                                    }

                                    // Card 3: Caffeine Mode.
                                    AetherGlassCard {
                                        Layout.fillWidth: true
                                        implicitHeight: 82
                                        interactive: true
                                        active: AetherBridge.caffeineActive
                                        padding: 14
                                        onClicked: AetherBridge.requestSetCaffeineMode(!AetherBridge.caffeineActive)

                                        RowLayout {
                                            anchors.fill: parent
                                            spacing: 12

                                            Rectangle {
                                                implicitWidth: 40
                                                implicitHeight: 40
                                                radius: 20
                                                color: AetherBridge.caffeineActive
                                                    ? AetherBridge.primary
                                                    : AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.outline

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: "\uf0f4"
                                                    color: AetherBridge.caffeineActive
                                                        ? AetherBridge.surfaceColor
                                                        : AetherBridge.primary
                                                    font.pixelSize: 16
                                                }
                                            }

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 2

                                                Text {
                                                    text: AetherI18n.t("caffeine")
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 13
                                                    font.bold: true
                                                }

                                                Text {
                                                    text: AetherBridge.caffeineActive
                                                        ? AetherI18n.t("caffeine_on")
                                                        : AetherI18n.t("caffeine_off")
                                                    color: AetherBridge.caffeineActive
                                                        ? AetherBridge.primary
                                                        : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 11
                                                }
                                            }

                                            Text {
                                                text: "\uf054"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                            }
                                        }
                                    }

                                    // Card 4: Eco Mode.
                                    AetherGlassCard {
                                        Layout.fillWidth: true
                                        implicitHeight: 82
                                        interactive: true
                                        active: AetherBridge.ecoMode
                                        padding: 14
                                        onClicked: AetherBridge.requestSetEcoMode(!AetherBridge.ecoMode)

                                        RowLayout {
                                            anchors.fill: parent
                                            spacing: 12

                                            Rectangle {
                                                implicitWidth: 40
                                                implicitHeight: 40
                                                radius: 20
                                                color: AetherBridge.ecoMode
                                                    ? AetherBridge.primary
                                                    : AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.outline

                                                Text {
                                                    anchors.centerIn: parent
                                                    text: "\uf06c"
                                                    color: AetherBridge.ecoMode
                                                        ? AetherBridge.surfaceColor
                                                        : AetherBridge.primary
                                                    font.pixelSize: 16
                                                }
                                            }

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 2

                                                Text {
                                                    text: AetherI18n.t("eco_mode")
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 13
                                                    font.bold: true
                                                }

                                                Text {
                                                    text: AetherBridge.ecoMode
                                                        ? AetherI18n.t("eco_on")
                                                        : AetherI18n.t("eco_off")
                                                    color: AetherBridge.ecoMode
                                                        ? AetherBridge.primary
                                                        : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 11
                                                }
                                            }

                                            Text {
                                                text: "\uf054"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                            }
                                        }
                                    }
                                }

                                // Hardware Monitoring Panel: "Estado del Hardware (RTD3-Safe)".
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 196
                                    padding: 16

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 12

                                        RowLayout {
                                            Layout.fillWidth: true

                                            AetherIconLabel {
                                                icon: "\uf2db"
                                                text: AetherI18n.t("hw_title")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurface
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }

                                            Item {
                                                Layout.fillWidth: true
                                            }

                                            Rectangle {
                                                implicitWidth: safeBadgeRow.implicitWidth + 14
                                                implicitHeight: 22
                                                radius: 11
                                                color: AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.outline

                                                RowLayout {
                                                    id: safeBadgeRow
                                                    anchors.centerIn: parent
                                                    spacing: 5

                                                    Rectangle {
                                                        implicitWidth: 6
                                                        implicitHeight: 6
                                                        radius: 3
                                                        color: AetherBridge.primary
                                                    }

                                                    Text {
                                                        text: AetherI18n.t("hw_safe")
                                                            + (AetherBridge.diskPercent >= 0
                                                                ? " · " + AetherI18n.t("disk_root") + " " + AetherBridge.diskPercent + "%"
                                                                : "")
                                                        color: AetherBridge.primary
                                                        font.pixelSize: 10
                                                        font.bold: true
                                                    }
                                                }
                                            }
                                        }

                                        // 3-Column Row: CPU, RAM, dGPU.
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 14

                                            // CPU Column.
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 5

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text {
                                                        text: "CPU"
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                        font.bold: true
                                                    }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: AetherBridge.cpuPercent + "%"
                                                            + (AetherBridge.cpuTempC >= 0 ? " · " + AetherBridge.cpuTempC + "°C" : "")
                                                        color: AetherBridge.onSurface
                                                        font.pixelSize: 11
                                                        font.bold: true
                                                    }
                                                }

                                                AetherProgressBar {
                                                    Layout.fillWidth: true
                                                    value: AetherBridge.cpuPercent
                                                    accentColor: AetherBridge.primary
                                                    secondaryAccentColor: AetherBridge.gradientMidAccent
                                                }
                                            }

                                            // RAM Column.
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 5

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text {
                                                        text: "RAM"
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                        font.bold: true
                                                    }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: (AetherBridge.ramUsedMib / 1024.0).toFixed(1)
                                                            + "/" + (AetherBridge.ramTotalMib / 1024.0).toFixed(1)
                                                            + "G (" + AetherBridge.ramPercent + "%)"
                                                        color: AetherBridge.onSurface
                                                        font.pixelSize: 11
                                                        font.bold: true
                                                    }
                                                }

                                                AetherProgressBar {
                                                    Layout.fillWidth: true
                                                    value: AetherBridge.ramPercent
                                                    accentColor: AetherBridge.primary
                                                    secondaryAccentColor: AetherBridge.secondary
                                                }
                                            }

                                            // dGPU Column (RTD3-Safe).
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 5

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text {
                                                        text: "dGPU"
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                        font.bold: true
                                                    }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: AetherBridge.gpuTempC >= 0
                                                            ? AetherBridge.gpuTempC + "°C (" + AetherI18n.t("gpu_active") + ")"
                                                            : AetherI18n.t("gpu_suspended")
                                                        color: AetherBridge.gpuTempC >= 0
                                                            ? AetherBridge.onSurface
                                                            : AetherBridge.primary
                                                        font.pixelSize: 11
                                                        font.bold: true
                                                        elide: Text.ElideRight
                                                    }
                                                }

                                                AetherProgressBar {
                                                    Layout.fillWidth: true
                                                    value: AetherBridge.gpuTempC >= 0
                                                        ? Math.min(100, AetherBridge.gpuTempC)
                                                        : 0
                                                    accentColor: AetherBridge.gradientMidAccent
                                                    secondaryAccentColor: AetherBridge.gradientEndAccent
                                                }
                                            }
                                        }

                                        // Full-width Battery Progress Row.
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5

                                            RowLayout {
                                                Layout.fillWidth: true

                                                AetherIconLabel {
                                                    icon: hubWindow.batteryCharging ? "\uf0e7" : "\uf240"
                                                    text: AetherI18n.t("battery")
                                                    iconColor: AetherBridge.primary
                                                    textColor: AetherBridge.onSurfaceMuted
                                                    iconSize: 12
                                                    fontSize: 11
                                                    bold: true
                                                    gap: 7
                                                }

                                                Item {
                                                    Layout.fillWidth: true
                                                }

                                                Text {
                                                    text: hubWindow.hasBattery
                                                        ? hubWindow.batteryPercent + "% · "
                                                            + (hubWindow.batteryCharging
                                                                ? AetherI18n.t("battery_charging")
                                                                : AetherI18n.t("battery_discharging"))
                                                        : AetherI18n.t("battery_ac")
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 11
                                                    font.bold: true
                                                }
                                            }

                                            AetherProgressBar {
                                                Layout.fillWidth: true
                                                value: hubWindow.hasBattery ? hubWindow.batteryPercent : 100
                                                invertWarning: hubWindow.hasBattery && !hubWindow.batteryCharging
                                                accentColor: AetherBridge.primary
                                                secondaryAccentColor: AetherBridge.gradientEndAccent
                                            }
                                        }
                                    }
                                }

                                // System Sounds Quick Control Card (Zero-Idle pw-play synthesis).
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 64
                                    padding: 14

                                    RowLayout {
                                        anchors.fill: parent
                                        spacing: 12

                                        AetherIconLabel {
                                            icon: AetherBridge.soundEffectsEnabled ? "\uf028" : "\uf026"
                                            text: AetherI18n.t("sound_title")
                                            iconColor: AetherBridge.primary
                                            textColor: AetherBridge.onSurface
                                            iconSize: 15
                                            fontSize: 13
                                            bold: true
                                            gap: 8
                                        }

                                        Text {
                                            text: AetherI18n.t("sound_desc")
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 11
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }

                                        AetherButton {
                                            icon: "\uf04b"
                                            text: AetherI18n.t("sound_test")
                                            variant: "ghost"
                                            implicitHeight: 28
                                            enabledState: AetherBridge.soundEffectsEnabled
                                            onClicked: AetherBridge.requestPlaySound("theme_changed")
                                        }

                                        AetherSwitch {
                                            checked: AetherBridge.soundEffectsEnabled
                                            onToggled: function (checked) {
                                                AetherBridge.requestSetSoundEffectsMode(checked)
                                            }
                                        }
                                    }
                                }
                            }

                            // =================================================================
                            // SECTION 2: Apariencia y Temas
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "appearance"
                                Layout.fillWidth: true
                                spacing: 12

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
                                        onClicked: hubWindow.launchTool("tools/ThemeStudio.qml")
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
                                        onClicked: AetherBridge.requestNextWallpaper(hubWindow.primaryMonitor)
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
                                                            hubWindow.primaryMonitor,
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
                                                model: hubWindow.systemStandardIntegrations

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
                                                            text: hubWindow.formatIntegrationName(stdBadge.modelData.target)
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
                                                + " (" + hubWindow.detectedAppIntegrations.length + ")"
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 11
                                            font.bold: true
                                        }

                                        Text {
                                            visible: hubWindow.detectedAppIntegrations.length === 0
                                            text: AetherI18n.t("apps_none_detected")
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 11
                                        }

                                        GridLayout {
                                            visible: hubWindow.detectedAppIntegrations.length > 0
                                            Layout.fillWidth: true
                                            columns: 4
                                            columnSpacing: 8
                                            rowSpacing: 8

                                            Repeater {
                                                model: hubWindow.detectedAppIntegrations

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
                                                            text: hubWindow.formatIntegrationName(appBadge.modelData.target)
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
                                            visible: hubWindow.uninstalledIntegrations.length > 0
                                            Layout.fillWidth: true

                                            AetherButton {
                                                variant: "ghost"
                                                implicitHeight: 26
                                                icon: hubWindow.showUninstalledApps ? "\uf070" : "\uf06e"
                                                text: (hubWindow.showUninstalledApps
                                                    ? AetherI18n.t("apps_hide_uninstalled")
                                                    : AetherI18n.t("apps_show_uninstalled"))
                                                    + " (" + hubWindow.uninstalledIntegrations.length + ")"
                                                onClicked: hubWindow.showUninstalledApps = !hubWindow.showUninstalledApps
                                            }

                                            Item { Layout.fillWidth: true }
                                        }

                                        GridLayout {
                                            visible: hubWindow.showUninstalledApps && hubWindow.uninstalledIntegrations.length > 0
                                            Layout.fillWidth: true
                                            columns: 4
                                            columnSpacing: 8
                                            rowSpacing: 8

                                            Repeater {
                                                model: hubWindow.uninstalledIntegrations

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
                                                            text: hubWindow.formatIntegrationName(missingBadge.modelData.target)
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

                            // =================================================================
                            // SECTION 2B: Widgets de Escritorio (Wallpaper + Animated Pet)
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "widgets"
                                Layout.fillWidth: true
                                spacing: 12

                                RowLayout {
                                    Layout.fillWidth: true

                                    Text {
                                        text: AetherI18n.t("widgets_title")
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 16
                                        font.bold: true
                                    }

                                    Item { Layout.fillWidth: true }

                                    Rectangle {
                                        implicitWidth: wgtStateText.implicitWidth + 18
                                        implicitHeight: 26
                                        radius: 13
                                        color: AetherBridge.desktopWidgetsActive
                                            ? AetherBridge.primarySubtle
                                            : AetherBridge.glassPillBg
                                        border.width: 1
                                        border.color: AetherBridge.desktopWidgetsActive
                                            ? AetherBridge.primary
                                            : AetherBridge.outline

                                        Text {
                                            id: wgtStateText
                                            anchors.centerIn: parent
                                            text: hubWindow.desktopWidgetsStatusText()
                                            color: AetherBridge.desktopWidgetsActive
                                                ? AetherBridge.primary
                                                : AetherBridge.onSurfaceMuted
                                            font.pixelSize: 11
                                            font.bold: true
                                        }
                                    }
                                }

                                // Featured entry point to Native Widget Gallery & Screen Drag-and-Drop Edit Mode.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: wgtGalleryBar.implicitHeight + 24
                                    padding: 12
                                    showGlow: true

                                    RowLayout {
                                        id: wgtGalleryBar
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        AetherButton {
                                            Layout.fillWidth: true
                                            icon: "\uf009"
                                            text: AetherI18n.t("wgt_customize_btn")
                                            active: true
                                            onClicked: AetherBridge.requestToggleWidgetGallery()
                                        }

                                        AetherButton {
                                            icon: "\uf047"
                                            text: AetherI18n.t("wgt_edit_positions")
                                            active: AetherBridge.widgetEditModeActive
                                            onClicked: AetherBridge.requestSetWidgetEditMode(true)
                                        }
                                    }
                                }

                                // Master Power & Gaming Auto-Suspend Card.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: wgtMasterCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: wgtMasterCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true
                                            AetherIconLabel {
                                                icon: "\uf2d2"
                                                text: AetherI18n.t("widgets_master")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurface
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }
                                            Item { Layout.fillWidth: true }
                                            AetherSwitch {
                                                checked: AetherBridge.desktopWidgetsEnabled
                                                onToggled: function (checked) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ enabled: checked })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            AetherIconLabel {
                                                icon: "\uf11b"
                                                text: AetherI18n.t("widgets_auto_gaming")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurfaceMuted
                                                iconSize: 13
                                                fontSize: 12
                                                gap: 8
                                            }
                                            Item { Layout.fillWidth: true }
                                            AetherSwitch {
                                                checked: AetherBridge.widgetsAutoSuspendGaming
                                                onToggled: function (checked) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ auto_suspend_in_gaming: checked })
                                                }
                                            }
                                        }
                                    }
                                }

                                // Theme-Coupled Widget Visual Style Card (ThemeDefault vs CustomOverride).
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: wgtStyleCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: wgtStyleCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8
                                            AetherIconLabel {
                                                icon: "\uf53f"
                                                text: AetherI18n.t("widget_style_title")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.primary
                                                iconSize: 13
                                                fontSize: 12
                                                bold: true
                                                gap: 7
                                            }
                                            Item { Layout.fillWidth: true }
                                            Rectangle {
                                                implicitWidth: styleModeBadge.implicitWidth + 14
                                                implicitHeight: 22
                                                radius: 11
                                                color: AetherBridge.widgetStyleSourceKind === "theme_default"
                                                    ? AetherBridge.primarySubtle
                                                    : AetherBridge.glassPillBg
                                                border.width: 1
                                                border.color: AetherBridge.widgetStyleSourceKind === "theme_default"
                                                    ? AetherBridge.primary
                                                    : AetherBridge.outline
                                                Text {
                                                    id: styleModeBadge
                                                    anchors.centerIn: parent
                                                    text: AetherBridge.widgetStyleSourceKind === "theme_default"
                                                        ? AetherBridge.activeTheme
                                                        : AetherI18n.t("widget_style_custom")
                                                    color: AetherBridge.widgetStyleSourceKind === "theme_default"
                                                        ? AetherBridge.primary
                                                        : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 10
                                                    font.bold: true
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf53f"
                                                text: AetherI18n.t("widget_style_follow_theme")
                                                active: AetherBridge.widgetStyleSourceKind === "theme_default"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                    style_source_kind: "theme_default"
                                                })
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf1de"
                                                text: AetherI18n.t("widget_style_custom")
                                                active: AetherBridge.widgetStyleSourceKind === "custom_override"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                    style_source_kind: "custom_override",
                                                    surface_style: AetherBridge.resolvedWidgetStyle,
                                                    gauge_style: AetherBridge.resolvedGaugeStyle,
                                                    accent_glow: AetherBridge.resolvedGlowLevel
                                                })
                                            }
                                        }

                                        ColumnLayout {
                                            visible: AetherBridge.widgetStyleSourceKind === "custom_override"
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Text {
                                                text: AetherI18n.t("widget_surface_label")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 10
                                                font.bold: true
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                spacing: 8
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("surface_luminous")
                                                    active: AetherBridge.resolvedWidgetStyle === "luminous_glass"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        surface_style: "luminous_glass"
                                                    })
                                                }
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("surface_frosted")
                                                    active: AetherBridge.resolvedWidgetStyle === "frosted_minimal"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        surface_style: "frosted_minimal"
                                                    })
                                                }
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("surface_technical")
                                                    active: AetherBridge.resolvedWidgetStyle === "technical_frame"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        surface_style: "technical_frame"
                                                    })
                                                }
                                            }

                                            Text {
                                                text: AetherI18n.t("widget_gauge_label")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 10
                                                font.bold: true
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                spacing: 8
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("gauge_radial")
                                                    active: AetherBridge.resolvedGaugeStyle === "radial_arc"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        gauge_style: "radial_arc"
                                                    })
                                                }
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("gauge_linear")
                                                    active: AetherBridge.resolvedGaugeStyle === "linear_bar"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        gauge_style: "linear_bar"
                                                    })
                                                }
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("gauge_compact")
                                                    active: AetherBridge.resolvedGaugeStyle === "compact_numeric"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        gauge_style: "compact_numeric"
                                                    })
                                                }
                                            }

                                            Text {
                                                text: AetherI18n.t("widget_glow_label")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 10
                                                font.bold: true
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                spacing: 8
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("glow_subtle")
                                                    active: AetherBridge.resolvedGlowLevel === "subtle"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        accent_glow: "subtle"
                                                    })
                                                }
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("glow_vivid")
                                                    active: AetherBridge.resolvedGlowLevel === "vivid"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        accent_glow: "vivid"
                                                    })
                                                }
                                                AetherButton {
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    text: AetherI18n.t("glow_none")
                                                    active: AetherBridge.resolvedGlowLevel === "none"
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        style_source_kind: "custom_override",
                                                        accent_glow: "none"
                                                    })
                                                }
                                            }
                                        }
                                    }
                                }

                                // Modular Desktop Widgets Toggles (System, Media, Network, Clock, Weather, Notes, Pet).
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: wgtModulesCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: wgtModulesCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        Text {
                                            text: AetherI18n.t("widgets_modules_title")
                                            color: AetherBridge.primary
                                            font.pixelSize: 12
                                            font.bold: true
                                        }

                                        GridLayout {
                                            Layout.fillWidth: true
                                            columns: 3
                                            columnSpacing: 8
                                            rowSpacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf2db"
                                                text: AetherI18n.t("hw_widget_title")
                                                active: AetherBridge.hwWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ hw_enabled: !AetherBridge.hwWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf001"
                                                text: AetherI18n.t("media_widget_title")
                                                active: AetherBridge.mediaWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ media_enabled: !AetherBridge.mediaWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf1eb"
                                                text: AetherI18n.t("net_widget_title")
                                                active: AetherBridge.networkWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ network_enabled: !AetherBridge.networkWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf001"
                                                text: AetherI18n.t("visualizer_widget_label")
                                                active: AetherBridge.visualizerWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ visualizer_enabled: !AetherBridge.visualizerWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf073"
                                                text: AetherI18n.t("wgt_name_calendar")
                                                active: AetherBridge.calendarWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ calendar_enabled: !AetherBridge.calendarWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf252"
                                                text: AetherI18n.t("wgt_name_focus_timer")
                                                active: AetherBridge.focusTimerWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ focus_timer_enabled: !AetherBridge.focusTimerWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf017"
                                                text: AetherI18n.t("clock_widget_title")
                                                active: AetherBridge.clockWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ clock_enabled: !AetherBridge.clockWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf0c2"
                                                text: AetherI18n.t("weather_widget_title")
                                                active: AetherBridge.weatherWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ weather_enabled: !AetherBridge.weatherWidgetEnabled })
                                            }
                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf249"
                                                text: AetherI18n.t("notes_widget_title")
                                                active: AetherBridge.notesWidgetEnabled
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ notes_enabled: !AetherBridge.notesWidgetEnabled })
                                            }
                                        }
                                    }
                                }

                                // Clock Widget Card.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: clockCfgCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: clockCfgCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true
                                            AetherIconLabel {
                                                icon: "\uf017"
                                                text: AetherI18n.t("clock_widget_title")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.primary
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }
                                            Item { Layout.fillWidth: true }
                                            AetherSwitch {
                                                checked: AetherBridge.clockWidgetEnabled
                                                onToggled: function (checked) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ clock_enabled: checked })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                text: AetherI18n.t("clock_format_24h")
                                                active: AetherBridge.clockWidgetFormat === "hour24"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ clock_format: "hour24" })
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                text: AetherI18n.t("clock_format_12h")
                                                active: AetherBridge.clockWidgetFormat === "hour12"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ clock_format: "hour12" })
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Rectangle {
                                                Layout.fillWidth: true
                                                implicitHeight: 34
                                                radius: 8
                                                color: AetherBridge.glassPillBg
                                                border.width: 1
                                                border.color: clockQuoteInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                                                TextInput {
                                                    id: clockQuoteInput
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 10
                                                    anchors.rightMargin: 10
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 11
                                                    clip: true
                                                    text: hubWindow.clockQuoteDraft
                                                    onTextEdited: hubWindow.clockQuoteDraft = text
                                                    onAccepted: AetherBridge.requestUpdateDesktopWidgets({
                                                        clock_quote_source_kind: "custom_override",
                                                        clock_quote: hubWindow.clockQuoteDraft
                                                    })

                                                    Text {
                                                        anchors.fill: parent
                                                        verticalAlignment: Text.AlignVCenter
                                                        visible: clockQuoteInput.text.length === 0
                                                        text: AetherI18n.t("clock_quote_ph")
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                    }
                                                }
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("apply")
                                                variant: "primary"
                                                implicitHeight: 34
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                    clock_quote_source_kind: "custom_override",
                                                    clock_quote: hubWindow.clockQuoteDraft
                                                })
                                            }

                                            AetherButton {
                                                icon: "\uf53f"
                                                text: AetherI18n.t("clock_quote_follow_theme")
                                                variant: "ghost"
                                                active: AetherBridge.clockQuoteSourceKind === "theme_default"
                                                implicitHeight: 34
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                    clock_quote_source_kind: "theme_default"
                                                })
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            Text {
                                                text: AetherI18n.t("widget_scale") + " (" + AetherBridge.clockWidgetScale + "%)"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 110
                                            }
                                            AetherSlider {
                                                Layout.fillWidth: true
                                                from: 50
                                                to: 200
                                                stepSize: 5
                                                value: AetherBridge.clockWidgetScale
                                                onMoved: function (val) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ clock_scale: Math.round(val) })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Text {
                                                text: AetherI18n.t("widget_anchor")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 70
                                            }
                                            Repeater {
                                                model: hubWindow.anchorChoices
                                                AetherButton {
                                                    id: clkAnchorBtn
                                                    required property var modelData
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    horizontalPadding: 6
                                                    text: String(clkAnchorBtn.modelData.label)
                                                    active: AetherBridge.clockWidgetAnchor === String(clkAnchorBtn.modelData.id)
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        clock_anchor: String(clkAnchorBtn.modelData.id)
                                                    })
                                                }
                                            }
                                        }
                                    }
                                }

                                // Hardware Telemetry Widget Card.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: hwCfgCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: hwCfgCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true
                                            AetherIconLabel {
                                                icon: "\uf2db"
                                                text: AetherI18n.t("hw_widget_card_title")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.primary
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }
                                            Item { Layout.fillWidth: true }
                                            AetherSwitch {
                                                checked: AetherBridge.hwWidgetEnabled
                                                onToggled: function (checked) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ hw_enabled: checked })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            Text {
                                                text: AetherI18n.t("widget_scale") + " (" + AetherBridge.hwWidgetScale + "%)"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 110
                                            }
                                            AetherSlider {
                                                Layout.fillWidth: true
                                                from: 50
                                                to: 200
                                                stepSize: 5
                                                value: AetherBridge.hwWidgetScale
                                                onMoved: function (val) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ hw_scale: Math.round(val) })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Text {
                                                text: AetherI18n.t("widget_anchor")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 70
                                            }
                                            Repeater {
                                                model: hubWindow.anchorChoices
                                                AetherButton {
                                                    id: hwAnchorBtn
                                                    required property var modelData
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    horizontalPadding: 6
                                                    text: String(hwAnchorBtn.modelData.label)
                                                    active: AetherBridge.hwWidgetAnchor === String(hwAnchorBtn.modelData.id)
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        hw_anchor: String(hwAnchorBtn.modelData.id)
                                                    })
                                                }
                                            }
                                        }
                                    }
                                }

                                // Weather City & Quick Notes Manager Card.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: weatherNotesCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: weatherNotesCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        AetherIconLabel {
                                            icon: "\uf0c2"
                                            text: AetherI18n.t("weather_widget_title")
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

                                            Rectangle {
                                                Layout.fillWidth: true
                                                implicitHeight: 34
                                                radius: 8
                                                color: AetherBridge.glassPillBg
                                                border.width: 1
                                                border.color: weatherCityInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                                                TextInput {
                                                    id: weatherCityInput
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 10
                                                    anchors.rightMargin: 10
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 11
                                                    clip: true
                                                    text: hubWindow.weatherCityDraft
                                                    onTextEdited: hubWindow.weatherCityDraft = text
                                                    onAccepted: AetherBridge.requestSetWeatherLocation(hubWindow.weatherCityDraft)

                                                    Text {
                                                        anchors.fill: parent
                                                        verticalAlignment: Text.AlignVCenter
                                                        visible: weatherCityInput.text.length === 0
                                                        text: AetherI18n.t("weather_city_ph")
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                    }
                                                }
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("apply")
                                                variant: "primary"
                                                implicitHeight: 34
                                                onClicked: AetherBridge.requestSetWeatherLocation(hubWindow.weatherCityDraft)
                                            }

                                            AetherButton {
                                                icon: "\uf021"
                                                text: ""
                                                variant: "ghost"
                                                implicitHeight: 34
                                                onClicked: AetherBridge.requestRefreshWeather()
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("weather_clear")
                                                variant: "ghost"
                                                implicitHeight: 34
                                                enabledState: AetherBridge.weatherLocation.length > 0
                                                onClicked: {
                                                    hubWindow.weatherCityDraft = ""
                                                    AetherBridge.requestSetWeatherLocation("")
                                                }
                                            }
                                        }

                                        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline }

                                        AetherIconLabel {
                                            icon: "\uf249"
                                            text: AetherI18n.t("notes_widget_title") + " (" + AetherBridge.quickNotes.length + "/12)"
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

                                            Rectangle {
                                                Layout.fillWidth: true
                                                implicitHeight: 34
                                                radius: 8
                                                color: AetherBridge.glassPillBg
                                                border.width: 1
                                                border.color: newNoteInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                                                TextInput {
                                                    id: newNoteInput
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 10
                                                    anchors.rightMargin: 10
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 11
                                                    clip: true
                                                    text: hubWindow.newNoteDraft
                                                    onTextEdited: hubWindow.newNoteDraft = text
                                                    onAccepted: {
                                                        AetherBridge.requestAddQuickNote(hubWindow.newNoteDraft)
                                                        hubWindow.newNoteDraft = ""
                                                    }

                                                    Text {
                                                        anchors.fill: parent
                                                        verticalAlignment: Text.AlignVCenter
                                                        visible: newNoteInput.text.length === 0
                                                        text: AetherI18n.t("notes_add_ph")
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                    }
                                                }
                                            }

                                            AetherButton {
                                                icon: "\uf067"
                                                text: AetherI18n.t("notes_add_btn")
                                                variant: "primary"
                                                implicitHeight: 34
                                                onClicked: {
                                                    AetherBridge.requestAddQuickNote(hubWindow.newNoteDraft)
                                                    hubWindow.newNoteDraft = ""
                                                }
                                            }
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 4

                                            Repeater {
                                                model: AetherBridge.quickNotes

                                                RowLayout {
                                                    id: hubNoteItem
                                                    required property var modelData
                                                    readonly property bool isDone: String(hubNoteItem.modelData.state) === "completed"
                                                    Layout.fillWidth: true
                                                    spacing: 8

                                                    AetherButton {
                                                        icon: hubNoteItem.isDone ? "\uf14a" : "\uf096"
                                                        variant: "ghost"
                                                        implicitHeight: 26
                                                        horizontalPadding: 6
                                                        onClicked: AetherBridge.requestToggleQuickNote(hubNoteItem.modelData.id)
                                                    }

                                                    Text {
                                                        text: String(hubNoteItem.modelData.text || "")
                                                        color: hubNoteItem.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                                                        font.pixelSize: 11
                                                        font.strikeout: hubNoteItem.isDone
                                                        elide: Text.ElideRight
                                                        Layout.fillWidth: true
                                                    }

                                                    AetherButton {
                                                        icon: "\uf1f8"
                                                        variant: "ghost"
                                                        implicitHeight: 26
                                                        horizontalPadding: 6
                                                        onClicked: AetherBridge.requestRemoveQuickNote(hubNoteItem.modelData.id)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // Animated Desktop Pet Companion Card.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: petCfgCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: petCfgCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8
                                            AetherIconLabel {
                                                icon: "\uf1b0"
                                                text: AetherI18n.t("pet_widget_title")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.primary
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }
                                            Rectangle {
                                                implicitWidth: petSourceLabel.implicitWidth + 14
                                                implicitHeight: 22
                                                radius: 11
                                                color: AetherBridge.petAssetSourceKind === "theme_default"
                                                    ? AetherBridge.primarySubtle
                                                    : AetherBridge.glassPillBg
                                                border.width: 1
                                                border.color: AetherBridge.petAssetSourceKind === "theme_default"
                                                    ? AetherBridge.primary
                                                    : AetherBridge.outline

                                                Text {
                                                    id: petSourceLabel
                                                    anchors.centerIn: parent
                                                    text: AetherBridge.petAssetSourceKind === "theme_default"
                                                        ? AetherI18n.t("pet_source_theme") + " (" + AetherBridge.activeTheme + ")"
                                                        : AetherI18n.t("pet_source_custom")
                                                    color: AetherBridge.petAssetSourceKind === "theme_default"
                                                        ? AetherBridge.primary
                                                        : AetherBridge.onSurfaceMuted
                                                    font.pixelSize: 10
                                                    font.bold: true
                                                }
                                            }
                                            Item { Layout.fillWidth: true }
                                            AetherSwitch {
                                                checked: AetherBridge.petWidgetEnabled
                                                onToggled: function (checked) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ pet_enabled: checked })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf04c"
                                                text: AetherI18n.t("pet_mode_static")
                                                active: AetherBridge.petMotionMode === "static"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "static" })
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf554"
                                                text: AetherI18n.t("pet_mode_patrol")
                                                active: AetherBridge.petMotionMode === "patrol_bottom"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "patrol_bottom" })
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf0b2"
                                                text: AetherI18n.t("pet_mode_wallpaper")
                                                active: AetherBridge.petMotionMode === "patrol_wallpaper"
                                                onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "patrol_wallpaper" })
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            Text {
                                                text: AetherI18n.t("pet_speed") + " (" + AetherBridge.petSpeed + " px/s)"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 130
                                            }
                                            AetherSlider {
                                                Layout.fillWidth: true
                                                from: 20
                                                to: 240
                                                stepSize: 5
                                                value: AetherBridge.petSpeed
                                                onMoved: function (val) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ pet_speed: Math.round(val) })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            Text {
                                                text: AetherI18n.t("widget_scale") + " (" + AetherBridge.petScale + "%)"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 130
                                            }
                                            AetherSlider {
                                                Layout.fillWidth: true
                                                from: 50
                                                to: 250
                                                stepSize: 5
                                                value: AetherBridge.petScale
                                                onMoved: function (val) {
                                                    AetherBridge.requestUpdateDesktopWidgets({ pet_scale: Math.round(val) })
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Text {
                                                text: AetherI18n.t("widget_anchor")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                Layout.preferredWidth: 70
                                            }
                                            Repeater {
                                                model: hubWindow.anchorChoices
                                                AetherButton {
                                                    id: petAnchorBtn
                                                    required property var modelData
                                                    Layout.fillWidth: true
                                                    implicitHeight: 28
                                                    horizontalPadding: 6
                                                    text: String(petAnchorBtn.modelData.label)
                                                    active: AetherBridge.petAnchor === String(petAnchorBtn.modelData.id)
                                                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                                        pet_anchor: String(petAnchorBtn.modelData.id)
                                                    })
                                                }
                                            }
                                        }

                                        // Custom GIF / WebP path input + Apply / Reset to built-in Mascot.
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Rectangle {
                                                Layout.fillWidth: true
                                                implicitHeight: 34
                                                radius: 8
                                                color: AetherBridge.glassPillBg
                                                border.width: 1
                                                border.color: petPathInput.activeFocus
                                                    ? AetherBridge.primary
                                                    : AetherBridge.outline

                                                TextInput {
                                                    id: petPathInput
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 10
                                                    anchors.rightMargin: 10
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: AetherBridge.onSurface
                                                    font.pixelSize: 11
                                                    clip: true
                                                    text: hubWindow.petAssetDraft
                                                    onTextEdited: hubWindow.petAssetDraft = text
                                                    onAccepted: AetherBridge.requestSetDesktopPetAsset(hubWindow.petAssetDraft)

                                                    Text {
                                                        anchors.fill: parent
                                                        verticalAlignment: Text.AlignVCenter
                                                        visible: petPathInput.text.length === 0
                                                        text: AetherI18n.t("pet_asset_ph")
                                                        color: AetherBridge.onSurfaceMuted
                                                        font.pixelSize: 11
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("apply")
                                                variant: "primary"
                                                implicitHeight: 34
                                                onClicked: AetherBridge.requestSetDesktopPetAsset(hubWindow.petAssetDraft)
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("pet_asset_clear")
                                                variant: "ghost"
                                                implicitHeight: 34
                                                enabledState: AetherBridge.petAssetSourceKind !== "theme_default"
                                                onClicked: {
                                                    hubWindow.petAssetDraft = ""
                                                    AetherBridge.requestUseThemeDefaultPet()
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // =================================================================
                            // SECTION 3: Pantalla y Luz Nocturna
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "display"
                                Layout.fillWidth: true
                                spacing: 12

                                Text {
                                    text: AetherI18n.t("nav_display")
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 16
                                    font.bold: true
                                }

                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 172

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 12

                                        RowLayout {
                                            Layout.fillWidth: true

                                            AetherIconLabel {
                                                icon: "\uf186"
                                                text: AetherI18n.t("night_light")
                                                    + " (" + AetherBridge.nightLightKelvin + "K)"
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurface
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }

                                            Item { Layout.fillWidth: true }

                                            AetherSwitch {
                                                checked: AetherBridge.nightLightEnabled
                                                onToggled: function (checked) {
                                                    AetherBridge.requestSetNightLight(
                                                        checked,
                                                        AetherBridge.nightLightKelvin
                                                    )
                                                }
                                            }
                                        }

                                        AetherSlider {
                                            Layout.fillWidth: true
                                            from: 2500
                                            to: 6500
                                            stepSize: 100
                                            value: AetherBridge.nightLightKelvin
                                            onMoved: function (newValue) {
                                                AetherBridge.nightLightKelvin = Math.round(newValue)
                                                AetherBridge.requestSetNightLight(
                                                    true,
                                                    AetherBridge.nightLightKelvin
                                                )
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                text: AetherI18n.t("warm_preset")
                                                active: AetherBridge.nightLightEnabled
                                                    && AetherBridge.nightLightKelvin === 3400
                                                onClicked: AetherBridge.requestSetNightLight(true, 3400)
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("reading_preset")
                                                active: AetherBridge.nightLightEnabled
                                                    && AetherBridge.nightLightKelvin === 4200
                                                onClicked: AetherBridge.requestSetNightLight(true, 4200)
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("neutral_preset")
                                                active: AetherBridge.nightLightEnabled
                                                    && AetherBridge.nightLightKelvin === 6500
                                                onClicked: AetherBridge.requestSetNightLight(true, 6500)
                                            }

                                            Item { Layout.fillWidth: true }

                                            AetherButton {
                                                text: AetherI18n.t("turn_off")
                                                variant: "ghost"
                                                onClicked: AetherBridge.requestSetNightLight(
                                                    false,
                                                    AetherBridge.nightLightKelvin
                                                )
                                            }
                                        }
                                    }
                                }

                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 104

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true

                                            AetherIconLabel {
                                                icon: "\uf185"
                                                text: AetherI18n.t("brightness")
                                                    + " (" + Math.round(hubWindow.screenBrightness) + "%)"
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurface
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }

                                            Item { Layout.fillWidth: true }
                                        }

                                        AetherSlider {
                                            Layout.fillWidth: true
                                            from: 10
                                            to: 100
                                            stepSize: 5
                                            value: hubWindow.screenBrightness
                                            onMoved: function (newValue) {
                                                hubWindow.screenBrightness = newValue
                                                const rounded = Math.round(newValue)
                                                brightnessProc.command = ["brightnessctl", "set", rounded + "%"]
                                                brightnessProc.running = true
                                                AetherBridge.triggerOsd("brightness", rounded)
                                            }
                                        }
                                    }
                                }

                                // Banner de confirmación de modo con cuenta regresiva de 10 s
                                AetherGlassCard {
                                    visible: AetherBridge.monitorConfirmPending
                                    Layout.fillWidth: true
                                    implicitHeight: confirmRow.implicitHeight + 24

                                    RowLayout {
                                        id: confirmRow
                                        anchors.fill: parent
                                        spacing: 10

                                        AetherIconLabel {
                                            Layout.fillWidth: true
                                            icon: "\uf071"
                                            text: AetherBridge.monitorConfirmName
                                                + " · Revirtiendo en "
                                                + AetherBridge.monitorConfirmRemainingSecs + " s"
                                            iconColor: "#f59e0b"
                                            textColor: AetherBridge.onSurface
                                            iconSize: 14
                                            fontSize: 12
                                            bold: true
                                            gap: 8
                                        }

                                        AetherButton {
                                            icon: "\uf00c"
                                            text: "Conservar"
                                            active: true
                                            onClicked: AetherBridge.requestConfirmMonitorConfig()
                                        }

                                        AetherButton {
                                            icon: "\uf0e2"
                                            text: "Revertir ahora"
                                            variant: "ghost"
                                            onClicked: AetherBridge.requestRevertMonitorConfig()
                                        }
                                    }
                                }

                                // Gestor Nativo de Monitores
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: monitorManagerCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: monitorManagerCol
                                        anchors.fill: parent
                                        spacing: 12

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherIconLabel {
                                                icon: "\uf108"
                                                text: "Pantallas y Resolución"
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurface
                                                iconSize: 14
                                                fontSize: 13
                                                bold: true
                                                gap: 8
                                            }

                                            Item { Layout.fillWidth: true }

                                            Text {
                                                readonly property var curMon: hubWindow.currentMonitorObj()
                                                text: curMon ? String(curMon.name) + " · " + String(curMon.description || "") : ""
                                                visible: (AetherBridge.monitorList || []).length === 1 && text.length > 0
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                elide: Text.ElideRight
                                                Layout.maximumWidth: 260
                                            }

                                            AetherButton {
                                                icon: "\uf021"
                                                text: ""
                                                variant: "ghost"
                                                implicitWidth: 32
                                                implicitHeight: 28
                                                onClicked: AetherBridge.requestRefreshMonitors()
                                            }
                                        }

                                        // Selector de monitor (visible si hay >1 salida conectada)
                                        Flow {
                                            visible: (AetherBridge.monitorList || []).length > 1
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Repeater {
                                                model: AetherBridge.monitorList

                                                AetherButton {
                                                    id: monChip
                                                    required property var modelData
                                                    icon: "\uf108"
                                                    text: String(monChip.modelData.name)
                                                    active: hubWindow.selectedMonitorName === String(monChip.modelData.name)
                                                    onClicked: {
                                                        const m = monChip.modelData
                                                        hubWindow.selectedMonitorName = String(m.name)
                                                        hubWindow.selectedMonW = Number(m.width || 0)
                                                        hubWindow.selectedMonH = Number(m.height || 0)
                                                        hubWindow.selectedMonHz = Number(m.refresh_rate || 60)
                                                        hubWindow.selectedMonScale = Number(m.scale || 1.0)
                                                    }
                                                }
                                            }
                                        }

                                        // Selector de Resolución
                                        Text {
                                            text: "Resolución"
                                            color: AetherBridge.primary
                                            font.pixelSize: 11
                                            font.bold: true
                                        }

                                        Flow {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Repeater {
                                                model: {
                                                    const mon = hubWindow.currentMonitorObj()
                                                    return mon && Array.isArray(mon.modes) ? mon.modes : []
                                                }

                                                AetherButton {
                                                    id: resChip
                                                    required property var modelData
                                                    text: Number(resChip.modelData.width) + " × " + Number(resChip.modelData.height)
                                                    active: hubWindow.selectedMonW === Number(resChip.modelData.width)
                                                        && hubWindow.selectedMonH === Number(resChip.modelData.height)
                                                    onClicked: {
                                                        hubWindow.selectedMonW = Number(resChip.modelData.width)
                                                        hubWindow.selectedMonH = Number(resChip.modelData.height)
                                                        const rates = resChip.modelData.refresh_rates
                                                        if (Array.isArray(rates) && rates.length > 0) {
                                                            hubWindow.selectedMonHz = Number(rates[0])
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        // Chips dinámicos de Tasa de Refresco (Hz)
                                        Text {
                                            text: "Tasa de Refresco"
                                            color: AetherBridge.primary
                                            font.pixelSize: 11
                                            font.bold: true
                                        }

                                        Flow {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Repeater {
                                                model: hubWindow.ratesForSelectedResolution()

                                                AetherButton {
                                                    id: hzChip
                                                    required property real modelData
                                                    text: hubWindow.formatHzLabel(hzChip.modelData)
                                                    active: Math.abs(hubWindow.selectedMonHz - hzChip.modelData) < 0.05
                                                    onClicked: hubWindow.selectedMonHz = hzChip.modelData
                                                }
                                            }
                                        }

                                        // Selector de Escala
                                        Text {
                                            text: "Escala"
                                            color: AetherBridge.primary
                                            font.pixelSize: 11
                                            font.bold: true
                                        }

                                        Flow {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Repeater {
                                                model: [1.0, 1.25, 1.5, 1.75, 2.0]

                                                AetherButton {
                                                    id: scaleChip
                                                    required property real modelData
                                                    text: scaleChip.modelData.toFixed(2).replace(/\.00$/, ".0") + "x"
                                                    active: Math.abs(hubWindow.selectedMonScale - scaleChip.modelData) < 0.02
                                                    onClicked: hubWindow.selectedMonScale = scaleChip.modelData
                                                }
                                            }
                                        }

                                        // Selector de VRR + Botón Aplicar
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Text {
                                                text: "VRR"
                                                color: AetherBridge.primary
                                                font.pixelSize: 11
                                                font.bold: true
                                            }

                                            AetherButton {
                                                text: "Off"
                                                active: hubWindow.selectedMonVrr === "off"
                                                onClicked: hubWindow.selectedMonVrr = "off"
                                            }

                                            AetherButton {
                                                text: "On"
                                                active: hubWindow.selectedMonVrr === "on"
                                                onClicked: hubWindow.selectedMonVrr = "on"
                                            }

                                            AetherButton {
                                                text: "Fullscreen"
                                                active: hubWindow.selectedMonVrr === "fullscreen_only"
                                                onClicked: hubWindow.selectedMonVrr = "fullscreen_only"
                                            }

                                            Item { Layout.fillWidth: true }

                                            AetherButton {
                                                icon: "\uf00c"
                                                text: "Aplicar"
                                                active: true
                                                enabledState: hubWindow.selectedMonitorName.length > 0
                                                    && hubWindow.selectedMonW > 0
                                                    && hubWindow.selectedMonH > 0
                                                    && hubWindow.selectedMonHz > 0
                                                    && !AetherBridge.monitorConfirmPending
                                                onClicked: AetherBridge.requestApplyMonitorConfig(
                                                    hubWindow.selectedMonitorName,
                                                    hubWindow.selectedMonW,
                                                    hubWindow.selectedMonH,
                                                    hubWindow.selectedMonHz,
                                                    hubWindow.selectedMonScale,
                                                    hubWindow.selectedMonVrr
                                                )
                                            }
                                        }
                                    }
                                }
                            }

                            // =================================================================
                            // SECTION 4: Gaming y Rendimiento
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "gaming"
                                Layout.fillWidth: true
                                spacing: 12

                                Text {
                                    text: AetherI18n.t("nav_gaming")
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 16
                                    font.bold: true
                                }

                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 100

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        Text {
                                            text: AetherI18n.t("power_profile")
                                            color: AetherBridge.primary
                                            font.pixelSize: 12
                                            font.bold: true
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf06c"
                                                text: AetherI18n.t("profile_eco")
                                                active: AetherBridge.performanceProfile === "power_saver"
                                                onClicked: AetherBridge.requestSetPerformanceProfile("power_saver")
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf24e"
                                                text: AetherI18n.t("profile_balanced")
                                                active: AetherBridge.performanceProfile === "balanced"
                                                onClicked: AetherBridge.requestSetPerformanceProfile("balanced")
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf0e7"
                                                text: AetherI18n.t("profile_performance")
                                                active: AetherBridge.performanceProfile === "performance"
                                                onClicked: AetherBridge.requestSetPerformanceProfile("performance")
                                            }
                                        }
                                    }
                                }

                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 100

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        Text {
                                            text: AetherI18n.t("pointer_accel")
                                            color: AetherBridge.primary
                                            font.pixelSize: 12
                                            font.bold: true
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf05b"
                                                text: AetherI18n.t("accel_flat")
                                                active: AetherBridge.pointerAccel === "flat"
                                                onClicked: AetherBridge.requestSetPointerAccel("flat")
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf245"
                                                text: AetherI18n.t("accel_adaptive")
                                                active: AetherBridge.pointerAccel === "adaptive"
                                                onClicked: AetherBridge.requestSetPointerAccel("adaptive")
                                            }
                                        }
                                    }
                                }

                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 152

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 8

                                        Text {
                                            text: AetherI18n.t("game_mode_title")
                                            color: AetherBridge.primary
                                            font.pixelSize: 12
                                            font.bold: true
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            Text {
                                                text: "Surgical Game Mode"
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 12
                                                Layout.fillWidth: true
                                            }
                                            AetherSwitch {
                                                checked: hubWindow.surgicalGameMode
                                                onToggled: function (checked) { hubWindow.surgicalGameMode = checked }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            Text {
                                                text: "Variable Refresh Rate (VRR)"
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 12
                                                Layout.fillWidth: true
                                            }
                                            AetherSwitch {
                                                checked: hubWindow.gamingVrrEnabled
                                                onToggled: function (checked) { hubWindow.gamingVrrEnabled = checked }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            Text {
                                                text: "Allow Tearing"
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 12
                                                Layout.fillWidth: true
                                            }
                                            AetherSwitch {
                                                checked: hubWindow.gamingAllowTearing
                                                onToggled: function (checked) { hubWindow.gamingAllowTearing = checked }
                                            }
                                        }
                                    }
                                }

                                // Interface Motion Preference (Auto-Off 0 ms in Game Mode / PowerSaver).
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 108

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        RowLayout {
                                            Layout.fillWidth: true

                                            AetherIconLabel {
                                                icon: "\uf0e7"
                                                text: AetherI18n.t("motion_title")
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.primary
                                                iconSize: 13
                                                fontSize: 12
                                                bold: true
                                                gap: 7
                                            }

                                            Item { Layout.fillWidth: true }

                                            Rectangle {
                                                visible: AetherBridge.effectiveMotionMs === 0
                                                    && AetherBridge.motionPreference !== "disabled"
                                                implicitWidth: autoOffText.implicitWidth + 14
                                                implicitHeight: 20
                                                radius: 10
                                                color: AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.warningColor

                                                Text {
                                                    id: autoOffText
                                                    anchors.centerIn: parent
                                                    text: AetherI18n.t("motion_auto_off")
                                                    color: AetherBridge.warningColor
                                                    font.pixelSize: 10
                                                    font.bold: true
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                text: AetherI18n.t("motion_full") + " (180 ms)"
                                                active: AetherBridge.motionPreference === "full"
                                                onClicked: AetherBridge.requestSetMotionPreference("full")
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                text: AetherI18n.t("motion_reduced") + " (90 ms)"
                                                active: AetherBridge.motionPreference === "reduced"
                                                onClicked: AetherBridge.requestSetMotionPreference("reduced")
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                text: AetherI18n.t("motion_disabled") + " (0 ms)"
                                                active: AetherBridge.motionPreference === "disabled"
                                                onClicked: AetherBridge.requestSetMotionPreference("disabled")
                                            }
                                        }
                                    }
                                }
                            }

                            // =================================================================
                            // SECTION 5: Teclado, Idioma (i18n) y Dev
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "input_dev"
                                Layout.fillWidth: true
                                spacing: 12

                                Text {
                                    text: AetherI18n.t("nav_input_dev")
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 16
                                    font.bold: true
                                }

                                // Scalable 8-Language Fluid Grid Selector (LatAm, Spain, Quechua, EN, DE, PT, FR, IT).
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: langGridCol.implicitHeight + 28

                                    ColumnLayout {
                                        id: langGridCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        spacing: 10

                                        AetherIconLabel {
                                            icon: "\uf1ab"
                                            text: AetherI18n.t("ui_language")
                                            iconColor: AetherBridge.primary
                                            textColor: AetherBridge.primary
                                            iconSize: 13
                                            fontSize: 12
                                            bold: true
                                            gap: 7
                                        }

                                        GridLayout {
                                            Layout.fillWidth: true
                                            columns: 4
                                            columnSpacing: 8
                                            rowSpacing: 8

                                            Repeater {
                                                model: hubWindow.languageChoices

                                                AetherButton {
                                                    id: langBtn
                                                    required property var modelData
                                                    Layout.fillWidth: true
                                                    text: String(langBtn.modelData.label)
                                                    active: AetherBridge.uiLanguage === String(langBtn.modelData.code)
                                                        || (String(langBtn.modelData.code) === "es-419" && AetherBridge.uiLanguage === "es")
                                                    onClicked: AetherBridge.requestSetUiLanguage(String(langBtn.modelData.code))
                                                }
                                            }
                                        }
                                    }
                                }

                                // Keyboard XKB Layout Selector.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 150

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        AetherIconLabel {
                                            icon: "\uf11c"
                                            text: AetherI18n.t("keyboard_layout")
                                                + ": " + AetherBridge.keyboardLayout.toUpperCase()
                                            iconColor: AetherBridge.primary
                                            textColor: AetherBridge.primary
                                            iconSize: 13
                                            fontSize: 12
                                            bold: true
                                            gap: 7
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Repeater {
                                                model: hubWindow.xkbPresets

                                                AetherButton {
                                                    id: xkbBtn
                                                    required property string modelData
                                                    Layout.fillWidth: true
                                                    text: xkbBtn.modelData.toUpperCase()
                                                    active: AetherBridge.keyboardLayout === xkbBtn.modelData
                                                    onClicked: AetherBridge.requestSetKeyboardLayout(xkbBtn.modelData)
                                                }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherSearchField {
                                                Layout.fillWidth: true
                                                text: hubWindow.customLayoutInput
                                                placeholderText: AetherI18n.t("custom_layout_ph")
                                                onQueryEdited: function (newText) {
                                                    hubWindow.customLayoutInput = newText
                                                }
                                                onAccepted: {
                                                    AetherBridge.requestSetKeyboardLayout(hubWindow.customLayoutInput)
                                                    hubWindow.customLayoutInput = ""
                                                }
                                                onEscapePressed: hubWindow.closeHub()
                                            }

                                            AetherButton {
                                                text: AetherI18n.t("apply")
                                                variant: "primary"
                                                onClicked: {
                                                    AetherBridge.requestSetKeyboardLayout(hubWindow.customLayoutInput)
                                                    hubWindow.customLayoutInput = ""
                                                }
                                            }
                                        }
                                    }
                                }

                                // Serial Ports + SSH Guard + Dev Inspector.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 136

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 8

                                        AetherIconLabel {
                                            icon: "\uf287"
                                            text: AetherI18n.t("serial_and_guard")
                                            iconColor: AetherBridge.primary
                                            textColor: AetherBridge.primary
                                            iconSize: 13
                                            fontSize: 12
                                            bold: true
                                            gap: 7
                                        }

                                        Text {
                                            text: AetherBridge.serialPorts.length > 0
                                                ? AetherBridge.serialPorts.join(", ")
                                                : AetherI18n.t("no_serial")
                                            color: AetherBridge.onSurface
                                            font.pixelSize: 12
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true

                                            Text {
                                                text: AetherI18n.t("ssh_guard_active")
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 11
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }

                                            AetherButton {
                                                icon: "\uf188"
                                                text: AetherI18n.t("open_inspector")
                                                onClicked: hubWindow.launchTool("tools/DevInspector.qml")
                                            }
                                        }
                                    }
                                }
                            }

                            // =================================================================
                            // SECTION 6: Energía y Atajos
                            // =================================================================
                            ColumnLayout {
                                visible: hubWindow.searchQuery.trim().length === 0
                                    && hubWindow.activeSection === "power"
                                Layout.fillWidth: true
                                spacing: 12

                                Text {
                                    text: AetherI18n.t("nav_power")
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 16
                                    font.bold: true
                                }

                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: hubWindow.pendingPowerAction.length > 0 ? 148 : 98

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        Text {
                                            text: AetherI18n.t("session_actions")
                                            color: AetherBridge.primary
                                            font.pixelSize: 12
                                            font.bold: true
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf023"
                                                text: AetherI18n.t("lock_session")
                                                variant: "primary"
                                                onClicked: {
                                                    AetherBridge.requestLockSession()
                                                    hubWindow.closeHub()
                                                }
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf186"
                                                text: AetherI18n.t("suspend")
                                                onClicked: hubWindow.executePowerAction("suspend")
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf01e"
                                                text: AetherI18n.t("reboot")
                                                variant: "danger"
                                                onClicked: hubWindow.pendingPowerAction = "reboot"
                                            }

                                            AetherButton {
                                                Layout.fillWidth: true
                                                icon: "\uf011"
                                                text: AetherI18n.t("poweroff")
                                                variant: "danger"
                                                onClicked: hubWindow.pendingPowerAction = "poweroff"
                                            }
                                        }

                                        // Inline double confirmation for destructive actions.
                                        AetherGlassCard {
                                            visible: hubWindow.pendingPowerAction.length > 0
                                            Layout.fillWidth: true
                                            implicitHeight: 46
                                            padding: 8
                                            customBorderColor: AetherBridge.dangerColor

                                            RowLayout {
                                                anchors.fill: parent
                                                spacing: 8

                                                Text {
                                                    text: hubWindow.pendingPowerAction === "reboot"
                                                        ? AetherI18n.t("confirm_reboot")
                                                        : AetherI18n.t("confirm_poweroff")
                                                    color: AetherBridge.dangerColor
                                                    font.pixelSize: 12
                                                    font.bold: true
                                                    Layout.fillWidth: true
                                                }

                                                AetherButton {
                                                    text: AetherI18n.t("cancel")
                                                    variant: "ghost"
                                                    implicitHeight: 28
                                                    onClicked: hubWindow.pendingPowerAction = ""
                                                }

                                                AetherButton {
                                                    text: AetherI18n.t("confirm")
                                                    variant: "danger"
                                                    implicitHeight: 28
                                                    onClicked: hubWindow.executePowerAction(hubWindow.pendingPowerAction)
                                                }
                                            }
                                        }
                                    }
                                }

                                // Quick Keybind Reference Card.
                                AetherGlassCard {
                                    Layout.fillWidth: true
                                    implicitHeight: 234

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 8

                                        AetherIconLabel {
                                            icon: "\uf11c"
                                            text: AetherI18n.t("shortcuts_title")
                                            iconColor: AetherBridge.primary
                                            textColor: AetherBridge.primary
                                            iconSize: 13
                                            fontSize: 12
                                            bold: true
                                            gap: 7
                                        }

                                        GridLayout {
                                            Layout.fillWidth: true
                                            columns: 2
                                            columnSpacing: 16
                                            rowSpacing: 6

                                            Text { text: "Super + Enter"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Aether Settings Hub"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + Space"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Aether App Launcher"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + V"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Aether Clipboard History"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + T"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Ghostty Terminal"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + Q"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Kill Active Window"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + L"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Lockscreen (ext-session-lock-v1)"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + W"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Next Theme Wallpaper (< 15 ms)"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + 1..9 / Shift+1..9"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Switch / Move Window to Workspace"; color: AetherBridge.onSurface; font.pixelSize: 12 }

                                            Text { text: "Super + LMB / RMB"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }
                                            Text { text: "Drag Move / Resize Window"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                                        }
                                    }
                                }
                            }

                            // Generous bottom clearance spacer so last card shadow never clips in any tab.
                            Item {
                                Layout.fillWidth: true
                                implicitHeight: 20
                            }
                        }
                        }

                        // Soft top scroll edge fade (0 FPS static gradient, hidden at top).
                        Rectangle {
                            visible: rightFlickable.contentY > 2
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.rightMargin: 6
                            height: 22
                            z: 5
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: AetherBridge.glassSurfaceTop }
                                GradientStop { position: 1.0; color: "transparent" }
                            }
                        }

                        // Soft bottom scroll edge fade (0 FPS static gradient, hidden at bottom).
                        Rectangle {
                            visible: !rightFlickable.atYEnd
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.rightMargin: 6
                            height: 24
                            z: 5
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: "transparent" }
                                GradientStop { position: 1.0; color: AetherBridge.glassSurfaceBottom }
                            }
                        }
                    }
                }
            }
            }
        }
    }
}
