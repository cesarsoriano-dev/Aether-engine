pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import "../bridge"

Item {
    id: silhouetteRoot

    property string silhouetteStyle: "prism"
    property real pulseScale: 1.0

    readonly property bool isVisibleSilhouette: {
        const s = String(silhouetteRoot.silhouetteStyle || "none").trim().toLowerCase()
        return s === "scallop" || s === "seal" || s === "prism" || s === "pixel_bubble"
    }
    readonly property int contentInsetX: {
        const s = String(silhouetteRoot.silhouetteStyle || "none").trim().toLowerCase()
        if (s === "prism" || s === "seal") return 34
        if (s === "scallop" || s === "pixel_bubble") return 26
        return 12
    }
    readonly property int contentInsetY: {
        const s = String(silhouetteRoot.silhouetteStyle || "none").trim().toLowerCase()
        if (s === "prism" || s === "seal" || s === "scallop" || s === "pixel_bubble") return 18
        return 12
    }
    readonly property bool bypassPulse: AetherBridge.ecoMode
        || String(AetherBridge.motionPreference || "") === "reduce"
        || AetherBridge.effectiveMotionMs <= 0

    function pulse() {
        pulseAnim.stop()
        if (!silhouetteRoot.isVisibleSilhouette || silhouetteRoot.bypassPulse) {
            silhouetteRoot.pulseScale = 1.0
            return
        }
        pulseAnim.restart()
    }

    visible: silhouetteRoot.isVisibleSilhouette
    scale: silhouetteRoot.pulseScale
    transformOrigin: Item.Center

    SequentialAnimation {
        id: pulseAnim
        loops: 1

        NumberAnimation {
            target: silhouetteRoot
            property: "pulseScale"
            from: 1.0
            to: 1.024
            duration: 110
            easing.type: Easing.OutQuad
        }
        NumberAnimation {
            target: silhouetteRoot
            property: "pulseScale"
            from: 1.024
            to: 1.0
            duration: 130
            easing.type: Easing.InOutQuad
        }
    }

    readonly property string activeSvgPath: {
        const s = String(silhouetteRoot.silhouetteStyle || "prism").trim().toLowerCase()
        if (s === "scallop") {
            return "M 22,12 Q 36,2 50,10 Q 64,2 78,10 Q 92,2 106,10 Q 120,2 134,10 Q 148,2 162,10 Q 176,2 190,10 Q 204,2 218,10 Q 232,2 246,10 Q 260,4 268,18 Q 278,34 268,50 Q 278,66 268,82 Q 276,98 260,104 Q 246,112 232,104 Q 218,112 204,104 Q 190,112 176,104 Q 162,112 148,104 Q 134,112 120,104 Q 106,112 92,104 Q 78,112 64,104 Q 50,112 36,104 Q 22,112 12,96 Q 2,80 12,64 Q 2,48 12,32 Q 4,18 22,12 Z"
        }
        if (s === "seal") {
            return "M 32,8 L 244,8 L 268,30 L 268,84 L 244,106 L 32,106 L 8,84 L 8,30 Z"
        }
        if (s === "pixel_bubble") {
            return "M 16,6 L 260,6 L 260,14 L 268,14 L 268,22 L 274,22 L 274,92 L 268,92 L 268,100 L 260,100 L 260,108 L 16,108 L 16,100 L 8,100 L 8,92 L 2,92 L 2,22 L 8,22 L 8,14 L 16,14 Z"
        }
        return "M 24,4 L 260,4 L 274,24 L 254,110 L 16,110 L 2,90 Z"
    }

    Shape {
        id: silhouetteShape
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        asynchronous: false

        transform: Scale {
            xScale: silhouetteShape.width > 0 ? silhouetteShape.width / 276.0 : 1.0
            yScale: silhouetteShape.height > 0 ? silhouetteShape.height / 114.0 : 1.0
        }

        ShapePath {
            strokeWidth: silhouetteRoot.silhouetteStyle === "pixel_bubble" ? 2.5 : 1.6
            strokeColor: Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.52)
            fillGradient: LinearGradient {
                x1: 0
                y1: 0
                x2: 276
                y2: 114
                GradientStop {
                    position: 0.0
                    color: Qt.rgba(AetherBridge.surfaceContainer.r, AetherBridge.surfaceContainer.g, AetherBridge.surfaceContainer.b, 0.78)
                }
                GradientStop {
                    position: 0.6
                    color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.68)
                }
                GradientStop {
                    position: 1.0
                    color: Qt.rgba(AetherBridge.secondary.r, AetherBridge.secondary.g, AetherBridge.secondary.b, 0.18)
                }
            }

            PathSvg {
                path: silhouetteRoot.activeSvgPath
            }
        }
    }
}
