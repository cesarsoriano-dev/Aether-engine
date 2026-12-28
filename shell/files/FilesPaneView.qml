pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"
import "FilesFormatHelper.js" as FormatHelper

Rectangle {
    id: pane

    property string panePath: ""
    property string parentPath: ""
    property var entries: []
    property var selectedPaths: []
    property var gitStatusMap: ({})
    property bool activePane: false
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal activated()
    signal navigateRequested(string targetPath)
    signal selectionChanged(var paths)
    signal entryActivated(var entry)
    signal copyToOppositeRequested()
    signal moveToOppositeRequested()
    signal quickLookRequested(string pathStr)
    signal contextMenuRequested(real px, real py, int idx, var entry)
    signal cursorChanged(int idx, int anchorIdx)
    signal requestExternalDrag(real paneX, real paneY, var paths, bool copyMode)
    signal filesDropped(string targetPath, var paths, bool copyMode, bool isInternal)

    property int anchorIndex: -1
    property int cursorIndex: 0
    property int dragThreshold: 8
    property bool lassoActive: false
    property bool lassoMoved: false
    property real lassoStartContentX: 0
    property real lassoStartContentY: 0
    property real lassoCurrentX: 0
    property real lassoCurrentY: 0
    property real lassoX: 0
    property real lassoY: 0
    property real lassoW: 0
    property real lassoH: 0
    property var lassoBaseSelection: []
    property int lassoAnchorIdx: -1
    property real edgeScrollVelocity: 0
    property bool itemDragPending: false
    property bool itemDragLaunched: false
    property var itemDragPaths: []
    property real itemDragStartX: 0
    property real itemDragStartY: 0
    property int itemDragIndex: -1
    property string dropTargetPath: ""
    property bool dropPaneHighlight: false

    function clampPaneContentY(nextY) {
        const maxY = Math.max(0, paneList.contentHeight - paneList.height)
        return Math.max(0, Math.min(maxY, nextY))
    }

    function updatePaneEdgeScrollVelocity(vy) {
        if (!pane.lassoActive) {
            pane.edgeScrollVelocity = 0
            return
        }
        const zone = 40
        if (vy < zone) {
            const ratio = Math.min(1, Math.max(0, (zone - vy) / zone))
            pane.edgeScrollVelocity = -Math.round(6 + ratio * 22)
        } else if (vy > (paneList.height - zone)) {
            const ratio = Math.min(1, Math.max(0, (vy - (paneList.height - zone)) / zone))
            pane.edgeScrollVelocity = Math.round(6 + ratio * 22)
        } else {
            pane.edgeScrollVelocity = 0
        }
    }

    function refreshPaneLassoGeometry() {
        const anchorVx = pane.lassoStartContentX - paneList.contentX
        const anchorVy = pane.lassoStartContentY - paneList.contentY
        const curVx = pane.lassoCurrentX
        const curVy = pane.lassoCurrentY
        const x1 = Math.max(0, Math.min(anchorVx, curVx))
        const y1 = Math.max(0, Math.min(anchorVy, curVy))
        const x2 = Math.min(paneList.width, Math.max(anchorVx, curVx))
        const y2 = Math.min(paneList.height, Math.max(anchorVy, curVy))
        pane.lassoX = x1
        pane.lassoY = y1
        pane.lassoW = Math.max(0, x2 - x1)
        pane.lassoH = Math.max(0, y2 - y1)
    }

    function applyPaneLassoSelection() {
        const selected = pane.lassoBaseSelection.slice()
        const curCX = pane.lassoCurrentX + paneList.contentX
        const curCY = pane.lassoCurrentY + paneList.contentY
        const lx1 = Math.min(pane.lassoStartContentX, curCX)
        const ly1 = Math.min(pane.lassoStartContentY, curCY)
        const lx2 = Math.max(pane.lassoStartContentX, curCX)
        const ly2 = Math.max(pane.lassoStartContentY, curCY)
        let firstIdx = -1
        let lastIdx = -1
        for (let i = 0; i < pane.entries.length; i++) {
            const entry = pane.entries[i]
            if (!entry || !entry.path) {
                continue
            }
            const iy1 = i * 35
            const iy2 = iy1 + 32
            if (0 < lx2 && paneList.width > lx1 && iy1 < ly2 && iy2 > ly1) {
                const p = String(entry.path)
                if (selected.indexOf(p) === -1) {
                    selected.push(p)
                }
                if (firstIdx < 0) {
                    firstIdx = i
                }
                lastIdx = i
            }
        }
        pane.selectionChanged(selected)
        if (pane.lassoAnchorIdx < 0 && firstIdx >= 0) {
            pane.lassoAnchorIdx = firstIdx
            pane.anchorIndex = firstIdx
        } else if (pane.lassoAnchorIdx >= 0) {
            pane.anchorIndex = pane.lassoAnchorIdx
        }
        if (lastIdx >= 0) {
            pane.cursorIndex = lastIdx
        }
        pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
    }

    function beginPaneLasso(px, py, additive) {
        pane.lassoActive = true
        pane.lassoMoved = false
        pane.lassoStartContentX = px + paneList.contentX
        pane.lassoStartContentY = py + paneList.contentY
        pane.lassoCurrentX = px
        pane.lassoCurrentY = py
        pane.lassoBaseSelection = additive ? pane.selectedPaths.slice() : []
        pane.lassoAnchorIdx = -1
        pane.edgeScrollVelocity = 0
        pane.refreshPaneLassoGeometry()
    }

    function updatePaneLasso(px, py) {
        if (!pane.lassoActive) {
            return
        }
        pane.lassoCurrentX = px
        pane.lassoCurrentY = py
        const dx = (px + paneList.contentX) - pane.lassoStartContentX
        const dy = (py + paneList.contentY) - pane.lassoStartContentY
        if (!pane.lassoMoved && Math.abs(dx) < 5 && Math.abs(dy) < 5) {
            return
        }
        pane.lassoMoved = true
        pane.updatePaneEdgeScrollVelocity(py)
        pane.refreshPaneLassoGeometry()
        pane.applyPaneLassoSelection()
    }

    function finishPaneLasso() {
        pane.lassoActive = false
        pane.lassoMoved = false
        pane.lassoW = 0
        pane.lassoH = 0
        pane.edgeScrollVelocity = 0
    }

    function handlePaneLassoWheel(wheelEvent) {
        if (!pane.lassoActive) {
            return
        }
        let deltaY = 0
        if (wheelEvent.pixelDelta && wheelEvent.pixelDelta.y !== 0) {
            deltaY = -wheelEvent.pixelDelta.y * 2.0
        } else if (wheelEvent.angleDelta && wheelEvent.angleDelta.y !== 0) {
            deltaY = -(wheelEvent.angleDelta.y / 120.0) * 180.0
        }
        if (deltaY === 0) {
            return
        }
        deltaY = Math.max(-360, Math.min(360, deltaY))
        const prevY = paneList.contentY
        paneList.contentY = pane.clampPaneContentY(prevY + deltaY)
        wheelEvent.accepted = true
        if (paneList.contentY !== prevY || pane.lassoMoved) {
            pane.lassoMoved = true
            pane.refreshPaneLassoGeometry()
            pane.applyPaneLassoSelection()
        }
    }

    function tickPaneEdgeScroll() {
        if (!pane.lassoActive || pane.edgeScrollVelocity === 0) {
            return
        }
        const prevY = paneList.contentY
        paneList.contentY = pane.clampPaneContentY(prevY + pane.edgeScrollVelocity)
        if (paneList.contentY === prevY) {
            pane.edgeScrollVelocity = 0
            return
        }
        pane.lassoMoved = true
        pane.refreshPaneLassoGeometry()
        pane.applyPaneLassoSelection()
    }

    function resolvePaneDropTargetAt(px, py) {
        const cy = py + paneList.contentY
        const idx = Math.floor(cy / 35)
        if (idx >= 0 && idx < pane.entries.length) {
            const entry = pane.entries[idx]
            if (entry && entry.kind === "directory" && entry.path) {
                const top = idx * 35
                if (cy >= top && cy <= (top + 32)) {
                    return String(entry.path)
                }
            }
        }
        return ""
    }

    function clearPaneDragState() {
        pane.itemDragPending = false
        pane.itemDragLaunched = false
        pane.itemDragPaths = []
        pane.itemDragIndex = -1
        pane.dropTargetPath = ""
        pane.dropPaneHighlight = false
    }

    Timer {
        id: paneEdgeScrollTimer
        interval: 16
        repeat: true
        running: pane.lassoActive && pane.edgeScrollVelocity !== 0
        onTriggered: pane.tickPaneEdgeScroll()
    }

    function selectRange(anchorIdx, idx) {
        const start = Math.min(anchorIdx, idx)
        const end = Math.max(anchorIdx, idx)
        const out = []
        for (let i = start; i <= end; i++) {
            if (pane.entries[i] && pane.entries[i].path) {
                out.push(String(pane.entries[i].path))
            }
        }
        return out
    }

    function isSelected(pathStr) {
        return pane.selectedPaths.indexOf(String(pathStr || "")) !== -1
    }

    function iconFor(entry) {
        if (!entry) return "\uf15b"
        return FormatHelper.detectFormatInfo(entry.name, entry.kind === "directory", entry.kind === "symlink").icon
    }

    function formatSize(bytes) {
        const val = Math.max(0, Number(bytes || 0))
        if (val < 1024) return String(val) + " B"
        if (val < 1048576) return (val / 1024).toFixed(1) + " KiB"
        if (val < 1073741824) return (val / 1048576).toFixed(1) + " MiB"
        return (val / 1073741824).toFixed(2) + " GiB"
    }

    radius: pane.rowRadius
    color: AetherBridge.surfaceContainer
    border.width: (pane.activePane || pane.dropPaneHighlight) ? 2 : 1
    border.color: pane.dropPaneHighlight
        ? AetherBridge.primary
        : (pane.activePane
            ? Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.72)
            : AetherBridge.outline)
    clip: true

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: function(mouse) {
            pane.activated()
            if (mouse.button === Qt.RightButton) {
                pane.contextMenuRequested(mouse.x, mouse.y, -1, null)
            } else {
                pane.selectionChanged([])
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 6
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            AetherButton {
                implicitWidth: 24
                implicitHeight: 24
                horizontalPadding: 3
                fontSize: 9
                variant: "ghost"
                icon: "\uf062"
                enabledState: pane.parentPath.length > 0
                onClicked: {
                    pane.activated()
                    if (pane.parentPath.length > 0) {
                        pane.navigateRequested(pane.parentPath)
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                elide: Text.ElideLeft
                text: pane.panePath.length > 0 ? pane.panePath : "/"
                color: pane.activePane ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: pane.activePane
            }

            AetherButton {
                visible: pane.selectedPaths.length > 0
                implicitHeight: 22
                horizontalPadding: 6
                fontSize: 9
                variant: "ghost"
                text: "F5"
                onClicked: pane.copyToOppositeRequested()
            }

            AetherButton {
                visible: pane.selectedPaths.length > 0
                implicitHeight: 22
                horizontalPadding: 6
                fontSize: 9
                variant: "ghost"
                text: "F6"
                onClicked: pane.moveToOppositeRequested()
            }
        }

        Item {
            id: paneListHost
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            MouseArea {
                anchors.fill: parent
                preventStealing: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onPressed: function(mouse) {
                    pane.activated()
                    if (mouse.button === Qt.LeftButton) {
                        pane.beginPaneLasso(mouse.x, mouse.y, Boolean(mouse.modifiers & Qt.ControlModifier))
                    }
                }
                onPositionChanged: function(mouse) {
                    if (mouse.buttons & Qt.LeftButton) {
                        pane.updatePaneLasso(mouse.x, mouse.y)
                    }
                }
                onReleased: function(mouse) {
                    if (mouse.button === Qt.LeftButton) {
                        const moved = pane.lassoMoved
                        pane.finishPaneLasso()
                        if (!moved && !(mouse.modifiers & Qt.ControlModifier)) {
                            pane.selectionChanged([])
                        }
                    }
                }
                onWheel: function(wheel) {
                    pane.handlePaneLassoWheel(wheel)
                }
                onCanceled: pane.finishPaneLasso()
                onClicked: function(mouse) {
                    if (mouse.button === Qt.RightButton) {
                        const pt = paneListHost.mapToItem(pane, mouse.x, mouse.y)
                        pane.contextMenuRequested(pt.x, pt.y, -1, null)
                    }
                }
            }

            ListView {
                id: paneList
                anchors.fill: parent
                spacing: 3
                clip: true
                interactive: !pane.lassoActive && !pane.itemDragPending
                model: pane.entries

                delegate: Rectangle {
                    id: rowItem
                    required property var modelData
                    required property int index
                    readonly property string rowPath: String(rowItem.modelData.path || "")
                    readonly property bool rowSelected: pane.isSelected(rowItem.rowPath)
                    readonly property bool isDropTarget: rowItem.modelData.kind === "directory"
                        && pane.dropTargetPath.length > 0
                        && pane.dropTargetPath === rowItem.rowPath

                    width: ListView.view.width
                    height: 32
                    radius: Math.max(2, pane.rowRadius - 2)
                    color: rowItem.isDropTarget
                        ? AetherBridge.primarySubtle
                        : (rowItem.rowSelected
                            ? Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.16)
                            : (rowMouse.containsMouse
                                ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.06)
                                : Qt.rgba(0, 0, 0, 0)))
                    border.width: rowItem.isDropTarget ? 2 : (rowItem.rowSelected ? 1 : 0)
                    border.color: rowItem.isDropTarget
                        ? AetherBridge.primary
                        : Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.48)

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        spacing: 8

                        Text {
                            text: pane.iconFor(rowItem.modelData)
                            color: rowItem.modelData.kind === "directory" ? pane.safeAccent : AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideMiddle
                            text: String(rowItem.modelData.name || "")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                        }

                        Rectangle {
                            readonly property string gCode: pane.gitStatusMap && pane.gitStatusMap[String(rowItem.modelData.name || "")]
                                ? String(pane.gitStatusMap[String(rowItem.modelData.name || "")])
                                : ""
                            visible: gCode.length > 0
                            implicitWidth: 18
                            implicitHeight: 16
                            radius: 3
                            color: gCode === "D"
                                ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.2)
                                : (gCode === "A"
                                    ? Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.26)
                                    : Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.14))
                            Text {
                                anchors.centerIn: parent
                                text: parent.gCode
                                color: parent.gCode === "D" ? AetherBridge.dangerColor : pane.safeAccent
                                font.pixelSize: 9
                                font.bold: true
                            }
                        }

                        Text {
                            visible: rowItem.modelData.kind !== "directory"
                            text: pane.formatSize(rowItem.modelData.size_bytes)
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.features: ({ "tnum": 1 })
                        }
                    }

                    MouseArea {
                        id: rowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onPressed: function(mouse) {
                            if (mouse.button !== Qt.LeftButton) {
                                return
                            }
                            pane.activated()
                            const ctrl = Boolean(mouse.modifiers & Qt.ControlModifier)
                            const shift = Boolean(mouse.modifiers & Qt.ShiftModifier)
                            if (!ctrl && !shift) {
                                const pt = rowItem.mapToItem(pane, mouse.x, mouse.y)
                                const dragSet = rowItem.rowSelected && pane.selectedPaths.length > 0
                                    ? pane.selectedPaths.slice()
                                    : [rowItem.rowPath]
                                pane.itemDragPending = true
                                pane.itemDragLaunched = false
                                pane.itemDragPaths = dragSet
                                pane.itemDragStartX = pt.x
                                pane.itemDragStartY = pt.y
                                pane.itemDragIndex = rowItem.index
                            } else if (ctrl) {
                                const lp = rowItem.mapToItem(paneListHost, mouse.x, mouse.y)
                                pane.beginPaneLasso(lp.x, lp.y, true)
                            }
                        }
                        onPositionChanged: function(mouse) {
                            if (!(mouse.buttons & Qt.LeftButton)) {
                                return
                            }
                            if (pane.itemDragPending && !pane.itemDragLaunched) {
                                const pt = rowItem.mapToItem(pane, mouse.x, mouse.y)
                                const threshold = Math.max(4, pane.dragThreshold)
                                if (Math.abs(pt.x - pane.itemDragStartX) >= threshold
                                    || Math.abs(pt.y - pane.itemDragStartY) >= threshold) {
                                    pane.itemDragLaunched = true
                                    if (!rowItem.rowSelected && pane.itemDragPaths.length === 1) {
                                        pane.selectionChanged(pane.itemDragPaths.slice())
                                        pane.cursorIndex = rowItem.index
                                        pane.anchorIndex = rowItem.index
                                        pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                                    }
                                    const copyMode = Boolean(mouse.modifiers & Qt.ControlModifier)
                                    const paths = pane.itemDragPaths.slice()
                                    pane.itemDragPending = false
                                    pane.itemDragLaunched = false
                                    pane.itemDragPaths = []
                                    pane.itemDragIndex = -1
                                    pane.requestExternalDrag(pt.x, pt.y, paths, copyMode)
                                }
                                return
                            }
                            if (pane.lassoActive) {
                                const lp = rowItem.mapToItem(paneListHost, mouse.x, mouse.y)
                                pane.updatePaneLasso(lp.x, lp.y)
                            }
                        }
                        onReleased: function(mouse) {
                            if (mouse.button !== Qt.LeftButton) {
                                return
                            }
                            const wasPending = pane.itemDragPending
                            const wasLaunched = pane.itemDragLaunched
                            pane.itemDragPending = false
                            pane.itemDragLaunched = false
                            pane.itemDragPaths = []
                            pane.itemDragIndex = -1
                            if (wasLaunched) {
                                return
                            }
                            if (pane.lassoActive) {
                                const moved = pane.lassoMoved
                                pane.finishPaneLasso()
                                if (moved) {
                                    return
                                }
                            }
                            const p = rowItem.rowPath
                            if ((mouse.modifiers & Qt.ShiftModifier) && pane.anchorIndex >= 0) {
                                pane.cursorIndex = rowItem.index
                                pane.selectionChanged(pane.selectRange(pane.anchorIndex, rowItem.index))
                                pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                            } else if (mouse.modifiers & Qt.ControlModifier) {
                                const copy = pane.selectedPaths.slice()
                                const pos = copy.indexOf(p)
                                if (pos === -1) copy.push(p)
                                else copy.splice(pos, 1)
                                pane.selectionChanged(copy)
                                pane.cursorIndex = rowItem.index
                                pane.anchorIndex = rowItem.index
                                pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                            } else if (wasPending) {
                                pane.selectionChanged([p])
                                pane.cursorIndex = rowItem.index
                                pane.anchorIndex = rowItem.index
                                pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                            }
                        }
                        onWheel: function(wheel) {
                            pane.handlePaneLassoWheel(wheel)
                        }
                        onCanceled: {
                            pane.finishPaneLasso()
                            pane.clearPaneDragState()
                        }
                        onClicked: function(mouse) {
                            pane.activated()
                            if (mouse.button === Qt.RightButton) {
                                const p = rowItem.rowPath
                                if (!pane.isSelected(p)) {
                                    pane.selectionChanged([p])
                                    pane.cursorIndex = rowItem.index
                                    pane.anchorIndex = rowItem.index
                                    pane.cursorChanged(pane.cursorIndex, pane.anchorIndex)
                                }
                                const pt = rowItem.mapToItem(pane, mouse.x, mouse.y)
                                pane.contextMenuRequested(pt.x, pt.y, rowItem.index, rowItem.modelData)
                            }
                        }
                        onDoubleClicked: function(mouse) {
                            if (mouse.button === Qt.LeftButton) {
                                pane.finishPaneLasso()
                                pane.clearPaneDragState()
                                pane.activated()
                                pane.entryActivated(rowItem.modelData)
                            }
                        }
                    }
                }
            }

            Rectangle {
                visible: pane.lassoActive && pane.lassoMoved
                x: pane.lassoX
                y: pane.lassoY
                width: pane.lassoW
                height: pane.lassoH
                z: 20
                radius: 3
                color: Qt.rgba(pane.safeAccent.r, pane.safeAccent.g, pane.safeAccent.b, 0.16)
                border.width: 1
                border.color: pane.safeAccent
                enabled: false
            }

            WheelHandler {
                enabled: pane.lassoActive
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                blocking: true
                onWheel: function(event) {
                    pane.handlePaneLassoWheel(event)
                }
            }

            DropArea {
                anchors.fill: parent
                function updateDrop(dragEvent) {
                    const paths = dragEvent && dragEvent.hasUrls ? FormatHelper.urlsToLocalPaths(dragEvent.urls) : []
                    const rowDir = pane.resolvePaneDropTargetAt(dragEvent.x, dragEvent.y)
                    if (rowDir.length > 0 && FormatHelper.isValidDropDirectory(rowDir, pane.panePath, paths)) {
                        pane.dropTargetPath = rowDir
                        pane.dropPaneHighlight = false
                        dragEvent.accept(Qt.CopyAction | Qt.MoveAction)
                        return
                    }
                    if (FormatHelper.isValidDropDirectory(pane.panePath, "", paths)) {
                        pane.dropTargetPath = ""
                        pane.dropPaneHighlight = true
                        dragEvent.accept(Qt.CopyAction | Qt.MoveAction)
                        return
                    }
                    pane.dropTargetPath = ""
                    pane.dropPaneHighlight = false
                    dragEvent.accepted = false
                }
                onEntered: function(dragEvent) { updateDrop(dragEvent) }
                onPositionChanged: function(dragEvent) { updateDrop(dragEvent) }
                onExited: {
                    pane.dropTargetPath = ""
                    pane.dropPaneHighlight = false
                }
                onDropped: function(dropEvent) {
                    const paths = dropEvent && dropEvent.hasUrls ? FormatHelper.urlsToLocalPaths(dropEvent.urls) : []
                    const rowDir = pane.resolvePaneDropTargetAt(dropEvent.x, dropEvent.y)
                    const mode = FormatHelper.internalDragMode(dropEvent)
                    const internal = mode.length > 0
                    const target = rowDir.length > 0 ? rowDir : pane.panePath
                    pane.dropTargetPath = ""
                    pane.dropPaneHighlight = false
                    const valid = rowDir.length > 0
                        ? FormatHelper.isValidDropDirectory(rowDir, pane.panePath, paths)
                        : FormatHelper.isValidDropDirectory(pane.panePath, "", paths)
                    if (!valid) {
                        dropEvent.accepted = false
                        return
                    }
                    const sameDir = rowDir.length === 0 && paths.every(function(p) {
                        const slash = p.lastIndexOf("/")
                        const parentDir = slash > 0 ? p.slice(0, slash) : "/"
                        return parentDir === pane.panePath
                    })
                    if (sameDir) {
                        dropEvent.accepted = false
                        return
                    }
                    const copyMode = !internal || mode === "copy"
                    pane.filesDropped(target, paths, copyMode, internal)
                    dropEvent.accept(copyMode ? Qt.CopyAction : Qt.MoveAction)
                }
            }
        }

        Text {
            visible: pane.entries.length === 0
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: AetherI18n.t("files_empty_dir")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
        }
    }
}
