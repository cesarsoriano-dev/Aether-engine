pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

AetherGlassCard {
    id: focusCard

    readonly property int focusDurationSec: Math.max(1, AetherBridge.focusDurationMinutes) * 60
    readonly property int breakDurationSec: Math.max(1, AetherBridge.focusBreakMinutes) * 60

    property bool isBreakPhase: false
    property bool timerRunning: false
    property int remainingSeconds: focusDurationSec
    property string activeSessionId: ""
    property int sessionNonce: 0

    Connections {
        target: AetherBridge
        function onFocusTimerConfigRevisionChanged() {
            focusCard.isBreakPhase = false
            focusCard.resetTimer()
        }
    }

    readonly property int totalPhaseSec: isBreakPhase ? breakDurationSec : focusDurationSec
    readonly property real progressRatio: totalPhaseSec > 0
        ? Math.max(0.0, Math.min(1.0, (totalPhaseSec - remainingSeconds) / totalPhaseSec))
        : 0.0

    function formatClock(sec) {
        const clamped = Math.max(0, Math.floor(sec))
        const mm = Math.floor(clamped / 60)
        const ss = clamped % 60
        return (mm < 10 ? "0" : "") + mm + ":" + (ss < 10 ? "0" : "") + ss
    }

    function syncZenAmbient() {
        const shouldPlay = focusCard.timerRunning
            && !focusCard.isBreakPhase
            && AetherBridge.desktopWidgetsActive
            && AetherBridge.focusZenSound !== "off"
        AetherBridge.requestSetZenFocusAmbient(
            shouldPlay ? AetherBridge.focusZenSound : "off",
            AetherBridge.focusZenVolume
        )
    }

    onTimerRunningChanged: focusCard.syncZenAmbient()
    onIsBreakPhaseChanged: focusCard.syncZenAmbient()
    Component.onDestruction: {
        if (AetherBridge.focusZenActive) {
            AetherBridge.requestSetZenFocusAmbient("off", AetherBridge.focusZenVolume)
        }
    }

    function selectPhase(breakPhase) {
        focusCard.timerRunning = false
        focusCard.activeSessionId = ""
        focusCard.isBreakPhase = Boolean(breakPhase)
        focusCard.remainingSeconds = focusCard.isBreakPhase
            ? focusCard.breakDurationSec
            : focusCard.focusDurationSec
    }

    function resetTimer() {
        focusCard.timerRunning = false
        focusCard.activeSessionId = ""
        focusCard.remainingSeconds = focusCard.isBreakPhase
            ? focusCard.breakDurationSec
            : focusCard.focusDurationSec
    }

    function toggleTimer() {
        if (!focusCard.timerRunning && !focusCard.isBreakPhase && focusCard.activeSessionId.length === 0) {
            focusCard.sessionNonce += 1
            focusCard.activeSessionId = "pomodoro-" + Date.now() + "-" + focusCard.sessionNonce
        }
        focusCard.timerRunning = !focusCard.timerRunning
    }

    implicitWidth: 264
    implicitHeight: focusCol.implicitHeight + 24
    padding: 12
    surfaceVariant: AetherBridge.resolvedWidgetStyle
    glowIntensity: focusCard.timerRunning ? AetherBridge.resolvedGlowLevel : "none"

    readonly property bool audioReactiveActive: focusCard.timerRunning
        && AetherBridge.system.audioReactiveActive
        && AetherBridge.system.audioEnergy > 0.01
        && !AetherBridge.system.ecoMode

    Rectangle {
        visible: focusCard.audioReactiveActive
        anchors.fill: parent
        anchors.margins: -focusCard.padding + 2
        radius: focusCard.effectiveRadius
        color: "transparent"
        border.width: 2
        border.color: AetherBridge.theme.safeAccent
        opacity: focusCard.audioReactiveActive
            ? Math.min(0.55, 0.12 + AetherBridge.system.audioEnergy * 0.43)
            : 0.0
        scale: focusCard.audioReactiveActive
            ? (1.0 + AetherBridge.system.audioEnergy * 0.014)
            : 1.0
    }

    Timer {
        id: countdownTimer
        interval: 1000
        repeat: true
        running: focusCard.timerRunning && AetherBridge.desktopWidgetsActive
        onTriggered: {
            if (focusCard.remainingSeconds > 1) {
                focusCard.remainingSeconds -= 1
            } else {
                const finishedFocus = !focusCard.isBreakPhase
                focusCard.timerRunning = false
                focusCard.isBreakPhase = !focusCard.isBreakPhase
                focusCard.remainingSeconds = focusCard.isBreakPhase
                    ? focusCard.breakDurationSec
                    : focusCard.focusDurationSec
                if (finishedFocus) {
                    const completedId = focusCard.activeSessionId
                    focusCard.activeSessionId = ""
                    AetherBridge.focusCompletedCount += 1
                    if (AetherBridge.petXpEnabled && completedId.length > 0) {
                        AetherBridge.requestRecordFocusSessionCompleted(
                            completedId,
                            Math.max(1, AetherBridge.focusDurationMinutes),
                            "pomodoro"
                        )
                    }
                    AetherBridge.requestRecordNotification(
                        "Aether Focus",
                        "Sesión completada",
                        AetherBridge.focusSessionLabel,
                        "normal"
                    )
                } else {
                    AetherBridge.requestRecordNotification(
                        "Aether Focus",
                        "Descanso finalizado",
                        "Listo para continuar: " + AetherBridge.focusSessionLabel,
                        "low"
                    )
                }
                AetherBridge.requestPlaySound("theme_changed")
            }
        }
    }

    ColumnLayout {
        id: focusCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Text {
                text: "\uf252"
                color: AetherBridge.primary
                font.pixelSize: 12
            }

            Text {
                text: AetherBridge.focusSessionLabel.length > 0
                    ? AetherBridge.focusSessionLabel
                    : AetherI18n.t("wgt_name_focus_timer")
                color: AetherBridge.onSurface
                font.pixelSize: 11
                font.bold: true
                Layout.fillWidth: true
                elide: Text.ElideRight
            }

            Rectangle {
                implicitWidth: focusChipTxt.implicitWidth + 8
                implicitHeight: 18
                radius: 9
                color: !focusCard.isBreakPhase && AetherBridge.focusDurationMinutes === 25 ? AetherBridge.primarySubtle : "transparent"
                border.width: 1
                border.color: !focusCard.isBreakPhase && AetherBridge.focusDurationMinutes === 25 ? AetherBridge.primary : AetherBridge.outline

                Text {
                    id: focusChipTxt
                    anchors.centerIn: parent
                    text: "25m"
                    color: !focusCard.isBreakPhase && AetherBridge.focusDurationMinutes === 25 ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        AetherBridge.focusDurationMinutes = 25
                        focusCard.selectPhase(false)
                    }
                }
            }

            Rectangle {
                implicitWidth: breakChipTxt.implicitWidth + 8
                implicitHeight: 18
                radius: 9
                color: focusCard.isBreakPhase ? AetherBridge.primarySubtle : "transparent"
                border.width: 1
                border.color: focusCard.isBreakPhase ? AetherBridge.primary : AetherBridge.outline

                Text {
                    id: breakChipTxt
                    anchors.centerIn: parent
                    text: "5m"
                    color: focusCard.isBreakPhase ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        AetherBridge.focusBreakMinutes = 5
                        focusCard.selectPhase(true)
                    }
                }
            }

            Rectangle {
                implicitWidth: longChipTxt.implicitWidth + 8
                implicitHeight: 18
                radius: 9
                color: !focusCard.isBreakPhase && AetherBridge.focusDurationMinutes === 15 ? AetherBridge.primarySubtle : "transparent"
                border.width: 1
                border.color: !focusCard.isBreakPhase && AetherBridge.focusDurationMinutes === 15 ? AetherBridge.primary : AetherBridge.outline

                Text {
                    id: longChipTxt
                    anchors.centerIn: parent
                    text: "15m"
                    color: !focusCard.isBreakPhase && AetherBridge.focusDurationMinutes === 15 ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                    font.pixelSize: 9
                    font.bold: true
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        AetherBridge.focusDurationMinutes = 15
                        focusCard.selectPhase(false)
                    }
                }
            }
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: focusCard.formatClock(focusCard.remainingSeconds)
            color: focusCard.timerRunning ? AetherBridge.accentAt(8) : AetherBridge.onSurface
            font.pixelSize: 30
            font.bold: true
            font.features: ({ "tnum": 1 })

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.openWidgetPopover("focus_timer", {})
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 4
            radius: 2
            color: AetherBridge.primarySubtle

            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: Math.round(parent.width * focusCard.progressRatio)
                radius: 2
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: AetherBridge.accentAt(8) }
                    GradientStop { position: 1.0; color: AetherBridge.accentAt(9) }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                Layout.fillWidth: true
                icon: focusCard.timerRunning ? "\uf04c" : "\uf04b"
                text: focusCard.timerRunning
                    ? AetherI18n.t("pomodoro_pause")
                    : AetherI18n.t("pomodoro_start")
                active: focusCard.timerRunning
                onClicked: focusCard.toggleTimer()
            }

            AetherButton {
                icon: "\uf021"
                text: AetherI18n.t("pomodoro_reset")
                onClicked: focusCard.resetTimer()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: [
                    { id: "off", icon: "\uf6a9", labelKey: "pomodoro_zen_off" },
                    { id: "brown_noise", icon: "\uf83e", labelKey: "pomodoro_zen_brown" },
                    { id: "soft_rain", icon: "\uf73d", labelKey: "pomodoro_zen_rain" }
                ]

                delegate: Rectangle {
                    id: zenPill
                    required property var modelData
                    readonly property bool selected: AetherBridge.focusZenSound === zenPill.modelData.id
                    Layout.fillWidth: true
                    implicitHeight: 22
                    radius: 11
                    color: zenPill.selected ? AetherBridge.primarySubtle : "transparent"
                    border.width: 1
                    border.color: zenPill.selected ? AetherBridge.primary : AetherBridge.outline

                    Row {
                        anchors.centerIn: parent
                        spacing: 4

                        Text {
                            text: zenPill.modelData.icon
                            color: zenPill.selected ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Text {
                            text: AetherI18n.t(zenPill.modelData.labelKey)
                            color: zenPill.selected ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.bold: zenPill.selected
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            AetherBridge.focusZenSound = zenPill.modelData.id
                            focusCard.syncZenAmbient()
                        }
                    }
                }
            }
        }
    }
}
