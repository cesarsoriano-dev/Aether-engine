pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import "../bridge"

Item {
    id: silhouetteRoot

    property string silhouetteStyle: "prism"
    property real pulseScale: 1.0
    property real pulseGlow: 0.0

    readonly property string normalizedStyle: String(silhouetteRoot.silhouetteStyle || "none").trim().toLowerCase()
    readonly property bool isVisibleSilhouette: silhouetteRoot.normalizedStyle === "scallop"
        || silhouetteRoot.normalizedStyle === "seal"
        || silhouetteRoot.normalizedStyle === "prism"
        || silhouetteRoot.normalizedStyle === "pixel_bubble"
    readonly property int contentInsetX: {
        const s = silhouetteRoot.normalizedStyle
        if (s === "prism" || s === "seal") return 34
        if (s === "scallop" || s === "pixel_bubble") return 26
        return 12
    }
    readonly property int contentInsetY: {
        const s = silhouetteRoot.normalizedStyle
        if (s === "prism" || s === "seal" || s === "scallop" || s === "pixel_bubble") return 18
        return 12
    }
    readonly property bool bypassPulse: AetherBridge.ecoMode
        || String(AetherBridge.motionPreference || "") === "reduce"
        || AetherBridge.effectiveMotionMs <= 0
        || AetherBridge.edition.isCrispInstantMotion
    readonly property bool isLightMode: AetherBridge.themeMode === "light"
    readonly property bool isPixelBubble: silhouetteRoot.normalizedStyle === "pixel_bubble"
    readonly property real baseStrokeAlpha: silhouetteRoot.isLightMode ? 0.62 : 0.56
    readonly property real activeStrokeAlpha: Math.min(0.96, silhouetteRoot.baseStrokeAlpha + silhouetteRoot.pulseGlow * 0.28)
    readonly property color resolvedAccent: AetherBridge.theme.safeAccent

    function resetPulse() {
        pulseAnim.stop()
        silhouetteRoot.pulseScale = 1.0
        silhouetteRoot.pulseGlow = 0.0
    }

    function pulse() {
        silhouetteRoot.resetPulse()
        if (!silhouetteRoot.isVisibleSilhouette || silhouetteRoot.bypassPulse) {
            return
        }
        pulseAnim.restart()
    }

    onBypassPulseChanged: {
        if (silhouetteRoot.bypassPulse) {
            silhouetteRoot.resetPulse()
        }
    }

    Component.onDestruction: silhouetteRoot.resetPulse()

    visible: silhouetteRoot.isVisibleSilhouette
    scale: silhouetteRoot.pulseScale
    transformOrigin: Item.Center

    SequentialAnimation {
        id: pulseAnim
        loops: 1

        ParallelAnimation {
            NumberAnimation {
                target: silhouetteRoot
                property: "pulseScale"
                from: 1.0
                to: 1.035
                duration: 110
                easing.type: Easing.OutQuad
            }
            NumberAnimation {
                target: silhouetteRoot
                property: "pulseGlow"
                from: 0.0
                to: 1.0
                duration: 110
                easing.type: Easing.OutQuad
            }
        }
        ParallelAnimation {
            NumberAnimation {
                target: silhouetteRoot
                property: "pulseScale"
                from: 1.035
                to: 1.0
                duration: 130
                easing.type: Easing.InOutQuad
            }
            NumberAnimation {
                target: silhouetteRoot
                property: "pulseGlow"
                from: 1.0
                to: 0.0
                duration: 130
                easing.type: Easing.InOutQuad
            }
        }
        onStopped: {
            silhouetteRoot.pulseScale = 1.0
            silhouetteRoot.pulseGlow = 0.0
        }
    }

    readonly property string activeSvgPath: {
        const s = silhouetteRoot.normalizedStyle
        if (s === "scallop") {
            return "M 22,12 Q 36,2 50,10 Q 64,2 78,10 Q 92,2 106,10 Q 120,2 134,10 Q 148,2 162,10 Q 176,2 190,10 Q 204,2 218,10 Q 232,2 246,10 Q 260,4 268,18 Q 278,34 268,50 Q 278,66 268,82 Q 276,98 260,104 Q 246,112 232,104 Q 218,112 204,104 Q 190,112 176,104 Q 162,112 148,104 Q 134,112 120,104 Q 106,112 92,104 Q 78,112 64,104 Q 50,112 36,104 Q 22,112 12,96 Q 2,80 12,64 Q 2,48 12,32 Q 4,18 22,12 Z"
        }
        if (s === "seal") {
            return "M 32,8 L 244,8 L 268,30 L 268,84 L 244,106 L 32,106 L 8,84 L 8,30 Z"
        }
        if (s === "pixel_bubble") {
            return "M 16,6 L 260,6 L 260,14 L 268,14 L 268,22 L 274,22 L 274,84 L 268,84 L 268,92 L 260,92 L 260,100 L 58,100 L 50,100 L 50,106 L 42,106 L 42,112 L 34,112 L 34,100 L 16,100 L 16,92 L 8,92 L 8,84 L 2,84 L 2,22 L 8,22 L 8,14 L 16,14 Z"
        }
        return "M 24,4 L 260,4 L 274,24 L 254,110 L 16,110 L 2,90 Z"
    }
    readonly property string innerAccentSvgPath: {
        const s = silhouetteRoot.normalizedStyle
        if (s === "seal") {
            return "M 38,16 L 238,16 L 260,36 L 260,78 L 238,98 L 38,98 L 16,78 L 16,36 Z"
        }
        if (s === "prism") {
            return "M 34,14 L 252,14 L 262,28 M 14,84 L 24,98 L 246,98"
        }
        return ""
    }

    Shape {
        id: silhouetteShape
        anchors.fill: parent
        preferredRendererType: silhouetteRoot.isPixelBubble ? Shape.GeometryRenderer : Shape.CurveRenderer
        antialiasing: !silhouetteRoot.isPixelBubble
        asynchronous: false

        transform: Scale {
            xScale: silhouetteShape.width > 0 ? silhouetteShape.width / 276.0 : 1.0
            yScale: silhouetteShape.height > 0 ? silhouetteShape.height / 114.0 : 1.0
        }

        ShapePath {
            strokeWidth: silhouetteRoot.isPixelBubble ? 2.5 : 1.6
            strokeColor: Qt.rgba(
                silhouetteRoot.resolvedAccent.r,
                silhouetteRoot.resolvedAccent.g,
                silhouetteRoot.resolvedAccent.b,
                silhouetteRoot.activeStrokeAlpha
            )
            fillGradient: LinearGradient {
                x1: 0
                y1: 0
                x2: 276
                y2: 114
                GradientStop {
                    position: 0.0
                    color: Qt.rgba(
                        AetherBridge.surfaceContainer.r,
                        AetherBridge.surfaceContainer.g,
                        AetherBridge.surfaceContainer.b,
                        silhouetteRoot.isLightMode ? 0.88 : 0.80
                    )
                }
                GradientStop {
                    position: 0.6
                    color: Qt.rgba(
                        AetherBridge.surfaceColor.r,
                        AetherBridge.surfaceColor.g,
                        AetherBridge.surfaceColor.b,
                        silhouetteRoot.isLightMode ? 0.80 : 0.72
                    )
                }
                GradientStop {
                    position: 1.0
                    color: Qt.rgba(
                        AetherBridge.secondary.r,
                        AetherBridge.secondary.g,
                        AetherBridge.secondary.b,
                        silhouetteRoot.isLightMode ? 0.22 : 0.20
                    )
                }
            }

            PathSvg {
                path: silhouetteRoot.activeSvgPath
            }
        }

        ShapePath {
            strokeWidth: 1.0
            strokeColor: silhouetteRoot.innerAccentSvgPath.length > 0
                ? Qt.rgba(
                    silhouetteRoot.resolvedAccent.r,
                    silhouetteRoot.resolvedAccent.g,
                    silhouetteRoot.resolvedAccent.b,
                    silhouetteRoot.isLightMode ? 0.34 : 0.28
                )
                : "transparent"
            fillColor: "transparent"

            PathSvg {
                path: silhouetteRoot.innerAccentSvgPath
            }
        }
    }
}
