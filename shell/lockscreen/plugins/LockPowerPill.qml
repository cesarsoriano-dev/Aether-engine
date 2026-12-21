pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io

Rectangle {
    id: powerPill

    required property string suspendLabel
    required property string rebootLabel
    required property string poweroffLabel
    required property color pillBg
    required property color glassBorder
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color dangerColor

    property string armedVerb: ""

    function triggerAction(verb) {
        if (powerPill.armedVerb === verb) {
            disarmTimer.stop()
            powerPill.armedVerb = ""
            powerProc.command = ["systemctl", verb]
            powerProc.running = true
            return
        }
        powerPill.armedVerb = verb
        disarmTimer.restart()
    }

    implicitWidth: actionsRow.implicitWidth + 16
    implicitHeight: 40
    radius: 20
    color: powerPill.pillBg
    border.width: 1
    border.color: powerPill.armedVerb.length > 0
        ? Qt.rgba(powerPill.dangerColor.r, powerPill.dangerColor.g, powerPill.dangerColor.b, 0.55)
        : powerPill.glassBorder

    Timer {
        id: disarmTimer
        interval: 4000
        repeat: false
        onTriggered: powerPill.armedVerb = ""
    }

    Process {
        id: powerProc
        running: false
        command: ["true"]
    }

    RowLayout {
        id: actionsRow
        anchors.centerIn: parent
        spacing: 4

        Repeater {
            model: [
                { verb: "suspend", icon: "\uf186", label: powerPill.suspendLabel, destructive: false },
                { verb: "reboot", icon: "\uf01e", label: powerPill.rebootLabel, destructive: false },
                { verb: "poweroff", icon: "\uf011", label: powerPill.poweroffLabel, destructive: true }
            ]

            Rectangle {
                id: btn
                required property var modelData
                readonly property bool isArmed: powerPill.armedVerb === String(btn.modelData.verb)
                readonly property color tintColor: btn.modelData.destructive ? powerPill.dangerColor : powerPill.primary

                implicitWidth: btnRow.implicitWidth + 18
                implicitHeight: 30
                radius: 15
                color: btn.isArmed
                    ? Qt.rgba(btn.tintColor.r, btn.tintColor.g, btn.tintColor.b, 0.28)
                    : (btnMa.containsMouse
                        ? Qt.rgba(btn.tintColor.r, btn.tintColor.g, btn.tintColor.b, 0.16)
                        : "transparent")
                border.width: btn.isArmed ? 1 : 0
                border.color: btn.tintColor

                RowLayout {
                    id: btnRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        text: String(btn.modelData.icon)
                        color: btn.isArmed || btn.modelData.destructive ? btn.tintColor : powerPill.surfaceText
                        font.pixelSize: 12
                    }

                    Text {
                        text: btn.isArmed ? (String(btn.modelData.label) + "?") : String(btn.modelData.label)
                        color: btn.isArmed ? powerPill.surfaceText : powerPill.mutedText
                        font.pixelSize: 11
                        font.weight: btn.isArmed ? Font.Bold : Font.Medium
                    }
                }

                MouseArea {
                    id: btnMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPill.triggerAction(String(btn.modelData.verb))
                }
            }
        }
    }
}
