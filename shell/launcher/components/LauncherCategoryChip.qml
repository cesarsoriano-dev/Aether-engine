pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"

Rectangle {
    id: chip

    property string icon: ""
    property string label: ""
    property int count: -1
    property bool selected: false
    property bool showIndicator: true
    property color accentColor: AetherBridge.primary
    property color accentNextColor: AetherBridge.secondary

    signal activated()

    activeFocusOnTab: true
    implicitHeight: 33
    radius: 10
    color: "transparent"

    Keys.onReturnPressed: chip.activated()
    Keys.onEnterPressed: chip.activated()
    Keys.onSpacePressed: chip.activated()

    Rectangle {
        anchors.fill: parent
        radius: chip.radius
        opacity: chip.selected ? 1.0 : (chipMouse.containsMouse || chip.activeFocus ? 0.45 : 0.0)
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop {
                position: 0.0
                color: Qt.rgba(chip.accentColor.r, chip.accentColor.g, chip.accentColor.b, 0.30)
            }
            GradientStop {
                position: 0.72
                color: Qt.rgba(chip.accentNextColor.r, chip.accentNextColor.g, chip.accentNextColor.b, 0.12)
            }
            GradientStop { position: 1.0; color: "transparent" }
        }

        Behavior on opacity {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs }
        }
    }

    Rectangle {
        visible: chip.showIndicator
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        width: 3
        height: chip.selected ? 20 : 0
        radius: 2
        color: chip.accentColor

        Behavior on height {
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 11
        anchors.rightMargin: 8
        spacing: 8

        Text {
            visible: chip.icon.length > 0
            text: chip.icon
            color: chip.selected
                ? chip.accentColor
                : (AetherBridge.isHybridPalette
                    ? Qt.rgba(chip.accentColor.r, chip.accentColor.g, chip.accentColor.b, 0.85)
                    : AetherBridge.onSurfaceMuted)
            font.pixelSize: 13
            Layout.preferredWidth: 18
            horizontalAlignment: Text.AlignHCenter
        }

        Text {
            Layout.fillWidth: true
            text: chip.label
            color: chip.selected ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
            font.pixelSize: 12
            font.bold: chip.selected
            elide: Text.ElideRight
        }

        Rectangle {
            visible: chip.count >= 0
            implicitWidth: Math.max(24, countLabel.implicitWidth + 10)
            implicitHeight: 19
            radius: 9.5
            color: chip.selected ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
            border.width: chip.selected ? 1 : 0
            border.color: AetherBridge.outline

            Text {
                id: countLabel
                anchors.centerIn: parent
                text: String(Math.max(0, chip.count))
                color: chip.selected ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: chip.selected
                font.features: ({ "tnum": 1 })
            }
        }
    }

    MouseArea {
        id: chipMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: chip.activated()
    }
}
