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
    property bool textInputFocused: false

    readonly property bool isDeltaMode: AetherBridge.welcomeLaunchMode === "delta"
    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(14, Math.min(22, AetherBridge.effectiveRounding + 2))
    readonly property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8
    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property real textLum: 0.2126 * AetherBridge.onSurface.r + 0.7152 * AetherBridge.onSurface.g + 0.0722 * AetherBridge.onSurface.b
    readonly property color safeAccent: Math.abs(welcomeWindow.primaryLum - welcomeWindow.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.accentLabel
    readonly property color safeAccentSubtle: Qt.rgba(welcomeWindow.safeAccent.r, welcomeWindow.safeAccent.g, welcomeWindow.safeAccent.b, 0.14)
    readonly property color accentBadgeBg: Math.abs(welcomeWindow.primaryLum - welcomeWindow.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.primary
    readonly property real accentBadgeBgLum: 0.2126 * welcomeWindow.accentBadgeBg.r + 0.7152 * welcomeWindow.accentBadgeBg.g + 0.0722 * welcomeWindow.accentBadgeBg.b
    readonly property color accentBadgeFg: Math.abs(welcomeWindow.accentBadgeBgLum - welcomeWindow.textLum) >= Math.abs(welcomeWindow.accentBadgeBgLum - welcomeWindow.surfaceLum)
        ? AetherBridge.onSurface
        : AetherBridge.surfaceColor

    readonly property var stepTitleKeys: [
        "welcome.step_language",
        "welcome.step_theme",
        "welcome.step_apps",
        "welcome.step_modules",
        "welcome.step_summary"
    ]

    function focusKeyboardRoot() {
        keySink.forceActiveFocus()
    }

    function goToStep(idx) {
        const clamped = Math.max(0, Math.min(4, Number(idx || 0)))
        welcomeWindow.currentStep = clamped
        if (clamped > welcomeWindow.highestVisitedStep) {
            welcomeWindow.highestVisitedStep = clamped
        }
        stepFlick.contentY = 0
        welcomeWindow.focusKeyboardRoot()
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
            0.46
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
                if (welcomeWindow.currentStep < 4) {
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
            width: Math.min(920, Math.max(580, parent.width - 64))
            height: Math.min(670, Math.max(460, parent.height - 64))
            cardRadius: welcomeWindow.cardRadius
            padding: 20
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
                spacing: 12

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Text {
                                text: AetherI18n.t("welcome.title")
                                font.pixelSize: 20
                                font.bold: true
                                color: AetherBridge.onSurface
                            }

                            Rectangle {
                                visible: welcomeWindow.isDeltaMode
                                implicitHeight: 22
                                implicitWidth: deltaTagText.implicitWidth + 14
                                radius: welcomeWindow.rowRadius
                                color: welcomeWindow.accentBadgeBg

                                Text {
                                    id: deltaTagText
                                    anchors.centerIn: parent
                                    text: AetherI18n.t("welcome.delta_badge")
                                    font.pixelSize: 10
                                    font.bold: true
                                    color: welcomeWindow.accentBadgeFg
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: welcomeWindow.isDeltaMode
                                ? AetherI18n.t("welcome.delta_subtitle")
                                : AetherI18n.t("welcome.subtitle")
                            font.pixelSize: 12
                            color: AetherBridge.onSurfaceMuted
                            elide: Text.ElideRight
                        }
                    }

                    AetherButton {
                        variant: "ghost"
                        fontSize: 11
                        text: AetherI18n.t("welcome.skip")
                        onClicked: welcomeWindow.requestSkipForNow()
                    }

                    AetherButton {
                        variant: "ghost"
                        implicitWidth: 30
                        implicitHeight: 30
                        horizontalPadding: 4
                        icon: "\uf00d"
                        onClicked: welcomeWindow.requestDismiss()
                    }
                }

                Rectangle {
                    visible: welcomeWindow.isDeltaMode
                    Layout.fillWidth: true
                    implicitHeight: deltaBannerRow.implicitHeight + 14
                    radius: welcomeWindow.rowRadius
                    color: welcomeWindow.safeAccentSubtle
                    border.width: 1
                    border.color: Qt.rgba(welcomeWindow.safeAccent.r, welcomeWindow.safeAccent.g, welcomeWindow.safeAccent.b, 0.42)

                    RowLayout {
                        id: deltaBannerRow
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 8

                        Text {
                            text: "\uf0e7"
                            color: welcomeWindow.safeAccent
                            font.pixelSize: 12
                        }

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("welcome.delta_banner")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: welcomeWindow.stepTitleKeys

                        delegate: AetherButton {
                            id: stepPill
                            required property int index
                            required property var modelData
                            readonly property bool completed: index < welcomeWindow.currentStep
                            Layout.fillWidth: true
                            implicitHeight: 30
                            fontSize: 11
                            text: (completed ? "\uf00c  " : (String(index + 1) + ". ")) + AetherI18n.t(String(modelData))
                            active: welcomeWindow.currentStep === index
                            onClicked: welcomeWindow.goToStep(index)
                        }
                    }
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
                                : (step1.visible ? step1.implicitHeight
                                : (step2.visible ? step2.implicitHeight
                                : (step3.visible ? step3.implicitHeight : step4.implicitHeight)))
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

                        WelcomeThemeStep {
                            id: step1
                            visible: welcomeWindow.currentStep === 1
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            selectedPreset: welcomeWindow.selectedPreset
                            safeAccent: welcomeWindow.safeAccent
                            safeAccentSubtle: welcomeWindow.safeAccentSubtle
                            rowRadius: welcomeWindow.rowRadius
                            onPresetChosen: function (preset) {
                                welcomeWindow.applyLivePreset(preset)
                            }
                        }

                        WelcomeAppsStep {
                            id: step2
                            visible: welcomeWindow.currentStep === 2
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
                            visible: welcomeWindow.currentStep === 3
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
                            visible: welcomeWindow.currentStep === 4
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            selectedPreset: welcomeWindow.selectedPreset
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

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    AetherButton {
                        visible: welcomeWindow.currentStep > 0
                        variant: "ghost"
                        icon: "\uf060"
                        text: AetherI18n.t("welcome.back")
                        onClicked: welcomeWindow.goToStep(welcomeWindow.currentStep - 1)
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("welcome.nav_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        elide: Text.ElideRight
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep === 4
                        variant: "ghost"
                        icon: "\uf013"
                        text: AetherI18n.t("welcome.open_hub")
                        onClicked: welcomeWindow.requestFinish(true)
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep < 4
                        variant: "primary"
                        text: AetherI18n.t("welcome.next")
                        onClicked: welcomeWindow.goToStep(welcomeWindow.currentStep + 1)
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep === 4
                        variant: "primary"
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
        if (welcomeWindow.isDeltaMode) {
            welcomeWindow.currentStep = 2
            welcomeWindow.highestVisitedStep = 2
        }
        AetherBridge.requestGetWelcomeCapabilities()
        welcomeWindow.focusKeyboardRoot()
    }

    Component.onDestruction: {
        AetherBridge.clearWelcomeCapabilities()
    }
}
