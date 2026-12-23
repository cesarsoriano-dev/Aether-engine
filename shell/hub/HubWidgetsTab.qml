pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"
import "widgets"

ColumnLayout {
    id: widgetsTab

    spacing: 12

    readonly property var anchorChoices: [
        { id: "top_left", label: "TL" },
        { id: "top_center", label: "TC" },
        { id: "top_right", label: "TR" },
        { id: "center", label: "C" },
        { id: "bottom_left", label: "BL" },
        { id: "bottom_center", label: "BC" },
        { id: "bottom_right", label: "BR" }
    ]

    function desktopWidgetsStatusText() {
        const st = AetherBridge.desktopWidgetsState
        if (st === "suspended_by_game_mode") return AetherI18n.t("widgets_status_gaming")
        if (st === "suspended_by_eco_mode") return AetherI18n.t("widgets_status_eco")
        if (st === "suspended_by_fullscreen") return AetherI18n.t("widgets_status_fullscreen")
        if (st === "disabled_by_user" || !AetherBridge.desktopWidgetsEnabled) return AetherI18n.t("widgets_status_disabled")
        return AetherI18n.t("widgets_status_active")
    }

    RowLayout {
        Layout.fillWidth: true

        Text {
            text: AetherI18n.t("widgets_title")
            color: AetherBridge.onSurface
            font.pixelSize: 16
            font.bold: true
        }

        Item { Layout.fillWidth: true }

        Rectangle {
            implicitWidth: wgtStateText.implicitWidth + 18
            implicitHeight: 26
            radius: 13
            color: AetherBridge.desktopWidgetsActive
                ? AetherBridge.primarySubtle
                : AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.desktopWidgetsActive
                ? AetherBridge.primary
                : AetherBridge.outline

            Text {
                id: wgtStateText
                anchors.centerIn: parent
                text: widgetsTab.desktopWidgetsStatusText()
                color: AetherBridge.desktopWidgetsActive
                    ? AetherBridge.primary
                    : AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                font.bold: true
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: wgtGalleryBar.implicitHeight + 24
        padding: 12
        showGlow: true

        RowLayout {
            id: wgtGalleryBar
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf009"
                text: AetherI18n.t("wgt_customize_btn")
                active: true
                onClicked: AetherBridge.requestToggleWidgetGallery()
            }

            AetherButton {
                icon: "\uf047"
                text: AetherI18n.t("wgt_edit_positions")
                active: AetherBridge.widgetEditModeActive
                onClicked: AetherBridge.requestSetWidgetEditMode(true)
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: wgtMasterCol.implicitHeight + 28

        ColumnLayout {
            id: wgtMasterCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                AetherIconLabel {
                    icon: "\uf2d2"
                    text: AetherI18n.t("widgets_master")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }
                Item { Layout.fillWidth: true }
                AetherSwitch {
                    checked: AetherBridge.desktopWidgetsEnabled
                    onToggled: function (checked) {
                        AetherBridge.requestUpdateDesktopWidgets({ enabled: checked })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                AetherIconLabel {
                    icon: "\uf11b"
                    text: AetherI18n.t("widgets_auto_gaming")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurfaceMuted
                    iconSize: 13
                    fontSize: 12
                    gap: 8
                }
                Item { Layout.fillWidth: true }
                AetherSwitch {
                    checked: AetherBridge.widgetsAutoSuspendGaming
                    onToggled: function (checked) {
                        AetherBridge.requestUpdateDesktopWidgets({ auto_suspend_in_gaming: checked })
                    }
                }
            }
        }
    }

    WidgetStyleSection {}

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: wgtModulesCol.implicitHeight + 28

        ColumnLayout {
            id: wgtModulesCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            Text {
                text: AetherI18n.t("widgets_modules_title")
                color: AetherBridge.primary
                font.pixelSize: 12
                font.bold: true
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 3
                columnSpacing: 8
                rowSpacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf2db"
                    text: AetherI18n.t("hw_widget_title")
                    active: AetherBridge.hwWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ hw_enabled: !AetherBridge.hwWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf001"
                    text: AetherI18n.t("media_widget_title")
                    active: AetherBridge.mediaWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ media_enabled: !AetherBridge.mediaWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf1eb"
                    text: AetherI18n.t("net_widget_title")
                    active: AetherBridge.networkWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ network_enabled: !AetherBridge.networkWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf001"
                    text: AetherI18n.t("visualizer_widget_label")
                    active: AetherBridge.visualizerWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ visualizer_enabled: !AetherBridge.visualizerWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf073"
                    text: AetherI18n.t("wgt_name_calendar")
                    active: AetherBridge.calendarWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ calendar_enabled: !AetherBridge.calendarWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf252"
                    text: AetherI18n.t("wgt_name_focus_timer")
                    active: AetherBridge.focusTimerWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ focus_timer_enabled: !AetherBridge.focusTimerWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf121"
                    text: AetherI18n.t("wgt_name_dev_hud")
                    active: AetherBridge.devHudWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ dev_hud_enabled: !AetherBridge.devHudWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf017"
                    text: AetherI18n.t("clock_widget_title")
                    active: AetherBridge.clockWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ clock_enabled: !AetherBridge.clockWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf0c2"
                    text: AetherI18n.t("weather_widget_title")
                    active: AetherBridge.weatherWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ weather_enabled: !AetherBridge.weatherWidgetEnabled })
                }
                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf249"
                    text: AetherI18n.t("notes_widget_title")
                    active: AetherBridge.notesWidgetEnabled
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ notes_enabled: !AetherBridge.notesWidgetEnabled })
                }
            }
        }
    }

    WidgetClockHardwareSection {
        anchorChoices: widgetsTab.anchorChoices
    }

    WidgetWeatherNotesSection {}

    WidgetPetSection {
        anchorChoices: widgetsTab.anchorChoices
    }
}
