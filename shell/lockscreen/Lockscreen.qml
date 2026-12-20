pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "../bridge"

// Isolated ephemeral lockscreen process over ext-session-lock-v1 (0 MB when unlocked).
// Monitored by aetherd's < 500 ms watchdog with automatic fallback to FailSafeLockscreen.qml.
ShellRoot {
    id: lockRoot

    signal unlockRequested(string credential)

    WlSessionLock {
        id: sessionLock
        locked: true

        WlSessionLockSurface {
            Rectangle {
                anchors.fill: parent
                color: AetherBridge.surfaceColor

                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: 14
                    width: 320

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Aether Session Locked"
                        color: AetherBridge.textColor
                        font.pixelSize: 22
                        font.bold: true
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 42
                        radius: 8
                        color: AetherBridge.surfaceContainerColor
                        border.width: 1
                        border.color: AetherBridge.accentColor

                        TextInput {
                            id: passwordInput
                            anchors.fill: parent
                            anchors.margins: 10
                            color: AetherBridge.textColor
                            echoMode: TextInput.Password
                            focus: true
                            font.pixelSize: 14

                            onAccepted: {
                                const entered = passwordInput.text
                                passwordInput.text = ""
                                lockRoot.unlockRequested(entered)
                            }
                        }
                    }
                }
            }
        }
    }
}
