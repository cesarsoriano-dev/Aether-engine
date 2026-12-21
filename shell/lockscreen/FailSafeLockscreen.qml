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
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#060a10" }
                    GradientStop { position: 0.5; color: "#0e1624" }
                    GradientStop { position: 1.0; color: "#070b12" }
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 12
                    radius: 16
                    color: "transparent"
                    border.width: 1
                    border.color: Qt.rgba(0.20, 0.83, 0.60, 0.16)
                }

                Rectangle {
                    id: failsafeCard
                    anchors.centerIn: parent
                    width: 380
                    implicitHeight: cardBody.implicitHeight + 48
                    radius: 24
                    border.width: 1
                    border.color: failsafeRoot.errorText.length > 0
                        ? Qt.rgba(0.97, 0.44, 0.44, 0.58)
                        : Qt.rgba(1.0, 1.0, 1.0, 0.15)
                    clip: true

                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(0.08, 0.12, 0.18, 0.84) }
                        GradientStop { position: 1.0; color: Qt.rgba(0.05, 0.08, 0.12, 0.92) }
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.leftMargin: 16
                        anchors.rightMargin: 16
                        height: 1
                        color: Qt.rgba(1.0, 1.0, 1.0, 0.20)
                    }

                    ColumnLayout {
                        id: cardBody
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 24
                        spacing: 14

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: failsafeClock.date ? Qt.formatDate(failsafeClock.date, "dddd, d MMMM").toUpperCase() : ""
                            color: "#94a3b8"
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            font.letterSpacing: 2.2
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: failsafeClock.date ? Qt.formatDateTime(failsafeClock.date, "HH:mm") : "--:--"
                            color: "#f8fafc"
                            font.pixelSize: 68
                            font.weight: Font.Bold
                            font.letterSpacing: -2.0
                            font.features: ({ "tnum": 1 })
                        }

                        Rectangle {
                            Layout.alignment: Qt.AlignHCenter
                            implicitWidth: badgeText.implicitWidth + 20
                            implicitHeight: 24
                            radius: 12
                            color: Qt.rgba(0.20, 0.83, 0.60, 0.12)
                            border.width: 1
                            border.color: Qt.rgba(0.20, 0.83, 0.60, 0.34)

                            Text {
                                id: badgeText
                                anchors.centerIn: parent
                                text: "AETHER FAIL-SAFE · " + failsafeRoot.username
                                color: "#cbd5e1"
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                font.letterSpacing: 1.2
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 46
                            radius: 23
                            color: Qt.rgba(1.0, 1.0, 1.0, 0.06)
                            border.width: 1.2
                            border.color: failsafeRoot.errorText.length > 0 ? "#f87171" : "#34d399"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 18
                                anchors.rightMargin: 8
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
                                    clip: true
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

                                Rectangle {
                                    implicitWidth: 30
                                    implicitHeight: 30
                                    radius: 15
                                    color: "transparent"

                                    Text {
                                        anchors.centerIn: parent
                                        text: failsafeRoot.showPassword ? "\uf070" : "\uf06e"
                                        color: "#94a3b8"
                                        font.pixelSize: 12
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            failsafeRoot.showPassword = !failsafeRoot.showPassword
                                            failsafePassword.forceActiveFocus()
                                        }
                                    }
                                }

                                Rectangle {
                                    implicitWidth: 32
                                    implicitHeight: 32
                                    radius: 16
                                    color: Qt.rgba(0.20, 0.83, 0.60, 0.24)
                                    border.width: 1
                                    border.color: "#34d399"

                                    Text {
                                        anchors.centerIn: parent
                                        text: failsafeRoot.authenticating ? "\uf110" : "\uf061"
                                        color: "#f8fafc"
                                        font.pixelSize: 12
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: failsafeRoot.submitPassword()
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
                            font.weight: Font.Medium
                        }
                    }
                }
            }
        }
    }
}
