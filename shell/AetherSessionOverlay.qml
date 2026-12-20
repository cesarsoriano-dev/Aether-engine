pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import Quickshell.Wayland
import "bridge"
import "components"

// Full-screen Glassmorphism Session & Suspend Overlay (`Super + S`, WlrLayer.Overlay).
// Mounted strictly under Loader { active: AetherBridge.sessionOverlayVisible } in shell.qml
// -> 0 MB RAM and 0 FPS when closed; invokes real Hyprland layer blur (`aether:session`).
PanelWindow {
    id: sessionWindow

    signal closeRequested()

    property bool entered: false
    property bool suspendPending: false

    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging

    function formatTime() {
        const dt = sessionClock.date
        const h = dt.getHours()
        const m = dt.getMinutes()
        return (h < 10 ? "0" : "") + h + ":" + (m < 10 ? "0" : "") + m
    }

    function formatDate() {
        const dt = sessionClock.date
        const lang = AetherBridge.uiLanguage
        const localeName = lang === "en" ? "en_US"
            : (lang === "de" ? "de_DE"
                : (lang === "pt" ? "pt_BR"
                    : (lang === "fr" ? "fr_FR"
                        : (lang === "it" ? "it_IT" : "es_ES"))))
        const formatted = dt.toLocaleDateString(Qt.locale(localeName), "dddd, d MMMM")
        return formatted.length > 0 ? (formatted.charAt(0).toUpperCase() + formatted.slice(1)) : ""
    }

    function dismissOverlay() {
        suspendDelayTimer.stop()
        sessionWindow.suspendPending = false
        sessionWindow.closeRequested()
    }

    function triggerSuspend() {
        if (sessionWindow.suspendPending) {
            return
        }
        sessionWindow.suspendPending = true
        AetherBridge.requestLockSession()
        suspendDelayTimer.restart()
    }

    function triggerLock() {
        AetherBridge.requestLockSession()
        sessionWindow.dismissOverlay()
    }

    function runSystemctl(verb) {
        sessionActionProc.command = ["systemctl", verb]
        sessionActionProc.running = true
        sessionWindow.dismissOverlay()
    }

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:session"
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: sessionWindow.entered = true
    Component.onDestruction: {
        suspendDelayTimer.stop()
        const win = sessionRoot.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    SystemClock {
        id: sessionClock
        precision: SystemClock.Minutes
        enabled: true
    }

    Process {
        id: sessionActionProc
        running: false
        command: ["true"]
    }

    // Brief 250ms confirmation delay after LockSession so aesthetic lockscreen presents before suspend.
    Timer {
        id: suspendDelayTimer
        interval: 250
        repeat: false
        running: false
        onTriggered: {
            sessionActionProc.command = ["systemctl", "suspend"]
            sessionActionProc.running = true
            sessionWindow.dismissOverlay()
        }
    }

    Item {
        id: sessionRoot
        anchors.fill: parent
        focus: true

        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_Escape) {
                sessionWindow.dismissOverlay()
                event.accepted = true
            } else if (event.key === Qt.Key_S) {
                sessionWindow.triggerSuspend()
                event.accepted = true
            } else if (event.key === Qt.Key_L) {
                sessionWindow.triggerLock()
                event.accepted = true
            } else if (event.key === Qt.Key_R) {
                sessionWindow.runSystemctl("reboot")
                event.accepted = true
            } else if (event.key === Qt.Key_P) {
                sessionWindow.runSystemctl("poweroff")
                event.accepted = true
            }
        }

        // Translucent frosted backdrop coupled to active theme surface (blurred by Hyprland `aether:session`).
        Rectangle {
            anchors.fill: parent
            color: Qt.rgba(
                AetherBridge.surfaceColor.r,
                AetherBridge.surfaceColor.g,
                AetherBridge.surfaceColor.b,
                0.68
            )
            opacity: sessionWindow.entered ? 1.0 : 0.0

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: sessionWindow.dismissOverlay()
            }
        }

        ColumnLayout {
            anchors.centerIn: parent
            spacing: 28
            opacity: sessionWindow.entered ? 1.0 : 0.0
            scale: sessionWindow.entered ? 1.0 : 0.96

            Behavior on opacity {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
            }

            // =================================================================
            // TOP: Large Typographic Clock + Localized Date + Battery/Weather Pill
            // =================================================================
            ColumnLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 6

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: sessionWindow.formatTime()
                    color: AetherBridge.onSurface
                    font.pixelSize: 78
                    font.weight: Font.Bold
                    font.features: ({ "tnum": 1 })
                    style: Text.Outline
                    styleColor: Qt.rgba(0, 0, 0, 0.36)
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: sessionWindow.formatDate()
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                }

                // Discreet battery / weather status pill when available.
                Rectangle {
                    visible: sessionWindow.hasBattery || (AetherBridge.weatherStatus === "ready" && AetherBridge.weatherData !== null)
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 6
                    implicitWidth: statusPillRow.implicitWidth + 24
                    implicitHeight: 28
                    radius: 14
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.outline

                    RowLayout {
                        id: statusPillRow
                        anchors.centerIn: parent
                        spacing: 12

                        RowLayout {
                            visible: sessionWindow.hasBattery
                            spacing: 5
                            Text {
                                text: sessionWindow.batteryCharging ? "\uf0e7" : "\uf240"
                                color: AetherBridge.primary
                                font.pixelSize: 11
                            }
                            Text {
                                text: sessionWindow.batteryPercent + "%"
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.bold: true
                                font.features: ({ "tnum": 1 })
                            }
                        }

                        RowLayout {
                            visible: AetherBridge.weatherStatus === "ready" && AetherBridge.weatherData !== null
                            spacing: 5
                            Text {
                                text: "\uf6c4"
                                color: AetherBridge.primary
                                font.pixelSize: 11
                            }
                            Text {
                                text: AetherBridge.weatherData
                                    ? (String(AetherBridge.weatherData.location || "") + " · " + Number(AetherBridge.weatherData.temp_c || 0) + "°C")
                                    : ""
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.bold: true
                                font.features: ({ "tnum": 1 })
                            }
                        }
                    }
                }
            }

            // =================================================================
            // CENTER: 4 Glassmorphism Action Cards (Suspend, Lock, Reboot, Poweroff)
            // =================================================================
            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 18

                component SessionActionCard: AetherGlassCard {
                    id: actionCard
                    required property string iconText
                    required property string titleText
                    required property string descText
                    required property string keyHint
                    property bool danger: false
                    property bool featured: false

                    implicitWidth: 176
                    implicitHeight: 168
                    padding: 16
                    interactive: true
                    popoverSurface: true
                    showGlow: actionCard.hovered || actionCard.featured
                    customBorderColor: actionCard.hovered
                        ? (actionCard.danger ? AetherBridge.dangerColor : AetherBridge.primary)
                        : "transparent"

                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 8

                        RowLayout {
                            Layout.fillWidth: true
                            Item { Layout.fillWidth: true }
                            Rectangle {
                                implicitWidth: 22
                                implicitHeight: 20
                                radius: 6
                                color: actionCard.hovered
                                    ? (actionCard.danger ? Qt.rgba(0.94, 0.27, 0.27, 0.22) : AetherBridge.primarySubtle)
                                    : AetherBridge.glassPillBg
                                border.width: 1
                                border.color: actionCard.hovered
                                    ? (actionCard.danger ? AetherBridge.dangerColor : AetherBridge.primary)
                                    : AetherBridge.outline

                                Text {
                                    anchors.centerIn: parent
                                    text: actionCard.keyHint
                                    color: actionCard.hovered
                                        ? (actionCard.danger ? AetherBridge.dangerColor : AetherBridge.primary)
                                        : AetherBridge.onSurfaceMuted
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: actionCard.iconText
                            color: actionCard.danger && actionCard.hovered
                                ? AetherBridge.dangerColor
                                : AetherBridge.primary
                            font.pixelSize: 34
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: actionCard.titleText
                            color: AetherBridge.onSurface
                            font.pixelSize: 14
                            font.bold: true
                        }

                        Text {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            text: actionCard.descText
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                        }
                    }
                }

                SessionActionCard {
                    iconText: "\uf186"
                    titleText: AetherI18n.t("suspend")
                    descText: AetherI18n.t("session_suspend_desc")
                    keyHint: "S"
                    featured: true
                    onClicked: sessionWindow.triggerSuspend()
                }

                SessionActionCard {
                    iconText: "\uf023"
                    titleText: AetherI18n.t("lock_session")
                    descText: AetherI18n.t("session_lock_desc")
                    keyHint: "L"
                    onClicked: sessionWindow.triggerLock()
                }

                SessionActionCard {
                    iconText: "\uf01e"
                    titleText: AetherI18n.t("reboot")
                    descText: AetherI18n.t("session_reboot_desc")
                    keyHint: "R"
                    danger: true
                    onClicked: sessionWindow.runSystemctl("reboot")
                }

                SessionActionCard {
                    iconText: "\uf011"
                    titleText: AetherI18n.t("poweroff")
                    descText: AetherI18n.t("session_poweroff_desc")
                    keyHint: "P"
                    danger: true
                    onClicked: sessionWindow.runSystemctl("poweroff")
                }
            }

            // =================================================================
            // BOTTOM: Subtle Cancel Pill & Keyboard Hint
            // =================================================================
            ColumnLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 8

                AetherButton {
                    Layout.alignment: Qt.AlignHCenter
                    icon: "\uf00d"
                    text: AetherI18n.t("session_cancel") + "  (Esc)"
                    onClicked: sessionWindow.dismissOverlay()
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: AetherI18n.t("session_overlay_hint")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }
            }
        }
    }
}
