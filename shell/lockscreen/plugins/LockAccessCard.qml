pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes

Item {
    id: cardHost

    signal passwordEdited(string nextText)
    signal submitRequested()
    signal escapePressed()
    signal lockModifierKeyPressed()
    signal toggleShowPasswordRequested()
    signal activityDetected()

    required property string username
    required property string userInitials
    required property string passwordValue
    required property string placeholderText
    required property string errorText
    required property bool showPassword
    required property bool authenticating
    required property bool unlockedSuccess
    required property bool inBackoff
    required property real backoffProgress
    required property int shakeRevision
    required property int typingPulseRev
    required property int effectiveMotionMs
    required property int cardRadius
    required property color glassTop
    required property color glassBottom
    required property color glassBorder
    required property color specularTop
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color secondary
    required property color dangerColor
    required property color inputFill

    function focusPassword() {
        passwordInput.forceActiveFocus()
    }

    implicitWidth: 368
    implicitHeight: accessCard.implicitHeight

    SequentialAnimation {
        id: shakeAnim
        NumberAnimation { target: accessCard; property: "x"; to: -10; duration: 48; easing.type: Easing.InOutQuad }
        NumberAnimation { target: accessCard; property: "x"; to: 10; duration: 54; easing.type: Easing.InOutQuad }
        NumberAnimation { target: accessCard; property: "x"; to: -6; duration: 48; easing.type: Easing.InOutQuad }
        NumberAnimation { target: accessCard; property: "x"; to: 4; duration: 44; easing.type: Easing.InOutQuad }
        NumberAnimation { target: accessCard; property: "x"; to: 0; duration: 46; easing.type: Easing.OutCubic }
    }

    onShakeRevisionChanged: {
        if (cardHost.shakeRevision > 0 && cardHost.effectiveMotionMs > 0) {
            shakeAnim.restart()
        }
        passwordInput.forceActiveFocus()
    }

    onTypingPulseRevChanged: {
        if (cardHost.effectiveMotionMs > 0 && cardHost.typingPulseRev > 0) {
            typePulseAnim.restart()
        }
    }

    Rectangle {
        id: accessCard
        width: cardHost.implicitWidth
        implicitHeight: cardColumn.implicitHeight + 40
        radius: Math.min(26, Math.max(16, cardHost.cardRadius + 6))
        border.width: 1
        border.color: cardHost.errorText.length > 0 || cardHost.inBackoff
            ? Qt.rgba(cardHost.dangerColor.r, cardHost.dangerColor.g, cardHost.dangerColor.b, 0.58)
            : cardHost.glassBorder
        clip: true

        gradient: Gradient {
            GradientStop { position: 0.0; color: cardHost.glassTop }
            GradientStop { position: 1.0; color: cardHost.glassBottom }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: parent.radius * 0.6
            anchors.rightMargin: parent.radius * 0.6
            height: 1
            color: cardHost.specularTop
        }

        ColumnLayout {
            id: cardColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 22
            spacing: 14

            Item {
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 80
                implicitHeight: 80

                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        fillColor: "transparent"
                        strokeWidth: 2.5
                        strokeColor: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.20)
                        PathAngleArc {
                            centerX: 40
                            centerY: 40
                            radiusX: 37
                            radiusY: 37
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }

                    ShapePath {
                        fillColor: "transparent"
                        strokeWidth: 3.0
                        capStyle: ShapePath.RoundCap
                        strokeColor: cardHost.inBackoff || cardHost.errorText.length > 0
                            ? cardHost.dangerColor
                            : (cardHost.authenticating ? cardHost.secondary : cardHost.primary)
                        PathAngleArc {
                            centerX: 40
                            centerY: 40
                            radiusX: 37
                            radiusY: 37
                            startAngle: -90
                            sweepAngle: cardHost.inBackoff
                                ? Math.max(8, 360 * cardHost.backoffProgress)
                                : (cardHost.passwordValue.length > 0
                                    ? Math.min(360, 72 + cardHost.passwordValue.length * 24)
                                    : 360)
                        }
                    }
                }

                Rectangle {
                    id: avatarCircle
                    anchors.centerIn: parent
                    width: 64
                    height: 64
                    radius: 32
                    color: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.16)
                    border.width: 1
                    border.color: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.36)

                    Text {
                        anchors.centerIn: parent
                        text: cardHost.userInitials
                        color: cardHost.surfaceText
                        font.pixelSize: 22
                        font.weight: Font.Bold
                        font.letterSpacing: 1.0
                    }

                    SequentialAnimation {
                        id: typePulseAnim
                        NumberAnimation { target: avatarCircle; property: "scale"; to: 1.05; duration: 75; easing.type: Easing.OutQuad }
                        NumberAnimation { target: avatarCircle; property: "scale"; to: 1.0; duration: 110; easing.type: Easing.OutCubic }
                    }
                }
            }

            Text {
                Layout.alignment: Qt.AlignHCenter
                text: cardHost.username
                color: cardHost.surfaceText
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 46
                radius: 23
                color: cardHost.inputFill
                border.width: 1.5
                border.color: cardHost.inBackoff || cardHost.errorText.length > 0
                    ? cardHost.dangerColor
                    : (passwordInput.activeFocus ? cardHost.primary : cardHost.glassBorder)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 8
                    spacing: 8

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: passwordInput.text.length === 0
                            text: cardHost.placeholderText
                            color: cardHost.inBackoff ? cardHost.dangerColor : cardHost.mutedText
                            font.pixelSize: 13
                        }

                        TextInput {
                            id: passwordInput
                            anchors.fill: parent
                            verticalAlignment: TextInput.AlignVCenter
                            color: cardHost.surfaceText
                            selectionColor: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.35)
                            selectedTextColor: cardHost.surfaceText
                            echoMode: cardHost.showPassword ? TextInput.Normal : TextInput.Password
                            passwordCharacter: "•"
                            font.pixelSize: 14
                            enabled: !cardHost.authenticating && !cardHost.inBackoff && !cardHost.unlockedSuccess
                            focus: true
                            clip: true
                            text: cardHost.passwordValue

                            onTextEdited: cardHost.passwordEdited(passwordInput.text)
                            onAccepted: cardHost.submitRequested()

                            Keys.onPressed: function (event) {
                                cardHost.activityDetected()
                                if (event.key === Qt.Key_Escape) {
                                    cardHost.escapePressed()
                                    event.accepted = true
                                    return
                                }
                                if (event.key === Qt.Key_CapsLock || event.key === Qt.Key_NumLock) {
                                    cardHost.lockModifierKeyPressed()
                                }
                            }
                        }
                    }

                    Rectangle {
                        implicitWidth: 30
                        implicitHeight: 30
                        radius: 15
                        color: eyeMa.containsMouse
                            ? Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.16)
                            : "transparent"

                        Text {
                            anchors.centerIn: parent
                            text: cardHost.showPassword ? "\uf070" : "\uf06e"
                            color: cardHost.mutedText
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: eyeMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                cardHost.toggleShowPasswordRequested()
                                passwordInput.forceActiveFocus()
                            }
                        }
                    }

                    Rectangle {
                        implicitWidth: 32
                        implicitHeight: 32
                        radius: 16
                        color: cardHost.inBackoff
                            ? Qt.rgba(cardHost.dangerColor.r, cardHost.dangerColor.g, cardHost.dangerColor.b, 0.22)
                            : Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, submitMa.containsMouse ? 0.36 : 0.24)
                        border.width: 1
                        border.color: cardHost.inBackoff ? cardHost.dangerColor : cardHost.primary

                        Text {
                            anchors.centerIn: parent
                            text: cardHost.authenticating ? "\uf110" : "\uf061"
                            color: cardHost.surfaceText
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: submitMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: cardHost.submitRequested()
                        }
                    }
                }
            }

            Text {
                visible: cardHost.errorText.length > 0
                Layout.alignment: Qt.AlignHCenter
                text: cardHost.errorText
                color: cardHost.dangerColor
                font.pixelSize: 12
                font.weight: Font.Medium
            }
        }
    }
}
