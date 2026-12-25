pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../bridge"
import "../components"

Window {
    id: monitorWindow

    signal closeRequested()
    signal applyRequested(var profile)
    signal confirmRequested()
    signal revertRequested()

    property string selectedOutput: "DP-1"
    property string selectedMode: "2560x1440@144"
    property real fractionalScale: 1.0
    property bool vrrEnabled: true
    property bool xwaylandZeroScaling: true
    property bool awaitingConfirmation: false
    property int secondsRemaining: 15

    width: 540
    height: 416
    visible: true
    title: "Aether Monitor Manager"
    color: AetherBridge.surfaceColor

    onClosing: {
        rollbackCountdownTimer.stop()
        monitorWindow.releaseResources()
        monitorWindow.closeRequested()
    }

    function beginConfirmationWindow() {
        monitorWindow.secondsRemaining = 15
        monitorWindow.awaitingConfirmation = true
        rollbackCountdownTimer.start()
        monitorWindow.applyRequested({
            output: monitorWindow.selectedOutput,
            mode: monitorWindow.selectedMode,
            scale: monitorWindow.fractionalScale,
            vrr: monitorWindow.vrrEnabled,
            force_zero_scaling: monitorWindow.xwaylandZeroScaling
        })
    }

    function confirmChanges() {
        rollbackCountdownTimer.stop()
        monitorWindow.awaitingConfirmation = false
        monitorWindow.confirmRequested()
    }

    function revertChanges() {
        rollbackCountdownTimer.stop()
        monitorWindow.awaitingConfirmation = false
        monitorWindow.revertRequested()
    }

    Timer {
        id: rollbackCountdownTimer
        interval: 1000
        repeat: true
        running: false
        onTriggered: {
            monitorWindow.secondsRemaining -= 1
            if (monitorWindow.secondsRemaining <= 0) {
                monitorWindow.revertChanges()
            }
        }
    }

    ColumnLayout {
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        anchors.margins: 18
        spacing: 14

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            AetherLogo { size: 30 }

            Text {
                text: "Monitor Manager — " + monitorWindow.selectedOutput
                color: AetherBridge.onSurface
                font.pixelSize: 17
                font.bold: true
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 196

            GridLayout {
                anchors.fill: parent
                columns: 2
                rowSpacing: 12
                columnSpacing: 14

                Text { text: "Resolution & Refresh"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                Text { text: monitorWindow.selectedMode + " Hz"; color: AetherBridge.primary; font.bold: true; font.pixelSize: 12 }

                Text { text: "Fractional Scale (" + monitorWindow.fractionalScale.toFixed(2) + "x)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 1.0; to: 2.5; stepSize: 0.25
                    value: monitorWindow.fractionalScale
                    onMoved: function (v) { monitorWindow.fractionalScale = v }
                }

                Text { text: "Variable Refresh Rate (VRR)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSwitch {
                    checked: monitorWindow.vrrEnabled
                    onToggled: function (c) { monitorWindow.vrrEnabled = c }
                }

                Text { text: "XWayland Zero-Scaling (Gaming)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSwitch {
                    checked: monitorWindow.xwaylandZeroScaling
                    onToggled: function (c) { monitorWindow.xwaylandZeroScaling = c }
                }
            }
        }

        AetherGlassCard {
            visible: monitorWindow.awaitingConfirmation
            Layout.fillWidth: true
            implicitHeight: 58
            padding: 10
            customBorderColor: AetherBridge.warningColor

            RowLayout {
                anchors.fill: parent
                spacing: 10

                Text {
                    text: "Reverting automatically in " + monitorWindow.secondsRemaining + "s"
                    color: AetherBridge.warningColor
                    font.bold: true
                    font.pixelSize: 12
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    text: AetherI18n.t("confirm")
                    variant: "primary"
                    implicitHeight: 28
                    onClicked: monitorWindow.confirmChanges()
                }

                AetherButton {
                    text: "Revert"
                    variant: "danger"
                    implicitHeight: 28
                    onClicked: monitorWindow.revertChanges()
                }
            }
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Item { Layout.fillWidth: true }

            AetherButton {
                text: "Apply (15s Guard)"
                variant: "primary"
                enabledState: !monitorWindow.awaitingConfirmation
                onClicked: monitorWindow.beginConfirmationWindow()
            }

            AetherButton {
                text: AetherI18n.t("close")
                onClicked: monitorWindow.close()
            }
        }
    }
}
