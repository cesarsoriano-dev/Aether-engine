pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import "../bridge"
import "../bridge/OklchTransition.js" as Oklch
import "MotionCurveMath.js" as MotionMath
import "../components"

Window {
    id: studioWindow

    signal closeRequested()

    property int roundingValue: 16
    property int borderSizeValue: 2
    property int gapsInValue: 6
    property int gapsOutValue: 12
    property int blurSizeValue: 8
    property int blurPassesValue: 3
    property real oklchHueValue: 145.0
    property int multiAccentCount: Math.max(2, Math.min(12, AetherBridge.accentPalette.length >= 2 ? AetherBridge.accentPalette.length : 4))
    property bool lockPreviewVisible: false
    property bool apcaBaseValid: true
    property bool apcaSyntaxValid: true
    property string motionMode: "bezier"
    property real bezierX1: 0.22
    property real bezierY1: 1.0
    property real bezierX2: 0.36
    property real bezierY2: 1.0
    property real springStiffness: 280.0
    property real springDamping: 24.0
    property real springMass: 1.0
    property int motionDurationMs: 420
    property real motionPreviewPhase: 0.0
    property bool motionDirty: false

    readonly property real motionPreviewValue: MotionMath.evaluateMotion(
        studioWindow.motionMode,
        studioWindow.bezierX1,
        studioWindow.bezierY1,
        studioWindow.bezierX2,
        studioWindow.bezierY2,
        studioWindow.springStiffness,
        studioWindow.springDamping,
        studioWindow.springMass,
        studioWindow.motionDurationMs,
        studioWindow.motionPreviewPhase
    )

    readonly property var studioAccentColors: {
        const count = Math.max(2, Math.min(12, studioWindow.multiAccentCount))
        const baseL = AetherBridge.themeMode === "light" ? 0.45 : 0.72
        const list = []
        for (let i = 0; i < count; i++) {
            const hue = (studioWindow.oklchHueValue + (i * (360.0 / count))) % 360.0
            const rgb = Oklch.oklchToRgb(baseL, 0.14, hue)
            list.push(Qt.rgba(rgb.r, rgb.g, rgb.b, 1.0))
        }
        return list
    }

    width: 680
    height: lockPreviewVisible ? 860 : 780
    visible: true
    title: "Aether Theme Studio"
    color: AetherBridge.surfaceColor

    function hydrateStudioMotion(m) {
        if (!m) return
        studioWindow.motionMode = String(m.mode || "bezier")
        studioWindow.bezierX1 = Number(m.x1_milli !== undefined ? m.x1_milli : 220) / 1000.0
        studioWindow.bezierY1 = Number(m.y1_milli !== undefined ? m.y1_milli : 1000) / 1000.0
        studioWindow.bezierX2 = Number(m.x2_milli !== undefined ? m.x2_milli : 360) / 1000.0
        studioWindow.bezierY2 = Number(m.y2_milli !== undefined ? m.y2_milli : 1000) / 1000.0
        studioWindow.springStiffness = Number(m.stiffness_tenths !== undefined ? m.stiffness_tenths : 2800) / 10.0
        studioWindow.springDamping = Number(m.damping_tenths !== undefined ? m.damping_tenths : 240) / 10.0
        studioWindow.springMass = Number(m.mass_tenths !== undefined ? m.mass_tenths : 10) / 10.0
        studioWindow.motionDurationMs = Number(m.duration_ms !== undefined ? m.duration_ms : 420)
        studioWindow.motionDirty = false
    }

    function applyStudioMotionExplicit() {
        AetherBridge.requestApplyStudioMotion({
            mode: studioWindow.motionMode,
            x1_milli: Math.round(studioWindow.bezierX1 * 1000.0),
            y1_milli: Math.round(studioWindow.bezierY1 * 1000.0),
            x2_milli: Math.round(studioWindow.bezierX2 * 1000.0),
            y2_milli: Math.round(studioWindow.bezierY2 * 1000.0),
            stiffness_tenths: Math.round(studioWindow.springStiffness * 10.0),
            damping_tenths: Math.round(studioWindow.springDamping * 10.0),
            mass_tenths: Math.round(studioWindow.springMass * 10.0),
            duration_ms: Math.round(studioWindow.motionDurationMs)
        })
        studioWindow.motionDirty = false
    }

    function triggerMotionPreview() {
        if (!studioWindow.visible) return
        motionPreviewAnim.restart()
    }

    Component.onCompleted: {
        studioWindow.hydrateStudioMotion(AetherBridge.studioMotion)
        AetherBridge.requestGetStudioMotion()
    }

    Connections {
        target: AetherBridge
        function onStudioMotionChanged() {
            if (!studioWindow.motionDirty) {
                studioWindow.hydrateStudioMotion(AetherBridge.studioMotion)
            }
        }
    }

    onVisibleChanged: {
        if (!studioWindow.visible) {
            motionPreviewAnim.stop()
            studioWindow.motionPreviewPhase = 0.0
        }
    }

    onClosing: {
        motionPreviewAnim.stop()
        studioWindow.motionPreviewPhase = 0.0
        studioWindow.releaseResources()
        studioWindow.closeRequested()
    }

    Component.onDestruction: {
        motionPreviewAnim.stop()
    }

    NumberAnimation {
        id: motionPreviewAnim
        target: studioWindow
        property: "motionPreviewPhase"
        from: 0.0
        to: 1.0
        duration: Math.max(50, Math.min(3000, studioWindow.motionDurationMs))
        easing.type: Easing.Linear
        running: false
    }

    function scheduleCompositorGeometrySync() {
        if (!geometryThrottleTimer.running) {
            geometryThrottleTimer.start()
        }
    }

    Timer {
        id: geometryThrottleTimer
        interval: 33
        repeat: false
        running: false
        onTriggered: AetherBridge.sendCommand({ type: "ping" })
    }

    ColumnLayout {
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        anchors.margins: 18
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            AetherLogo { size: 30 }

            Text {
                text: "Theme Studio — " + AetherBridge.activeTheme
                color: AetherBridge.onSurface
                font.pixelSize: 17
                font.bold: true
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                implicitWidth: 178
                implicitHeight: 28
                radius: 14
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: studioWindow.apcaBaseValid && studioWindow.apcaSyntaxValid
                    ? AetherBridge.primary
                    : AetherBridge.dangerColor

                Text {
                    anchors.centerIn: parent
                    text: "APCA |Lc|>=75 / >=60 OK"
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 78
            cardRadius: studioWindow.roundingValue
            ambientImageSource: AetherBridge.activeWallpaperThumb
            ambientOpacity: 0.40

            Text {
                anchors.centerIn: parent
                text: "Rounding " + studioWindow.roundingValue
                    + "px  ·  Border " + studioWindow.borderSizeValue
                    + "px  ·  Gaps " + studioWindow.gapsInValue + "/" + studioWindow.gapsOutValue
                color: AetherBridge.onSurface
                font.pixelSize: 13
                font.bold: true
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 86
            padding: 10

            ColumnLayout {
                anchors.fill: parent
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: AetherI18n.t("studio_multi_accent_title") + " (" + studioWindow.multiAccentCount + "/12)"
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Item { Layout.fillWidth: true }

                    AetherButton {
                        text: "-"
                        enabled: studioWindow.multiAccentCount > 2
                        onClicked: studioWindow.multiAccentCount = Math.max(2, studioWindow.multiAccentCount - 1)
                    }

                    AetherButton {
                        text: "+"
                        enabled: studioWindow.multiAccentCount < 12
                        onClicked: studioWindow.multiAccentCount = Math.min(12, studioWindow.multiAccentCount + 1)
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: studioWindow.studioAccentColors

                        delegate: Rectangle {
                            id: accentSwatch
                            required property color modelData
                            required property int index
                            Layout.fillWidth: true
                            implicitHeight: 24
                            radius: Math.min(8, studioWindow.roundingValue)
                            color: accentSwatch.modelData
                            border.width: 1
                            border.color: AetherBridge.outline
                        }
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 204

            GridLayout {
                anchors.fill: parent
                columns: 2
                rowSpacing: 8
                columnSpacing: 14

                Text { text: "Rounding (" + studioWindow.roundingValue + "px)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 32; stepSize: 1
                    value: studioWindow.roundingValue
                    onMoved: function (v) {
                        studioWindow.roundingValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "Border Size (" + studioWindow.borderSizeValue + "px)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 8; stepSize: 1
                    value: studioWindow.borderSizeValue
                    onMoved: function (v) {
                        studioWindow.borderSizeValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "Gaps In (" + studioWindow.gapsInValue + "px)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 24; stepSize: 1
                    value: studioWindow.gapsInValue
                    onMoved: function (v) {
                        studioWindow.gapsInValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "Blur Size (" + studioWindow.blurSizeValue + ")"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 16; stepSize: 1
                    value: studioWindow.blurSizeValue
                    onMoved: function (v) {
                        studioWindow.blurSizeValue = Math.round(v)
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }

                Text { text: "OKLCH Hue (" + Math.round(studioWindow.oklchHueValue) + "°)"; color: AetherBridge.onSurface; font.pixelSize: 12 }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 0; to: 360; stepSize: 1
                    value: studioWindow.oklchHueValue
                    onMoved: function (v) {
                        studioWindow.oklchHueValue = v
                        studioWindow.scheduleCompositorGeometrySync()
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 204
            padding: 10

            ColumnLayout {
                anchors.fill: parent
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: AetherI18n.t("studio_motion_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Item { Layout.fillWidth: true }

                    AetherButton {
                        text: AetherI18n.t("studio_motion_bezier")
                        active: studioWindow.motionMode === "bezier"
                        implicitHeight: 24
                        onClicked: {
                            studioWindow.motionMode = "bezier"
                            studioWindow.motionDirty = true
                        }
                    }

                    AetherButton {
                        text: AetherI18n.t("studio_motion_spring")
                        active: studioWindow.motionMode === "spring"
                        implicitHeight: 24
                        onClicked: {
                            studioWindow.motionMode = "spring"
                            studioWindow.motionDirty = true
                        }
                    }

                    AetherButton {
                        text: AetherI18n.t("studio_motion_preview")
                        implicitHeight: 24
                        onClicked: studioWindow.triggerMotionPreview()
                    }

                    AetherButton {
                        text: AetherI18n.t("studio_motion_apply")
                        variant: "primary"
                        implicitHeight: 24
                        enabledState: studioWindow.motionDirty
                        onClicked: studioWindow.applyStudioMotionExplicit()
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    Rectangle {
                        id: curveBox
                        Layout.preferredWidth: 210
                        implicitHeight: 84
                        radius: 8
                        color: AetherBridge.surfaceContainer
                        border.width: 1
                        border.color: AetherBridge.outline
                        clip: true

                        Shape {
                            anchors.fill: parent
                            preferredRendererType: Shape.CurveRenderer

                            ShapePath {
                                strokeWidth: 2
                                strokeColor: AetherBridge.primary
                                fillColor: "transparent"

                                PathSvg {
                                    path: MotionMath.buildCurveSvgPath(
                                        studioWindow.motionMode,
                                        studioWindow.bezierX1,
                                        studioWindow.bezierY1,
                                        studioWindow.bezierX2,
                                        studioWindow.bezierY2,
                                        studioWindow.springStiffness,
                                        studioWindow.springDamping,
                                        studioWindow.springMass,
                                        studioWindow.motionDurationMs,
                                        curveBox.width,
                                        curveBox.height
                                    )
                                }
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: studioWindow.triggerMotionPreview()
                        }
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        visible: studioWindow.motionMode === "bezier"
                        columns: 2
                        rowSpacing: 4
                        columnSpacing: 8

                        Text { text: "X1 " + studioWindow.bezierX1.toFixed(2); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: 0.0; to: 1.0; stepSize: 0.01
                            value: studioWindow.bezierX1
                            onMoved: function (v) { studioWindow.bezierX1 = v; studioWindow.motionDirty = true }
                        }

                        Text { text: "Y1 " + studioWindow.bezierY1.toFixed(2); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: -1.0; to: 2.0; stepSize: 0.05
                            value: studioWindow.bezierY1
                            onMoved: function (v) { studioWindow.bezierY1 = v; studioWindow.motionDirty = true }
                        }

                        Text { text: "X2 " + studioWindow.bezierX2.toFixed(2); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: 0.0; to: 1.0; stepSize: 0.01
                            value: studioWindow.bezierX2
                            onMoved: function (v) { studioWindow.bezierX2 = v; studioWindow.motionDirty = true }
                        }

                        Text { text: "Y2 " + studioWindow.bezierY2.toFixed(2); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: -1.0; to: 2.0; stepSize: 0.05
                            value: studioWindow.bezierY2
                            onMoved: function (v) { studioWindow.bezierY2 = v; studioWindow.motionDirty = true }
                        }
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        visible: studioWindow.motionMode === "spring"
                        columns: 2
                        rowSpacing: 4
                        columnSpacing: 8

                        Text { text: AetherI18n.t("studio_motion_stiffness") + " " + Math.round(studioWindow.springStiffness); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: 1.0; to: 1000.0; stepSize: 5.0
                            value: studioWindow.springStiffness
                            onMoved: function (v) { studioWindow.springStiffness = v; studioWindow.motionDirty = true }
                        }

                        Text { text: AetherI18n.t("studio_motion_damping") + " " + Math.round(studioWindow.springDamping); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: 1.0; to: 100.0; stepSize: 1.0
                            value: studioWindow.springDamping
                            onMoved: function (v) { studioWindow.springDamping = v; studioWindow.motionDirty = true }
                        }

                        Text { text: AetherI18n.t("studio_motion_mass") + " " + studioWindow.springMass.toFixed(1); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        AetherSlider {
                            Layout.fillWidth: true
                            from: 0.1; to: 10.0; stepSize: 0.1
                            value: studioWindow.springMass
                            onMoved: function (v) { studioWindow.springMass = v; studioWindow.motionDirty = true }
                        }
                    }
                }

                Rectangle {
                    id: previewTrack
                    Layout.fillWidth: true
                    implicitHeight: 16
                    radius: 8
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    Rectangle {
                        width: 14
                        height: 14
                        radius: 7
                        anchors.verticalCenter: parent.verticalCenter
                        color: AetherBridge.primary
                        x: Math.max(1, Math.min(previewTrack.width - width - 1, Math.round(1 + (previewTrack.width - width - 2) * studioWindow.motionPreviewValue)))
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: studioWindow.triggerMotionPreview()
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 68
            padding: 10

            RowLayout {
                anchors.fill: parent
                spacing: 10

                ColumnLayout {
                    spacing: 2
                    Text {
                        text: AetherI18n.t("studio_cursor_preview_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }
                    Text {
                        text: AetherBridge.resolvedCursorTheme + " · " + AetherBridge.cursorSize + "px · " + AetherI18n.t("studio_cursor_hover_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                Item { Layout.fillWidth: true }

                Repeater {
                    model: [
                        { icon: "\uf245", shape: Qt.ArrowCursor },
                        { icon: "\uf25a", shape: Qt.PointingHandCursor },
                        { icon: "\uf246", shape: Qt.IBeamCursor },
                        { icon: "\uf0b2", shape: Qt.SizeAllCursor }
                    ]

                    delegate: Rectangle {
                        id: cursorTile
                        required property var modelData
                        implicitWidth: 32
                        implicitHeight: 32
                        radius: 8
                        color: tileArea.containsMouse ? AetherBridge.primarySubtle : "transparent"
                        border.width: 1
                        border.color: tileArea.containsMouse ? AetherBridge.primary : AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: cursorTile.modelData.icon
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: tileArea
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: cursorTile.modelData.shape
                        }
                    }
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            visible: studioWindow.lockPreviewVisible
            implicitHeight: studioWindow.lockPreviewVisible ? 106 : 0
            cardRadius: studioWindow.roundingValue
            ambientImageSource: AetherBridge.activeWallpaperThumb
            ambientOpacity: 0.55
            padding: 12

            ColumnLayout {
                anchors.fill: parent
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true

                    Text {
                        text: Qt.formatDateTime(new Date(), "hh:mm")
                        color: AetherBridge.onSurface
                        font.pixelSize: 22
                        font.bold: true
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        text: AetherI18n.t("studio_lock_preview_safe_note")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 32
                    radius: Math.min(16, studioWindow.roundingValue)
                    color: AetherBridge.surfaceContainer
                    border.width: Math.max(1, studioWindow.borderSizeValue)
                    border.color: AetherBridge.primary

                    Text {
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_lock_preview_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }
            }
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                icon: "\uf023"
                text: studioWindow.lockPreviewVisible
                    ? AetherI18n.t("studio_lock_preview_hide")
                    : AetherI18n.t("studio_lock_preview_btn")
                active: studioWindow.lockPreviewVisible
                onClicked: studioWindow.lockPreviewVisible = !studioWindow.lockPreviewVisible
            }

            Item { Layout.fillWidth: true }

            AetherButton {
                text: AetherI18n.t("close")
                onClicked: studioWindow.close()
            }
        }
    }
}
