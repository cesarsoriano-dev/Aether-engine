pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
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
    property string avatarUrl: ""
    property string avatarStaticUrl: ""
    property bool avatarIsAnimated: false
    property string avatarRingStyle: "accent_ring"
    property bool showAvatarOnLockscreen: true
    property bool isPixelArtTheme: false
    required property string passwordValue
    required property string placeholderText
    required property string errorText
    required property bool capsLockOn
    required property string capsLockText
    required property bool showPassword
    required property bool authenticating
    required property bool unlockedSuccess
    required property bool inBackoff
    required property real backoffProgress
    required property int shakeRevision
    required property int typingPulseRev
    required property int effectiveMotionMs
    required property int cardRadius
    required property bool isLight
    required property color glassTop
    required property color glassBottom
    required property color glassBorder
    required property color specularTop
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color secondary
    required property color warningColor
    required property color dangerColor
    required property color inputFill

    function focusPassword() {
        passwordInput.forceActiveFocus()
    }

    implicitWidth: 380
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
        x: accessCard.x + 6
        y: 12
        width: accessCard.width - 12
        height: accessCard.implicitHeight
        radius: accessCard.radius + 4
        color: cardHost.isLight ? Qt.rgba(0.06, 0.10, 0.18, 0.12) : Qt.rgba(0.0, 0.0, 0.0, 0.36)
    }

    Rectangle {
        id: accessCard
        width: cardHost.implicitWidth
        implicitHeight: cardColumn.implicitHeight + 44
        radius: Math.min(28, Math.max(18, cardHost.cardRadius + 8))
        border.width: 1
        border.color: cardHost.errorText.length > 0 || cardHost.inBackoff
            ? Qt.rgba(cardHost.dangerColor.r, cardHost.dangerColor.g, cardHost.dangerColor.b, 0.62)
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
            height: 52
            gradient: Gradient {
                GradientStop {
                    position: 0.0
                    color: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, cardHost.isLight ? 0.09 : 0.12)
                }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: parent.radius * 0.55
            anchors.rightMargin: parent.radius * 0.55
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
                implicitWidth: 82
                implicitHeight: 82

                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        fillColor: "transparent"
                        strokeWidth: 2.5
                        strokeColor: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.22)
                        PathAngleArc {
                            centerX: 41
                            centerY: 41
                            radiusX: 38
                            radiusY: 38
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
                            centerX: 41
                            centerY: 41
                            radiusX: 38
                            radiusY: 38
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
                    border.width: cardHost.avatarRingStyle === "none" ? 0 : 1
                    border.color: cardHost.avatarRingStyle === "glass_ring"
                        ? cardHost.glassBorder
                        : Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.44)

                    gradient: Gradient {
                        GradientStop {
                            position: 0.0
                            color: Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.28)
                        }
                        GradientStop {
                            position: 1.0
                            color: Qt.rgba(cardHost.secondary.r, cardHost.secondary.g, cardHost.secondary.b, 0.16)
                        }
                    }

                    Item {
                        id: lockAvatarMask
                        anchors.fill: parent
                        anchors.margins: 2
                        layer.enabled: true
                        visible: false

                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: cardHost.surfaceText
                        }
                    }

                    Item {
                        id: lockAvatarMedia
                        anchors.fill: parent
                        anchors.margins: 2
                        readonly property bool canShowPhoto: cardHost.showAvatarOnLockscreen
                            && (cardHost.avatarStaticUrl.length > 0 || cardHost.avatarUrl.length > 0)
                        readonly property bool canPlayAnim: lockAvatarMedia.canShowPhoto
                            && cardHost.avatarIsAnimated
                            && cardHost.visible
                            && cardHost.effectiveMotionMs > 0
                            && cardHost.avatarUrl.length > 0
                        visible: lockAvatarMedia.canShowPhoto
                        layer.enabled: lockAvatarMedia.visible
                        layer.effect: MultiEffect {
                            maskEnabled: true
                            maskSource: lockAvatarMask
                            maskThresholdMin: 0.5
                            maskSpreadAtMin: 1.0
                        }

                        Image {
                            id: lockAvatarStatic
                            anchors.fill: parent
                            source: lockAvatarMedia.canShowPhoto ? cardHost.avatarStaticUrl : ""
                            visible: lockAvatarMedia.canShowPhoto
                                && status === Image.Ready
                                && !lockAvatarAnim.visible
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            cache: false
                            mipmap: !cardHost.isPixelArtTheme
                            smooth: !cardHost.isPixelArtTheme
                            sourceSize.width: 128
                            sourceSize.height: 128
                        }

                        AnimatedImage {
                            id: lockAvatarAnim
                            anchors.fill: parent
                            source: lockAvatarMedia.canPlayAnim ? cardHost.avatarUrl : ""
                            playing: lockAvatarMedia.canPlayAnim
                            visible: lockAvatarMedia.canPlayAnim && status === AnimatedImage.Ready
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            cache: false
                            smooth: !cardHost.isPixelArtTheme
                        }
                    }

                    Text {
                        anchors.centerIn: parent
                        text: cardHost.userInitials
                        visible: !lockAvatarStatic.visible && !lockAvatarAnim.visible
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
                font.letterSpacing: 0.2
            }

            Item {
                Layout.fillWidth: true
                implicitHeight: 52

                Rectangle {
                    anchors.fill: parent
                    radius: 26
                    color: "transparent"
                    border.width: 2
                    border.color: cardHost.inBackoff || cardHost.errorText.length > 0
                        ? Qt.rgba(cardHost.dangerColor.r, cardHost.dangerColor.g, cardHost.dangerColor.b, 0.28)
                        : (passwordInput.activeFocus
                            ? Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.28)
                            : "transparent")
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 2
                    radius: 24
                    color: cardHost.inputFill
                    border.width: 1.2
                    border.color: cardHost.inBackoff || cardHost.errorText.length > 0
                        ? cardHost.dangerColor
                        : (passwordInput.activeFocus ? cardHost.primary : cardHost.glassBorder)

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 18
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
                                ? Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, 0.18)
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
                            implicitWidth: 34
                            implicitHeight: 34
                            radius: 17
                            color: cardHost.inBackoff
                                ? Qt.rgba(cardHost.dangerColor.r, cardHost.dangerColor.g, cardHost.dangerColor.b, 0.24)
                                : Qt.rgba(cardHost.primary.r, cardHost.primary.g, cardHost.primary.b, submitMa.containsMouse ? 0.42 : 0.28)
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
            }

            Rectangle {
                visible: cardHost.capsLockOn
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: capsRow.implicitWidth + 18
                implicitHeight: 24
                radius: 12
                color: Qt.rgba(cardHost.warningColor.r, cardHost.warningColor.g, cardHost.warningColor.b, 0.16)
                border.width: 1
                border.color: Qt.rgba(cardHost.warningColor.r, cardHost.warningColor.g, cardHost.warningColor.b, 0.46)

                RowLayout {
                    id: capsRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        text: "\uf071"
                        color: cardHost.warningColor
                        font.pixelSize: 10
                    }

                    Text {
                        text: cardHost.capsLockText
                        color: cardHost.warningColor
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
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
