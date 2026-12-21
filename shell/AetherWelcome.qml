pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"

PanelWindow {
    id: welcomeWindow

    signal closeRequested()
    signal completeRequested()

    property int currentStep: 0

    readonly property var stepSources: [
        Qt.resolvedUrl("welcome/WelcomeLanguageStep.qml"),
        Qt.resolvedUrl("welcome/WelcomeThemeStep.qml"),
        Qt.resolvedUrl("welcome/WelcomeLayoutAppsStep.qml")
    ]

    readonly property var stepTitleKeys: [
        "welcome.step_language",
        "welcome.step_theme",
        "welcome.step_layout_apps"
    ]

    function teardownResources() {
        stepLoader.source = ""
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

    function requestFinish() {
        welcomeWindow.teardownResources()
        welcomeWindow.completeRequested()
    }

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:welcome"
    BackgroundEffect.blurRegion: Region {
        item: welcomeModal
        radius: Math.max(12, AetherBridge.geometryRounding + 4)
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Rectangle {
        anchors.fill: parent
        color: AetherBridge.themeMode === "light"
            ? Qt.rgba(0.08, 0.10, 0.14, 0.28)
            : Qt.rgba(0.02, 0.04, 0.06, 0.56)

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
        Keys.onEscapePressed: welcomeWindow.requestDismiss()

        AetherGlassCard {
            id: welcomeModal
            anchors.centerIn: parent
            width: Math.min(820, Math.max(540, parent.width - 80))
            height: Math.min(600, Math.max(460, parent.height - 80))
            cardRadius: Math.max(16, Math.min(22, AetherBridge.geometryRounding + 2))
            padding: 24
            popoverSurface: true
            blockPointer: true
            showGlow: true
            glowIntensity: "vivid"

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: function (mouse) { mouse.accepted = true }
            }

            ColumnLayout {
                anchors.fill: parent
                spacing: 16

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            text: AetherI18n.t("welcome.title")
                            font.pixelSize: 22
                            font.bold: true
                            color: AetherBridge.onSurface
                        }

                        Text {
                            text: AetherI18n.t("welcome.subtitle")
                            font.pixelSize: 12
                            color: AetherBridge.onSurfaceMuted
                        }
                    }

                    AetherButton {
                        variant: "ghost"
                        text: AetherI18n.t("welcome.skip")
                        onClicked: welcomeWindow.requestFinish()
                    }

                    AetherButton {
                        variant: "ghost"
                        text: "✕"
                        onClicked: welcomeWindow.requestDismiss()
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: welcomeWindow.stepTitleKeys

                        delegate: AetherButton {
                            id: stepTab
                            required property int index
                            required property var modelData
                            Layout.fillWidth: true
                            text: (index + 1) + ". " + AetherI18n.t(String(modelData))
                            active: welcomeWindow.currentStep === index
                            onClicked: welcomeWindow.currentStep = index
                        }
                    }
                }

                Loader {
                    id: stepLoader
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    active: true
                    asynchronous: false
                    source: welcomeWindow.stepSources[welcomeWindow.currentStep]
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    AetherButton {
                        visible: welcomeWindow.currentStep > 0
                        text: AetherI18n.t("welcome.back")
                        onClicked: welcomeWindow.currentStep = Math.max(0, welcomeWindow.currentStep - 1)
                    }

                    Item {
                        Layout.fillWidth: true
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep < welcomeWindow.stepSources.length - 1
                        variant: "primary"
                        text: AetherI18n.t("welcome.next")
                        onClicked: welcomeWindow.currentStep = Math.min(welcomeWindow.stepSources.length - 1, welcomeWindow.currentStep + 1)
                    }

                    AetherButton {
                        visible: welcomeWindow.currentStep === welcomeWindow.stepSources.length - 1
                        variant: "primary"
                        text: AetherI18n.t("welcome.finish")
                        onClicked: welcomeWindow.requestFinish()
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        keyboardScope.forceActiveFocus()
    }

    Component.onDestruction: {
        stepLoader.source = ""
    }
}
