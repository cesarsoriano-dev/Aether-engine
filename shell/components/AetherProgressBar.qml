pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

// Hardware telemetry progress bar with semantic color thresholds and finite 200 ms width animation.
Rectangle {
    id: bar

    property real value: 0
    property real warningThreshold: 75
    property real dangerThreshold: 90
    property bool invertWarning: false
    property color accentColor: AetherBridge.primary
    property color secondaryAccentColor: AetherBridge.gradientMidAccent

    readonly property real clampedRatio: Math.max(0, Math.min(1, bar.value / 100.0))
    readonly property bool isAlertState: bar.invertWarning
        ? (bar.value <= 25)
        : (bar.value >= bar.warningThreshold)
    readonly property color fillColor: {
        if (bar.invertWarning) {
            if (bar.value <= 15) {
                return AetherBridge.dangerColor
            }
            if (bar.value <= 25) {
                return AetherBridge.warningColor
            }
            return bar.accentColor
        }
        if (bar.value >= bar.dangerThreshold) {
            return AetherBridge.dangerColor
        }
        if (bar.value >= bar.warningThreshold) {
            return AetherBridge.warningColor
        }
        return bar.accentColor
    }
    readonly property color endFillColor: bar.isAlertState
        ? Qt.lighter(bar.fillColor, 1.18)
        : (AetherBridge.isHybridPalette
            ? bar.secondaryAccentColor
            : Qt.lighter(bar.fillColor, 1.16))

    implicitWidth: 160
    implicitHeight: 7
    radius: height / 2
    color: Qt.rgba(0, 0, 0, 0.36)
    border.width: 1
    border.color: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.5)
    clip: true

    Rectangle {
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        radius: bar.radius
        width: Math.round(bar.width * bar.clampedRatio)
        opacity: 0.80 + (bar.clampedRatio * 0.20)

        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: bar.fillColor }
            GradientStop { position: 1.0; color: bar.endFillColor }
        }

        // Subtle specular top gleam along loaded bar segment.
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 1
            radius: 1
            color: Qt.rgba(1.0, 1.0, 1.0, 0.16 + bar.clampedRatio * 0.14)
        }

        Behavior on width {
            NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
        }
    }
}
