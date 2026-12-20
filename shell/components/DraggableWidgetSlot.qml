pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import "../bridge"

// Resolution-independent draggable desktop widget wrapper (`x_permille` / `y_permille` 0..=1000,
// `scale_percent` 75..=175) with 16px snap-to-grid, safe-area clamping, luminous dashed edit frame,
// and floating `-` / `+` / `×` controls visible ONLY during Widget Edit Mode (0 FPS at rest).
Item {
    id: slot

    required property string widgetKind
    required property int safeLeft
    required property int safeTop
    required property int safeWidth
    required property int safeHeight
    required property int baseWidth
    required property int baseHeight
    property bool editMode: AetherBridge.widgetEditModeActive

    default property alias contentData: contentHost.data

    signal geometrySettled()

    readonly property var placement: AetherBridge.placementFor(widgetKind)
    readonly property int scalePercent: Math.max(
        75,
        Math.min(175, Number(placement && placement.scale_percent ? placement.scale_percent : 100))
    )
    readonly property real scaleFactor: scalePercent / 100.0
    readonly property int effectiveWidth: Math.max(80, Math.round(baseWidth * scaleFactor))
    readonly property int effectiveHeight: Math.max(40, Math.round(baseHeight * scaleFactor))
    readonly property int availX: Math.max(0, safeWidth - effectiveWidth)
    readonly property int availY: Math.max(0, safeHeight - effectiveHeight)

    property bool dragging: false
    property real dragStartMouseX: 0
    property real dragStartMouseY: 0
    property real dragStartX: 0
    property real dragStartY: 0
    property int dragX: 0
    property int dragY: 0

    visible: AetherBridge.isWidgetVisible(widgetKind)
    width: effectiveWidth
    height: effectiveHeight
    z: dragging ? 45 : (editMode ? 20 : 5)

    x: dragging
        ? dragX
        : (safeLeft + Math.round((Number(placement ? placement.x_permille : 0) / 1000.0) * availX))
    y: dragging
        ? dragY
        : (safeTop + Math.round((Number(placement ? placement.y_permille : 0) / 1000.0) * availY))

    onXChanged: slot.geometrySettled()
    onYChanged: slot.geometrySettled()
    onWidthChanged: slot.geometrySettled()
    onHeightChanged: slot.geometrySettled()
    onVisibleChanged: slot.geometrySettled()

    function stepScale(delta) {
        const nextScale = Math.max(75, Math.min(175, slot.scalePercent + delta))
        if (nextScale === slot.scalePercent) {
            return
        }
        AetherBridge.requestSetWidgetPlacement(
            slot.widgetKind,
            Number(slot.placement ? slot.placement.x_permille : 0),
            Number(slot.placement ? slot.placement.y_permille : 0),
            nextScale,
            "visible"
        )
    }

    function commitDraggedPosition(px, py) {
        const clampedX = Math.max(slot.safeLeft, Math.min(slot.safeLeft + slot.availX, px))
        const clampedY = Math.max(slot.safeTop, Math.min(slot.safeTop + slot.availY, py))
        const xPermille = slot.availX > 0
            ? Math.round(((clampedX - slot.safeLeft) / slot.availX) * 1000.0)
            : 0
        const yPermille = slot.availY > 0
            ? Math.round(((clampedY - slot.safeTop) / slot.availY) * 1000.0)
            : 0
        AetherBridge.requestSetWidgetPlacement(
            slot.widgetKind,
            Math.max(0, Math.min(1000, xPermille)),
            Math.max(0, Math.min(1000, yPermille)),
            slot.scalePercent,
            "visible"
        )
    }

    // Scaled content host keeping top-left alignment exact for safe-area bounds.
    Item {
        id: contentHost
        width: slot.baseWidth
        height: slot.baseHeight
        transformOrigin: Item.TopLeft
        scale: slot.scaleFactor
    }

    // Full-surface drag handler active ONLY in Edit Mode (0 overhead when inactive).
    MouseArea {
        id: dragArea
        anchors.fill: parent
        visible: slot.editMode
        enabled: slot.editMode
        hoverEnabled: slot.editMode
        cursorShape: slot.dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
        z: 30

        onPressed: function (mouse) {
            const globalPt = dragArea.mapToItem(slot.parent, mouse.x, mouse.y)
            slot.dragStartMouseX = globalPt.x
            slot.dragStartMouseY = globalPt.y
            slot.dragStartX = slot.x
            slot.dragStartY = slot.y
            slot.dragX = slot.x
            slot.dragY = slot.y
            slot.dragging = true
        }

        onPositionChanged: function (mouse) {
            if (!slot.dragging) {
                return
            }
            const globalPt = dragArea.mapToItem(slot.parent, mouse.x, mouse.y)
            const rawX = slot.dragStartX + (globalPt.x - slot.dragStartMouseX)
            const rawY = slot.dragStartY + (globalPt.y - slot.dragStartMouseY)
            // Snap cleanly to 16px alignment grid relative to Safe Area origin.
            const snappedX = slot.safeLeft + Math.round((rawX - slot.safeLeft) / 16.0) * 16
            const snappedY = slot.safeTop + Math.round((rawY - slot.safeTop) / 16.0) * 16
            slot.dragX = Math.max(slot.safeLeft, Math.min(slot.safeLeft + slot.availX, snappedX))
            slot.dragY = Math.max(slot.safeTop, Math.min(slot.safeTop + slot.availY, snappedY))
        }

        onReleased: {
            if (!slot.dragging) {
                return
            }
            const finalX = slot.dragX
            const finalY = slot.dragY
            slot.dragging = false
            slot.commitDraggedPosition(finalX, finalY)
        }

        onCanceled: {
            slot.dragging = false
        }
    }

    // Luminous dashed primary border frame in Edit Mode (0 FPS static GPU Shape).
    Shape {
        id: editDashFrame
        visible: slot.editMode
        anchors.fill: parent
        anchors.margins: -3
        z: 32
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            fillColor: slot.dragging
                ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.10)
                : "transparent"
            strokeColor: AetherBridge.primary
            strokeWidth: slot.dragging ? 2.0 : 1.4
            strokeStyle: ShapePath.DashLine
            dashPattern: [5, 4]
            joinStyle: ShapePath.RoundJoin

            startX: 6; startY: 1
            PathLine { x: Math.max(8, editDashFrame.width - 6); y: 1 }
            PathQuad { x: editDashFrame.width - 1; y: 6; controlX: editDashFrame.width - 1; controlY: 1 }
            PathLine { x: editDashFrame.width - 1; y: Math.max(8, editDashFrame.height - 6) }
            PathQuad { x: Math.max(8, editDashFrame.width - 6); y: editDashFrame.height - 1; controlX: editDashFrame.width - 1; controlY: editDashFrame.height - 1 }
            PathLine { x: 6; y: editDashFrame.height - 1 }
            PathQuad { x: 1; y: Math.max(8, editDashFrame.height - 6); controlX: 1; controlY: editDashFrame.height - 1 }
            PathLine { x: 1; y: 6 }
            PathQuad { x: 6; y: 1; controlX: 1; controlY: 1 }
        }
    }

    // Floating top mini-toolbar (`-` / `+` scale & `×` remove) visible ONLY in Edit Mode.
    Rectangle {
        id: editControlsPill
        visible: slot.editMode
        anchors.right: parent.right
        anchors.bottom: parent.top
        anchors.bottomMargin: 5
        implicitWidth: ctrlRow.implicitWidth + 12
        implicitHeight: 24
        radius: 12
        z: 36
        color: AetherBridge.glassPopoverTop
        border.width: 1
        border.color: AetherBridge.primary

        RowLayout {
            id: ctrlRow
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: slot.scalePercent + "%"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            Rectangle {
                implicitWidth: 18
                implicitHeight: 18
                radius: 9
                color: minusMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "−"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                }

                MouseArea {
                    id: minusMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: slot.stepScale(-10)
                }
            }

            Rectangle {
                implicitWidth: 18
                implicitHeight: 18
                radius: 9
                color: plusMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "+"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                }

                MouseArea {
                    id: plusMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: slot.stepScale(10)
                }
            }

            Rectangle {
                implicitWidth: 18
                implicitHeight: 18
                radius: 9
                color: removeMouse.containsMouse ? Qt.rgba(0.94, 0.27, 0.27, 0.28) : "transparent"

                Text {
                    anchors.centerIn: parent
                    text: "×"
                    color: AetherBridge.dangerColor
                    font.pixelSize: 13
                    font.bold: true
                }

                MouseArea {
                    id: removeMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: AetherBridge.requestRemoveDesktopWidget(slot.widgetKind)
                }
            }
        }
    }
}
