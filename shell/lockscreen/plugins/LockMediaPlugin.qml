pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Mpris

Rectangle {
    id: mediaPill

    required property color glassTop
    required property color glassBottom
    required property color glassBorder
    required property color specularTop
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color secondary
    required property int cardRadius
    required property int effectiveMotionMs
    property bool idleFrozen: false

    readonly property MprisPlayer activePlayer: {
        const players = Mpris.players.values
        for (let i = 0; i < players.length; i++) {
            if (players[i] && players[i].isPlaying) {
                return players[i]
            }
        }
        return players.length > 0 ? players[0] : null
    }

    readonly property bool isPlaying: mediaPill.activePlayer !== null && mediaPill.activePlayer.isPlaying
    readonly property bool animateEq: mediaPill.isPlaying
        && mediaPill.effectiveMotionMs > 0
        && !mediaPill.idleFrozen
    readonly property real progressRatio: {
        const p = mediaPill.activePlayer
        if (!p || !(p.length > 0)) {
            return 0.0
        }
        return Math.max(0.0, Math.min(1.0, Number(p.position || 0) / Number(p.length)))
    }
    readonly property string trackArt: {
        const p = mediaPill.activePlayer
        if (!p) return ""
        const raw = String(p.trackArtUrl || "").trim()
        if (raw.startsWith("/")) return "file://" + raw
        return raw
    }

    visible: mediaPill.activePlayer !== null
    implicitWidth: 344
    implicitHeight: 74
    radius: Math.min(20, Math.max(12, mediaPill.cardRadius))
    border.width: 1
    border.color: mediaPill.glassBorder
    clip: true

    gradient: Gradient {
        GradientStop { position: 0.0; color: mediaPill.glassTop }
        GradientStop { position: 1.0; color: mediaPill.glassBottom }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: parent.radius * 0.5
        anchors.rightMargin: parent.radius * 0.5
        height: 1
        color: mediaPill.specularTop
    }

    Timer {
        interval: 1000
        repeat: true
        running: mediaPill.visible && mediaPill.isPlaying && !mediaPill.idleFrozen
        onTriggered: {
            if (mediaPill.activePlayer) {
                mediaPill.activePlayer.positionChanged()
            }
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        anchors.topMargin: 10
        anchors.bottomMargin: 12
        spacing: 12

        Rectangle {
            implicitWidth: 48
            implicitHeight: 48
            radius: 10
            color: Qt.rgba(mediaPill.primary.r, mediaPill.primary.g, mediaPill.primary.b, 0.16)
            border.width: 1
            border.color: Qt.rgba(mediaPill.primary.r, mediaPill.primary.g, mediaPill.primary.b, 0.36)
            clip: true

            Image {
                anchors.fill: parent
                source: mediaPill.trackArt
                visible: mediaPill.trackArt.length > 0 && status === Image.Ready
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: false
                smooth: true
                mipmap: true
                sourceSize.width: 96
                sourceSize.height: 96
            }

            Text {
                anchors.centerIn: parent
                visible: mediaPill.trackArt.length === 0
                text: "\uf001"
                color: mediaPill.primary
                font.pixelSize: 18
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: mediaPill.activePlayer && mediaPill.activePlayer.trackTitle
                        ? String(mediaPill.activePlayer.trackTitle)
                        : "MPRIS"
                    color: mediaPill.surfaceText
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                Row {
                    spacing: 2
                    Layout.alignment: Qt.AlignVCenter

                    Repeater {
                        model: 4

                        Rectangle {
                            id: eqBar
                            required property int index
                            width: 2.5
                            radius: 1.25
                            color: mediaPill.primary
                            anchors.bottom: parent.bottom
                            height: mediaPill.animateEq ? 11 : 4

                            SequentialAnimation on height {
                                running: mediaPill.animateEq
                                loops: Animation.Infinite
                                NumberAnimation {
                                    from: 4
                                    to: 7 + ((eqBar.index * 3) % 7)
                                    duration: 240 + (eqBar.index * 85)
                                    easing.type: Easing.InOutSine
                                }
                                NumberAnimation {
                                    from: 7 + ((eqBar.index * 3) % 7)
                                    to: 3
                                    duration: 220 + (eqBar.index * 70)
                                    easing.type: Easing.InOutSine
                                }
                            }
                        }
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                text: mediaPill.activePlayer && mediaPill.activePlayer.trackArtist
                    ? String(mediaPill.activePlayer.trackArtist)
                    : ""
                color: mediaPill.mutedText
                font.pixelSize: 11
                elide: Text.ElideRight
            }
        }

        Row {
            spacing: 4

            Rectangle {
                implicitWidth: 28
                implicitHeight: 28
                radius: 14
                color: prevMa.containsMouse
                    ? Qt.rgba(mediaPill.primary.r, mediaPill.primary.g, mediaPill.primary.b, 0.20)
                    : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "\uf048"
                    color: mediaPill.surfaceText
                    font.pixelSize: 11
                }

                MouseArea {
                    id: prevMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (mediaPill.activePlayer && mediaPill.activePlayer.canGoPrevious) {
                            mediaPill.activePlayer.previous()
                        }
                    }
                }
            }

            Rectangle {
                implicitWidth: 32
                implicitHeight: 32
                radius: 16
                color: Qt.rgba(
                    mediaPill.primary.r,
                    mediaPill.primary.g,
                    mediaPill.primary.b,
                    playMa.containsMouse ? 0.34 : 0.22
                )
                border.width: 1
                border.color: Qt.rgba(mediaPill.primary.r, mediaPill.primary.g, mediaPill.primary.b, 0.55)

                Text {
                    anchors.centerIn: parent
                    text: mediaPill.isPlaying ? "\uf04c" : "\uf04b"
                    color: mediaPill.surfaceText
                    font.pixelSize: 12
                }

                MouseArea {
                    id: playMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (mediaPill.activePlayer && mediaPill.activePlayer.canTogglePlaying) {
                            mediaPill.activePlayer.togglePlaying()
                        }
                    }
                }
            }

            Rectangle {
                implicitWidth: 28
                implicitHeight: 28
                radius: 14
                color: nextMa.containsMouse
                    ? Qt.rgba(mediaPill.primary.r, mediaPill.primary.g, mediaPill.primary.b, 0.20)
                    : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "\uf051"
                    color: mediaPill.surfaceText
                    font.pixelSize: 11
                }

                MouseArea {
                    id: nextMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (mediaPill.activePlayer && mediaPill.activePlayer.canGoNext) {
                            mediaPill.activePlayer.next()
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 3
        color: Qt.rgba(mediaPill.primary.r, mediaPill.primary.g, mediaPill.primary.b, 0.14)

        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: Math.round(parent.width * mediaPill.progressRatio)
            color: mediaPill.primary
        }
    }
}
