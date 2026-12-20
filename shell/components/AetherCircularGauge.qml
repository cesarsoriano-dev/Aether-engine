pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import "../bridge"

// Lightweight GPU-friendly circular vector gauge using QtQuick.Shapes (0 FPS at rest).
Item {
    id: gauge

    property real value: 0
    property real maxValue: 100
    property string label: ""
    property string displayValue: Math.round(value) + "%"
    property color accentColor: AetherBridge.primary
    property int ringSize: 56

    readonly property real normalized: Math.max(0.0, Math.min(1.0, maxValue > 0 ? (value / maxValue) : 0.0))
    readonly property real sweepDegrees: Math.max(4, normalized * 360.0)

    implicitWidth: ringSize + 8
    implicitHeight: ringSize + 18

    Item {
        id: ringBox
        anchors.top: parent.top
        anchors.horizontalCenter: parent.horizontalCenter
        width: gauge.ringSize
        height: gauge.ringSize

        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer

            // Subtle background track ring.
            ShapePath {
                fillColor: "transparent"
                strokeColor: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.35)
                strokeWidth: 5
                capStyle: ShapePath.RoundCap

                PathAngleArc {
                    centerX: ringBox.width / 2
                    centerY: ringBox.height / 2
                    radiusX: (ringBox.width / 2) - 4
                    radiusY: (ringBox.height / 2) - 4
                    startAngle: -90
                    sweepAngle: 360
                }
            }

            // Active progress arc.
            ShapePath {
                fillColor: "transparent"
                strokeColor: gauge.accentColor
                strokeWidth: 5
                capStyle: ShapePath.RoundCap

                PathAngleArc {
                    centerX: ringBox.width / 2
                    centerY: ringBox.height / 2
                    radiusX: (ringBox.width / 2) - 4
                    radiusY: (ringBox.height / 2) - 4
                    startAngle: -90
                    sweepAngle: gauge.sweepDegrees
                }
            }
        }

        Text {
            anchors.centerIn: parent
            text: gauge.displayValue
            color: AetherBridge.onSurface
            font.pixelSize: 11
            font.bold: true
            font.features: ({ "tnum": 1 })
        }
    }

    Text {
        anchors.top: ringBox.bottom
        anchors.topMargin: 3
        anchors.horizontalCenter: parent.horizontalCenter
        text: gauge.label
        color: AetherBridge.onSurfaceMuted
        font.pixelSize: 9
        font.bold: true
    }
}
