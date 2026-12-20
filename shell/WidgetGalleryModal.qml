pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

// Native Desktop Widget Gallery modal (WlrLayer.Overlay).
// Mounted strictly under Loader { active: AetherBridge.widgetGalleryVisible } in shell.qml
// -> 0 MB RAM and 0 FPS when closed.
PanelWindow {
    id: galleryWindow

    signal closeRequested()

    readonly property var widgetCatalog: [
        { kind: "clock", icon: "\uf017", nameKey: "wgt_name_clock", descKey: "wgt_desc_clock" },
        { kind: "system_hardware", icon: "\uf2db", nameKey: "wgt_name_system_hardware", descKey: "wgt_desc_system_hardware" },
        { kind: "media_player", icon: "\uf001", nameKey: "wgt_name_media_player", descKey: "wgt_desc_media_player" },
        { kind: "network_monitor", icon: "\uf1eb", nameKey: "wgt_name_network_monitor", descKey: "wgt_desc_network_monitor" },
        { kind: "audio_visualizer", icon: "\uf8f2", nameKey: "wgt_name_audio_visualizer", descKey: "wgt_desc_audio_visualizer" },
        { kind: "weather", icon: "\uf6c4", nameKey: "wgt_name_weather", descKey: "wgt_desc_weather" },
        { kind: "quick_notes", icon: "\uf249", nameKey: "wgt_name_quick_notes", descKey: "wgt_desc_quick_notes" },
        { kind: "calendar", icon: "\uf073", nameKey: "wgt_name_calendar", descKey: "wgt_desc_calendar" },
        { kind: "focus_timer", icon: "\uf252", nameKey: "wgt_name_focus_timer", descKey: "wgt_desc_focus_timer" },
        { kind: "theme_pet", icon: "\uf1b0", nameKey: "wgt_name_theme_pet", descKey: "wgt_desc_theme_pet" }
    ]

    function closeGallery() {
        galleryWindow.closeRequested()
    }

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:widget-gallery"
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    // Translucent backdrop dismissing the gallery on outside click.
    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.46)

        MouseArea {
            anchors.fill: parent
            onClicked: galleryWindow.closeGallery()
        }
    }

    ClippingRectangle {
        id: modalShell
        anchors.centerIn: parent
        width: Math.min(parent.width - 80, 920)
        height: Math.min(parent.height - 80, 690)
        radius: Math.max(14, AetherBridge.geometryRounding + 2)
        color: "transparent"
        border.width: 1
        border.color: AetherBridge.outline
        focus: true

        Keys.onEscapePressed: galleryWindow.closeGallery()

        // Absorb clicks inside modal so backdrop does not dismiss.
        MouseArea {
            anchors.fill: parent
        }

        // Frosted glass backdrop gradient coupled to active theme.
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: AetherBridge.glassPopoverTop }
                GradientStop { position: 1.0; color: AetherBridge.glassPopoverBottom }
            }
        }

        // 1px specular glass top edge.
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            anchors.topMargin: 1
            height: 1
            color: AetherBridge.specularHighlight
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 20
            spacing: 14

            // =================================================================
            // HEADER: Title + Subtitle + "Edit positions on screen" + Close
            // =================================================================
            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    AetherIconLabel {
                        icon: "\uf009"
                        text: AetherI18n.t("wgt_gallery_title")
                        iconColor: AetherBridge.primary
                        textColor: AetherBridge.onSurface
                        iconSize: 16
                        fontSize: 16
                        bold: true
                        gap: 9
                    }

                    Text {
                        text: AetherI18n.t("wgt_gallery_subtitle")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }

                AetherButton {
                    icon: "\uf047"
                    text: AetherI18n.t("wgt_edit_positions")
                    active: true
                    onClicked: AetherBridge.requestSetWidgetEditMode(true)
                }

                AetherButton {
                    icon: "\uf00d"
                    text: ""
                    onClicked: galleryWindow.closeGallery()
                }
            }

            // =================================================================
            // ONE-CLICK PRESETS + WIDGET STYLE SELECTOR BAR
            // =================================================================
            AetherGlassCard {
                Layout.fillWidth: true
                implicitHeight: toolbarCol.implicitHeight + 22
                padding: 11

                ColumnLayout {
                    id: toolbarCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            Layout.fillWidth: true
                            icon: "\uf009"
                            text: AetherI18n.t("wgt_preset_classic")
                            active: AetherBridge.activeWidgetPreset === "aether_classic"
                            onClicked: AetherBridge.requestApplyWidgetLayoutPreset("aether_classic")
                        }
                        AetherButton {
                            Layout.fillWidth: true
                            icon: "\uf252"
                            text: AetherI18n.t("wgt_preset_focus")
                            active: AetherBridge.activeWidgetPreset === "minimal_focus"
                            onClicked: AetherBridge.requestApplyWidgetLayoutPreset("minimal_focus")
                        }
                        AetherButton {
                            Layout.fillWidth: true
                            icon: "\uf2db"
                            text: AetherI18n.t("wgt_preset_monitor")
                            active: AetherBridge.activeWidgetPreset === "system_monitor"
                            onClicked: AetherBridge.requestApplyWidgetLayoutPreset("system_monitor")
                        }
                        AetherButton {
                            Layout.fillWidth: true
                            icon: "\uf017"
                            text: AetherI18n.t("wgt_preset_clean")
                            active: AetherBridge.activeWidgetPreset === "clean_canvas"
                            onClicked: AetherBridge.requestApplyWidgetLayoutPreset("clean_canvas")
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            Layout.fillWidth: true
                            text: AetherI18n.t("wgt_style_follow_theme")
                            active: AetherBridge.widgetStyleSourceKind === "theme_default"
                            onClicked: AetherBridge.requestUpdateDesktopWidgets({ style_source_kind: "theme_default" })
                        }
                        AetherButton {
                            Layout.fillWidth: true
                            text: AetherI18n.t("wgt_style_glass")
                            active: AetherBridge.widgetStyleSourceKind === "custom_override"
                                && AetherBridge.resolvedWidgetStyle === "luminous_glass"
                            onClicked: AetherBridge.requestUpdateDesktopWidgets({ surface_style: "luminous_glass" })
                        }
                        AetherButton {
                            Layout.fillWidth: true
                            text: AetherI18n.t("wgt_style_minimal")
                            active: AetherBridge.widgetStyleSourceKind === "custom_override"
                                && AetherBridge.resolvedWidgetStyle === "frosted_minimal"
                            onClicked: AetherBridge.requestUpdateDesktopWidgets({ surface_style: "frosted_minimal" })
                        }
                        AetherButton {
                            Layout.fillWidth: true
                            text: AetherI18n.t("wgt_style_technical")
                            active: AetherBridge.widgetStyleSourceKind === "custom_override"
                                && AetherBridge.resolvedWidgetStyle === "technical_frame"
                            onClicked: AetherBridge.requestUpdateDesktopWidgets({ surface_style: "technical_frame" })
                        }
                    }
                }
            }

            // =================================================================
            // 10 NATIVE WIDGETS CATALOG GRID WITH LIVE AESTHETIC MINI-PREVIEWS
            // =================================================================
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Flickable {
                    id: galleryFlick
                    anchors.fill: parent
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    contentWidth: width
                    contentHeight: catalogGrid.implicitHeight + 16

                    Controls.ScrollBar.vertical: Controls.ScrollBar {
                        id: galleryScroll
                        policy: Controls.ScrollBar.AsNeeded
                        width: 5
                        contentItem: Rectangle {
                            implicitWidth: 4
                            radius: 2
                            color: AetherBridge.primary
                            opacity: galleryScroll.active ? 0.85 : 0.30
                        }
                        background: Rectangle { color: "transparent" }
                    }

                    GridLayout {
                        id: catalogGrid
                        width: galleryFlick.width - 10
                        columns: 2
                        columnSpacing: 12
                        rowSpacing: 12

                        Repeater {
                            model: galleryWindow.widgetCatalog

                            AetherGlassCard {
                                id: widgetTile
                                required property var modelData
                                readonly property string wKind: String(modelData.kind)
                                readonly property bool onDesktop: AetherBridge.isWidgetVisible(wKind)

                                Layout.fillWidth: true
                                implicitHeight: 150
                                padding: 12
                                active: widgetTile.onDesktop
                                surfaceVariant: AetherBridge.resolvedWidgetStyle

                                RowLayout {
                                    anchors.fill: parent
                                    spacing: 12

                                    // Aesthetic theme-coupled miniature preview box (0 FPS static).
                                    Rectangle {
                                        Layout.preferredWidth: 112
                                        Layout.fillHeight: true
                                        radius: Math.max(8, AetherBridge.geometryRounding - 4)
                                        color: Qt.rgba(
                                            AetherBridge.surfaceColor.r,
                                            AetherBridge.surfaceColor.g,
                                            AetherBridge.surfaceColor.b,
                                            0.55
                                        )
                                        border.width: 1
                                        border.color: widgetTile.onDesktop
                                            ? Qt.rgba(AetherBridge.primary.r, AetherBridge.primary.g, AetherBridge.primary.b, 0.55)
                                            : AetherBridge.outline

                                        // Clock preview
                                        Column {
                                            visible: widgetTile.wKind === "clock"
                                            anchors.centerIn: parent
                                            spacing: 2
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "12:45"
                                                color: AetherBridge.onSurface
                                                font.pixelSize: 22
                                                font.bold: true
                                            }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "Aether"
                                                color: AetherBridge.primary
                                                font.pixelSize: 10
                                                font.italic: true
                                            }
                                        }

                                        // System hardware preview
                                        Row {
                                            visible: widgetTile.wKind === "system_hardware"
                                            anchors.centerIn: parent
                                            spacing: 6
                                            Repeater {
                                                model: [0.65, 0.45, 0.80]
                                                Rectangle {
                                                    id: hwPreviewBar
                                                    required property real modelData
                                                    width: 18
                                                    height: 44
                                                    radius: 6
                                                    color: AetherBridge.primarySubtle
                                                    Rectangle {
                                                        anchors.left: parent.left
                                                        anchors.right: parent.right
                                                        anchors.bottom: parent.bottom
                                                        height: Math.round(parent.height * hwPreviewBar.modelData)
                                                        radius: 6
                                                        color: AetherBridge.primary
                                                    }
                                                }
                                            }
                                        }

                                        // Media player preview
                                        Column {
                                            visible: widgetTile.wKind === "media_player"
                                            anchors.centerIn: parent
                                            spacing: 6
                                            width: 86
                                            Row {
                                                spacing: 6
                                                Rectangle {
                                                    width: 26; height: 26; radius: 6
                                                    color: AetherBridge.primarySubtle
                                                    Text { anchors.centerIn: parent; text: "\uf001"; color: AetherBridge.primary; font.pixelSize: 12 }
                                                }
                                                Column {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    spacing: 3
                                                    Rectangle { width: 48; height: 5; radius: 2; color: AetherBridge.onSurface; opacity: 0.8 }
                                                    Rectangle { width: 32; height: 4; radius: 2; color: AetherBridge.onSurfaceMuted; opacity: 0.6 }
                                                }
                                            }
                                            Rectangle {
                                                width: 82; height: 4; radius: 2; color: AetherBridge.primarySubtle
                                                Rectangle { width: 52; height: 4; radius: 2; color: AetherBridge.primary }
                                            }
                                        }

                                        // Network monitor preview
                                        Column {
                                            visible: widgetTile.wKind === "network_monitor"
                                            anchors.centerIn: parent
                                            spacing: 5
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "↓ 4.2 MB/s"
                                                color: AetherBridge.primary
                                                font.pixelSize: 11
                                                font.bold: true
                                            }
                                            Row {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                spacing: 3
                                                Repeater {
                                                    model: [10, 18, 14, 24, 16, 28, 20]
                                                    Rectangle {
                                                        required property int modelData
                                                        width: 7
                                                        height: modelData
                                                        radius: 3
                                                        anchors.bottom: parent ? parent.bottom : undefined
                                                        color: AetherBridge.primary
                                                        opacity: 0.72
                                                    }
                                                }
                                            }
                                        }

                                        // Audio visualizer preview
                                        Row {
                                            visible: widgetTile.wKind === "audio_visualizer"
                                            anchors.centerIn: parent
                                            spacing: 4
                                            Repeater {
                                                model: [14, 28, 42, 24, 38, 46, 22, 30, 16]
                                                Rectangle {
                                                    required property int modelData
                                                    width: 6
                                                    height: modelData
                                                    radius: 3
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    color: AetherBridge.primary
                                                }
                                            }
                                        }

                                        // Weather preview
                                        Column {
                                            visible: widgetTile.wKind === "weather"
                                            anchors.centerIn: parent
                                            spacing: 4
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "\uf185  22°"
                                                color: AetherBridge.primary
                                                font.pixelSize: 18
                                                font.bold: true
                                            }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "18° · 24°"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 10
                                            }
                                        }

                                        // Quick notes preview
                                        Column {
                                            visible: widgetTile.wKind === "quick_notes"
                                            anchors.centerIn: parent
                                            spacing: 5
                                            width: 82
                                            Repeater {
                                                model: [72, 58, 66]
                                                Row {
                                                    id: notePreviewRow
                                                    required property int modelData
                                                    spacing: 5
                                                    Rectangle { width: 7; height: 7; radius: 3.5; color: AetherBridge.primary; anchors.verticalCenter: parent.verticalCenter }
                                                    Rectangle { width: notePreviewRow.modelData; height: 5; radius: 2.5; color: AetherBridge.onSurface; opacity: 0.75; anchors.verticalCenter: parent.verticalCenter }
                                                }
                                            }
                                        }

                                        // Calendar preview
                                        Grid {
                                            visible: widgetTile.wKind === "calendar"
                                            anchors.centerIn: parent
                                            columns: 5
                                            spacing: 4
                                            Repeater {
                                                model: 15
                                                Rectangle {
                                                    required property int index
                                                    width: 12; height: 12; radius: 3
                                                    color: index === 7 ? AetherBridge.primary : AetherBridge.primarySubtle
                                                }
                                            }
                                        }

                                        // Focus Pomodoro timer preview
                                        Column {
                                            visible: widgetTile.wKind === "focus_timer"
                                            anchors.centerIn: parent
                                            spacing: 4
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "25:00"
                                                color: AetherBridge.primary
                                                font.pixelSize: 20
                                                font.bold: true
                                            }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "\uf04b  \uf021"
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 10
                                            }
                                        }

                                        // Theme pet preview
                                        Column {
                                            visible: widgetTile.wKind === "theme_pet"
                                            anchors.centerIn: parent
                                            spacing: 4
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: "\uf1b0"
                                                color: AetherBridge.primary
                                                font.pixelSize: 26
                                            }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: AetherBridge.activeTheme
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 10
                                            }
                                        }
                                    }

                                    // Info + On-Desktop Badge + Add/Remove Action
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        spacing: 6

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6

                                            AetherIconLabel {
                                                icon: String(widgetTile.modelData.icon)
                                                text: AetherI18n.t(String(widgetTile.modelData.nameKey))
                                                iconColor: AetherBridge.primary
                                                textColor: AetherBridge.onSurface
                                                iconSize: 13
                                                fontSize: 12
                                                bold: true
                                                gap: 6
                                                Layout.fillWidth: true
                                            }

                                            Rectangle {
                                                visible: widgetTile.onDesktop
                                                implicitWidth: badgeLbl.implicitWidth + 12
                                                implicitHeight: 18
                                                radius: 9
                                                color: AetherBridge.primarySubtle
                                                border.width: 1
                                                border.color: AetherBridge.primary

                                                Text {
                                                    id: badgeLbl
                                                    anchors.centerIn: parent
                                                    text: AetherI18n.t("wgt_on_desktop")
                                                    color: AetherBridge.primary
                                                    font.pixelSize: 9
                                                    font.bold: true
                                                }
                                            }
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: AetherI18n.t(String(widgetTile.modelData.descKey))
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 11
                                            wrapMode: Text.WordWrap
                                            maximumLineCount: 2
                                            elide: Text.ElideRight
                                        }

                                        Item { Layout.fillHeight: true }

                                        AetherButton {
                                            Layout.fillWidth: true
                                            active: !widgetTile.onDesktop
                                            text: widgetTile.onDesktop
                                                ? AetherI18n.t("wgt_remove_from_desktop")
                                                : AetherI18n.t("wgt_add_to_desktop")
                                            onClicked: {
                                                if (widgetTile.onDesktop) {
                                                    AetherBridge.requestRemoveDesktopWidget(widgetTile.wKind)
                                                } else {
                                                    AetherBridge.requestAddDesktopWidget(widgetTile.wKind)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Soft scroll fades top & bottom (0 FPS static).
                Rectangle {
                    visible: galleryFlick.contentY > 2
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.rightMargin: 8
                    height: 18
                    z: 4
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: AetherBridge.glassPopoverTop }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }

                Rectangle {
                    visible: !galleryFlick.atYEnd
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.rightMargin: 8
                    height: 20
                    z: 4
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: "transparent" }
                        GradientStop { position: 1.0; color: AetherBridge.glassPopoverBottom }
                    }
                }
            }
        }
    }
}
