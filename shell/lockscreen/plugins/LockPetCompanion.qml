pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Window

Item {
    id: petRoot

    signal interacted()

    required property string assetUrl
    required property color primary
    required property int effectiveMotionMs
    required property bool isPixelArt
    property bool idleFrozen: false

    readonly property real dpr: Math.max(1.0, Number(Screen.devicePixelRatio || 1.0))
    readonly property bool allowAnimation: petRoot.effectiveMotionMs > 0 && !petRoot.idleFrozen

    visible: petRoot.assetUrl.length > 0
    implicitWidth: 112
    implicitHeight: 112

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 2
        width: 82
        height: 18
        radius: 9
        color: Qt.rgba(petRoot.primary.r, petRoot.primary.g, petRoot.primary.b, petMa.containsMouse ? 0.26 : 0.14)
    }

    Item {
        id: spriteContainer
        anchors.fill: parent
        scale: petMa.containsMouse ? 1.06 : 1.0
        transformOrigin: Item.Bottom

        Behavior on scale {
            enabled: petRoot.effectiveMotionMs > 0
            NumberAnimation {
                duration: 160
                easing.type: Easing.OutCubic
            }
        }

        AnimatedImage {
            id: petSprite
            anchors.fill: parent
            source: petRoot.assetUrl
            playing: petRoot.visible && petRoot.allowAnimation && status === Image.Ready
            asynchronous: true
            cache: false
            smooth: !petRoot.isPixelArt
            fillMode: Image.PreserveAspectFit
            verticalAlignment: Image.AlignBottom
            sourceSize.width: Math.max(1, Math.ceil(petRoot.implicitWidth * petRoot.dpr))
            sourceSize.height: Math.max(1, Math.ceil(petRoot.implicitHeight * petRoot.dpr))
        }

        SequentialAnimation {
            id: hopAnim
            NumberAnimation {
                target: spriteContainer
                property: "y"
                to: -10
                duration: 110
                easing.type: Easing.OutQuad
            }
            NumberAnimation {
                target: spriteContainer
                property: "y"
                to: 0
                duration: 150
                easing.type: Easing.InQuad
            }
        }
    }

    MouseArea {
        id: petMa
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            petRoot.interacted()
            if (petRoot.effectiveMotionMs > 0) {
                hopAnim.restart()
            }
        }
    }

    Component.onDestruction: {
        petSprite.playing = false
        petSprite.source = ""
    }
}
