pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"

Rectangle {
    id: card

    property string iconName: ""
    property string title: ""
    property string countLabel: ""
    property int count: 0
    property bool selected: false
    property bool disabled: false
    property color accentColor: AetherBridge.primary
    property color accentNextColor: AetherBridge.secondary

    signal activated()
    signal hovered()

    radius: Math.max(14, Math.min(18, AetherBridge.geometryRounding))
    opacity: card.disabled ? 0.56 : 1.0
    color: card.selected
        ? AetherBridge.primarySubtle
        : (cardMouse.containsMouse ? AetherBridge.glassSurfaceTop : AetherBridge.glassPillBg)
    border.width: card.selected ? 1.5 : 1
    border.color: card.selected
        ? card.accentColor
        : (cardMouse.containsMouse ? AetherBridge.outline : Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.72))

    Behavior on color {
        enabled: AetherBridge.effectiveMotionMs > 0
        ColorAnimation { duration: AetherBridge.effectiveMotionMs }
    }

    Rectangle {
        anchors.fill: parent
        radius: card.radius
        opacity: card.selected ? 0.24 : (cardMouse.containsMouse ? 0.14 : 0.0)
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: card.accentColor }
            GradientStop { position: 1.0; color: card.accentNextColor }
        }

        Behavior on opacity {
            enabled: AetherBridge.effectiveMotionMs > 0
            NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            Rectangle {
                implicitWidth: 44
                implicitHeight: 44
                radius: 12
                color: Qt.rgba(card.accentColor.r, card.accentColor.g, card.accentColor.b, AetherBridge.themeMode === "light" ? 0.16 : 0.22)
                border.width: 1
                border.color: Qt.rgba(card.accentColor.r, card.accentColor.g, card.accentColor.b, 0.40)

                Text {
                    anchors.centerIn: parent
                    text: card.iconName
                    color: card.selected ? card.accentColor : AetherBridge.onSurface
                    font.pixelSize: 18
                }
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                implicitWidth: Math.max(28, countText.implicitWidth + 12)
                implicitHeight: 22
                radius: 11
                color: card.selected ? AetherBridge.glassSurfaceTop : AetherBridge.glassPopoverTop
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: countText
                    anchors.centerIn: parent
                    text: String(Math.max(0, card.count))
                    color: card.selected ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                }
            }
        }

        Item { Layout.fillHeight: true }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Text {
                Layout.fillWidth: true
                text: card.title
                color: AetherBridge.onSurface
                font.pixelSize: 15
                font.bold: true
                elide: Text.ElideRight
            }

            Text {
                Layout.fillWidth: true
                text: card.countLabel
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                elide: Text.ElideRight
            }
        }
    }

    MouseArea {
        id: cardMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: card.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor
        onEntered: card.hovered()
        onClicked: card.activated()
    }
}
