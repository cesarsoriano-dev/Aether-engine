pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import "../bridge"

// Geometric vector Aether "A" emblem tinted dynamically with AetherBridge.primary.
// Static Shape paths guarantee crisp HiDPI rendering at 0 FPS idle.
Item {
    id: logo

    property int size: 28
    property bool showHalo: true
    property color tintColor: AetherBridge.primary

    implicitWidth: size
    implicitHeight: size

    Rectangle {
        visible: logo.showHalo
        anchors.fill: parent
        radius: Math.max(6, Math.round(logo.size * 0.30))
        color: AetherBridge.primarySubtle
        border.width: 1
        border.color: AetherBridge.outline

        // Subtle inner top specular line.
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 3
            anchors.rightMargin: 3
            anchors.topMargin: 1
            height: 1
            color: AetherBridge.specularHighlight
        }
    }

    Shape {
        id: vectorMark
        anchors.centerIn: parent
        width: logo.size * 0.62
        height: logo.size * 0.62
        antialiasing: true
        preferredRendererType: Shape.CurveRenderer

        // Outer geometric apex of the Aether "A".
        ShapePath {
            strokeWidth: Math.max(1.8, logo.size * 0.085)
            strokeColor: logo.tintColor
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            startX: vectorMark.width * 0.14
            startY: vectorMark.height * 0.88
            PathLine { x: vectorMark.width * 0.50; y: vectorMark.height * 0.10 }
            PathLine { x: vectorMark.width * 0.86; y: vectorMark.height * 0.88 }
        }

        // Floating geometric crossbar / orbital chevron.
        ShapePath {
            strokeWidth: Math.max(1.6, logo.size * 0.075)
            strokeColor: AetherBridge.onSurface
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            startX: vectorMark.width * 0.30
            startY: vectorMark.height * 0.64
            PathLine { x: vectorMark.width * 0.50; y: vectorMark.height * 0.54 }
            PathLine { x: vectorMark.width * 0.70; y: vectorMark.height * 0.64 }
        }
    }
}
