pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import "../../bridge"
import "../../components"
import "../LauncherEngine.js" as Engine

Item {
    id: card

    property var itemData: null
    property int distance: 0
    property bool interactive: true

    signal activated()
    signal launchRequested(var entry)
    signal toggleFavoriteRequested(string desktopId)
    signal contextMenuRequested(var entry, real sceneX, real sceneY)

    readonly property bool isCenter: card.distance === 0
    readonly property int absDist: Math.abs(card.distance)
    readonly property var entry: card.itemData ? card.itemData.entry : null
    readonly property string entryId: card.entry && card.entry.id ? String(card.entry.id) : ""
    readonly property string entryName: card.entry && card.entry.name ? String(card.entry.name) : ""
    readonly property string entryDesc: card.entry
        ? Engine.appDescription(card.entry, AetherI18n.t("launcher_no_desc"))
        : ""
    readonly property bool isFavorite: Boolean(card.itemData && card.itemData.isFavorite)
    readonly property int launchCount: card.itemData ? Number(card.itemData.launchCount || 0) : 0
    readonly property string primaryCategory: card.itemData ? String(card.itemData.primaryCategory || "other") : "other"
    readonly property real targetScale: card.isCenter ? 1.0 : (card.absDist === 1 ? 0.76 : 0.62)
    readonly property real targetOpacity: card.isCenter ? 1.0 : (card.absDist === 1 ? 0.56 : 0.26)
    readonly property int cardWidth: card.isCenter ? 292 : 264
    readonly property int cardHeight: card.isCenter ? 318 : 292

    width: card.cardWidth
    height: card.cardHeight
    scale: card.targetScale
    opacity: card.targetOpacity
    z: 10 - card.absDist

    Behavior on scale {
        enabled: AetherBridge.effectiveMotionMs > 0
        NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
    }
    Behavior on opacity {
        enabled: AetherBridge.effectiveMotionMs > 0
        NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
    }

    RectangularShadow {
        visible: card.isCenter
        anchors.fill: body
        radius: Math.max(18, AetherBridge.geometryRounding + 4)
        blur: 28
        spread: 2
        color: AetherBridge.luminousHalo
        opacity: AetherBridge.resolvedGlowLevel === "vivid" ? 0.85 : 0.60
    }

    Rectangle {
        id: body
        anchors.fill: parent
        radius: Math.max(18, AetherBridge.geometryRounding + 4)
        gradient: Gradient {
            GradientStop { position: 0.0; color: card.isCenter ? AetherBridge.glassPopoverTop : AetherBridge.glassSurfaceTop }
            GradientStop { position: 1.0; color: card.isCenter ? AetherBridge.glassPopoverBottom : AetherBridge.glassPillBg }
        }
        border.width: card.isCenter ? 1.5 : 1
        border.color: card.isCenter
            ? AetherBridge.primary
            : (cardMouse.containsMouse ? AetherBridge.outline : Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.7))

        MouseArea {
            id: cardMouse
            anchors.fill: parent
            enabled: card.interactive
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.PointingHandCursor
            onClicked: function (mouse) {
                if (mouse.button === Qt.RightButton) {
                    if (card.isCenter && card.entry) {
                        const pt = cardMouse.mapToItem(null, mouse.x, mouse.y)
                        card.contextMenuRequested(card.entry, pt.x, pt.y)
                    }
                    return
                }
                if (card.isCenter && card.entry) {
                    card.launchRequested(card.entry)
                } else {
                    card.activated()
                }
            }
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: card.isCenter ? 20 : 16
            spacing: card.isCenter ? 10 : 8

            RowLayout {
                visible: card.isCenter
                Layout.fillWidth: true
                spacing: 6

                Rectangle {
                    implicitWidth: catChipLabel.implicitWidth + 14
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: catChipLabel
                        anchors.centerIn: parent
                        text: AetherI18n.t(Engine.categoryTitleKey(card.primaryCategory))
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                Rectangle {
                    visible: card.launchCount > 0
                    implicitWidth: launchBadgeLabel.implicitWidth + 12
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: launchBadgeLabel
                        anchors.centerIn: parent
                        text: AetherI18n.t("launcher_details_launches").replace("{count}", String(card.launchCount))
                        color: AetherBridge.safeAccent
                        font.pixelSize: 10
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                    }
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    implicitWidth: 28
                    implicitHeight: 28
                    radius: 9
                    color: favMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: card.isFavorite ? AetherBridge.primary : AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: card.isFavorite ? "\uf005" : "\uf006"
                        color: card.isFavorite ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                        font.pixelSize: 12
                    }

                    MouseArea {
                        id: favMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (card.entryId.length > 0) {
                                card.toggleFavoriteRequested(card.entryId)
                            }
                        }
                    }
                }
            }

            Item { Layout.fillHeight: !card.isCenter }

            LauncherAppIcon {
                Layout.alignment: Qt.AlignHCenter
                entry: card.entry
                iconSize: card.isCenter ? 88 : 68
                containerRadius: card.isCenter ? 22 : 16
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: card.entryName
                    color: AetherBridge.onSurface
                    font.pixelSize: card.isCenter ? 18 : 15
                    font.bold: true
                    elide: Text.ElideRight
                    maximumLineCount: 1
                }

                Text {
                    visible: card.isCenter
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignTop
                    text: card.entryDesc
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 12
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                    maximumLineCount: 2
                }
            }

            Item { Layout.fillHeight: true }

            AetherButton {
                visible: card.isCenter
                Layout.fillWidth: true
                implicitHeight: 36
                variant: "primary"
                icon: "\uf04b"
                text: AetherI18n.t("launcher_launch")
                onClicked: {
                    if (card.entry) {
                        card.launchRequested(card.entry)
                    }
                }
            }
        }
    }
}
