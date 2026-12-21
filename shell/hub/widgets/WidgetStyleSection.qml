pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: styleCard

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
