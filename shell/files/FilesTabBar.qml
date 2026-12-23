pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

RowLayout {
    id: tabBar

    property var tabs: []
    property int activeIndex: 0
    property bool dualPane: false
    property bool shelfOpen: false
    property int shelfCount: 0
    property bool showGit: true
    property var gitStatus: null
    property bool termLogOpen: false
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 7

    signal tabSelected(int idx)
    signal tabClosed(int idx)
    signal newTabRequested()
    signal toggleDualPaneRequested()
    signal toggleShelfRequested()
    signal toggleGitRequested()
    signal findDuplicatesRequested()
    signal toggleTermLogRequested()
    signal openTerminalRequested()

    readonly property real accentLum: 0.2126 * tabBar.safeAccent.r + 0.7152 * tabBar.safeAccent.g + 0.0722 * tabBar.safeAccent.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property color activeBg: Qt.rgba(tabBar.safeAccent.r, tabBar.safeAccent.g, tabBar.safeAccent.b, 0.16)
    readonly property color activeBorder: Qt.rgba(tabBar.safeAccent.r, tabBar.safeAccent.g, tabBar.safeAccent.b, 0.55)

    Layout.fillWidth: true
    spacing: 4

    Flickable {
        Layout.fillWidth: true
        implicitHeight: 28
        contentWidth: tabsRow.implicitWidth
        contentHeight: 28
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Row {
            id: tabsRow
            spacing: 4
            height: 28

            Repeater {
                model: tabBar.tabs

                Rectangle {
                    id: tabChip
                    required property var modelData
                    required property int index
                    readonly property bool isActive: tabChip.index === tabBar.activeIndex

                    height: 26
                    width: Math.max(90, Math.min(180, tabInner.implicitWidth + 16))
                    radius: tabBar.rowRadius
                    color: tabChip.isActive ? tabBar.activeBg : AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: tabChip.isActive ? tabBar.activeBorder : AetherBridge.outline

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: tabBar.tabSelected(tabChip.index)
                    }

                    RowLayout {
                        id: tabInner
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 6
                        spacing: 6

                        Text {
                            text: "\uf07b"
                            color: tabChip.isActive ? tabBar.safeAccent : AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                        }

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: String(tabChip.modelData.title || "/")
                            color: tabChip.isActive ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                            font.bold: tabChip.isActive
                        }

                        Rectangle {
                            visible: tabBar.tabs.length > 1
                            implicitWidth: 16
                            implicitHeight: 16
                            radius: 4
                            color: closeArea.containsMouse
                                ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.14)
                                : Qt.rgba(0, 0, 0, 0)

                            Text {
                                anchors.centerIn: parent
                                text: "\uf00d"
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                            }

                            MouseArea {
                                id: closeArea
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: tabBar.tabClosed(tabChip.index)
                            }
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        visible: tabBar.showGit && tabBar.gitStatus !== null && Boolean(tabBar.gitStatus.is_repo)
        implicitHeight: 24
        implicitWidth: Math.min(170, gitRow.implicitWidth + 14)
        radius: tabBar.rowRadius
        color: tabBar.activeBg
        border.width: 1
        border.color: tabBar.activeBorder

        RowLayout {
            id: gitRow
            anchors.centerIn: parent
            spacing: 4

            Text {
                text: "\uf126"
                color: tabBar.safeAccent
                font.pixelSize: 10
            }
            Text {
                text: {
                    if (!tabBar.gitStatus) return ""
                    const b = String(tabBar.gitStatus.branch || "HEAD")
                    const d = Number(tabBar.gitStatus.dirty_count || 0)
                    const u = Number(tabBar.gitStatus.untracked_count || 0)
                    const suffix = (d + u) > 0 ? (" · " + String(d + u)) : ""
                    return b + suffix
                }
                elide: Text.ElideRight
                color: AetherBridge.onSurface
                font.pixelSize: 10
                font.bold: true
            }
        }
    }

    AetherButton {
        implicitWidth: 26
        implicitHeight: 26
        horizontalPadding: 3
        fontSize: 10
        variant: "ghost"
        icon: "\uf067"
        onClicked: tabBar.newTabRequested()
    }

    AetherButton {
        implicitHeight: 26
        horizontalPadding: 7
        fontSize: 10
        variant: "ghost"
        active: tabBar.showGit
        icon: "\uf126"
        text: "Git"
        onClicked: tabBar.toggleGitRequested()
    }

    AetherButton {
        implicitWidth: 26
        implicitHeight: 26
        horizontalPadding: 3
        fontSize: 10
        variant: "ghost"
        icon: "\uf24d"
        onClicked: tabBar.findDuplicatesRequested()
    }

    AetherButton {
        implicitHeight: 26
        horizontalPadding: 8
        fontSize: 10
        variant: "ghost"
        active: tabBar.dualPane
        icon: "\uf0db"
        text: "F3"
        onClicked: tabBar.toggleDualPaneRequested()
    }

    AetherButton {
        implicitHeight: 26
        horizontalPadding: 8
        fontSize: 10
        variant: "ghost"
        active: tabBar.shelfOpen || tabBar.shelfCount > 0
        icon: "\uf291"
        text: tabBar.shelfCount > 0 ? String(tabBar.shelfCount) : ""
        onClicked: tabBar.toggleShelfRequested()
    }

    AetherButton {
        implicitWidth: 26
        implicitHeight: 26
        horizontalPadding: 3
        fontSize: 10
        variant: "ghost"
        active: tabBar.termLogOpen
        icon: "\uf0cb"
        onClicked: tabBar.toggleTermLogRequested()
    }

    AetherButton {
        implicitWidth: 26
        implicitHeight: 26
        horizontalPadding: 3
        fontSize: 10
        variant: "ghost"
        icon: "\uf120"
        onClicked: tabBar.openTerminalRequested()
    }
}
