pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"
import "palette/PaletteEngine.js" as PaletteEngine

PanelWindow {
    id: paletteWindow

    signal closeRequested()

    property string query: ""
    property int selectedIndex: 0
    property bool entered: false
    property string feedbackText: ""

    readonly property var parsedMode: PaletteEngine.detectMode(paletteWindow.query)
    readonly property string activeMode: String(paletteWindow.parsedMode.mode || "apps")
    readonly property string activeArg: String(paletteWindow.parsedMode.arg || "")
    readonly property var colorResult: paletteWindow.activeMode === "color"
        ? PaletteEngine.parseColorInput(paletteWindow.activeArg)
        : null
    readonly property var calcResult: paletteWindow.activeMode === "calc"
        ? PaletteEngine.evaluateMath(paletteWindow.activeArg)
        : null

    readonly property var appEntries: {
        const raw = DesktopEntries.applications.values
        const out = []
        for (let i = 0; i < raw.length; i++) {
            const entry = raw[i]
            if (entry && !entry.noDisplay) {
                out.push(entry)
            }
        }
        return out
    }

    readonly property var commandCatalog: [
        { key: "palette_act_settings", icon: "\uf013", keywords: "hub config ajustes settings", action: "hub", arg: "dashboard" },
        { key: "palette_act_appearance", icon: "\uf53f", keywords: "theme tema appearance colores", action: "hub", arg: "appearance" },
        { key: "palette_act_widgets", icon: "\uf009", keywords: "widgets escritorio desktop", action: "hub", arg: "widgets" },
        { key: "palette_act_display", icon: "\uf108", keywords: "monitor display pantalla hz", action: "hub", arg: "display" },
        { key: "palette_act_gaming", icon: "\uf11b", keywords: "game gaming modo juego", action: "hub", arg: "gaming" },
        { key: "palette_act_input", icon: "\uf11c", keywords: "keyboard teclado mouse input", action: "hub", arg: "input" },
        { key: "palette_act_power", icon: "\uf0e7", keywords: "energy energia battery bateria", action: "hub", arg: "power" },
        { key: "palette_act_eco", icon: "\uf06c", keywords: "eco ahorro power profile", action: "eco", arg: "" },
        { key: "palette_act_dnd", icon: "\uf1f6", keywords: "dnd focus no molestar notifications", action: "dnd", arg: "" },
        { key: "palette_act_night_light", icon: "\uf186", keywords: "night light luz nocturna kelvin", action: "night", arg: "" },
        { key: "palette_act_caffeine", icon: "\uf0f4", keywords: "caffeine cafeina awake", action: "caffeine", arg: "" },
        { key: "palette_act_next_wall", icon: "\uf074", keywords: "wallpaper fondo random next", action: "next_wall", arg: "" },
        { key: "palette_act_wall_picker", icon: "\uf03e", keywords: "wallpaper picker gallery", action: "wall_picker", arg: "" },
        { key: "palette_act_launcher", icon: "\uf00a", keywords: "launcher apps menu", action: "launcher", arg: "" },
        { key: "palette_act_clipboard", icon: "\uf328", keywords: "clipboard portapapeles history", action: "clipboard", arg: "" },
        { key: "palette_act_shot_region", icon: "\uf125", keywords: "screenshot captura region", action: "shot_region", arg: "" },
        { key: "palette_act_shot_full", icon: "\uf030", keywords: "screenshot captura full", action: "shot_full", arg: "" },
        { key: "palette_act_bar_islands", icon: "\uf2d0", keywords: "bar barra floating islands", action: "bar_style", arg: "floating_islands" },
        { key: "palette_act_bar_glass", icon: "\uf2d0", keywords: "bar barra full glass", action: "bar_style", arg: "full_glass" },
        { key: "palette_act_bar_pill", icon: "\uf2d0", keywords: "bar barra minimal pill", action: "bar_style", arg: "minimal_pill" },
        { key: "palette_act_welcome", icon: "\uf059", keywords: "welcome guia onboarding", action: "welcome", arg: "" },
        { key: "palette_act_lock", icon: "\uf023", keywords: "lock bloquear screen", action: "lock", arg: "" },
        { key: "palette_act_session", icon: "\uf011", keywords: "power logout reboot shutdown session", action: "session", arg: "" }
    ]

    readonly property var results: {
        const mode = paletteWindow.activeMode
        const arg = paletteWindow.activeArg
        const q = arg.toLowerCase()
        const items = []

        if (mode === "color" && paletteWindow.colorResult) {
            const c = paletteWindow.colorResult
            items.push({ kind: "copy", title: c.hex, subtitle: "HEX", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf53f", iconSource: "", copyValue: c.hex, payload: c.hex })
            items.push({ kind: "copy", title: c.oklchCss, subtitle: "OKLCH", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf53f", iconSource: "", copyValue: c.oklchCss, payload: c.oklchCss })
            items.push({ kind: "copy", title: c.oklchPct, subtitle: "OKLCH (%)", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf53f", iconSource: "", copyValue: c.oklchPct, payload: c.oklchPct })
            items.push({ kind: "copy", title: c.rgbCss, subtitle: "RGB", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf53f", iconSource: "", copyValue: c.rgbCss, payload: c.rgbCss })
            items.push({ kind: "copy", title: c.hslCss, subtitle: "HSL", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf53f", iconSource: "", copyValue: c.hslCss, payload: c.hslCss })
            return items
        }

        if (mode === "calc") {
            const res = paletteWindow.calcResult
            if (res && res.ok) {
                items.push({ kind: "copy", title: res.formatted, subtitle: arg, badge: AetherI18n.t("palette_badge_copy"), icon: "\uf1ec", iconSource: "", copyValue: res.formatted, payload: res.formatted })
                if (res.hex.length > 0) {
                    items.push({ kind: "copy", title: res.hex, subtitle: "HEX", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf121", iconSource: "", copyValue: res.hex, payload: res.hex })
                }
                if (res.bin.length > 0) {
                    items.push({ kind: "copy", title: res.bin, subtitle: "BIN", badge: AetherI18n.t("palette_badge_copy"), icon: "\uf121", iconSource: "", copyValue: res.bin, payload: res.bin })
                }
            }
            return items
        }

        if (mode === "translate") {
            const entries = PaletteEngine.lookupTechnicalTerms(arg, 16)
            for (let i = 0; i < entries.length; i++) {
                const entry = entries[i]
                items.push({
                    kind: "copy",
                    title: entry.title,
                    subtitle: entry.subtitle,
                    badge: entry.direction,
                    icon: "\uf1ab",
                    iconSource: "",
                    copyValue: entry.copyValue,
                    payload: entry.copyValue
                })
            }
            return items
        }

        if (mode === "commands") {
            const catalog = paletteWindow.commandCatalog
            for (let i = 0; i < catalog.length; i++) {
                const c = catalog[i]
                const label = AetherI18n.t(c.key)
                const score = q.length === 0 ? 10 : Math.max(
                    PaletteEngine.fuzzyScore(label, q),
                    PaletteEngine.fuzzyScore(c.keywords, q)
                )
                if (score > 0) {
                    items.push({
                        kind: "cmd",
                        score: score,
                        title: label,
                        subtitle: c.keywords,
                        badge: AetherI18n.t("palette_badge_cmd"),
                        icon: c.icon,
                        iconSource: "",
                        action: c.action,
                        payload: c.arg
                    })
                }
            }
            const themes = Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : []
            if (q.length > 0) {
                for (let t = 0; t < themes.length; t++) {
                    const tid = String(themes[t])
                    const score = PaletteEngine.fuzzyScore(tid, q)
                    if (score > 0) {
                        items.push({
                            kind: "theme",
                            score: score - 10,
                            title: tid,
                            subtitle: AetherI18n.t("palette_badge_theme"),
                            badge: AetherI18n.t("palette_badge_theme"),
                            icon: "\uf53f",
                            iconSource: "",
                            payload: tid
                        })
                    }
                }
            }
            items.sort(function (a, b) { return b.score - a.score })
            return items.slice(0, 18)
        }

        if (mode === "jump") {
            const wins = ToplevelManager.toplevels.values
            for (let w = 0; w < wins.length; w++) {
                const tl = wins[w]
                if (!tl) {
                    continue
                }
                const title = String(tl.title || tl.appId || "Window")
                const appId = String(tl.appId || "")
                const score = q.length === 0 ? 900 - w : Math.max(
                    PaletteEngine.fuzzyScore(title, q),
                    PaletteEngine.fuzzyScore(appId, q)
                )
                if (score > 0) {
                    items.push({
                        kind: "window",
                        score: score + 20,
                        title: title,
                        subtitle: appId,
                        badge: AetherI18n.t("palette_badge_win"),
                        icon: "\uf2d0",
                        iconSource: "",
                        payload: tl
                    })
                }
            }
            for (let ws = 1; ws <= 9; ws++) {
                const wsLabel = "Workspace " + ws
                const score = q.length === 0
                    ? (AetherBridge.isWorkspaceOccupied(ws) ? 500 - ws : 0)
                    : Math.max(PaletteEngine.fuzzyScore(String(ws), q), PaletteEngine.fuzzyScore(wsLabel, q))
                if (score > 0) {
                    items.push({
                        kind: "workspace",
                        score: score,
                        title: wsLabel,
                        subtitle: AetherBridge.isWorkspaceOccupied(ws) ? "●" : "○",
                        badge: AetherI18n.t("palette_badge_ws"),
                        icon: "\uf009",
                        iconSource: "",
                        payload: ws
                    })
                }
            }
            const themes = Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : []
            const maxThemes = q.length === 0 ? Math.min(8, themes.length) : themes.length
            for (let t = 0; t < maxThemes; t++) {
                const tid = String(themes[t])
                const score = q.length === 0 ? (200 - t) : PaletteEngine.fuzzyScore(tid, q)
                if (score > 0) {
                    items.push({
                        kind: "theme",
                        score: score,
                        title: tid,
                        subtitle: tid === AetherBridge.activeTheme ? "●" : "",
                        badge: AetherI18n.t("palette_badge_theme"),
                        icon: "\uf53f",
                        iconSource: "",
                        payload: tid
                    })
                }
            }
            items.sort(function (a, b) { return b.score - a.score })
            return items.slice(0, 20)
        }

        const favs = Array.isArray(AetherBridge.favoriteApps) ? AetherBridge.favoriteApps : []
        const apps = paletteWindow.appEntries
        for (let i = 0; i < apps.length; i++) {
            const entry = apps[i]
            const name = String(entry.name || entry.id || "")
            const desc = String(entry.genericName || entry.comment || entry.id || "")
            const isFav = favs.indexOf(String(entry.id)) !== -1
            let score = q.length === 0 ? (isFav ? 900 : 100) : Math.max(
                PaletteEngine.fuzzyScore(name, q),
                PaletteEngine.fuzzyScore(desc, q) - 10,
                PaletteEngine.fuzzyScore(String(entry.id || ""), q) - 15
            )
            if (score > 0) {
                items.push({
                    kind: "app",
                    score: score + (isFav ? 60 : 0),
                    title: name,
                    subtitle: desc,
                    badge: AetherI18n.t("palette_badge_app"),
                    icon: "\uf135",
                    iconSource: paletteWindow.resolveIcon(entry.icon || ""),
                    payload: entry
                })
            }
        }
        if (q.length > 0) {
            const catalog = paletteWindow.commandCatalog
            for (let c = 0; c < catalog.length; c++) {
                const cmd = catalog[c]
                const label = AetherI18n.t(cmd.key)
                const score = Math.max(
                    PaletteEngine.fuzzyScore(label, q),
                    PaletteEngine.fuzzyScore(cmd.keywords, q) - 20
                )
                if (score > 40) {
                    items.push({
                        kind: "cmd",
                        score: score - 5,
                        title: label,
                        subtitle: cmd.keywords,
                        badge: AetherI18n.t("palette_badge_cmd"),
                        icon: cmd.icon,
                        iconSource: "",
                        action: cmd.action,
                        payload: cmd.arg
                    })
                }
            }
        }
        items.sort(function (a, b) {
            if (b.score !== a.score) return b.score - a.score
            return String(a.title).localeCompare(String(b.title))
        })
        return items.slice(0, 18)
    }

    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(16, Math.min(22, AetherBridge.geometryRounding))
    readonly property string modeBadgeText: {
        if (paletteWindow.activeMode === "commands") return AetherI18n.t("palette_mode_cmd")
        if (paletteWindow.activeMode === "jump") return AetherI18n.t("palette_mode_jump")
        if (paletteWindow.activeMode === "calc") return AetherI18n.t("palette_mode_calc")
        if (paletteWindow.activeMode === "translate") return AetherI18n.t("palette_mode_tr")
        if (paletteWindow.activeMode === "color") return AetherI18n.t("palette_mode_color")
        return AetherI18n.t("palette_mode_apps")
    }

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:palette"
    BackgroundEffect.blurRegion: Region {
        item: modalCard
        radius: paletteWindow.cardRadius
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    onResultsChanged: {
        if (paletteWindow.selectedIndex >= paletteWindow.results.length) {
            paletteWindow.selectedIndex = Math.max(0, paletteWindow.results.length - 1)
        }
    }

    Component.onCompleted: {
        paletteWindow.entered = true
        inputField.forceActiveFocus()
        AetherBridge.requestPlaySound("overlay_open")
    }

    Component.onDestruction: {
        paletteWindow.releaseGpuResources()
    }

    function releaseGpuResources() {
        const win = modalCard.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function closePalette() {
        paletteWindow.releaseGpuResources()
        paletteWindow.closeRequested()
    }

    function resolveIcon(candidate) {
        const name = String(candidate || "").trim()
        if (name.length === 0) return ""
        if (name.startsWith("file://")) return name
        if (name.startsWith("/")) return "file://" + name
        const verified = Quickshell.iconPath(name, true)
        if (verified && verified.length > 0) return verified
        return ""
    }

    function copyTextAndClose(value) {
        const clean = String(value || "")
        if (clean.length === 0) return
        copyProc.command = ["wl-copy", "--", clean]
        copyProc.running = true
        paletteWindow.feedbackText = AetherI18n.t("palette_copied") + ": " + clean
        copyCloseTimer.restart()
    }

    function moveSelection(delta) {
        const count = paletteWindow.results.length
        if (count === 0) return
        const next = (paletteWindow.selectedIndex + delta + count) % count
        paletteWindow.selectedIndex = next
        resultList.positionViewAtIndex(next, ListView.Contain)
    }

    function runCommandAction(action, arg) {
        if (action === "hub") {
            paletteWindow.closePalette()
            AetherBridge.requestOpenSettingsSection(arg)
        } else if (action === "eco") {
            AetherBridge.requestSetEcoMode(!AetherBridge.ecoMode)
            paletteWindow.closePalette()
        } else if (action === "dnd") {
            AetherBridge.requestSetNotificationMode(!AetherBridge.doNotDisturb)
            paletteWindow.closePalette()
        } else if (action === "night") {
            AetherBridge.requestSetNightLight(!AetherBridge.nightLightEnabled, AetherBridge.nightLightKelvin)
            paletteWindow.closePalette()
        } else if (action === "caffeine") {
            AetherBridge.requestSetCaffeineMode(!AetherBridge.caffeineActive)
            paletteWindow.closePalette()
        } else if (action === "next_wall") {
            const mon = Quickshell.screens.length > 0 ? Quickshell.screens[0].name : "DP-1"
            AetherBridge.requestNextWallpaper(mon)
            paletteWindow.closePalette()
        } else if (action === "wall_picker") {
            paletteWindow.closePalette()
            AetherBridge.toggleWallpaperPicker()
        } else if (action === "launcher") {
            paletteWindow.closePalette()
            AetherBridge.toggleLauncher()
        } else if (action === "clipboard") {
            paletteWindow.closePalette()
            AetherBridge.toggleClipboard()
        } else if (action === "shot_region") {
            paletteWindow.closePalette()
            AetherBridge.requestOpenScreenshotBar("region_editor", 0)
        } else if (action === "shot_full") {
            paletteWindow.closePalette()
            AetherBridge.requestOpenScreenshotBar("full_screen_preview", 0)
        } else if (action === "bar_style") {
            AetherBridge.requestSetBarStyle(arg)
            paletteWindow.closePalette()
        } else if (action === "welcome") {
            paletteWindow.closePalette()
            AetherBridge.requestOpenWelcome()
        } else if (action === "lock") {
            paletteWindow.closePalette()
            AetherBridge.requestLockSession()
        } else if (action === "session") {
            paletteWindow.closePalette()
            AetherBridge.requestToggleSessionOverlay()
        }
    }

    function executeItem(item) {
        if (!item) return
        if (item.kind === "copy") {
            paletteWindow.copyTextAndClose(item.copyValue)
        } else if (item.kind === "app" && item.payload) {
            item.payload.execute()
            paletteWindow.closePalette()
        } else if (item.kind === "cmd") {
            paletteWindow.runCommandAction(item.action, item.payload)
        } else if (item.kind === "theme") {
            AetherBridge.requestApplyTheme(String(item.payload))
            paletteWindow.closePalette()
        } else if (item.kind === "workspace") {
            AetherBridge.requestSwitchWorkspace(Number(item.payload))
            paletteWindow.closePalette()
        } else if (item.kind === "window" && item.payload) {
            if (item.payload.activate) {
                item.payload.activate()
            }
            paletteWindow.closePalette()
        }
    }

    Process {
        id: copyProc
        running: false
        command: ["true"]
    }

    Timer {
        id: copyCloseTimer
        interval: 260
        repeat: false
        running: false
        onTriggered: paletteWindow.closePalette()
    }

    FocusScope {
        id: viewport
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        focus: true

        Rectangle {
            anchors.fill: parent
            color: AetherBridge.themeMode === "light"
                ? Qt.rgba(0.06, 0.08, 0.12, 0.24)
                : Qt.rgba(0.0, 0.0, 0.0, 0.44)
            opacity: paletteWindow.entered ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

            MouseArea {
                anchors.fill: parent
                onClicked: paletteWindow.closePalette()
            }
        }

        RectangularShadow {
            anchors.fill: modalCard
            radius: paletteWindow.cardRadius
            blur: 32
            spread: 2
            color: AetherBridge.themeMode === "light"
                ? Qt.rgba(0.05, 0.08, 0.14, 0.22)
                : Qt.rgba(0.0, 0.0, 0.0, 0.52)
            opacity: paletteWindow.entered ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
        }

        AetherGlassCard {
            id: modalCard
            width: Math.min(680, Math.max(360, viewport.width - 48))
            height: Math.min(
                Math.min(540, viewport.height - 140),
                Math.max(138, contentCol.implicitHeight + 32)
            )
            anchors.horizontalCenter: parent.horizontalCenter
            y: paletteWindow.entered
                ? Math.max(76, Math.round(viewport.height * 0.14))
                : Math.max(58, Math.round(viewport.height * 0.14) - 14)
            cardRadius: paletteWindow.cardRadius
            popoverSurface: true
            padding: 16
            opacity: paletteWindow.entered ? 1.0 : 0.0
            scale: paletteWindow.entered ? 1.0 : 0.97

            Behavior on opacity { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }
            Behavior on y { NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic } }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: function (mouse) { mouse.accepted = true }
            }

            ColumnLayout {
                id: contentCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 44
                    radius: AetherBridge.isPixelArtTheme ? 4 : 12
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: inputField.activeFocus ? AetherBridge.primary : AetherBridge.outline

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 10
                        spacing: 9

                        Text {
                            text: "\uf002"
                            color: AetherBridge.primary
                            font.pixelSize: 14
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                visible: inputField.text.length === 0
                                text: AetherI18n.t("palette_placeholder")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 14
                                elide: Text.ElideRight
                            }

                            Timer {
                                id: paletteQueryDebounce
                                interval: 45
                                repeat: false
                                running: false
                                onTriggered: {
                                    if (paletteWindow.query !== inputField.text) {
                                        paletteWindow.query = inputField.text
                                        paletteWindow.selectedIndex = 0
                                    }
                                }
                            }

                            TextInput {
                                id: inputField
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                color: AetherBridge.onSurface
                                selectionColor: AetherBridge.primary
                                selectedTextColor: AetherBridge.surfaceColor
                                font.pixelSize: 14
                                clip: true

                                function flushPaletteQuery() {
                                    if (paletteQueryDebounce.running) {
                                        paletteQueryDebounce.stop()
                                        if (paletteWindow.query !== inputField.text) {
                                            paletteWindow.query = inputField.text
                                            paletteWindow.selectedIndex = 0
                                        }
                                    }
                                }

                                Component.onCompleted: inputField.text = paletteWindow.query
                                Component.onDestruction: paletteQueryDebounce.stop()
                                Connections {
                                    target: paletteWindow
                                    function onQueryChanged() {
                                        if (!paletteQueryDebounce.running && inputField.text !== paletteWindow.query) {
                                            inputField.text = paletteWindow.query
                                        }
                                    }
                                }

                                onTextChanged: {
                                    if (text === paletteWindow.query) {
                                        paletteQueryDebounce.stop()
                                        return
                                    }
                                    if (text.length === 0) {
                                        paletteQueryDebounce.stop()
                                        paletteWindow.query = ""
                                        paletteWindow.selectedIndex = 0
                                    } else {
                                        paletteQueryDebounce.restart()
                                    }
                                }
                                Keys.onEscapePressed: function (event) {
                                    event.accepted = true
                                    paletteQueryDebounce.stop()
                                    paletteWindow.closePalette()
                                }
                                Keys.onUpPressed: function (event) {
                                    event.accepted = true
                                    inputField.flushPaletteQuery()
                                    paletteWindow.moveSelection(-1)
                                }
                                Keys.onDownPressed: function (event) {
                                    event.accepted = true
                                    inputField.flushPaletteQuery()
                                    paletteWindow.moveSelection(1)
                                }
                                Keys.onTabPressed: function (event) {
                                    event.accepted = true
                                    inputField.flushPaletteQuery()
                                    paletteWindow.moveSelection(1)
                                }
                                Keys.onBacktabPressed: function (event) {
                                    event.accepted = true
                                    inputField.flushPaletteQuery()
                                    paletteWindow.moveSelection(-1)
                                }
                                Keys.onReturnPressed: function (event) {
                                    event.accepted = true
                                    inputField.flushPaletteQuery()
                                    if (paletteWindow.results.length > 0) {
                                        paletteWindow.executeItem(paletteWindow.results[paletteWindow.selectedIndex])
                                    }
                                }
                                Keys.onEnterPressed: function (event) {
                                    event.accepted = true
                                    inputField.flushPaletteQuery()
                                    if (paletteWindow.results.length > 0) {
                                        paletteWindow.executeItem(paletteWindow.results[paletteWindow.selectedIndex])
                                    }
                                }
                            }
                        }

                        Rectangle {
                            implicitWidth: modeBadgeLabel.implicitWidth + 14
                            implicitHeight: 22
                            radius: AetherBridge.isPixelArtTheme ? 3 : 8
                            color: AetherBridge.primarySubtle
                            border.width: 1
                            border.color: AetherBridge.primary

                            Text {
                                id: modeBadgeLabel
                                anchors.centerIn: parent
                                text: paletteWindow.modeBadgeText
                                color: AetherBridge.primary
                                font.pixelSize: 10
                                font.bold: true
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: [
                            { prefix: ">", labelKey: "palette_chip_cmd" },
                            { prefix: "@", labelKey: "palette_chip_jump" },
                            { prefix: "=", labelKey: "palette_chip_calc" },
                            { prefix: "#", labelKey: "palette_chip_color" },
                            { prefix: "tr:", labelKey: "palette_chip_tr" }
                        ]

                        Rectangle {
                            id: hintChip
                            required property var modelData
                            implicitWidth: chipText.implicitWidth + 16
                            implicitHeight: 22
                            radius: AetherBridge.isPixelArtTheme ? 3 : 7
                            color: hintMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: hintMouse.containsMouse ? AetherBridge.primary : AetherBridge.outline

                            Text {
                                id: chipText
                                anchors.centerIn: parent
                                text: String(hintChip.modelData.prefix) + "  " + AetherI18n.t(hintChip.modelData.labelKey)
                                color: hintMouse.containsMouse ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }

                            MouseArea {
                                id: hintMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    paletteWindow.query = String(hintChip.modelData.prefix)
                                    inputField.forceActiveFocus()
                                    inputField.cursorPosition = inputField.text.length
                                }
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        visible: paletteWindow.feedbackText.length > 0
                        text: paletteWindow.feedbackText
                        color: AetherBridge.primary
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                AetherGlassCard {
                    visible: paletteWindow.activeMode === "color" && paletteWindow.colorResult !== null
                    Layout.fillWidth: true
                    implicitHeight: 62
                    cardRadius: 12
                    padding: 10
                    active: true

                    RowLayout {
                        anchors.fill: parent
                        spacing: 12

                        Rectangle {
                            implicitWidth: 42
                            implicitHeight: 42
                            radius: AetherBridge.isPixelArtTheme ? 4 : 10
                            color: paletteWindow.colorResult ? paletteWindow.colorResult.hex : "transparent"
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                anchors.centerIn: parent
                                text: "Aa"
                                color: paletteWindow.colorResult ? paletteWindow.colorResult.bestTextHex : "#ffffff"
                                font.pixelSize: 13
                                font.bold: true
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            LayoutMirroring.enabled: false
                            LayoutMirroring.childrenInherit: true
                            spacing: 2

                            Text {
                                text: paletteWindow.colorResult ? ("\u2066" + paletteWindow.colorResult.hex.toUpperCase() + "\u2069") : ""
                                color: AetherBridge.onSurface
                                font.pixelSize: 14
                                font.bold: true
                                font.features: ({ "tnum": 1 })
                            }

                            Text {
                                text: paletteWindow.colorResult ? ("\u2066" + paletteWindow.colorResult.oklchCss + "\u2069") : ""
                                color: AetherBridge.onSurface
                                opacity: 0.92
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                font.features: ({ "tnum": 1 })
                            }
                        }

                        Text {
                            text: paletteWindow.colorResult
                                ? (AetherI18n.t("palette_contrast_label")
                                    + "  W " + paletteWindow.colorResult.lcWhite
                                    + " · B " + paletteWindow.colorResult.lcBlack)
                                : ""
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.features: ({ "tnum": 1 })
                        }
                    }
                }

                AetherGlassCard {
                    visible: paletteWindow.activeMode === "calc"
                    Layout.fillWidth: true
                    implicitHeight: 56
                    cardRadius: 12
                    padding: 12
                    active: Boolean(paletteWindow.calcResult && paletteWindow.calcResult.ok)

                    RowLayout {
                        anchors.fill: parent
                        spacing: 10

                        Text {
                            text: "="
                            color: AetherBridge.primary
                            font.pixelSize: 18
                            font.bold: true
                        }

                        Text {
                            Layout.fillWidth: true
                            text: paletteWindow.calcResult && paletteWindow.calcResult.ok
                                ? paletteWindow.calcResult.formatted
                                : AetherI18n.t("palette_calc_invalid")
                            color: paletteWindow.calcResult && paletteWindow.calcResult.ok
                                ? AetherBridge.onSurface
                                : AetherBridge.onSurfaceMuted
                            font.pixelSize: paletteWindow.calcResult && paletteWindow.calcResult.ok ? 20 : 12
                            font.bold: Boolean(paletteWindow.calcResult && paletteWindow.calcResult.ok)
                            font.features: ({ "tnum": 1 })
                            elide: Text.ElideRight
                        }

                        Text {
                            visible: Boolean(paletteWindow.calcResult && paletteWindow.calcResult.ok)
                            text: AetherI18n.t("palette_copy_hint")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                        }
                    }
                }

                Rectangle {
                    visible: paletteWindow.results.length === 0 && paletteWindow.activeMode !== "calc"
                    Layout.fillWidth: true
                    implicitHeight: 46
                    radius: 10
                    color: "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: AetherI18n.t("palette_empty")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                    }
                }

                ListView {
                    id: resultList
                    visible: paletteWindow.results.length > 0
                    Layout.fillWidth: true
                    implicitHeight: Math.min(308, paletteWindow.results.length * 44)
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    model: paletteWindow.results
                    currentIndex: paletteWindow.selectedIndex

                    delegate: Rectangle {
                        id: rowItem
                        required property int index
                        required property var modelData
                        readonly property bool isSelected: rowItem.index === paletteWindow.selectedIndex

                        width: resultList.width
                        height: 44
                        radius: AetherBridge.isPixelArtTheme ? 4 : 10
                        color: rowItem.isSelected
                            ? AetherBridge.primarySubtle
                            : (rowMouse.containsMouse ? AetherBridge.glassPillBg : "transparent")
                        border.width: rowItem.isSelected ? 1 : 0
                        border.color: AetherBridge.primary

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            spacing: 10

                            Rectangle {
                                implicitWidth: 28
                                implicitHeight: 28
                                radius: AetherBridge.isPixelArtTheme ? 3 : 8
                                color: rowItem.isSelected ? AetherBridge.primary : AetherBridge.glassPillBg
                                border.width: 1
                                border.color: rowItem.isSelected ? AetherBridge.primary : AetherBridge.outline

                                IconImage {
                                    anchors.centerIn: parent
                                    width: 18
                                    height: 18
                                    implicitSize: 18
                                    visible: String(rowItem.modelData.iconSource || "").length > 0 && status === Image.Ready
                                    source: String(rowItem.modelData.iconSource || "")
                                }

                                Text {
                                    anchors.centerIn: parent
                                    visible: String(rowItem.modelData.iconSource || "").length === 0
                                    text: String(rowItem.modelData.icon || "\uf135")
                                    color: rowItem.isSelected ? AetherBridge.surfaceColor : AetherBridge.primary
                                    font.pixelSize: 12
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1

                                Text {
                                    Layout.fillWidth: true
                                    text: String(rowItem.modelData.title || "")
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 12
                                    font.weight: rowItem.isSelected ? Font.Bold : Font.DemiBold
                                    elide: Text.ElideRight
                                }

                                Text {
                                    visible: String(rowItem.modelData.subtitle || "").length > 0
                                    Layout.fillWidth: true
                                    text: String(rowItem.modelData.subtitle || "")
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 10
                                    elide: Text.ElideRight
                                }
                            }

                            Rectangle {
                                implicitWidth: rowBadge.implicitWidth + 12
                                implicitHeight: 20
                                radius: AetherBridge.isPixelArtTheme ? 3 : 6
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: AetherBridge.outline

                                Text {
                                    id: rowBadge
                                    anchors.centerIn: parent
                                    text: String(rowItem.modelData.badge || "")
                                    color: rowItem.isSelected ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 9
                                    font.bold: true
                                }
                            }
                        }

                        MouseArea {
                            id: rowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: paletteWindow.selectedIndex = rowItem.index
                            onClicked: paletteWindow.executeItem(rowItem.modelData)
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: AetherBridge.outline
                    opacity: 0.45
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14

                    Text {
                        text: "↑↓  " + AetherI18n.t("palette_nav_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }

                    Text {
                        text: "↵  " + AetherI18n.t("palette_exec_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        text: "Esc  " + AetherI18n.t("palette_esc_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }
            }
        }
    }
}
