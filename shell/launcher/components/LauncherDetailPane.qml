pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"
import "../../components"
import "../LauncherEngine.js" as Engine

Rectangle {
    id: pane

    property var entry: null
    property bool isFavorite: false
    property int launchCount: 0
    property real lastLaunchedUnix: 0
    property var categories: []
    property bool compactLayout: false

    signal launchRequested(var entry)
    signal toggleFavoriteRequested(string desktopId)

    readonly property bool hasEntry: pane.entry !== null && pane.entry !== undefined
    readonly property string entryName: pane.hasEntry && pane.entry.name ? String(pane.entry.name) : ""
    readonly property string entryId: pane.hasEntry && pane.entry.id ? String(pane.entry.id) : ""
    readonly property string entryDescription: pane.hasEntry
        ? Engine.appDescription(pane.entry, AetherI18n.t("launcher_no_desc"))
        : ""
    readonly property var categoryIds: Array.isArray(pane.categories) && pane.categories.length > 0
        ? pane.categories
        : (pane.hasEntry ? Engine.classifyEntryCategories(pane.entry) : [])
    readonly property string launchesLabel: pane.launchCount > 0
        ? AetherI18n.t("launcher_details_launches").replace("{count}", String(pane.launchCount))
        : ""

    color: "transparent"

    Text {
        visible: !pane.hasEntry
        anchors.centerIn: parent
        width: parent.width - 24
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: AetherI18n.t("launcher_details_empty")
        color: AetherBridge.onSurfaceMuted
        font.pixelSize: 12
    }

    RowLayout {
        visible: pane.hasEntry && pane.compactLayout
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        anchors.topMargin: 8
        anchors.bottomMargin: 8
        spacing: 12

        LauncherAppIcon {
            entry: pane.entry
            iconSize: 38
            containerRadius: 10
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: pane.entryName
                    color: AetherBridge.onSurface
                    font.pixelSize: 13
                    font.bold: true
                    elide: Text.ElideRight
                }

                Rectangle {
                    visible: pane.launchCount > 0
                    implicitWidth: compactLaunchLabel.implicitWidth + 12
                    implicitHeight: 18
                    radius: 9
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: compactLaunchLabel
                        anchors.centerIn: parent
                        text: pane.launchesLabel
                        color: AetherBridge.safeAccent
                        font.pixelSize: 10
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                text: pane.entryDescription
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                elide: Text.ElideRight
            }
        }

        AetherButton {
            implicitHeight: 30
            horizontalPadding: 10
            fontSize: 11
            variant: "secondary"
            icon: pane.isFavorite ? "\uf006" : "\uf005"
            text: ""
            onClicked: {
                if (pane.entryId.length > 0) {
                    pane.toggleFavoriteRequested(pane.entryId)
                }
            }
        }

        AetherButton {
            implicitHeight: 30
            horizontalPadding: 12
            fontSize: 11
            variant: "primary"
            icon: "\uf04b"
            text: AetherI18n.t("launcher_launch")
            onClicked: {
                if (pane.hasEntry) {
                    pane.launchRequested(pane.entry)
                }
            }
        }
    }

    ColumnLayout {
        visible: pane.hasEntry && !pane.compactLayout
        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        LauncherAppIcon {
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: 4
            entry: pane.entry
            iconSize: 56
            containerRadius: 14
        }

        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: pane.entryName
            color: AetherBridge.onSurface
            font.pixelSize: 15
            font.bold: true
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }

        Rectangle {
            visible: pane.launchCount > 0
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: wideLaunchLabel.implicitWidth + 16
            implicitHeight: 22
            radius: 11
            color: AetherBridge.primarySubtle
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: wideLaunchLabel
                anchors.centerIn: parent
                text: pane.launchesLabel
                color: AetherBridge.safeAccent
                font.pixelSize: 10
                font.bold: true
                font.features: ({ "tnum": 1 })
            }
        }

        Flickable {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 60
            contentWidth: width
            contentHeight: descText.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            Controls.ScrollBar.vertical: Controls.ScrollBar {
                id: descScroll
                policy: Controls.ScrollBar.AsNeeded
                width: 4
                contentItem: Rectangle {
                    implicitWidth: 4
                    radius: 2
                    color: AetherBridge.primary
                    opacity: descScroll.active ? 0.85 : 0.25
                }
                background: Rectangle { color: "transparent" }
            }

            Text {
                id: descText
                width: parent.width - 8
                text: pane.entryDescription
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 12
                lineHeight: 1.35
                wrapMode: Text.Wrap
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("launcher_details_category")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: pane.categoryIds
                    Rectangle {
                        id: tagChip
                        required property string modelData
                        implicitWidth: tagLabel.implicitWidth + 14
                        implicitHeight: 22
                        radius: 11
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: AetherBridge.outline

                        Text {
                            id: tagLabel
                            anchors.centerIn: parent
                            text: AetherI18n.t(Engine.categoryTitleKey(tagChip.modelData))
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                        }
                    }
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                Layout.fillWidth: true
                implicitHeight: 34
                variant: "primary"
                icon: "\uf04b"
                text: AetherI18n.t("launcher_launch")
                onClicked: {
                    if (pane.hasEntry) {
                        pane.launchRequested(pane.entry)
                    }
                }
            }

            AetherButton {
                Layout.fillWidth: true
                implicitHeight: 32
                variant: "secondary"
                icon: pane.isFavorite ? "\uf006" : "\uf005"
                text: pane.isFavorite
                    ? AetherI18n.t("launcher_unpin_favorite")
                    : AetherI18n.t("launcher_pin_favorite")
                onClicked: {
                    if (pane.entryId.length > 0) {
                        pane.toggleFavoriteRequested(pane.entryId)
                    }
                }
            }
        }
    }
}
