pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Pam
import Quickshell.Wayland

ShellRoot {
    id: failsafeRoot

    property string sharedPassword: ""
    property string pendingPassword: ""
    property bool showPassword: false
    property bool authenticating: false
    property string errorText: ""

    readonly property string username: Quickshell.env("USER") || "linux"

    function clearSecrets() {
        failsafeRoot.sharedPassword = ""
        failsafeRoot.pendingPassword = ""
    }

    function submitPassword() {
        if (failsafeRoot.authenticating) {
            return
        }
        const entered = failsafeRoot.sharedPassword
        if (entered.length === 0) {
            return
        }
        failsafeRoot.errorText = ""
        failsafeRoot.authenticating = true
        failsafeRoot.pendingPassword = entered
        failsafeRoot.sharedPassword = ""

        if (pam.active) {
            if (pam.responseRequired) {
                const secret = failsafeRoot.pendingPassword
                failsafeRoot.pendingPassword = ""
                pam.respond(secret)
            }
            return
        }

        pam.start()
    }

    function completeUnlock() {
        failsafeRoot.clearSecrets()
        failsafeRoot.authenticating = false
        failsafeRoot.errorText = ""
        if (typeof failsafeLock.unlock === "function") {
            failsafeLock.unlock()
        }
        failsafeLock.locked = false
        Qt.callLater(function () {
            Qt.quit()
        })
    }

    Component.onDestruction: {
        failsafeRoot.clearSecrets()
        if (pam.active) {
            pam.abort()
        }
    }

    SystemClock {
        id: failsafeClock
        precision: SystemClock.Minutes
        enabled: true
    }

    PamContext {
        id: pam
        config: "login"

        onPamMessage: {
            if (pam.responseRequired) {
                const secret = failsafeRoot.pendingPassword
                failsafeRoot.pendingPassword = ""
                pam.respond(secret)
            }
        }

        onCompleted: function (result) {
            failsafeRoot.authenticating = false
            failsafeRoot.pendingPassword = ""
            if (result === PamResult.Success) {
                failsafeRoot.completeUnlock()
                return
            }
            failsafeRoot.sharedPassword = ""
            failsafeRoot.errorText = "Authentication failed"
        }
    }

    WlSessionLock {
        id: failsafeLock
        locked: true

        WlSessionLockSurface {
            Rectangle {
                anchors.fill: parent
                color: "#0b0f14"

                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: 16
                    width: 340

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: failsafeClock.date ? Qt.formatDateTime(failsafeClock.date, "HH:mm") : "--:--"
                        color: "#f1f5f9"
                        font.pixelSize: 64
                        font.weight: Font.Bold
                        font.features: ({ "tnum": 1 })
                    }

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "AETHER FAIL-SAFE LOCK · " + failsafeRoot.username
                        color: "#94a3b8"
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        font.letterSpacing: 1.4
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 44
                        radius: 10
                        color: "#141a22"
                        border.width: 1
                        border.color: failsafeRoot.errorText.length > 0 ? "#f87171" : "#34d399"

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 10
                            spacing: 8

                            TextInput {
                                id: failsafePassword
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                verticalAlignment: TextInput.AlignVCenter
                                color: "#f8fafc"
                                echoMode: failsafeRoot.showPassword ? TextInput.Normal : TextInput.Password
                                passwordCharacter: "•"
                                focus: true
                                font.pixelSize: 14
                                enabled: !failsafeRoot.authenticating
                                text: failsafeRoot.sharedPassword

                                onTextEdited: {
                                    failsafeRoot.sharedPassword = failsafePassword.text
                                    failsafeRoot.errorText = ""
                                }

                                onAccepted: failsafeRoot.submitPassword()

                                Keys.onEscapePressed: {
                                    failsafeRoot.clearSecrets()
                                    failsafeRoot.errorText = ""
                                }
                            }

                            Text {
                                text: failsafeRoot.showPassword ? "\uf070" : "\uf06e"
                                color: "#94a3b8"
                                font.pixelSize: 12

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        failsafeRoot.showPassword = !failsafeRoot.showPassword
                                        failsafePassword.forceActiveFocus()
                                    }
                                }
                            }
                        }
                    }

                    Text {
                        visible: failsafeRoot.errorText.length > 0
                        Layout.alignment: Qt.AlignHCenter
                        text: failsafeRoot.errorText
                        color: "#f87171"
                        font.pixelSize: 12
                    }
                }
            }
        }
    }
}
