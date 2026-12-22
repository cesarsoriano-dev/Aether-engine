pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

PanelWindow {
    id: studioWindow

    readonly property bool isPreviewMode: AetherBridge.screenshotMode === "full_screen_preview"
        || AetherBridge.screenshotMode === "active_window"
    readonly property string imageFileUrl: AetherBridge.screenshotImagePath.length > 0
        ? ("file://" + AetherBridge.screenshotImagePath)
        : ""
    readonly property real scaleX: AetherBridge.screenshotImageWidth / Math.max(1, studioWindow.width)
    readonly property real scaleY: AetherBridge.screenshotImageHeight / Math.max(1, studioWindow.height)

    property bool hasSelection: false
    property bool initialCropApplied: false
    property real selX: 0
    property real selY: 0
    property real selW: 0
    property real selH: 0

    function toHexRgb(c) {
        const s = String(c || "#7aa2f7")
        if (s.length === 9 && s.charAt(0) === "#") {
            return "#" + s.slice(3)
        }
        return s.length === 7 && s.charAt(0) === "#" ? s : "#7aa2f7"
    }

    property string activeTool: "select"
    property string activeColorHex: toHexRgb(AetherBridge.accentColor)
    property int strokeWidthPx: 4

    property var annotations: []
    property var draftAnnotation: null

    readonly property var paletteHexes: [
        toHexRgb(AetherBridge.accentColor),
        "#f87171",
        "#fbbf24",
        "#ffffff"
    ]

    readonly property int physSelW: Math.max(1, Math.round(selW * scaleX))
    readonly property int physSelH: Math.max(1, Math.round(selH * scaleY))

    function toPhysX(lx) {
        return Math.max(0, Math.min(AetherBridge.screenshotImageWidth, Math.round(lx * studioWindow.scaleX)))
    }

    function toPhysY(ly) {
        return Math.max(0, Math.min(AetherBridge.screenshotImageHeight, Math.round(ly * studioWindow.scaleY)))
    }

    function cancelSession() {
        AetherBridge.requestCancelScreenshot(AetherBridge.screenshotSessionId)
    }

    function undoLastAnnotation() {
        if (studioWindow.annotations.length === 0) {
            return
        }
        studioWindow.annotations = studioWindow.annotations.slice(0, studioWindow.annotations.length - 1)
    }

    function buildPhysicalAnnotations() {
        const out = []
        const list = studioWindow.annotations || []
        const sw = Math.max(2, Math.min(12, Math.round(studioWindow.strokeWidthPx * Math.max(1.0, studioWindow.scaleX))))
        for (let i = 0; i < list.length; i++) {
            const op = list[i]
            if (!op) continue
            if (op.kind === "rectangle") {
                const px = studioWindow.toPhysX(op.x)
                const py = studioWindow.toPhysY(op.y)
                const pw = Math.max(2, studioWindow.toPhysX(op.x + op.w) - px)
                const ph = Math.max(2, studioWindow.toPhysY(op.y + op.h) - py)
                out.push({
                    kind: "rectangle",
                    x: px,
                    y: py,
                    width: pw,
                    height: ph,
                    color: op.color,
                    stroke_width: sw
                })
            } else if (op.kind === "arrow") {
                out.push({
                    kind: "arrow",
                    start_x: studioWindow.toPhysX(op.x1),
                    start_y: studioWindow.toPhysY(op.y1),
                    end_x: studioWindow.toPhysX(op.x2),
                    end_y: studioWindow.toPhysY(op.y2),
                    color: op.color,
                    stroke_width: sw
                })
            } else if (op.kind === "freehand" && Array.isArray(op.points) && op.points.length > 0) {
                const physPts = []
                for (let j = 0; j < op.points.length; j++) {
                    physPts.push({
                        x: studioWindow.toPhysX(op.points[j].x),
                        y: studioWindow.toPhysY(op.points[j].y)
                    })
                }
                out.push({
                    kind: "freehand",
                    points: physPts,
                    color: op.color,
                    stroke_width: sw
                })
            } else if (op.kind === "pixelate") {
                const px = studioWindow.toPhysX(op.x)
                const py = studioWindow.toPhysY(op.y)
                const pw = Math.max(4, studioWindow.toPhysX(op.x + op.w) - px)
                const ph = Math.max(4, studioWindow.toPhysY(op.y + op.h) - py)
                out.push({
                    kind: "pixelate",
                    x: px,
                    y: py,
                    width: pw,
                    height: ph,
                    block_size: 14
                })
            }
        }
        return out
    }

    function commitExport(actionName) {
        let cropObj = {
            x: 0,
            y: 0,
            width: Math.max(1, AetherBridge.screenshotImageWidth),
            height: Math.max(1, AetherBridge.screenshotImageHeight)
        }
        if (!studioWindow.isPreviewMode && studioWindow.hasSelection && studioWindow.selW >= 4 && studioWindow.selH >= 4) {
            const cx = studioWindow.toPhysX(studioWindow.selX)
            const cy = studioWindow.toPhysY(studioWindow.selY)
            const cw = Math.max(1, Math.min(AetherBridge.screenshotImageWidth - cx, studioWindow.toPhysX(studioWindow.selX + studioWindow.selW) - cx))
            const ch = Math.max(1, Math.min(AetherBridge.screenshotImageHeight - cy, studioWindow.toPhysY(studioWindow.selY + studioWindow.selH) - cy))
            cropObj = { x: cx, y: cy, width: cw, height: ch }
        }
        AetherBridge.requestCommitScreenshot(
            AetherBridge.screenshotSessionId,
            cropObj,
            studioWindow.buildPhysicalAnnotations(),
            actionName
        )
    }

    function openRegionEditorWithFullSelection() {
        studioWindow.selX = 0
        studioWindow.selY = 0
        studioWindow.selW = studioWindow.width
        studioWindow.selH = studioWindow.height
        studioWindow.hasSelection = true
        studioWindow.activeTool = "arrow"
        AetherBridge.switchScreenshotToRegionEditor()
    }

    function applyInitialCropIfPresent() {
        if (studioWindow.initialCropApplied || studioWindow.isPreviewMode) {
            return
        }
        if (studioWindow.width <= 0 || studioWindow.height <= 0) {
            return
        }
        const crop = AetherBridge.screenshotInitialCrop
        if (!crop || Number(crop.width || 0) <= 0 || Number(crop.height || 0) <= 0) {
            return
        }
        const sx = Math.max(0.001, studioWindow.scaleX)
        const sy = Math.max(0.001, studioWindow.scaleY)
        const lx = Math.max(0, Math.min(studioWindow.width - 8, Number(crop.x || 0) / sx))
        const ly = Math.max(0, Math.min(studioWindow.height - 8, Number(crop.y || 0) / sy))
        const lw = Math.max(16, Math.min(studioWindow.width - lx, Number(crop.width) / sx))
        const lh = Math.max(16, Math.min(studioWindow.height - ly, Number(crop.height) / sy))
        studioWindow.selX = lx
        studioWindow.selY = ly
        studioWindow.selW = lw
        studioWindow.selH = lh
        studioWindow.hasSelection = true
        studioWindow.initialCropApplied = true
    }

    function selectCaptureMode(modeKey) {
        if (modeKey === "full_screen_preview") {
            AetherBridge.switchScreenshotToPreview()
            return
        }
        if (modeKey === "region_editor") {
            AetherBridge.switchScreenshotToRegionEditor()
            return
        }
        AetherBridge.requestStartScreenshot(modeKey, AetherBridge.screenshotDelaySecs)
    }

    function recaptureCurrentMode() {
        const target = String(AetherBridge.screenshotMode || "region_editor")
        AetherBridge.requestOpenScreenshotBar(target, AetherBridge.screenshotDelaySecs)
    }

    onWidthChanged: studioWindow.applyInitialCropIfPresent()
    onHeightChanged: studioWindow.applyInitialCropIfPresent()

    Connections {
        target: AetherBridge
        function onScreenshotSessionIdChanged() {
            studioWindow.initialCropApplied = false
            studioWindow.annotations = []
            studioWindow.draftAnnotation = null
            studioWindow.hasSelection = false
            studioWindow.applyInitialCropIfPresent()
        }
        function onScreenshotInitialCropChanged() {
            studioWindow.initialCropApplied = false
            studioWindow.applyInitialCropIfPresent()
        }
    }

    function buildArrowSvg(x1, y1, x2, y2) {
        const dx = x2 - x1
        const dy = y2 - y1
        const len = Math.sqrt(dx * dx + dy * dy)
        if (len < 2) {
            return ""
        }
        const ux = dx / len
        const uy = dy / len
        const headLen = Math.min(len * 0.65, Math.max(14, studioWindow.strokeWidthPx * 4.0))
        const halfW = headLen * 0.52
        const bx = x2 - ux * headLen
        const by = y2 - uy * headLen
        const wx1 = bx - uy * halfW
        const wy1 = by + ux * halfW
        const wx2 = bx + uy * halfW
        const wy2 = by - ux * halfW
        return "M " + Math.round(x1) + " " + Math.round(y1)
            + " L " + Math.round(x2 - ux * (headLen * 0.6)) + " " + Math.round(y2 - uy * (headLen * 0.6))
            + " M " + Math.round(wx1) + " " + Math.round(wy1)
            + " L " + Math.round(x2) + " " + Math.round(y2)
            + " L " + Math.round(wx2) + " " + Math.round(wy2)
    }

    function buildFreehandSvg(points) {
        if (!Array.isArray(points) || points.length === 0) {
            return ""
        }
        let d = "M " + Math.round(points[0].x) + " " + Math.round(points[0].y)
        for (let i = 1; i < points.length; i++) {
            d += " L " + Math.round(points[i].x) + " " + Math.round(points[i].y)
        }
        return d
    }

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:screenshot"
    color: "transparent"

    mask: studioWindow.isPreviewMode ? previewMask : null

    Region {
        id: previewMask
        Region { item: previewCard.visible ? previewCard : null }
        Region { item: topHudToolbar.visible ? topHudToolbar : null }
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        studioRoot.forceActiveFocus()
        studioWindow.applyInitialCropIfPresent()
    }

    Component.onDestruction: {
        const win = studioRoot.Window.window
        if (win) {
            win.releaseResources()
        }
    }

    Item {
        id: studioRoot
        anchors.fill: parent
        focus: true

        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_Escape) {
                studioWindow.cancelSession()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                studioWindow.commitExport("copy_only")
                event.accepted = true
                return
            }
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Z) {
                studioWindow.undoLastAnnotation()
                event.accepted = true
                return
            }
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_C) {
                studioWindow.commitExport("copy_only")
                event.accepted = true
                return
            }
            if ((event.modifiers & Qt.ControlModifier) && (event.modifiers & Qt.ShiftModifier) && event.key === Qt.Key_S) {
                studioWindow.commitExport("save_and_copy")
                event.accepted = true
                return
            }
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_S) {
                studioWindow.commitExport("save_only")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_1) {
                studioWindow.selectCaptureMode("region_editor")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_2) {
                studioWindow.selectCaptureMode("active_window")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_3) {
                studioWindow.selectCaptureMode("full_screen_preview")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_4) {
                studioWindow.selectCaptureMode("last_region")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_P && (studioWindow.isPreviewMode || studioWindow.hasSelection)) {
                studioWindow.commitExport("pin")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_O && (studioWindow.isPreviewMode || studioWindow.hasSelection)) {
                studioWindow.commitExport("ocr")
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_E && (studioWindow.isPreviewMode || studioWindow.hasSelection)) {
                studioWindow.commitExport("open_external_editor")
                event.accepted = true
                return
            }
            if (!studioWindow.isPreviewMode) {
                if (event.key === Qt.Key_A) { studioWindow.activeTool = "arrow"; event.accepted = true }
                else if (event.key === Qt.Key_R) { studioWindow.activeTool = "rectangle"; event.accepted = true }
                else if (event.key === Qt.Key_D) { studioWindow.activeTool = "freehand"; event.accepted = true }
                else if (event.key === Qt.Key_B) { studioWindow.activeTool = "pixelate"; event.accepted = true }
                else if (event.key === Qt.Key_V) { studioWindow.activeTool = "select"; event.accepted = true }
            }
        }

        Item {
            id: regionEditorLayer
            anchors.fill: parent
            visible: !studioWindow.isPreviewMode

            Image {
                anchors.fill: parent
                source: studioWindow.imageFileUrl
                cache: false
                asynchronous: false
                fillMode: Image.Stretch
            }

            Rectangle {
                visible: !studioWindow.hasSelection
                anchors.fill: parent
                color: Qt.rgba(0, 0, 0, 0.48)
            }
            Rectangle {
                visible: studioWindow.hasSelection
                x: 0; y: 0; width: parent.width; height: Math.max(0, studioWindow.selY)
                color: Qt.rgba(0, 0, 0, 0.48)
            }
            Rectangle {
                visible: studioWindow.hasSelection
                x: 0; y: studioWindow.selY + studioWindow.selH
                width: parent.width; height: Math.max(0, parent.height - (studioWindow.selY + studioWindow.selH))
                color: Qt.rgba(0, 0, 0, 0.48)
            }
            Rectangle {
                visible: studioWindow.hasSelection
                x: 0; y: studioWindow.selY
                width: Math.max(0, studioWindow.selX); height: studioWindow.selH
                color: Qt.rgba(0, 0, 0, 0.48)
            }
            Rectangle {
                visible: studioWindow.hasSelection
                x: studioWindow.selX + studioWindow.selW; y: studioWindow.selY
                width: Math.max(0, parent.width - (studioWindow.selX + studioWindow.selW)); height: studioWindow.selH
                color: Qt.rgba(0, 0, 0, 0.48)
            }

            AetherGlassCard {
                visible: !studioWindow.hasSelection
                anchors.centerIn: parent
                implicitWidth: hintRow.implicitWidth + 32
                implicitHeight: 44
                padding: 10
                popoverSurface: true
                showGlow: true

                RowLayout {
                    id: hintRow
                    anchors.centerIn: parent
                    spacing: 10
                    Text { text: "\uf125"; color: AetherBridge.primary; font.pixelSize: 15 }
                    Text {
                        text: AetherI18n.t("shot_drag_hint")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                    }
                }
            }

            Item {
                id: annotationsLayer
                anchors.fill: parent
                z: 8

                component AnnotationPreviewItem: Item {
                    id: annItem
                    required property var opData
                    anchors.fill: parent

                    Rectangle {
                        visible: annItem.opData && annItem.opData.kind === "pixelate"
                        x: annItem.opData ? Number(annItem.opData.x || 0) : 0
                        y: annItem.opData ? Number(annItem.opData.y || 0) : 0
                        width: annItem.opData ? Number(annItem.opData.w || 0) : 0
                        height: annItem.opData ? Number(annItem.opData.h || 0) : 0
                        color: Qt.rgba(AetherBridge.surfaceColor.r, AetherBridge.surfaceColor.g, AetherBridge.surfaceColor.b, 0.78)
                        border.width: 1
                        border.color: AetherBridge.primary
                    }

                    Rectangle {
                        visible: annItem.opData && annItem.opData.kind === "rectangle"
                        x: annItem.opData ? Number(annItem.opData.x || 0) : 0
                        y: annItem.opData ? Number(annItem.opData.y || 0) : 0
                        width: annItem.opData ? Number(annItem.opData.w || 0) : 0
                        height: annItem.opData ? Number(annItem.opData.h || 0) : 0
                        color: "transparent"
                        border.width: studioWindow.strokeWidthPx
                        border.color: annItem.opData && annItem.opData.color ? annItem.opData.color : AetherBridge.primary
                    }

                    Shape {
                        visible: annItem.opData && (annItem.opData.kind === "arrow" || annItem.opData.kind === "freehand")
                        anchors.fill: parent
                        preferredRendererType: Shape.CurveRenderer

                        ShapePath {
                            fillColor: "transparent"
                            strokeColor: annItem.opData && annItem.opData.color ? annItem.opData.color : AetherBridge.primary
                            strokeWidth: studioWindow.strokeWidthPx
                            capStyle: ShapePath.RoundCap
                            joinStyle: ShapePath.RoundJoin

                            PathSvg {
                                path: {
                                    if (!annItem.opData) return ""
                                    if (annItem.opData.kind === "arrow") {
                                        return studioWindow.buildArrowSvg(
                                            Number(annItem.opData.x1 || 0),
                                            Number(annItem.opData.y1 || 0),
                                            Number(annItem.opData.x2 || 0),
                                            Number(annItem.opData.y2 || 0)
                                        )
                                    }
                                    if (annItem.opData.kind === "freehand") {
                                        return studioWindow.buildFreehandSvg(annItem.opData.points)
                                    }
                                    return ""
                                }
                            }
                        }
                    }
                }

                Repeater {
                    model: studioWindow.annotations
                    AnnotationPreviewItem {
                        required property var modelData
                        opData: modelData
                    }
                }

                AnnotationPreviewItem {
                    visible: studioWindow.draftAnnotation !== null
                    opData: studioWindow.draftAnnotation
                }
            }

            MouseArea {
                id: canvasMouse
                anchors.fill: parent
                z: 10
                cursorShape: studioWindow.activeTool === "select" ? Qt.CrossCursor : Qt.CrossCursor

                property real startX: 0
                property real startY: 0
                property bool draggingNewSelection: false
                property bool movingSelection: false
                property real origSelX: 0
                property real origSelY: 0

                onPressed: function (mouse) {
                    startX = mouse.x
                    startY = mouse.y
                    const insideSel = studioWindow.hasSelection
                        && mouse.x >= studioWindow.selX && mouse.x <= studioWindow.selX + studioWindow.selW
                        && mouse.y >= studioWindow.selY && mouse.y <= studioWindow.selY + studioWindow.selH

                    if (!studioWindow.hasSelection || (studioWindow.activeTool === "select" && !insideSel)) {
                        draggingNewSelection = true
                        movingSelection = false
                        studioWindow.selX = mouse.x
                        studioWindow.selY = mouse.y
                        studioWindow.selW = 0
                        studioWindow.selH = 0
                        studioWindow.hasSelection = true
                        return
                    }

                    if (studioWindow.activeTool === "select" && insideSel) {
                        movingSelection = true
                        draggingNewSelection = false
                        origSelX = studioWindow.selX
                        origSelY = studioWindow.selY
                        return
                    }

                    draggingNewSelection = false
                    movingSelection = false
                    if (studioWindow.activeTool === "arrow") {
                        studioWindow.draftAnnotation = {
                            kind: "arrow",
                            x1: mouse.x, y1: mouse.y, x2: mouse.x, y2: mouse.y,
                            color: studioWindow.activeColorHex
                        }
                    } else if (studioWindow.activeTool === "rectangle") {
                        studioWindow.draftAnnotation = {
                            kind: "rectangle",
                            x: mouse.x, y: mouse.y, w: 0, h: 0,
                            color: studioWindow.activeColorHex
                        }
                    } else if (studioWindow.activeTool === "pixelate") {
                        studioWindow.draftAnnotation = {
                            kind: "pixelate",
                            x: mouse.x, y: mouse.y, w: 0, h: 0
                        }
                    } else if (studioWindow.activeTool === "freehand") {
                        studioWindow.draftAnnotation = {
                            kind: "freehand",
                            points: [{ x: mouse.x, y: mouse.y }],
                            color: studioWindow.activeColorHex
                        }
                    }
                }

                onPositionChanged: function (mouse) {
                    const cx = Math.max(0, Math.min(regionEditorLayer.width, mouse.x))
                    const cy = Math.max(0, Math.min(regionEditorLayer.height, mouse.y))
                    if (draggingNewSelection) {
                        studioWindow.selX = Math.min(startX, cx)
                        studioWindow.selY = Math.min(startY, cy)
                        studioWindow.selW = Math.abs(cx - startX)
                        studioWindow.selH = Math.abs(cy - startY)
                        return
                    }
                    if (movingSelection) {
                        const nx = origSelX + (cx - startX)
                        const ny = origSelY + (cy - startY)
                        studioWindow.selX = Math.max(0, Math.min(regionEditorLayer.width - studioWindow.selW, nx))
                        studioWindow.selY = Math.max(0, Math.min(regionEditorLayer.height - studioWindow.selH, ny))
                        return
                    }
                    if (!studioWindow.draftAnnotation) {
                        return
                    }
                    const d = studioWindow.draftAnnotation
                    if (d.kind === "arrow") {
                        studioWindow.draftAnnotation = { kind: "arrow", x1: startX, y1: startY, x2: cx, y2: cy, color: d.color }
                    } else if (d.kind === "rectangle") {
                        studioWindow.draftAnnotation = {
                            kind: "rectangle",
                            x: Math.min(startX, cx), y: Math.min(startY, cy),
                            w: Math.abs(cx - startX), h: Math.abs(cy - startY),
                            color: d.color
                        }
                    } else if (d.kind === "pixelate") {
                        studioWindow.draftAnnotation = {
                            kind: "pixelate",
                            x: Math.min(startX, cx), y: Math.min(startY, cy),
                            w: Math.abs(cx - startX), h: Math.abs(cy - startY)
                        }
                    } else if (d.kind === "freehand") {
                        const pts = d.points.slice()
                        pts.push({ x: cx, y: cy })
                        studioWindow.draftAnnotation = { kind: "freehand", points: pts, color: d.color }
                    }
                }

                onReleased: {
                    if (draggingNewSelection) {
                        draggingNewSelection = false
                        if (studioWindow.selW < 8 || studioWindow.selH < 8) {
                            studioWindow.hasSelection = false
                        }
                        return
                    }
                    movingSelection = false
                    if (studioWindow.draftAnnotation) {
                        const next = studioWindow.annotations.slice()
                        next.push(studioWindow.draftAnnotation)
                        studioWindow.annotations = next
                        studioWindow.draftAnnotation = null
                    }
                }
            }

            Item {
                id: selectionChrome
                visible: studioWindow.hasSelection && studioWindow.selW >= 4 && studioWindow.selH >= 4
                x: studioWindow.selX
                y: studioWindow.selY
                width: studioWindow.selW
                height: studioWindow.selH
                z: 16

                Rectangle {
                    anchors.fill: parent
                    color: "transparent"
                    border.width: 2
                    border.color: AetherBridge.primary
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.bottom: parent.top
                    anchors.bottomMargin: 6
                    implicitWidth: dimText.implicitWidth + 16
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.glassPopoverTop
                    border.width: 1
                    border.color: AetherBridge.primary

                    Text {
                        id: dimText
                        anchors.centerIn: parent
                        text: studioWindow.physSelW + " × " + studioWindow.physSelH + " px"
                        color: AetherBridge.onSurface
                        font.pixelSize: 10
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                }

                component ResizeHandle: Rectangle {
                    id: handle
                    required property string edgeKey
                    width: 10
                    height: 10
                    radius: 5
                    color: AetherBridge.primary
                    border.width: 1.5
                    border.color: AetherBridge.surfaceColor

                    MouseArea {
                        id: hMouse
                        anchors.fill: parent
                        anchors.margins: -5
                        cursorShape: (handle.edgeKey === "nw" || handle.edgeKey === "se") ? Qt.SizeFDiagCursor
                            : ((handle.edgeKey === "ne" || handle.edgeKey === "sw") ? Qt.SizeBDiagCursor
                                : ((handle.edgeKey === "n" || handle.edgeKey === "s") ? Qt.SizeVerCursor : Qt.SizeHorCursor))

                        property real sX: 0
                        property real sY: 0
                        property real oX: 0
                        property real oY: 0
                        property real oW: 0
                        property real oH: 0

                        onPressed: function (mouse) {
                            const g = hMouse.mapToItem(regionEditorLayer, mouse.x, mouse.y)
                            sX = g.x; sY = g.y
                            oX = studioWindow.selX; oY = studioWindow.selY
                            oW = studioWindow.selW; oH = studioWindow.selH
                        }

                        onPositionChanged: function (mouse) {
                            const g = hMouse.mapToItem(regionEditorLayer, mouse.x, mouse.y)
                            const dx = g.x - sX
                            const dy = g.y - sY
                            let nx = oX; let ny = oY; let nw = oW; let nh = oH
                            if (handle.edgeKey.indexOf("w") !== -1) {
                                nx = Math.max(0, Math.min(oX + oW - 16, oX + dx))
                                nw = (oX + oW) - nx
                            }
                            if (handle.edgeKey.indexOf("e") !== -1) {
                                nw = Math.max(16, Math.min(regionEditorLayer.width - oX, oW + dx))
                            }
                            if (handle.edgeKey.indexOf("n") !== -1) {
                                ny = Math.max(0, Math.min(oY + oH - 16, oY + dy))
                                nh = (oY + oH) - ny
                            }
                            if (handle.edgeKey.indexOf("s") !== -1) {
                                nh = Math.max(16, Math.min(regionEditorLayer.height - oY, oH + dy))
                            }
                            studioWindow.selX = nx
                            studioWindow.selY = ny
                            studioWindow.selW = nw
                            studioWindow.selH = nh
                        }
                    }
                }

                ResizeHandle { edgeKey: "nw"; x: -5; y: -5 }
                ResizeHandle { edgeKey: "ne"; x: parent.width - 5; y: -5 }
                ResizeHandle { edgeKey: "sw"; x: -5; y: parent.height - 5 }
                ResizeHandle { edgeKey: "se"; x: parent.width - 5; y: parent.height - 5 }
                ResizeHandle { edgeKey: "n"; x: parent.width / 2 - 5; y: -5 }
                ResizeHandle { edgeKey: "s"; x: parent.width / 2 - 5; y: parent.height - 5 }
                ResizeHandle { edgeKey: "w"; x: -5; y: parent.height / 2 - 5 }
                ResizeHandle { edgeKey: "e"; x: parent.width - 5; y: parent.height / 2 - 5 }
            }

            AetherGlassCard {
                id: floatingToolbar
                visible: studioWindow.hasSelection && studioWindow.selW >= 16 && studioWindow.selH >= 16
                z: 24
                padding: 8
                popoverSurface: true
                showGlow: true
                implicitWidth: Math.min(regionEditorLayer.width - 24, toolbarOuterRow.implicitWidth + 20)
                implicitHeight: 46

                x: Math.max(
                    12,
                    Math.min(
                        regionEditorLayer.width - width - 12,
                        studioWindow.selX + (studioWindow.selW - width) / 2
                    )
                )
                y: {
                    const below = studioWindow.selY + studioWindow.selH + 12
                    if (below + height + 12 <= regionEditorLayer.height) {
                        return below
                    }
                    const above = studioWindow.selY - height - 12
                    if (above >= 12) {
                        return above
                    }
                    return Math.max(12, regionEditorLayer.height - height - 16)
                }

                RowLayout {
                    id: toolbarOuterRow
                    anchors.centerIn: parent
                    spacing: 6

                    component ToolIconBtn: Rectangle {
                        id: tBtn
                        required property string iconGlyph
                        required property string tipText
                        property bool isActive: false
                        signal triggered()

                        implicitWidth: 30
                        implicitHeight: 28
                        radius: 8
                        color: tBtn.isActive
                            ? AetherBridge.primary
                            : (tMouse.containsMouse ? AetherBridge.primarySubtle : "transparent")
                        border.width: tBtn.isActive ? 0 : 1
                        border.color: tMouse.containsMouse ? AetherBridge.primary : "transparent"

                        Text {
                            anchors.centerIn: parent
                            text: tBtn.iconGlyph
                            color: tBtn.isActive ? AetherBridge.surfaceColor : AetherBridge.onSurface
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: tMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: tBtn.triggered()
                        }

                        Controls.ToolTip.visible: tMouse.containsMouse
                        Controls.ToolTip.delay: 300
                        Controls.ToolTip.text: tBtn.tipText
                    }

                    ToolIconBtn {
                        iconGlyph: "\uf245"
                        tipText: AetherI18n.t("shot_tool_select")
                        isActive: studioWindow.activeTool === "select"
                        onTriggered: studioWindow.activeTool = "select"
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf061"
                        tipText: AetherI18n.t("shot_tool_arrow")
                        isActive: studioWindow.activeTool === "arrow"
                        onTriggered: studioWindow.activeTool = "arrow"
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf096"
                        tipText: AetherI18n.t("shot_tool_rect")
                        isActive: studioWindow.activeTool === "rectangle"
                        onTriggered: studioWindow.activeTool = "rectangle"
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf304"
                        tipText: AetherI18n.t("shot_tool_freehand")
                        isActive: studioWindow.activeTool === "freehand"
                        onTriggered: studioWindow.activeTool = "freehand"
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf00a"
                        tipText: AetherI18n.t("shot_tool_pixelate")
                        isActive: studioWindow.activeTool === "pixelate"
                        onTriggered: studioWindow.activeTool = "pixelate"
                    }

                    Rectangle { implicitWidth: 1; implicitHeight: 18; color: AetherBridge.outline }

                    Repeater {
                        model: studioWindow.paletteHexes

                        Rectangle {
                            id: swatch
                            required property string modelData
                            implicitWidth: 18
                            implicitHeight: 18
                            radius: 9
                            color: swatch.modelData
                            border.width: studioWindow.activeColorHex === swatch.modelData ? 2 : 1
                            border.color: studioWindow.activeColorHex === swatch.modelData
                                ? AetherBridge.onSurface
                                : AetherBridge.outline

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: studioWindow.activeColorHex = swatch.modelData
                            }
                        }
                    }

                    ToolIconBtn {
                        iconGlyph: "\uf0e2"
                        tipText: AetherI18n.t("shot_undo") + " (Ctrl+Z)"
                        opacity: studioWindow.annotations.length > 0 ? 1.0 : 0.4
                        onTriggered: studioWindow.undoLastAnnotation()
                    }

                    Rectangle { implicitWidth: 1; implicitHeight: 18; color: AetherBridge.outline }

                    ToolIconBtn {
                        iconGlyph: "\uf08d"
                        tipText: AetherI18n.t("shot_pin") + " (P)"
                        onTriggered: studioWindow.commitExport("pin")
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf031"
                        opacity: AetherBridge.screenshotOcrAvailable ? 1.0 : 0.45
                        tipText: (AetherBridge.screenshotOcrAvailable ? AetherI18n.t("shot_ocr") : AetherI18n.t("shot_ocr_missing")) + " (O)"
                        onTriggered: studioWindow.commitExport("ocr")
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf35d"
                        opacity: AetherBridge.screenshotExternalEditor.length > 0 ? 1.0 : 0.45
                        tipText: (AetherBridge.screenshotExternalEditor.length > 0
                            ? (AetherI18n.t("shot_open_editor") + " (" + AetherBridge.screenshotExternalEditor + ")")
                            : AetherI18n.t("shot_editor_missing")) + " (E)"
                        onTriggered: studioWindow.commitExport("open_external_editor")
                    }

                    Rectangle { implicitWidth: 1; implicitHeight: 18; color: AetherBridge.outline }

                    AetherButton {
                        icon: "\uf0c5"
                        text: AetherI18n.t("shot_copy")
                        implicitHeight: 28
                        onClicked: studioWindow.commitExport("copy_only")
                    }
                    AetherButton {
                        icon: "\uf0c7"
                        text: AetherI18n.t("shot_save")
                        implicitHeight: 28
                        onClicked: studioWindow.commitExport("save_only")
                    }
                    AetherButton {
                        icon: "\uf00c"
                        text: AetherI18n.t("shot_save_copy")
                        active: true
                        implicitHeight: 28
                        onClicked: studioWindow.commitExport("save_and_copy")
                    }
                    ToolIconBtn {
                        iconGlyph: "\uf00d"
                        tipText: AetherI18n.t("shot_discard") + " (Esc)"
                        onTriggered: studioWindow.cancelSession()
                    }
                }
            }
        }

        ScreenshotHudToolbar {
            id: topHudToolbar
            visible: !studioWindow.isPreviewMode
            z: 30
            anchors.top: parent.top
            anchors.topMargin: 18
            anchors.horizontalCenter: parent.horizontalCenter
            currentMode: AetherBridge.screenshotMode
            onModeSelected: function (modeKey) {
                studioWindow.selectCaptureMode(modeKey)
            }
            onRecaptureRequested: studioWindow.recaptureCurrentMode()
        }

        AetherGlassCard {
            id: previewCard
            visible: studioWindow.isPreviewMode
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.rightMargin: 24
            anchors.bottomMargin: 28
            implicitWidth: 360
            implicitHeight: previewCol.implicitHeight + 28
            padding: 14
            popoverSurface: true
            showGlow: true

            ColumnLayout {
                id: previewCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    AetherIconLabel {
                        icon: "\uf108"
                        text: AetherI18n.t("shot_preview_title")
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.onSurface
                        iconSize: 13
                        fontSize: 12
                        bold: true
                        gap: 7
                        Layout.fillWidth: true
                    }

                    Text {
                        text: AetherBridge.screenshotImageWidth + " × " + AetherBridge.screenshotImageHeight + " px"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                    }
                }

                ClippingRectangle {
                    Layout.fillWidth: true
                    implicitHeight: 168
                    radius: Math.max(8, AetherBridge.geometryRounding - 4)
                    color: AetherBridge.surfaceColor
                    border.width: 1
                    border.color: AetherBridge.outline

                    Image {
                        anchors.fill: parent
                        source: studioWindow.imageFileUrl
                        cache: false
                        asynchronous: true
                        fillMode: Image.PreserveAspectFit
                    }
                }

                GridLayout {
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: 8
                    rowSpacing: 8

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf0c5"
                        text: AetherI18n.t("shot_copy")
                        active: true
                        onClicked: studioWindow.commitExport("copy_only")
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf0c7"
                        text: AetherI18n.t("shot_save")
                        onClicked: studioWindow.commitExport("save_only")
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf304"
                        text: AetherI18n.t("shot_edit")
                        onClicked: studioWindow.openRegionEditorWithFullSelection()
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf08d"
                        text: AetherI18n.t("shot_pin")
                        onClicked: studioWindow.commitExport("pin")
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf031"
                        enabledState: AetherBridge.screenshotOcrAvailable
                        text: AetherI18n.t("shot_ocr")
                        onClicked: studioWindow.commitExport("ocr")
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf35d"
                        enabledState: AetherBridge.screenshotExternalEditor.length > 0
                        text: AetherI18n.t("shot_open_editor")
                        onClicked: studioWindow.commitExport("open_external_editor")
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf030"
                        text: AetherI18n.t("shot_recapture")
                        onClicked: studioWindow.recaptureCurrentMode()
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        icon: "\uf00d"
                        text: AetherI18n.t("shot_discard")
                        variant: "danger"
                        onClicked: studioWindow.cancelSession()
                    }
                }
            }
        }
    }
}
