pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"
import "FilesFormatHelper.js" as FormatHelper

Rectangle {
    id: crumbsRoot

    property string currentPath: ""
    property string homePath: ""
    property var knownSubdirs: []
    property bool editMode: false
    property bool readOnlyMode: false
    property string readOnlyLabel: ""
    property bool dragActive: false
    property string dropHighlightPath: ""
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8
    readonly property bool inputActiveFocus: crumbsRoot.editMode || pathField.activeFocus

    signal navigateRequested(string targetPath)
    signal editCancelled()
    signal dropHoveredPath(string targetPath)
    signal filesDropped(string targetPath, var paths, bool copyMode, bool isInternal)

    function segmentPathAt(px, py) {
        if (crumbsRoot.editMode || crumbsRoot.readOnlyMode) {
            return ""
        }
        if (py < 0 || py > crumbsRoot.height || px < 0 || px > crumbsRoot.width) {
            return ""
        }
        const pt = crumbsRoot.mapToItem(segRow, px, py)
        for (let i = 0; i < segRepeater.count; i++) {
            const it = segRepeater.itemAt(i)
            if (it && pt.x >= it.x && pt.x <= (it.x + it.width)) {
                return String(crumbsRoot.segments[i].path || "")
            }
        }
        return ""
    }

    readonly property var segments: {
        const raw = String(crumbsRoot.currentPath || "")
        if (raw.length === 0 || raw === "/") {
            return [{ label: "/", path: "/" }]
        }
        const parts = raw.split("/").filter(function(p) { return p.length > 0 })
        const list = [{ label: "/", path: "/" }]
        let acc = ""
        for (let i = 0; i < parts.length; i++) {
            acc += "/" + parts[i]
            list.push({ label: parts[i], path: acc })
        }
        return list
    }

    function beginEdit() {
        if (crumbsRoot.readOnlyMode) {
            return
        }
        crumbsRoot.editMode = true
        pathField.text = crumbsRoot.currentPath
        pathField.forceActiveFocus()
        pathField.selectAll()
    }

    function endEdit() {
        crumbsRoot.editMode = false
        crumbsRoot.editCancelled()
    }

    implicitHeight: 30
    radius: crumbsRoot.rowRadius
    color: AetherBridge.surfaceContainer
    border.width: Math.max(1, AetherBridge.geometryBorderSize > 0 ? 1 : 1)
    border.color: crumbsRoot.editMode && pathField.activeFocus ? AetherBridge.primary : AetherBridge.outline
    clip: true

    RowLayout {
        visible: !crumbsRoot.editMode && !crumbsRoot.readOnlyMode
        anchors.fill: parent
        anchors.leftMargin: 6
        anchors.rightMargin: 4
        spacing: 2

        Flickable {
            id: segFlick
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: segRow.implicitWidth
            contentHeight: height
            clip: true
            flickableDirection: Flickable.HorizontalFlick
            boundsBehavior: Flickable.StopAtBounds
            onContentWidthChanged: {
                if (contentWidth > width) {
                    contentX = contentWidth - width
                }
            }

            Row {
                id: segRow
                height: segFlick.height
                spacing: 2

                Repeater {
                    id: segRepeater
                    model: crumbsRoot.segments

                    Row {
                        id: segItem
                        required property var modelData
                        required property int index
                        readonly property bool isDropTarget: crumbsRoot.dragActive
                            && crumbsRoot.dropHighlightPath.length > 0
                            && crumbsRoot.dropHighlightPath === String(segItem.modelData.path)
                        height: segRow.height
                        spacing: 2

                        Text {
                            visible: segItem.index > 1
                            anchors.verticalCenter: parent.verticalCenter
                            text: "›"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            implicitWidth: segLabel.implicitWidth + 12
                            implicitHeight: 22
                            radius: AetherBridge.isPixelArtTheme ? 2 : 6
                            border.width: segItem.isDropTarget ? 1.5 : 0
                            border.color: AetherBridge.primary
                            color: segItem.isDropTarget
                                ? AetherBridge.primarySubtle
                                : (segMouse.containsMouse
                                    ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.12)
                                    : (segItem.index === crumbsRoot.segments.length - 1
                                        ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.08)
                                        : Qt.rgba(0, 0, 0, 0)))

                            Text {
                                id: segLabel
                                anchors.centerIn: parent
                                text: String(segItem.modelData.label)
                                color: segItem.index === crumbsRoot.segments.length - 1
                                    ? AetherBridge.onSurface
                                    : AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                font.bold: segItem.index === crumbsRoot.segments.length - 1
                            }

                            MouseArea {
                                id: segMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: crumbsRoot.navigateRequested(String(segItem.modelData.path))
                            }
                        }
                    }
                }
            }
        }

        AetherButton {
            implicitWidth: 26
            implicitHeight: 24
            horizontalPadding: 4
            fontSize: 10
            variant: "ghost"
            icon: "\uf304"
            onClicked: crumbsRoot.beginEdit()
        }
    }

    Text {
        visible: crumbsRoot.readOnlyMode
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        verticalAlignment: Text.AlignVCenter
        text: crumbsRoot.readOnlyLabel
        color: AetherBridge.onSurface
        font.pixelSize: 11
        font.bold: true
    }

    Controls.TextField {
        id: pathField
        visible: crumbsRoot.editMode && !crumbsRoot.readOnlyMode
        anchors.fill: parent
        anchors.leftMargin: 8
        anchors.rightMargin: 8
        color: AetherBridge.onSurface
        font.pixelSize: 11
        background: null
        Keys.onEscapePressed: crumbsRoot.endEdit()
        Keys.onTabPressed: function(event) {
            const raw = text.trim()
            const base = crumbsRoot.currentPath.length > 0 ? crumbsRoot.currentPath : "/"
            const slash = raw.lastIndexOf("/")
            const dirPart = slash >= 0 ? (slash === 0 ? "/" : raw.slice(0, slash)) : base
            const prefix = (slash >= 0 ? raw.slice(slash + 1) : raw).toLowerCase()
            if (dirPart === base && Array.isArray(crumbsRoot.knownSubdirs)) {
                for (let i = 0; i < crumbsRoot.knownSubdirs.length; i++) {
                    const name = String(crumbsRoot.knownSubdirs[i] || "")
                    if (name.toLowerCase().indexOf(prefix) === 0) {
                        text = (base === "/" ? "/" : (base + "/")) + name
                        cursorPosition = text.length
                        event.accepted = true
                        return
                    }
                }
            }
            event.accepted = true
        }
        onAccepted: {
            let clean = text.trim()
            if (clean === "~" && crumbsRoot.homePath.length > 0) {
                clean = crumbsRoot.homePath
            } else if (clean.indexOf("~/") === 0 && crumbsRoot.homePath.length > 0) {
                clean = crumbsRoot.homePath + clean.slice(1)
            }
            crumbsRoot.editMode = false
            if (clean.length > 0) {
                crumbsRoot.navigateRequested(clean)
            } else {
                crumbsRoot.editCancelled()
            }
        }
    }

    DropArea {
        anchors.fill: parent
        enabled: !crumbsRoot.editMode && !crumbsRoot.readOnlyMode
        function updateTarget(dragEvent) {
            const target = crumbsRoot.segmentPathAt(dragEvent.x, dragEvent.y)
            const paths = dragEvent && dragEvent.hasUrls ? FormatHelper.urlsToLocalPaths(dragEvent.urls) : []
            if (FormatHelper.isValidDropDirectory(target, crumbsRoot.currentPath, paths)) {
                crumbsRoot.dropHoveredPath(target)
                dragEvent.accept(Qt.CopyAction | Qt.MoveAction)
            } else {
                crumbsRoot.dropHoveredPath("")
                dragEvent.accepted = false
            }
        }
        onEntered: function(dragEvent) { updateTarget(dragEvent) }
        onPositionChanged: function(dragEvent) { updateTarget(dragEvent) }
        onExited: crumbsRoot.dropHoveredPath("")
        onDropped: function(dropEvent) {
            const target = crumbsRoot.segmentPathAt(dropEvent.x, dropEvent.y)
            const paths = dropEvent && dropEvent.hasUrls ? FormatHelper.urlsToLocalPaths(dropEvent.urls) : []
            const mode = FormatHelper.internalDragMode(dropEvent)
            const internal = mode.length > 0
            crumbsRoot.dropHoveredPath("")
            if (!FormatHelper.isValidDropDirectory(target, crumbsRoot.currentPath, paths)) {
                dropEvent.accepted = false
                return
            }
            const copyMode = !internal || mode === "copy"
            crumbsRoot.filesDropped(target, paths, copyMode, internal)
            dropEvent.accept(copyMode ? Qt.CopyAction : Qt.MoveAction)
        }
    }
}
