pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"
import "welcome"

PanelWindow {
    id: welcomeWindow

    signal closeRequested()
    signal skipRequested()
    signal completeRequested(var setupPatch)
    signal openHubRequested(var setupPatch)

    property int currentStep: 0
    property int highestVisitedStep: 0
    property string selectedPreset: "daily"
    property var selectedFileManager: ({ kind: "aether_files" })
    property var selectedTerminal: ({ kind: "auto" })
    property bool registerXdgMime: false
    property bool enableDevHud: false
    property string devRepoPath: ""
    property string selectedActiveTheme: ""
    property var selectedThemeIds: []
    property bool themeSelectionInitialized: false
    property bool textInputFocused: false

    readonly property bool isDeltaMode: AetherBridge.welcomeLaunchMode === "delta"
    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(16, Math.min(24, AetherBridge.effectiveRounding + 4))
    readonly property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 10
    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property real textLum: 0.2126 * AetherBridge.onSurface.r + 0.7152 * AetherBridge.onSurface.g + 0.0722 * AetherBridge.onSurface.b
    readonly property color safeAccent: Math.abs(welcomeWindow.primaryLum - welcomeWindow.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.accentLabel
    readonly property color safeAccentSubtle: Qt.rgba(welcomeWindow.safeAccent.r, welcomeWindow.safeAccent.g, welcomeWindow.safeAccent.b, 0.13)
    readonly property color accentBadgeBg: Math.abs(welcomeWindow.primaryLum - welcomeWindow.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.primary
    readonly property real accentBadgeBgLum: 0.2126 * welcomeWindow.accentBadgeBg.r + 0.7152 * welcomeWindow.accentBadgeBg.g + 0.0722 * welcomeWindow.accentBadgeBg.b
    readonly property color accentBadgeFg: Math.abs(welcomeWindow.accentBadgeBgLum - welcomeWindow.textLum) >= Math.abs(welcomeWindow.accentBadgeBgLum - welcomeWindow.surfaceLum)
        ? AetherBridge.onSurface
        : AetherBridge.surfaceColor

    readonly property var stepTitleKeys: [
        "welcome.step_language",
        "welcome.step_profile",
        "welcome.step_theme",
        "welcome.step_apps",
        "welcome.step_modules",
        "welcome.step_summary"
    ]

    function focusKeyboardRoot() {
        keySink.forceActiveFocus()
    }

    function goToStep(idx) {
        const clamped = Math.max(0, Math.min(5, Number(idx || 0)))
        if (welcomeWindow.currentStep === 1 && clamped !== 1) {
            stepProfile.clearStepSecrets()
        }
        welcomeWindow.currentStep = clamped
        if (clamped > welcomeWindow.highestVisitedStep) {
            welcomeWindow.highestVisitedStep = clamped
        }
        stepFlick.contentY = 0
        welcomeWindow.focusKeyboardRoot()
    }

    function initThemeSelectionIfNeeded() {
        if (welcomeWindow.themeSelectionInitialized) {
            return
        }
        const catalog = (AetherBridge.welcomeCapabilities && Array.isArray(AetherBridge.welcomeCapabilities.theme_catalog) && AetherBridge.welcomeCapabilities.theme_catalog.length > 0)
            ? AetherBridge.welcomeCapabilities.theme_catalog
            : (Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : [])
        if (catalog.length === 0) {
            return
        }
        const ids = []
        const seen = ({})
        const activeId = String(welcomeWindow.selectedActiveTheme || AetherBridge.activeTheme || "")
        if (activeId.length > 0) {
            seen[activeId] = true
            ids.push(activeId)
        }
        for (let i = 0; i < catalog.length; i++) {
            const item = catalog[i]
            if (!item || !item.id) {
                continue
            }
            const tid = String(item.id)
            const isInst = item.installed === undefined ? true : Boolean(item.installed)
            if (isInst && !seen[tid]) {
                seen[tid] = true
                ids.push(tid)
            }
        }
        welcomeWindow.selectedThemeIds = ids
        welcomeWindow.themeSelectionInitialized = true
    }

    function toggleThemePackId(themeId) {
        const tid = String(themeId || "")
        if (tid.length === 0) {
            return
        }
        const next = []
        let found = false
        const cur = welcomeWindow.selectedThemeIds || []
        for (let i = 0; i < cur.length; i++) {
            const existing = String(cur[i])
            if (existing === tid) {
                found = true
            } else {
                next.push(existing)
            }
        }
        if (!found) {
            next.push(tid)
        } else if (tid === welcomeWindow.selectedActiveTheme) {
            return
        }
        welcomeWindow.selectedThemeIds = next
    }

    function ensureThemeChecked(themeId) {
        const tid = String(themeId || "")
        if (tid.length === 0) {
            return
        }
        const cur = welcomeWindow.selectedThemeIds || []
        for (let i = 0; i < cur.length; i++) {
            if (String(cur[i]) === tid) {
                return
            }
        }
        const next = cur.slice()
        next.push(tid)
        welcomeWindow.selectedThemeIds = next
    }

    function buildSetupPatch(markComplete) {
        const patch = {
            profile_preset: welcomeWindow.selectedPreset,
            preferred_file_manager: welcomeWindow.selectedFileManager,
            preferred_terminal: welcomeWindow.selectedTerminal,
            register_xdg_mime: Boolean(
                welcomeWindow.registerXdgMime
                && welcomeWindow.selectedFileManager
                && welcomeWindow.selectedFileManager.kind === "aether_files"
            ),
            enable_dev_hud: Boolean(welcomeWindow.enableDevHud),
            dev_hud_repo_path: String(welcomeWindow.devRepoPath || "").trim(),
            active_theme_id: String(welcomeWindow.selectedActiveTheme || AetherBridge.activeTheme || ""),
            selected_theme_packs: Array.isArray(welcomeWindow.selectedThemeIds) ? welcomeWindow.selectedThemeIds : [],
            mark_complete: Boolean(markComplete)
        }
        return patch
    }

    function applyLivePreset(presetName) {
        welcomeWindow.selectedPreset = String(presetName || "daily")
        if (welcomeWindow.selectedPreset === "developer") {
            welcomeWindow.enableDevHud = true
        } else if (welcomeWindow.selectedPreset === "eco") {
            welcomeWindow.enableDevHud = false
        }
        AetherBridge.requestApplyWelcomeSetup({
            profile_preset: welcomeWindow.selectedPreset,
            mark_complete: false
        })
    }

    function teardownResources() {
        stepProfile.clearStepSecrets()
        AetherBridge.clearWelcomeCapabilities()
        const win = welcomeModal.Window.window
        if (win) {
            win.releaseResources()
        }
        gc()
    }

    function requestDismiss() {
        welcomeWindow.teardownResources()
        welcomeWindow.closeRequested()
    }

    function requestSkipForNow() {
        welcomeWindow.teardownResources()
        welcomeWindow.skipRequested()
    }

    function requestFinish(openHubAfter) {
        const patch = welcomeWindow.buildSetupPatch(true)
        welcomeWindow.teardownResources()
        if (openHubAfter) {
            welcomeWindow.openHubRequested(patch)
        } else {
            welcomeWindow.completeRequested(patch)
        }
    }

    Connections {
        target: AetherBridge
        function onWelcomeCapabilitiesChanged() {
            const caps = AetherBridge.welcomeCapabilities
            if (caps && caps.default_dev_repo && welcomeWindow.devRepoPath.length === 0) {
                welcomeWindow.devRepoPath = String(caps.default_dev_repo)
            }
            welcomeWindow.initThemeSelectionIfNeeded()
        }
    }

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: AetherBridge.welcomeOverlayVisible ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    WlrLayershell.namespace: "aether:welcome"
    BackgroundEffect.blurRegion: Region {
        item: welcomeModal
        radius: welcomeWindow.cardRadius
    }
    exclusionMode: ExclusionMode.Ignore
    color: Qt.rgba(0, 0, 0, 0)

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.48
        )

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onPressed: function (mouse) {
                mouse.accepted = true
                welcomeWindow.requestDismiss()
            }
        }
    }

    FocusScope {
        id: keyboardScope
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        focus: true

        Item {
            id: keySink
            focus: true
        }

        Keys.onEscapePressed: welcomeWindow.requestDismiss()
        Keys.onPressed: function (event) {
            const alt = Boolean(event.modifiers & Qt.AltModifier)
            if (event.key === Qt.Key_Left && alt) {
                welcomeWindow.goToStep(welcomeWindow.currentStep - 1)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Right && alt) {
                welcomeWindow.goToStep(welcomeWindow.currentStep + 1)
                event.accepted = true
                return
            }
            if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !welcomeWindow.textInputFocused) {
                if (welcomeWindow.currentStep < 5) {
                    welcomeWindow.goToStep(welcomeWindow.currentStep + 1)
                } else {
                    welcomeWindow.requestFinish(false)
                }
                event.accepted = true
            }
        }

        AetherGlassCard {
            id: welcomeModal
            anchors.centerIn: parent
            width: Math.min(960, Math.max(620, parent.width - 64))
            height: Math.min(736, Math.max(520, parent.height - 64))
            cardRadius: welcomeWindow.cardRadius
            padding: 24
            popoverSurface: true
            blockPointer: true
            showGlow: true
            glowIntensity: "vivid"

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onClicked: welcomeWindow.focusKeyboardRoot()
            }

            ColumnLayout {
                anchors.fill: parent
                spacing: 16

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14

                    Image {
                        source: Qt.resolvedUrl("assets/aether-mark.png")
                        Layout.preferredWidth: 36
                        Layout.preferredHeight: 36
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        mipmap: true
                        sourceSize.width: 128
                        sourceSize.height: 128
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1

                        RowLayout {
                            spacing: 6

                            Text {
                                text: "AETHER"
                                font.pixelSize: 19
                                font.weight: Font.Bold
                                font.letterSpacing: 1.5
                                color: AetherBridge.onSurface
                            }

                            Text {
                                text: "ENGINE"
                                font.pixelSize: 19
                                font.weight: Font.Light
                                font.letterSpacing: 2.4
                                color: AetherBridge.onSurfaceMuted
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("welcome.subtitle")
                            font.pixelSize: 12
                            color: AetherBridge.onSurfaceMuted
                            elide: Text.ElideRight
                        }
                    }

                    AetherButton {
                        variant: "ghost"
                        fontSize: 11
                        horizontalPadding: 10
                        text: AetherI18n.t("welcome.skip")
                        onClicked: welcomeWindow.requestSkipForNow()
                    }

                    AetherButton {
                        variant: "ghost"
                        implicitWidth: 32
                        implicitHeight: 32
                        horizontalPadding: 4
                        icon: "\uf00d"
                        onClicked: welcomeWindow.requestDismiss()
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 0

                    Repeater {
                        model: welcomeWindow.stepTitleKeys

                        delegate: RowLayout {
                            id: stepNode
                            required property int index
                            required property var modelData
                            readonly property bool isCurrent: welcomeWindow.currentStep === index
                            readonly property bool isDone: index < welcomeWindow.currentStep

                            Layout.fillWidth: index < 4
                            spacing: 0

                            Rectangle {
                                id: stepTouch
                                implicitHeight: 30
                                implicitWidth: stepInner.implicitWidth + 14
                                radius: 15
                                color: stepNode.isCurrent
                                    ? welcomeWindow.safeAccentSubtle
                                    : Qt.rgba(0, 0, 0, 0)
                                border.width: stepNode.isCurrent ? 1 : 0
                                border.color: Qt.rgba(welcomeWindow.safeAccent.r, welcomeWindow.safeAccent.g, welcomeWindow.safeAccent.b, 0.42)

                                RowLayout {
                                    id: stepInner
                                    anchors.centerIn: parent
                                    spacing: 7

                                    Rectangle {
                                        Layout.preferredWidth: 20
                                        Layout.preferredHeight: 20
                                        radius: 10
                                        color: stepNode.isCurrent
                                            ? welcomeWindow.accentBadgeBg
                                            : (stepNode.isDone
                                                ? welcomeWindow.safeAccentSubtle
                                                : Qt.rgba(0, 0, 0, 0))
                                        border.width: (stepNode.isCurrent || stepNode.isDone) ? 0 : 1
                                        border.color: AetherBridge.outline

                                        Text {
                                            anchors.centerIn: parent
                                            text: stepNode.isDone ? "\uf00c" : String(stepNode.index + 1)
                                            font.pixelSize: stepNode.isDone ? 9 : 10
                                            font.bold: true
                                            color: stepNode.isCurrent
                                                ? welcomeWindow.accentBadgeFg
                                                : (stepNode.isDone
                                                    ? welcomeWindow.safeAccent
                                                    : AetherBridge.onSurfaceMuted)
                                        }
                                    }

                                    Text {
                                        text: AetherI18n.t(String(stepNode.modelData))
                                        font.pixelSize: 11
                                        font.bold: stepNode.isCurrent
                                        color: stepNode.isCurrent
                                            ? AetherBridge.onSurface
                                            : (stepNode.isDone
                                                ? AetherBridge.onSurface
                                                : AetherBridge.onSurfaceMuted)
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: welcomeWindow.goToStep(stepNode.index)
                                }
                            }

                            Rectangle {
                                visible: stepNode.index < 5
                                Layout.fillWidth: true
                                Layout.preferredHeight: 1
                                Layout.leftMargin: 6
                                Layout.rightMargin: 6
                                Layout.alignment: Qt.AlignVCenter
                                color: stepNode.isDone
                                    ? Qt.rgba(welcomeWindow.safeAccent.r, welcomeWindow.safeAccent.g, welcomeWindow.safeAccent.b, 0.55)
                                    : AetherBridge.outline
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.45)
                }

                Flickable {
                    id: stepFlick
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    contentWidth: width
                    contentHeight: stepHost.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    Item {
                        id: stepHost
                        width: stepFlick.width
                        implicitHeight: Math.max(
                            stepFlick.height,
                            step0.visible ? step0.implicitHeight
                                : (stepProfile.visible ? stepProfile.implicitHeight
                                : (step1.visible ? step1.implicitHeight
                                : (step2.visible ? step2.implicitHeight
                                : (step3.visible ? step3.implicitHeight : step4.implicitHeight))))
                        )

                        WelcomeLanguageStep {
                            id: step0
                            visible: welcomeWindow.currentStep === 0
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            accentBadgeBg: welcomeWindow.accentBadgeBg
                            accentBadgeFg: welcomeWindow.accentBadgeFg
                            rowRadius: welcomeWindow.rowRadius
                        }

                        WelcomeProfileStep {
                            id: stepProfile
                            visible: welcomeWindow.currentStep === 1
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            rowRadius: welcomeWindow.rowRadius
                            onInputFocusChanged: function (focused) {
                                welcomeWindow.textInputFocused = Boolean(focused)
                            }
                        }

                        WelcomeThemeStep {
                            id: step1
                            visible: welcomeWindow.currentStep === 2
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            selectedPreset: welcomeWindow.selectedPreset
                            selectedActiveTheme: welcomeWindow.selectedActiveTheme
                            selectedThemeIds: welcomeWindow.selectedThemeIds
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            accentBadgeBg: welcomeWindow.accentBadgeBg
                            accentBadgeFg: welcomeWindow.accentBadgeFg
                            rowRadius: welcomeWindow.rowRadius
                            onPresetChosen: function (preset) {
                                welcomeWindow.applyLivePreset(preset)
                            }
                            onActiveThemeChosen: function (themeId, isInstalled) {
                                welcomeWindow.selectedActiveTheme = String(themeId)
                                welcomeWindow.ensureThemeChecked(themeId)
                                if (isInstalled) {
                                    AetherBridge.requestApplyTheme(String(themeId))
                                }
                            }
                            onThemePackToggled: function (themeId) {
                                welcomeWindow.toggleThemePackId(themeId)
                            }
                            onThemeSelectionReplaced: function (ids) {
                                welcomeWindow.selectedThemeIds = ids
                            }
                        }

                        WelcomeAppsStep {
                            id: step2
                            visible: welcomeWindow.currentStep === 3
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            selectedFileManager: welcomeWindow.selectedFileManager
                            selectedTerminal: welcomeWindow.selectedTerminal
                            registerXdgMime: welcomeWindow.registerXdgMime
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            accentBadgeBg: welcomeWindow.accentBadgeBg
                            accentBadgeFg: welcomeWindow.accentBadgeFg
                            rowRadius: welcomeWindow.rowRadius
                            onFileManagerChanged: function (fmObj) {
                                welcomeWindow.selectedFileManager = fmObj
                                if (!fmObj || fmObj.kind !== "aether_files") {
                                    welcomeWindow.registerXdgMime = false
                                }
                            }
                            onTerminalChanged: function (termObj) {
                                welcomeWindow.selectedTerminal = termObj
                            }
                            onRegisterMimeToggled: function (checked) {
                                welcomeWindow.registerXdgMime = Boolean(checked)
                            }
                        }

                        WelcomeModulesStep {
                            id: step3
                            visible: welcomeWindow.currentStep === 4
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            enableDevHud: welcomeWindow.enableDevHud
                            devRepoPath: welcomeWindow.devRepoPath
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            rowRadius: welcomeWindow.rowRadius
                            onDevHudToggled: function (enabled) {
                                welcomeWindow.enableDevHud = Boolean(enabled)
                            }
                            onDevRepoPathEdited: function (val) {
                                welcomeWindow.devRepoPath = String(val || "")
                            }
                            onInputFocusChanged: function (focused) {
                                welcomeWindow.textInputFocused = Boolean(focused)
                            }
                        }

                        WelcomeSummaryStep {
                            id: step4
                            visible: welcomeWindow.currentStep === 5
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            selectedPreset: welcomeWindow.selectedPreset
                            selectedActiveTheme: welcomeWindow.selectedActiveTheme
                            selectedThemeCount: Array.isArray(welcomeWindow.selectedThemeIds) ? welcomeWindow.selectedThemeIds.length : 0
                            selectedFileManager: welcomeWindow.selectedFileManager
                            selectedTerminal: welcomeWindow.selectedTerminal
                            enableDevHud: welcomeWindow.enableDevHud
                            devRepoPath: welcomeWindow.devRepoPath
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            rowRadius: welcomeWindow.rowRadius
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.45)
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    AetherButton {
                        visible: welcomeWindow.currentStep > 0
                        variant: "ghost"
                        implicitHeight: 34
                        horizontalPadding: 12
                        icon: "\uf060"
                        directionalIcon: true
                        text: AetherI18n.t("welcome.back")
                        onClicked: welcomeWindow.goToStep(welcomeWindow.currentStep - 1)
                    }

                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: welcomeWindow.currentStep > 0 ? Text.AlignHCenter : Text.AlignLeft
                        text: AetherI18n.t("welcome.nav_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep === 5
                        variant: "ghost"
                        implicitHeight: 34
                        horizontalPadding: 14
                        icon: "\uf013"
                        text: AetherI18n.t("welcome.open_hub")
                        onClicked: welcomeWindow.requestFinish(true)
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep < 5
                        variant: "primary"
                        implicitHeight: 34
                        horizontalPadding: 18
                        text: AetherI18n.t("welcome.next")
                        onClicked: welcomeWindow.goToStep(welcomeWindow.currentStep + 1)
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep === 5
                        variant: "primary"
                        implicitHeight: 34
                        horizontalPadding: 18
                        icon: "\uf00c"
                        text: AetherI18n.t("welcome.start_cta")
                        onClicked: welcomeWindow.requestFinish(false)
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        welcomeWindow.selectedPreset = String(AetherBridge.welcomeProfilePreset || "daily")
        welcomeWindow.selectedActiveTheme = String(AetherBridge.activeTheme || "")
        if (AetherBridge.preferredFileManager) {
            welcomeWindow.selectedFileManager = AetherBridge.preferredFileManager
        }
        if (AetherBridge.preferredTerminal) {
            welcomeWindow.selectedTerminal = AetherBridge.preferredTerminal
        }
        welcomeWindow.enableDevHud = Boolean(AetherBridge.devHudWidgetEnabled)
        const initialRepo = String(AetherBridge.devHudRepoPath || "")
        const detectedRepo = (AetherBridge.welcomeCapabilities && AetherBridge.welcomeCapabilities.default_dev_repo)
            ? String(AetherBridge.welcomeCapabilities.default_dev_repo)
            : ""
        welcomeWindow.devRepoPath = initialRepo.length > 0 ? initialRepo : detectedRepo
        welcomeWindow.initThemeSelectionIfNeeded()
        if (welcomeWindow.isDeltaMode) {
            welcomeWindow.currentStep = 3
            welcomeWindow.highestVisitedStep = 3
        }
        AetherBridge.requestGetWelcomeCapabilities()
        welcomeWindow.focusKeyboardRoot()
    }

    Component.onDestruction: {
        AetherBridge.clearWelcomeCapabilities()
    }
}
