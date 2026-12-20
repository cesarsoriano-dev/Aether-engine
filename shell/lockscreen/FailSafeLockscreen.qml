pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland

// Minimal emergency fail-safe lockscreen launched in < 500 ms by aetherd
// when primary Lockscreen.qml fails. Zero shaders, zero blur, zero external assets.
ShellRoot {
    id: failsafeRoot

    signal unlockRequested(string credential)

    WlSessionLock {
        id: failsafeLock
        locked: true

        WlSessionLockSurface {
            Rectangle {
                anchors.fill: parent
                color: "#121413"

                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: 12
                    width: 300

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Aether Fail-Safe Lock"
                        color: "#e6efe9"
                        font.pixelSize: 20
                        font.bold: true
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 40
                        radius: 4
                        color: "#1f2421"
                        border.width: 1
                        border.color: "#7ca88d"

                        TextInput {
                            id: failsafePassword
                            anchors.fill: parent
                            anchors.margins: 10
                            color: "#ffffff"
                            echoMode: TextInput.Password
                            focus: true
                            font.pixelSize: 14

                            onAccepted: {
                                const entered = failsafePassword.text
                                failsafePassword.text = ""
                                failsafeRoot.unlockRequested(entered)
                            }
                        }
                    }
                }
            }
        }
    }
}
