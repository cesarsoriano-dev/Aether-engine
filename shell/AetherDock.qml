pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

PanelWindow {
    id: dockWindow

    readonly property string activeSurfaceEffect: AetherBridge.resolvedBarSurface && AetherBridge.resolvedBarSurface.effect
        ? String(AetherBridge.resolvedBarSurface.effect)
        : "glass_clean"
    readonly property int dockRadius: (dockWindow.activeSurfaceEffect === "pixel_dither"
        || dockWindow.activeSurfaceEffect === "lcd_matrix"
        || dockWindow.activeSurfaceEffect === "swiss_flat")
        ? 4
        : Math.min(20, Math.max(12, AetherBridge.geometryRounding))
    readonly property bool isAlwaysVisible: AetherBridge.edition.resolvedDockMode === "always_visible"
    readonly property int dockMotionMs: AetherBridge.edition.resolvedMotionDurationMs
    readonly property bool hasFullscreenOrActiveWindow: {
        const list = ToplevelManager.toplevels.values
        for (let i = 0; i < list.length; i++) {
            const tl = list[i]
            if (tl && (tl.fullscreen || tl.maximized)) {
                return true
            }
        }
        return ToplevelManager.activeToplevel !== null
    }
    readonly property bool dockRevealed: dockWindow.isAlwaysVisible
        || !dockWindow.hasFullscreenOrActiveWindow
        || edgeHover.containsMouse
        || dockHover.containsMouse
        || AetherBridge.launcherVisible

    readonly property var dockItems: {
        const pinned = Array.isArray(AetherBridge.pinnedDockApps) ? AetherBridge.pinnedDockApps : []
        const runningList = ToplevelManager.toplevels.values
        const runningById = {}

        for (let r = 0; r < runningList.length; r++) {
            const tl = runningList[r]
            if (!tl) {
                continue
            }
            const rawId = String(tl.appId || "").trim()
            const rawTitle = String(tl.title || "").trim()
            if (rawId.length === 0 && rawTitle.length === 0) {
                continue
            }
            const lowerId = rawId.toLowerCase()
            if (
                lowerId.length === 0
                || lowerId.indexOf("xdg-desktop-portal") === 0
                || lowerId === "quickshell"
                || lowerId === "aether-shell"
            ) {
                continue
            }
            if (!runningById[rawId]) {
                runningById[rawId] = tl
            }
        }

        const merged = []
        const seen = {}

        for (let p = 0; p < pinned.length; p++) {
            const pinId = String(pinned[p] || "")
            if (pinId.length === 0 || seen[pinId.toLowerCase()]) {
                continue
            }
            const entry = dockWindow.resolveDesktopEntry(pinId)
            const tl = dockWindow.findMatchingToplevel(pinId, entry, runningById)
            if (!entry && !tl) {
                continue
            }
            seen[pinId.toLowerCase()] = true
            if (entry && entry.id) {
                seen[String(entry.id).toLowerCase()] = true
            }
            if (tl && tl.appId) {
                seen[String(tl.appId).toLowerCase()] = true
            }
            merged.push({
                appId: pinId,
                name: entry ? String(entry.name) : pinId,
                iconSource: dockWindow.resolveDockIcon(entry, pinId),
                desktopEntry: entry,
                toplevel: tl,
                running: tl !== null,
                pinned: true
            })
        }

        const runningKeys = Object.keys(runningById)
        for (let k = 0; k < runningKeys.length; k++) {
            const runId = runningKeys[k]
            if (seen[runId.toLowerCase()]) {
                continue
            }
            const tl = runningById[runId]
            const tlTitle = tl && tl.title ? String(tl.title) : ""
            const entry = dockWindow.resolveDesktopEntry(runId, tlTitle)
            const canonicalId = entry ? String(entry.id) : runId
            if (seen[canonicalId.toLowerCase()]) {
                continue
            }
            seen[runId.toLowerCase()] = true
            seen[canonicalId.toLowerCase()] = true
            merged.push({
                appId: canonicalId,
                name: entry ? String(entry.name) : (tlTitle.length > 0 ? tlTitle : runId),
                iconSource: dockWindow.resolveDockIcon(entry, runId),
                desktopEntry: entry,
                toplevel: tl,
                running: true,
                pinned: false
            })
        }

        return merged
    }

    property string hoveredTooltip: ""

    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "aether:dock"
    BackgroundEffect.blurRegion: Region {
        item: dockCapsule
        radius: dockWindow.dockRadius
    }
    exclusionMode: dockWindow.isAlwaysVisible ? ExclusionMode.Auto : ExclusionMode.Ignore
    implicitWidth: Math.max(220, dockCapsule.implicitWidth + 32)
    implicitHeight: 96
    color: "transparent"

    anchors {
        bottom: true
    }

    Component.onDestruction: {
        const win = dockCapsule.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    function stripDesktopSuffix(rawId) {
        const s = String(rawId || "").trim()
        return s.endsWith(".desktop") ? s.slice(0, -8) : s
    }

    function normalizeAppToken(rawId) {
        let s = dockWindow.stripDesktopSuffix(rawId).toLowerCase()
        s = s.replace(/\.exe$/i, "")
        s = s.replace(/-(bin|wayland|gtk|qt|stable|beta|nightly)$/i, "")
        s = s.replace(/-[0-9]+(\.[0-9]+)*$/, "")
        return s
    }

    function lastReverseDnsSegment(rawId) {
        const clean = dockWindow.normalizeAppToken(rawId)
        const dotIdx = clean.lastIndexOf(".")
        return dotIdx >= 0 ? clean.slice(dotIdx + 1) : clean
    }

    function extractExecBaseBinary(execStr) {
        const raw = String(execStr || "").trim()
        if (raw.length === 0) {
            return ""
        }
        const tokens = raw.split(/\s+/)
        for (let i = 0; i < tokens.length; i++) {
            let tok = tokens[i].replace(/^["']|["']$/g, "")
            if (tok.length === 0 || tok === "env" || tok.indexOf("=") !== -1) {
                continue
            }
            const slash = tok.lastIndexOf("/")
            if (slash >= 0) {
                tok = tok.slice(slash + 1)
            }
            return tok.toLowerCase()
        }
        return ""
    }

    function resolveDesktopEntry(appId, windowTitle) {
        const raw = String(appId || "").trim()
        if (raw.length === 0) {
            return null
        }

        const bare = dockWindow.stripDesktopSuffix(raw)
        const bareLower = bare.toLowerCase()
        const normToken = dockWindow.normalizeAppToken(bare)
        const targetSeg = dockWindow.lastReverseDnsSegment(bare)
        const titleLower = String(windowTitle || "").trim().toLowerCase()

        const byExact = DesktopEntries.byId(raw) || DesktopEntries.byId(bare)
        if (byExact) {
            return byExact
        }

        const entries = DesktopEntries.applications.values
        let caseIdMatch = null
        let reverseDnsMatch = null
        let classOrExecMatch = null
        let titleMatch = null

        for (let i = 0; i < entries.length; i++) {
            const entry = entries[i]
            if (!entry) {
                continue
            }
            const entryBare = dockWindow.stripDesktopSuffix(entry.id)
            const entryLower = entryBare.toLowerCase()
            const entryNorm = dockWindow.normalizeAppToken(entryBare)

            if (entryBare === bare) {
                return entry
            }
            if (!caseIdMatch && (entryLower === bareLower || entryNorm === normToken)) {
                caseIdMatch = entry
                continue
            }

            const entrySeg = dockWindow.lastReverseDnsSegment(entryBare)
            if (!reverseDnsMatch && targetSeg.length > 0 && (entrySeg === targetSeg || entryLower === targetSeg || entryNorm === targetSeg)) {
                reverseDnsMatch = entry
                continue
            }

            if (!classOrExecMatch) {
                const wmClass = dockWindow.normalizeAppToken(entry.startupClass || "")
                const wmSeg = dockWindow.lastReverseDnsSegment(wmClass)
                const execBin = dockWindow.normalizeAppToken(dockWindow.extractExecBaseBinary(entry.execString))
                if (
                    (wmClass.length > 0 && (wmClass === bareLower || wmClass === normToken || wmClass === targetSeg || wmSeg === targetSeg))
                    || (execBin.length > 0 && (execBin === bareLower || execBin === normToken || execBin === targetSeg))
                ) {
                    classOrExecMatch = entry
                    continue
                }
            }

            if (!titleMatch && titleLower.length >= 3) {
                const eName = String(entry.name || "").trim().toLowerCase()
                if (eName.length >= 3 && (titleLower === eName || titleLower.indexOf(eName) !== -1)) {
                    titleMatch = entry
                }
            }
        }

        if (caseIdMatch) return caseIdMatch
        if (reverseDnsMatch) return reverseDnsMatch
        if (classOrExecMatch) return classOrExecMatch
        if (titleMatch) return titleMatch
        return DesktopEntries.heuristicLookup(raw)
    }

    function findMatchingToplevel(pinId, entry, runningById) {
        if (runningById[pinId]) {
            return runningById[pinId]
        }
        const pinLower = dockWindow.stripDesktopSuffix(pinId).toLowerCase()
        const pinSeg = dockWindow.lastReverseDnsSegment(pinId)
        const entryIdLower = entry && entry.id ? dockWindow.stripDesktopSuffix(entry.id).toLowerCase() : ""
        const entryClassLower = entry && entry.startupClass ? String(entry.startupClass).toLowerCase() : ""

        const keys = Object.keys(runningById)
        for (let i = 0; i < keys.length; i++) {
            const k = keys[i]
            const kLower = dockWindow.stripDesktopSuffix(k).toLowerCase()
            const kSeg = dockWindow.lastReverseDnsSegment(k)
            if (
                kLower === pinLower
                || (pinSeg.length > 0 && (kLower === pinSeg || kSeg === pinSeg))
                || (entryIdLower.length > 0 && kLower === entryIdLower)
                || (entryClassLower.length > 0 && kLower === entryClassLower)
            ) {
                return runningById[k]
            }
        }
        return null
    }

    function resolveVerifiedIcon(candidate) {
        const name = String(candidate || "").trim()
        if (name.length === 0) {
            return ""
        }
        if (name.startsWith("file://")) {
            return name
        }
        if (name.startsWith("/")) {
            return "file://" + name
        }
        const verified = Quickshell.iconPath(name, true)
        if (verified && verified.length > 0) {
            return verified
        }
        if (Quickshell.hasThemeIcon(name)) {
            return Quickshell.iconPath(name, "")
        }
        return ""
    }

    function resolveCategoryFallbackIcon(entry, appId) {
        const cats = entry && Array.isArray(entry.categories)
            ? entry.categories.map(function (c) { return String(c).toLowerCase() })
            : []
        const lowerId = String(appId || "").toLowerCase()
        const categoryCandidates = []

        if (cats.indexOf("terminalemulator") !== -1 || lowerId.indexOf("term") !== -1 || lowerId.indexOf("kitty") !== -1 || lowerId.indexOf("alacritty") !== -1) {
            categoryCandidates.push("utilities-terminal")
        }
        if (cats.indexOf("webbrowser") !== -1 || lowerId.indexOf("browser") !== -1 || lowerId.indexOf("chrom") !== -1 || lowerId.indexOf("firefox") !== -1) {
            categoryCandidates.push("internet-web-browser")
        }
        if (cats.indexOf("filemanager") !== -1 || lowerId.indexOf("nautilus") !== -1 || lowerId.indexOf("dolphin") !== -1 || lowerId.indexOf("thunar") !== -1) {
            categoryCandidates.push("system-file-manager")
        }
        if (cats.indexOf("ide") !== -1 || cats.indexOf("development") !== -1 || lowerId.indexOf("code") !== -1 || lowerId.indexOf("antigravity") !== -1) {
            categoryCandidates.push("applications-development", "text-x-script")
        }
        if (cats.indexOf("game") !== -1) {
            categoryCandidates.push("applications-games")
        }
        if (cats.indexOf("audiovideo") !== -1 || cats.indexOf("audio") !== -1 || cats.indexOf("video") !== -1) {
            categoryCandidates.push("applications-multimedia")
        }
        if (cats.indexOf("graphics") !== -1) {
            categoryCandidates.push("applications-graphics")
        }
        if (cats.indexOf("office") !== -1) {
            categoryCandidates.push("applications-office")
        }
        if (cats.indexOf("network") !== -1) {
            categoryCandidates.push("applications-internet")
        }
        if (cats.indexOf("system") !== -1 || cats.indexOf("settings") !== -1) {
            categoryCandidates.push("applications-system", "preferences-system")
        }
        categoryCandidates.push("application-x-executable", "applications-other")

        for (let i = 0; i < categoryCandidates.length; i++) {
            const resolved = dockWindow.resolveVerifiedIcon(categoryCandidates[i])
            if (resolved.length > 0) {
                return resolved
            }
        }
        return ""
    }

    function resolveDockIcon(entry, appId) {
        const candidates = []
        if (entry && entry.icon && String(entry.icon).length > 0) {
            const eIcon = String(entry.icon)
            candidates.push(eIcon)
            const eTail = dockWindow.lastReverseDnsSegment(eIcon)
            if (eTail.length > 0 && eTail !== eIcon.toLowerCase()) {
                candidates.push(eTail)
            }
        }
        const bareLower = dockWindow.stripDesktopSuffix(appId).toLowerCase()
        const normToken = dockWindow.normalizeAppToken(appId)
        if (bareLower.length > 0) {
            candidates.push(bareLower)
            if (normToken.length > 0 && normToken !== bareLower) {
                candidates.push(normToken)
            }
            const tail = dockWindow.lastReverseDnsSegment(bareLower)
            if (tail.length > 0 && tail !== bareLower && tail !== normToken) {
                candidates.push(tail)
            }
        }
        for (let i = 0; i < candidates.length; i++) {
            const resolved = dockWindow.resolveVerifiedIcon(candidates[i])
            if (resolved.length > 0) {
                return resolved
            }
        }
        return dockWindow.resolveCategoryFallbackIcon(entry, appId)
    }

    function activateOrLaunch(item) {
        if (!item) {
            return
        }
        if (item.toplevel) {
            item.toplevel.activate()
            return
        }
        if (item.desktopEntry) {
            item.desktopEntry.execute()
        }
    }

    MouseArea {
        id: edgeHover
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 10
        hoverEnabled: true
        acceptedButtons: Qt.NoButton
    }

    Rectangle {
        visible: dockWindow.dockRevealed && dockWindow.hoveredTooltip.length > 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: dockCapsule.top
        anchors.bottomMargin: 8
        implicitWidth: tooltipText.implicitWidth + 18
        implicitHeight: 24
        radius: 12
        color: AetherBridge.glassSurfaceBottom
        border.width: 1
        border.color: AetherBridge.outline

        Text {
            id: tooltipText
            anchors.centerIn: parent
            text: dockWindow.hoveredTooltip
            color: AetherBridge.onSurface
            font.pixelSize: 11
            font.bold: true
        }
    }

    Rectangle {
        id: dockCapsule
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.horizontalCenter: parent.horizontalCenter
        y: dockWindow.dockRevealed ? parent.height - height - 10 : parent.height + 12
        opacity: dockWindow.dockRevealed ? 1.0 : 0.0
        implicitWidth: dockRow.implicitWidth + 20
        height: 54
        radius: dockWindow.dockRadius
        color: "transparent"

        Behavior on y {
            enabled: dockWindow.dockMotionMs > 0
            NumberAnimation { duration: dockWindow.dockMotionMs; easing.type: Easing.OutCubic }
        }
        Behavior on opacity {
            enabled: dockWindow.dockMotionMs > 0
            NumberAnimation { duration: dockWindow.dockMotionMs }
        }

        AetherSurfaceMaterial {
            anchors.fill: parent
            surfaceRadius: dockWindow.dockRadius
            orientation: "horizontal"
            compact: true
            pauseAmbient: !dockWindow.dockRevealed || dockWindow.hasFullscreenOrActiveWindow
        }

        MouseArea {
            id: dockHover
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.NoButton
            onExited: dockWindow.hoveredTooltip = ""
        }

        RowLayout {
            id: dockRow
            anchors.centerIn: parent
            spacing: 8

            Rectangle {
                id: launcherBtn
                implicitWidth: 38
                implicitHeight: 38
                radius: Math.max(8, dockWindow.dockRadius - 6)
                color: AetherBridge.launcherVisible
                    ? AetherBridge.primary
                    : (launcherBtnMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg)
                border.width: 1
                border.color: AetherBridge.launcherVisible || launcherBtnMouse.containsMouse
                    ? AetherBridge.primary
                    : AetherBridge.outline
                scale: launcherBtnMouse.containsMouse ? 1.12 : 1.0

                Behavior on scale {
                    NumberAnimation { duration: Math.min(140, AetherBridge.effectiveMotionMs); easing.type: Easing.OutCubic }
                }

                Text {
                    anchors.centerIn: parent
                    text: "\uf00a"
                    color: AetherBridge.launcherVisible
                        ? AetherBridge.surfaceColor
                        : AetherBridge.primary
                    font.pixelSize: 16
                }

                MouseArea {
                    id: launcherBtnMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: dockWindow.hoveredTooltip = AetherI18n.t("dock_apps")
                    onExited: dockWindow.hoveredTooltip = ""
                    onClicked: AetherBridge.toggleLauncher()
                }
            }

            Rectangle {
                implicitWidth: 1
                implicitHeight: 26
                color: AetherBridge.outline
            }

            Repeater {
                model: dockWindow.dockItems

                Item {
                    id: appSlot
                    required property var modelData
                    implicitWidth: 40
                    implicitHeight: 44

                    Rectangle {
                        id: appTile
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        width: 38
                        height: 38
                        radius: Math.max(8, dockWindow.dockRadius - 6)
                        color: appMouse.containsMouse
                            ? AetherBridge.primarySubtle
                            : "transparent"
                        border.width: appMouse.containsMouse ? 1 : 0
                        border.color: AetherBridge.outlineHover
                        scale: appMouse.containsMouse ? 1.14 : 1.0

                        Behavior on scale {
                            NumberAnimation { duration: Math.min(140, AetherBridge.effectiveMotionMs); easing.type: Easing.OutCubic }
                        }

                        IconImage {
                            visible: String(appSlot.modelData.iconSource || "").length > 0
                            anchors.centerIn: parent
                            implicitSize: 30
                            asynchronous: true
                            mipmap: true
                            source: String(appSlot.modelData.iconSource || "")
                        }

                        Text {
                            visible: String(appSlot.modelData.iconSource || "").length === 0
                            anchors.centerIn: parent
                            text: "\uf2d0"
                            color: AetherBridge.primary
                            font.pixelSize: 17
                        }
                    }

                    Rectangle {
                        visible: Boolean(appSlot.modelData.running)
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        width: 12
                        height: 3
                        radius: 2
                        color: AetherBridge.primary
                    }

                    MouseArea {
                        id: appMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onEntered: dockWindow.hoveredTooltip = String(appSlot.modelData.name || "")
                        onExited: dockWindow.hoveredTooltip = ""
                        onClicked: function (mouse) {
                            if (mouse.button === Qt.RightButton) {
                                AetherBridge.requestTogglePinDockApp(String(appSlot.modelData.appId))
                            } else {
                                dockWindow.activateOrLaunch(appSlot.modelData)
                            }
                        }
                    }
                }
            }

            Rectangle {
                implicitWidth: 1
                implicitHeight: 26
                color: AetherBridge.outline
            }

            Rectangle {
                id: settingsBtn
                implicitWidth: 38
                implicitHeight: 38
                radius: Math.max(8, dockWindow.dockRadius - 6)
                color: AetherBridge.settingsHubVisible
                    ? AetherBridge.primary
                    : (settingsBtnMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg)
                border.width: 1
                border.color: AetherBridge.settingsHubVisible || settingsBtnMouse.containsMouse
                    ? AetherBridge.primary
                    : AetherBridge.outline
                scale: settingsBtnMouse.containsMouse ? 1.12 : 1.0

                Behavior on scale {
                    NumberAnimation { duration: Math.min(140, AetherBridge.effectiveMotionMs); easing.type: Easing.OutCubic }
                }

                Text {
                    anchors.centerIn: parent
                    text: "\uf013"
                    color: AetherBridge.settingsHubVisible
                        ? AetherBridge.surfaceColor
                        : AetherBridge.onSurface
                    font.pixelSize: 16
                }

                MouseArea {
                    id: settingsBtnMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: dockWindow.hoveredTooltip = AetherI18n.t("dock_settings")
                    onExited: dockWindow.hoveredTooltip = ""
                    onClicked: AetherBridge.requestToggleSettingsHub()
                }
            }
        }
    }
}
