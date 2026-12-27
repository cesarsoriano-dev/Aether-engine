pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: gallery

    Layout.fillWidth: true
    implicitHeight: galleryCol.implicitHeight + 28
    padding: 14

    readonly property var stylesModel: [
        { id: "classic", nameKey: "launcher_style_classic_name", descKey: "launcher_style_classic_desc" },
        { id: "spotlight", nameKey: "launcher_style_spotlight_name", descKey: "launcher_style_spotlight_desc" },
        { id: "categories", nameKey: "launcher_style_categories_name", descKey: "launcher_style_categories_desc" },
        { id: "dock", nameKey: "launcher_style_dock_name", descKey: "launcher_style_dock_desc" },
        { id: "smart-list", nameKey: "launcher_style_smart_list_name", descKey: "launcher_style_smart_list_desc" },
        { id: "carousel", nameKey: "launcher_style_carousel_name", descKey: "launcher_style_carousel_desc" },
        { id: "compact", nameKey: "launcher_style_compact_name", descKey: "launcher_style_compact_desc" },
        { id: "modular", nameKey: "launcher_style_modular_name", descKey: "launcher_style_modular_desc" }
    ]
    readonly property string persistedStyle: String(AetherBridge.launcherStyle || "classic")
    readonly property string previewStyle: String(AetherBridge.launcherPreviewStyle || "")
    readonly property bool hasPreview: gallery.previewStyle.length > 0
    readonly property int gridColumns: gallery.width >= 680 ? 4 : 2

    function applyStyle(styleId) {
        AetherBridge.setLauncherPreviewStyle("")
        AetherBridge.setLauncherStyle(String(styleId))
    }

    function tryStyle(styleId) {
        AetherBridge.setLauncherPreviewStyle(String(styleId))
    }

    function cancelPreview() {
        AetherBridge.setLauncherPreviewStyle("")
    }

    function restoreDefault() {
        AetherBridge.setLauncherPreviewStyle("")
        AetherBridge.setLauncherStyle("classic")
    }

    Component.onCompleted: AetherBridge.getLauncherConfig()

    ColumnLayout {
        id: galleryCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 14
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    text: AetherI18n.t("launcher_gallery_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 14
                    font.bold: true
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("launcher_gallery_subtitle")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }
            }

            AetherButton {
                visible: gallery.hasPreview
                implicitHeight: 28
                horizontalPadding: 10
                fontSize: 10
                variant: "secondary"
                icon: "\uf00d"
                text: AetherI18n.t("launcher_gallery_cancel_preview")
                onClicked: gallery.cancelPreview()
            }

            AetherButton {
                visible: gallery.persistedStyle !== "classic" || gallery.hasPreview
                implicitHeight: 28
                horizontalPadding: 10
                fontSize: 10
                variant: "ghost"
                icon: "\uf0e2"
                text: AetherI18n.t("launcher_gallery_reset_default")
                onClicked: gallery.restoreDefault()
            }
        }

        Rectangle {
            visible: gallery.hasPreview
            Layout.fillWidth: true
            implicitHeight: previewHintText.implicitHeight + 14
            radius: 10
            color: AetherBridge.primarySubtle
            border.width: 1
            border.color: AetherBridge.primary

            Text {
                id: previewHintText
                anchors.fill: parent
                anchors.margins: 7
                horizontalAlignment: Text.AlignHCenter
                text: AetherI18n.t("launcher_gallery_preview_hint").replace("{shortcut}", String(AetherBridge.launcherShortcutLabel || "Super + Space"))
                color: AetherBridge.onSurface
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: gallery.gridColumns
            columnSpacing: 10
            rowSpacing: 10

            Repeater {
                model: gallery.stylesModel

                Rectangle {
                    id: styleCard
                    required property var modelData
                    readonly property string styleId: String(styleCard.modelData.id)
                    readonly property bool isActive: gallery.persistedStyle === styleId
                    readonly property bool isPreview: gallery.previewStyle === styleId

                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    implicitHeight: cardInner.implicitHeight + 20
                    radius: Math.max(12, Math.min(16, AetherBridge.geometryRounding))
                    activeFocusOnTab: true
                    color: styleCard.isActive || styleCard.isPreview
                        ? AetherBridge.primarySubtle
                        : (cardHover.hovered || styleCard.activeFocus ? AetherBridge.glassSurfaceTop : AetherBridge.glassPillBg)
                    border.width: styleCard.isActive || styleCard.isPreview || styleCard.activeFocus ? 1.5 : 1
                    border.color: styleCard.isPreview
                        ? AetherBridge.secondary
                        : (styleCard.isActive ? AetherBridge.primary : AetherBridge.outline)

                    Keys.onReturnPressed: gallery.applyStyle(styleCard.styleId)
                    Keys.onEnterPressed: gallery.applyStyle(styleCard.styleId)
                    Keys.onSpacePressed: gallery.tryStyle(styleCard.styleId)

                    HoverHandler { id: cardHover }

                    ColumnLayout {
                        id: cardInner
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 10
                        spacing: 8

                        Rectangle {
                            id: thumb
                            Layout.fillWidth: true
                            implicitHeight: 74
                            radius: 9
                            color: AetherBridge.glassPopoverBottom
                            border.width: 1
                            border.color: AetherBridge.outline
                            clip: true

                            RowLayout {
                                visible: styleCard.styleId === "classic"
                                anchors.fill: parent; anchors.margins: 7; spacing: 5
                                Rectangle { Layout.preferredWidth: 20; Layout.fillHeight: true; radius: 4; color: AetherBridge.glassPillBg }
                                ColumnLayout {
                                    Layout.fillWidth: true; Layout.fillHeight: true; spacing: 4
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 9; radius: 4; color: AetherBridge.primarySubtle }
                                    GridLayout {
                                        Layout.fillWidth: true; Layout.fillHeight: true; columns: 3; rowSpacing: 4; columnSpacing: 4
                                        Repeater { model: 6; Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 4; color: AetherBridge.outline; opacity: 0.45 } }
                                    }
                                }
                            }

                            ColumnLayout {
                                visible: styleCard.styleId === "spotlight"
                                anchors.centerIn: parent; width: parent.width - 28; spacing: 5
                                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 11; radius: 5; color: AetherBridge.primarySubtle; border.width: 1; border.color: AetherBridge.primary }
                                GridLayout {
                                    Layout.fillWidth: true; columns: 4; rowSpacing: 4; columnSpacing: 4
                                    Repeater { model: 8; Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 12; radius: 4; color: AetherBridge.outline; opacity: 0.5 } }
                                }
                            }

                            ColumnLayout {
                                visible: styleCard.styleId === "categories"
                                anchors.fill: parent; anchors.margins: 8; spacing: 5
                                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 8; radius: 4; color: AetherBridge.primarySubtle }
                                GridLayout {
                                    Layout.fillWidth: true; Layout.fillHeight: true; columns: 3; rowSpacing: 4; columnSpacing: 4
                                    Repeater {
                                        model: 6
                                        Rectangle {
                                            required property int index
                                            Layout.fillWidth: true; Layout.fillHeight: true; radius: 5
                                            color: index === 0 ? AetherBridge.primary : AetherBridge.outline
                                            opacity: index === 0 ? 0.55 : 0.42
                                        }
                                    }
                                }
                            }

                            RowLayout {
                                visible: styleCard.styleId === "dock"
                                anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom; anchors.margins: 6; width: Math.round(parent.width * 0.62); spacing: 4
                                Rectangle { Layout.preferredWidth: 14; Layout.fillHeight: true; radius: 4; color: AetherBridge.primary; opacity: 0.55 }
                                ColumnLayout {
                                    Layout.fillWidth: true; Layout.fillHeight: true; spacing: 3
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 8; radius: 4; color: AetherBridge.primarySubtle }
                                    Repeater { model: 4; Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 7; radius: 3; color: AetherBridge.outline; opacity: 0.45 } }
                                    Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 4; color: AetherBridge.glassSurfaceTop }
                                }
                            }

                            RowLayout {
                                visible: styleCard.styleId === "smart-list"
                                anchors.fill: parent; anchors.margins: 7; spacing: 5
                                ColumnLayout {
                                    Layout.fillWidth: true; Layout.fillHeight: true; spacing: 3
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 8; radius: 4; color: AetherBridge.primarySubtle }
                                    Repeater {
                                        model: 4
                                        Rectangle {
                                            required property int index
                                            Layout.fillWidth: true; Layout.preferredHeight: 8; radius: 3
                                            color: index === 0 ? AetherBridge.primary : AetherBridge.outline
                                            opacity: index === 0 ? 0.5 : 0.4
                                        }
                                    }
                                }
                                Rectangle { Layout.preferredWidth: 34; Layout.fillHeight: true; radius: 5; color: AetherBridge.glassPillBg; border.width: 1; border.color: AetherBridge.outline }
                            }

                            RowLayout {
                                visible: styleCard.styleId === "carousel"
                                anchors.centerIn: parent; spacing: 6
                                Rectangle { Layout.preferredWidth: 26; Layout.preferredHeight: 34; radius: 5; color: AetherBridge.outline; opacity: 0.35 }
                                Rectangle { Layout.preferredWidth: 42; Layout.preferredHeight: 50; radius: 7; color: AetherBridge.primarySubtle; border.width: 1.5; border.color: AetherBridge.primary }
                                Rectangle { Layout.preferredWidth: 26; Layout.preferredHeight: 34; radius: 5; color: AetherBridge.outline; opacity: 0.35 }
                            }

                            ColumnLayout {
                                visible: styleCard.styleId === "compact"
                                anchors.centerIn: parent; width: Math.round(parent.width * 0.62); spacing: 4
                                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 8; radius: 4; color: AetherBridge.primarySubtle }
                                GridLayout {
                                    Layout.fillWidth: true; columns: 4; rowSpacing: 3; columnSpacing: 3
                                    Repeater { model: 8; Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 10; radius: 3; color: AetherBridge.outline; opacity: 0.48 } }
                                }
                            }

                            ColumnLayout {
                                visible: styleCard.styleId === "modular"
                                anchors.fill: parent; anchors.margins: 7; spacing: 4
                                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 15; radius: 4; color: AetherBridge.primarySubtle; border.width: 1; border.color: AetherBridge.primary }
                                RowLayout {
                                    Layout.fillWidth: true; Layout.fillHeight: true; spacing: 4
                                    Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 4; color: AetherBridge.outline; opacity: 0.45 }
                                    Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; radius: 4; color: AetherBridge.outline; opacity: 0.45 }
                                }
                                Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 12; radius: 4; color: AetherBridge.outline; opacity: 0.38 }
                            }

                            Rectangle {
                                visible: styleCard.isActive || styleCard.isPreview
                                anchors.top: parent.top; anchors.right: parent.right; anchors.margins: 5
                                implicitWidth: badgeLabel.implicitWidth + 10; implicitHeight: 16; radius: 8
                                color: styleCard.isPreview ? AetherBridge.secondary : AetherBridge.primary

                                Text {
                                    id: badgeLabel
                                    anchors.centerIn: parent
                                    text: AetherI18n.t(styleCard.isPreview ? "launcher_gallery_preview_badge" : "launcher_gallery_active")
                                    color: AetherBridge.surfaceColor
                                    font.pixelSize: 9
                                    font.bold: true
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t(String(styleCard.modelData.nameKey))
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.bold: true
                            elide: Text.ElideRight
                        }

                        Text {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 28
                            text: AetherI18n.t(String(styleCard.modelData.descKey))
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            wrapMode: Text.Wrap
                            elide: Text.ElideRight
                            maximumLineCount: 2
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            AetherButton {
                                Layout.fillWidth: true
                                implicitHeight: 26
                                horizontalPadding: 6
                                fontSize: 10
                                variant: styleCard.isPreview ? "secondary" : "ghost"
                                text: AetherI18n.t("launcher_gallery_try")
                                onClicked: gallery.tryStyle(styleCard.styleId)
                            }

                            AetherButton {
                                Layout.fillWidth: true
                                implicitHeight: 26
                                horizontalPadding: 6
                                fontSize: 10
                                variant: styleCard.isActive ? "secondary" : "primary"
                                enabled: !styleCard.isActive || styleCard.isPreview
                                text: AetherI18n.t("launcher_gallery_apply")
                                onClicked: gallery.applyStyle(styleCard.styleId)
                            }
                        }
                    }
                }
            }
        }
    }
}
