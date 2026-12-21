pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Mpris

Item {
    id: mediaHost

    signal interacted()

    required property color glassTop
    required property color glassBottom
    required property color glassBorder
    required property color specularTop
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color secondary
    required property bool isLight
    required property string playingLabel
    required property string pausedLabel
    required property int cardRadius
    required property int effectiveMotionMs
    property bool idleFrozen: false
    property bool suppressForKeyboard: false

    readonly property MprisPlayer activePlayer: {
        const players = Mpris.players.values
        for (let i = 0; i < players.length; i++) {
            if (players[i] && players[i].isPlaying) {
                return players[i]
            }
        }
        for (let j = 0; j < players.length; j++) {
            if (players[j] && String(players[j].trackTitle || "").trim().length > 0) {
                return players[j]
            }
        }
        return players.length > 0 ? players[0] : null
    }

    readonly property bool isPlaying: mediaHost.activePlayer !== null && mediaHost.activePlayer.isPlaying
    readonly property bool animateEq: mediaHost.visible
        && mediaHost.isPlaying
        && mediaHost.effectiveMotionMs > 0
        && !mediaHost.idleFrozen
    readonly property real progressRatio: {
        const p = mediaHost.activePlayer
        if (!p || !(p.length > 0)) {
            return 0.0
        }
        return Math.max(0.0, Math.min(1.0, Number(p.position || 0) / Number(p.length)))
    }
    readonly property string trackArt: {
        const p = mediaHost.activePlayer
        if (!p) return ""
        const raw = String(p.trackArtUrl || "").trim()
        if (raw.startsWith("/")) return "file://" + raw
        return raw
    }
    readonly property string playerIdentity: {
        const p = mediaHost.activePlayer
        if (!p) return ""
        return String(p.identity || "").trim()
    }
    readonly property string statusBadgeText: {
        const stateText = mediaHost.isPlaying ? mediaHost.playingLabel : mediaHost.pausedLabel
        if (mediaHost.playerIdentity.length > 0) {
            return stateText + " · " + mediaHost.playerIdentity
        }
        return stateText
    }
    readonly property string titleText: {
        const p = mediaHost.activePlayer
        if (!p) return ""
        const t = String(p.trackTitle || "").trim()
        return t.length > 0 ? t : (mediaHost.playerIdentity.length > 0 ? mediaHost.playerIdentity : "MPRIS")
    }
    readonly property string artistText: {
        const p = mediaHost.activePlayer
        if (!p) return ""
        return String(p.trackArtist || "").trim()
    }

    visible: mediaHost.activePlayer !== null && !mediaHost.suppressForKeyboard
    implicitWidth: 380
    implicitHeight: 92

    Rectangle {
        x: 6
        y: 10
        width: mediaHost.implicitWidth - 12
        height: mediaHost.implicitHeight
        radius: mediaPill.radius + 4
        color: mediaHost.isLight ? Qt.rgba(0.06, 0.10, 0.18, 0.10) : Qt.rgba(0.0, 0.0, 0.0, 0.32)
    }

    Rectangle {
        id: mediaPill
        anchors.fill: parent
        radius: Math.min(24, Math.max(16, mediaHost.cardRadius + 4))
        border.width: 1
        border.color: mediaHost.isPlaying
            ? Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.34)
            : mediaHost.glassBorder
        clip: true

        gradient: Gradient {
            GradientStop { position: 0.0; color: mediaHost.glassTop }
            GradientStop { position: 1.0; color: mediaHost.glassBottom }
        }

        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: parent.radius * 0.5
            anchors.rightMargin: parent.radius * 0.5
            height: 1
            color: mediaHost.specularTop
        }

        Rectangle {
            x: -18
            y: -14
            width: 112
            height: 112
            radius: 56
            color: Qt.rgba(
                mediaHost.primary.r,
                mediaHost.primary.g,
                mediaHost.primary.b,
                mediaHost.isPlaying ? 0.18 : 0.10
            )
        }

        Timer {
            interval: 1000
            repeat: true
            running: mediaHost.visible && mediaHost.isPlaying && !mediaHost.idleFrozen
            onTriggered: {
                if (mediaHost.activePlayer) {
                    mediaHost.activePlayer.positionChanged()
                }
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            anchors.topMargin: 12
            anchors.bottomMargin: 15
            spacing: 12

            Item {
                implicitWidth: 60
                implicitHeight: 60

                Rectangle {
                    anchors.centerIn: parent
                    width: 66
                    height: 66
                    radius: 15
                    color: Qt.rgba(
                        mediaHost.primary.r,
                        mediaHost.primary.g,
                        mediaHost.primary.b,
                        mediaHost.isPlaying ? 0.22 : 0.12
                    )
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 12
                    color: Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.16)
                    border.width: 1
                    border.color: Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.40)
                    clip: true

                    Image {
                        id: coverImage
                        anchors.fill: parent
                        source: mediaHost.trackArt
                        visible: mediaHost.trackArt.length > 0 && status === Image.Ready
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                        cache: false
                        smooth: true
                        mipmap: true
                        sourceSize.width: 120
                        sourceSize.height: 120
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: !coverImage.visible
                        text: "\uf001"
                        color: mediaHost.primary
                        font.pixelSize: 22
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        implicitWidth: 6
                        implicitHeight: 6
                        radius: 3
                        color: mediaHost.isPlaying ? mediaHost.primary : mediaHost.mutedText
                    }

                    Text {
                        Layout.fillWidth: true
                        text: mediaHost.statusBadgeText
                        color: mediaHost.isPlaying ? mediaHost.primary : mediaHost.mutedText
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.4
                        elide: Text.ElideRight
                    }

                    Row {
                        visible: mediaHost.isPlaying
                        spacing: 2
                        Layout.alignment: Qt.AlignVCenter

                        Repeater {
                            model: 4

                            Rectangle {
                                id: eqBar
                                required property int index
                                width: 2.5
                                radius: 1.25
                                color: mediaHost.primary
                                anchors.bottom: parent.bottom
                                height: mediaHost.animateEq ? 10 : 4

                                SequentialAnimation on height {
                                    running: mediaHost.animateEq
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
                    text: mediaHost.titleText
                    color: mediaHost.surfaceText
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                Text {
                    visible: mediaHost.artistText.length > 0
                    Layout.fillWidth: true
                    text: mediaHost.artistText
                    color: mediaHost.mutedText
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }

            Row {
                spacing: 5

                Rectangle {
                    readonly property bool canPrev: mediaHost.activePlayer !== null && mediaHost.activePlayer.canGoPrevious
                    implicitWidth: 30
                    implicitHeight: 30
                    radius: 15
                    opacity: canPrev ? 1.0 : 0.42
                    color: prevMa.containsMouse && canPrev
                        ? Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.22)
                        : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "\uf048"
                        color: mediaHost.surfaceText
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: prevMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: parent.canPrev ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            mediaHost.interacted()
                            if (mediaHost.activePlayer && mediaHost.activePlayer.canGoPrevious) {
                                mediaHost.activePlayer.previous()
                            }
                        }
                    }
                }

                Rectangle {
                    readonly property bool canToggle: mediaHost.activePlayer !== null && mediaHost.activePlayer.canTogglePlaying
                    implicitWidth: 36
                    implicitHeight: 36
                    radius: 18
                    opacity: canToggle ? 1.0 : 0.50
                    color: Qt.rgba(
                        mediaHost.primary.r,
                        mediaHost.primary.g,
                        mediaHost.primary.b,
                        playMa.containsMouse ? 0.44 : 0.30
                    )
                    border.width: 1
                    border.color: Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.72)

                    Text {
                        anchors.centerIn: parent
                        text: mediaHost.isPlaying ? "\uf04c" : "\uf04b"
                        color: mediaHost.surfaceText
                        font.pixelSize: 13
                    }

                    MouseArea {
                        id: playMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: parent.canToggle ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            mediaHost.interacted()
                            if (mediaHost.activePlayer && mediaHost.activePlayer.canTogglePlaying) {
                                mediaHost.activePlayer.togglePlaying()
                            }
                        }
                    }
                }

                Rectangle {
                    readonly property bool canNext: mediaHost.activePlayer !== null && mediaHost.activePlayer.canGoNext
                    implicitWidth: 30
                    implicitHeight: 30
                    radius: 15
                    opacity: canNext ? 1.0 : 0.42
                    color: nextMa.containsMouse && canNext
                        ? Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.22)
                        : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "\uf051"
                        color: mediaHost.surfaceText
                        font.pixelSize: 11
                    }

                    MouseArea {
                        id: nextMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: parent.canNext ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            mediaHost.interacted()
                            if (mediaHost.activePlayer && mediaHost.activePlayer.canGoNext) {
                                mediaHost.activePlayer.next()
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
            color: Qt.rgba(mediaHost.primary.r, mediaHost.primary.g, mediaHost.primary.b, 0.14)

            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: Math.round(parent.width * mediaHost.progressRatio)
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: mediaHost.primary }
                    GradientStop { position: 1.0; color: mediaHost.secondary }
                }
            }
        }
    }
}
