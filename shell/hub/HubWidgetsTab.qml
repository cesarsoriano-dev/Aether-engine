pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

// Section 3: Desktop Widgets Suite, Follow-Theme Controls & Animated Pet (lazy-loaded).
ColumnLayout {
    id: widgetsTab

    spacing: 12

    property string petAssetDraft: AetherBridge.petCustomPath
    property string clockQuoteDraft: AetherBridge.clockWidgetQuote
    property string weatherCityDraft: AetherBridge.weatherLocation
    property string newNoteDraft: ""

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

    // Featured entry point to Native Widget Gallery & Screen Drag-and-Drop Edit Mode.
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

    // Master Power & Gaming Auto-Suspend Card.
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

    // Theme-Coupled Widget Visual Style Card (ThemeDefault vs CustomOverride).
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: wgtStyleCol.implicitHeight + 28

        ColumnLayout {
            id: wgtStyleCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                AetherIconLabel {
                    icon: "\uf53f"
                    text: AetherI18n.t("widget_style_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }
                Item { Layout.fillWidth: true }
                Rectangle {
                    implicitWidth: styleModeBadge.implicitWidth + 14
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.widgetStyleSourceKind === "theme_default"
                        ? AetherBridge.primarySubtle
                        : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.widgetStyleSourceKind === "theme_default"
                        ? AetherBridge.primary
                        : AetherBridge.outline
                    Text {
                        id: styleModeBadge
                        anchors.centerIn: parent
                        text: AetherBridge.widgetStyleSourceKind === "theme_default"
                            ? AetherBridge.activeTheme
                            : AetherI18n.t("widget_style_custom")
                        color: AetherBridge.widgetStyleSourceKind === "theme_default"
                            ? AetherBridge.primary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf53f"
                    text: AetherI18n.t("widget_style_follow_theme")
                    active: AetherBridge.widgetStyleSourceKind === "theme_default"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                        style_source_kind: "theme_default"
                    })
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf1de"
                    text: AetherI18n.t("widget_style_custom")
                    active: AetherBridge.widgetStyleSourceKind === "custom_override"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                        style_source_kind: "custom_override",
                        surface_style: AetherBridge.resolvedWidgetStyle,
                        gauge_style: AetherBridge.resolvedGaugeStyle,
                        accent_glow: AetherBridge.resolvedGlowLevel
                    })
                }
            }

            ColumnLayout {
                visible: AetherBridge.widgetStyleSourceKind === "custom_override"
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("widget_surface_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("surface_luminous")
                        active: AetherBridge.resolvedWidgetStyle === "luminous_glass"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            surface_style: "luminous_glass"
                        })
                    }
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("surface_frosted")
                        active: AetherBridge.resolvedWidgetStyle === "frosted_minimal"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            surface_style: "frosted_minimal"
                        })
                    }
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("surface_technical")
                        active: AetherBridge.resolvedWidgetStyle === "technical_frame"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            surface_style: "technical_frame"
                        })
                    }
                }

                Text {
                    text: AetherI18n.t("widget_gauge_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("gauge_radial")
                        active: AetherBridge.resolvedGaugeStyle === "radial_arc"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            gauge_style: "radial_arc"
                        })
                    }
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("gauge_linear")
                        active: AetherBridge.resolvedGaugeStyle === "linear_bar"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            gauge_style: "linear_bar"
                        })
                    }
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("gauge_compact")
                        active: AetherBridge.resolvedGaugeStyle === "compact_numeric"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            gauge_style: "compact_numeric"
                        })
                    }
                }

                Text {
                    text: AetherI18n.t("widget_glow_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("glow_subtle")
                        active: AetherBridge.resolvedGlowLevel === "subtle"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            accent_glow: "subtle"
                        })
                    }
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("glow_vivid")
                        active: AetherBridge.resolvedGlowLevel === "vivid"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            accent_glow: "vivid"
                        })
                    }
                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 28
                        text: AetherI18n.t("glow_none")
                        active: AetherBridge.resolvedGlowLevel === "none"
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            style_source_kind: "custom_override",
                            accent_glow: "none"
                        })
                    }
                }
            }
        }
    }

    // Modular Desktop Widgets Toggles (System, Media, Network, Clock, Weather, Notes, Pet).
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

    // Clock Widget Card.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: clockCfgCol.implicitHeight + 28

        ColumnLayout {
            id: clockCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                AetherIconLabel {
                    icon: "\uf017"
                    text: AetherI18n.t("clock_widget_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }
                Item { Layout.fillWidth: true }
                AetherSwitch {
                    checked: AetherBridge.clockWidgetEnabled
                    onToggled: function (checked) {
                        AetherBridge.requestUpdateDesktopWidgets({ clock_enabled: checked })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("clock_format_24h")
                    active: AetherBridge.clockWidgetFormat === "hour24"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ clock_format: "hour24" })
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("clock_format_12h")
                    active: AetherBridge.clockWidgetFormat === "hour12"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ clock_format: "hour12" })
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    radius: 8
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: clockQuoteInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                    TextInput {
                        id: clockQuoteInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: Text.AlignVCenter
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        clip: true
                        text: widgetsTab.clockQuoteDraft
                        onTextEdited: widgetsTab.clockQuoteDraft = text
                        onAccepted: AetherBridge.requestUpdateDesktopWidgets({
                            clock_quote_source_kind: "custom_override",
                            clock_quote: widgetsTab.clockQuoteDraft
                        })

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            visible: clockQuoteInput.text.length === 0
                            text: AetherI18n.t("clock_quote_ph")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }
                    }
                }

                AetherButton {
                    text: AetherI18n.t("apply")
                    variant: "primary"
                    implicitHeight: 34
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                        clock_quote_source_kind: "custom_override",
                        clock_quote: widgetsTab.clockQuoteDraft
                    })
                }

                AetherButton {
                    icon: "\uf53f"
                    text: AetherI18n.t("clock_quote_follow_theme")
                    variant: "ghost"
                    active: AetherBridge.clockQuoteSourceKind === "theme_default"
                    implicitHeight: 34
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                        clock_quote_source_kind: "theme_default"
                    })
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Text {
                    text: AetherI18n.t("widget_scale") + " (" + AetherBridge.clockWidgetScale + "%)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 110
                }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 50
                    to: 200
                    stepSize: 5
                    value: AetherBridge.clockWidgetScale
                    onMoved: function (val) {
                        AetherBridge.requestUpdateDesktopWidgets({ clock_scale: Math.round(val) })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    text: AetherI18n.t("widget_anchor")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 70
                }
                Repeater {
                    model: widgetsTab.anchorChoices
                    AetherButton {
                        id: clkAnchorBtn
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 28
                        horizontalPadding: 6
                        text: String(clkAnchorBtn.modelData.label)
                        active: AetherBridge.clockWidgetAnchor === String(clkAnchorBtn.modelData.id)
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            clock_anchor: String(clkAnchorBtn.modelData.id)
                        })
                    }
                }
            }
        }
    }

    // Hardware Telemetry Widget Card.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: hwCfgCol.implicitHeight + 28

        ColumnLayout {
            id: hwCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                AetherIconLabel {
                    icon: "\uf2db"
                    text: AetherI18n.t("hw_widget_card_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }
                Item { Layout.fillWidth: true }
                AetherSwitch {
                    checked: AetherBridge.hwWidgetEnabled
                    onToggled: function (checked) {
                        AetherBridge.requestUpdateDesktopWidgets({ hw_enabled: checked })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Text {
                    text: AetherI18n.t("widget_scale") + " (" + AetherBridge.hwWidgetScale + "%)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 110
                }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 50
                    to: 200
                    stepSize: 5
                    value: AetherBridge.hwWidgetScale
                    onMoved: function (val) {
                        AetherBridge.requestUpdateDesktopWidgets({ hw_scale: Math.round(val) })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    text: AetherI18n.t("widget_anchor")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 70
                }
                Repeater {
                    model: widgetsTab.anchorChoices
                    AetherButton {
                        id: hwAnchorBtn
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 28
                        horizontalPadding: 6
                        text: String(hwAnchorBtn.modelData.label)
                        active: AetherBridge.hwWidgetAnchor === String(hwAnchorBtn.modelData.id)
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            hw_anchor: String(hwAnchorBtn.modelData.id)
                        })
                    }
                }
            }
        }
    }

    // Weather City & Quick Notes Manager Card.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: weatherNotesCol.implicitHeight + 28

        ColumnLayout {
            id: weatherNotesCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf0c2"
                text: AetherI18n.t("weather_widget_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    radius: 8
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: weatherCityInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                    TextInput {
                        id: weatherCityInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: Text.AlignVCenter
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        clip: true
                        text: widgetsTab.weatherCityDraft
                        onTextEdited: widgetsTab.weatherCityDraft = text
                        onAccepted: AetherBridge.requestSetWeatherLocation(widgetsTab.weatherCityDraft)

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            visible: weatherCityInput.text.length === 0
                            text: AetherI18n.t("weather_city_ph")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }
                    }
                }

                AetherButton {
                    text: AetherI18n.t("apply")
                    variant: "primary"
                    implicitHeight: 34
                    onClicked: AetherBridge.requestSetWeatherLocation(widgetsTab.weatherCityDraft)
                }

                AetherButton {
                    icon: "\uf021"
                    text: ""
                    variant: "ghost"
                    implicitHeight: 34
                    onClicked: AetherBridge.requestRefreshWeather()
                }

                AetherButton {
                    text: AetherI18n.t("weather_clear")
                    variant: "ghost"
                    implicitHeight: 34
                    enabledState: AetherBridge.weatherLocation.length > 0
                    onClicked: {
                        widgetsTab.weatherCityDraft = ""
                        AetherBridge.requestSetWeatherLocation("")
                    }
                }
            }

            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline }

            AetherIconLabel {
                icon: "\uf249"
                text: AetherI18n.t("notes_widget_title") + " (" + AetherBridge.quickNotes.length + "/12)"
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    radius: 8
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: newNoteInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                    TextInput {
                        id: newNoteInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: Text.AlignVCenter
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        clip: true
                        text: widgetsTab.newNoteDraft
                        onTextEdited: widgetsTab.newNoteDraft = text
                        onAccepted: {
                            AetherBridge.requestAddQuickNote(widgetsTab.newNoteDraft)
                            widgetsTab.newNoteDraft = ""
                        }

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            visible: newNoteInput.text.length === 0
                            text: AetherI18n.t("notes_add_ph")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }
                    }
                }

                AetherButton {
                    icon: "\uf067"
                    text: AetherI18n.t("notes_add_btn")
                    variant: "primary"
                    implicitHeight: 34
                    onClicked: {
                        AetherBridge.requestAddQuickNote(widgetsTab.newNoteDraft)
                        widgetsTab.newNoteDraft = ""
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Repeater {
                    model: AetherBridge.quickNotes

                    RowLayout {
                        id: hubNoteItem
                        required property var modelData
                        readonly property bool isDone: String(hubNoteItem.modelData.state) === "completed"
                        Layout.fillWidth: true
                        spacing: 8

                        AetherButton {
                            icon: hubNoteItem.isDone ? "\uf14a" : "\uf096"
                            variant: "ghost"
                            implicitHeight: 26
                            horizontalPadding: 6
                            onClicked: AetherBridge.requestToggleQuickNote(hubNoteItem.modelData.id)
                        }

                        Text {
                            text: String(hubNoteItem.modelData.text || "")
                            color: hubNoteItem.isDone ? AetherBridge.onSurfaceMuted : AetherBridge.onSurface
                            font.pixelSize: 11
                            font.strikeout: hubNoteItem.isDone
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        AetherButton {
                            icon: "\uf1f8"
                            variant: "ghost"
                            implicitHeight: 26
                            horizontalPadding: 6
                            onClicked: AetherBridge.requestRemoveQuickNote(hubNoteItem.modelData.id)
                        }
                    }
                }
            }
        }
    }

    // Animated Desktop Pet Companion Card.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: petCfgCol.implicitHeight + 28

        ColumnLayout {
            id: petCfgCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                AetherIconLabel {
                    icon: "\uf1b0"
                    text: AetherI18n.t("pet_widget_title")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.primary
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }
                Rectangle {
                    implicitWidth: petSourceLabel.implicitWidth + 14
                    implicitHeight: 22
                    radius: 11
                    color: AetherBridge.petAssetSourceKind === "theme_default"
                        ? AetherBridge.primarySubtle
                        : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: AetherBridge.petAssetSourceKind === "theme_default"
                        ? AetherBridge.primary
                        : AetherBridge.outline

                    Text {
                        id: petSourceLabel
                        anchors.centerIn: parent
                        text: AetherBridge.petAssetSourceKind === "theme_default"
                            ? AetherI18n.t("pet_source_theme") + " (" + AetherBridge.activeTheme + ")"
                            : AetherI18n.t("pet_source_custom")
                        color: AetherBridge.petAssetSourceKind === "theme_default"
                            ? AetherBridge.primary
                            : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }
                }
                Item { Layout.fillWidth: true }
                AetherSwitch {
                    checked: AetherBridge.petWidgetEnabled
                    onToggled: function (checked) {
                        AetherBridge.requestUpdateDesktopWidgets({ pet_enabled: checked })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf04c"
                    text: AetherI18n.t("pet_mode_static")
                    active: AetherBridge.petMotionMode === "static"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "static" })
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf554"
                    text: AetherI18n.t("pet_mode_patrol")
                    active: AetherBridge.petMotionMode === "patrol_bottom"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "patrol_bottom" })
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf0b2"
                    text: AetherI18n.t("pet_mode_wallpaper")
                    active: AetherBridge.petMotionMode === "patrol_wallpaper"
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "patrol_wallpaper" })
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Text {
                    text: AetherI18n.t("pet_speed") + " (" + AetherBridge.petSpeed + " px/s)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 130
                }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 20
                    to: 240
                    stepSize: 5
                    value: AetherBridge.petSpeed
                    onMoved: function (val) {
                        AetherBridge.requestUpdateDesktopWidgets({ pet_speed: Math.round(val) })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Text {
                    text: AetherI18n.t("widget_scale") + " (" + AetherBridge.petScale + "%)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 130
                }
                AetherSlider {
                    Layout.fillWidth: true
                    from: 50
                    to: 250
                    stepSize: 5
                    value: AetherBridge.petScale
                    onMoved: function (val) {
                        AetherBridge.requestUpdateDesktopWidgets({ pet_scale: Math.round(val) })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    text: AetherI18n.t("widget_anchor")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    Layout.preferredWidth: 70
                }
                Repeater {
                    model: widgetsTab.anchorChoices
                    AetherButton {
                        id: petAnchorBtn
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 28
                        horizontalPadding: 6
                        text: String(petAnchorBtn.modelData.label)
                        active: AetherBridge.petAnchor === String(petAnchorBtn.modelData.id)
                        onClicked: AetherBridge.requestUpdateDesktopWidgets({
                            pet_anchor: String(petAnchorBtn.modelData.id)
                        })
                    }
                }
            }

            // Custom GIF / WebP path input + Apply / Reset to built-in Mascot.
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    radius: 8
                    color: AetherBridge.glassPillBg
                    border.width: 1
                    border.color: petPathInput.activeFocus
                        ? AetherBridge.primary
                        : AetherBridge.outline

                    TextInput {
                        id: petPathInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: Text.AlignVCenter
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        clip: true
                        text: widgetsTab.petAssetDraft
                        onTextEdited: widgetsTab.petAssetDraft = text
                        onAccepted: AetherBridge.requestSetDesktopPetAsset(widgetsTab.petAssetDraft)

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            visible: petPathInput.text.length === 0
                            text: AetherI18n.t("pet_asset_ph")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                }

                AetherButton {
                    text: AetherI18n.t("apply")
                    variant: "primary"
                    implicitHeight: 34
                    onClicked: AetherBridge.requestSetDesktopPetAsset(widgetsTab.petAssetDraft)
                }

                AetherButton {
                    text: AetherI18n.t("pet_asset_clear")
                    variant: "ghost"
                    implicitHeight: 34
                    enabledState: AetherBridge.petAssetSourceKind !== "theme_default"
                    onClicked: {
                        widgetsTab.petAssetDraft = ""
                        AetherBridge.requestUseThemeDefaultPet()
                    }
                }
            }
        }
    }
}
