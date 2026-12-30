pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

ColumnLayout {
    id: sectionRoot

    required property var anchorChoices
    property string clockQuoteDraft: AetherBridge.clockWidgetQuote

    Layout.fillWidth: true
    spacing: 12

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

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: AetherI18n.t("clock_silhouette_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: [
                            { key: "auto", label: AetherI18n.t("clock_silhouette_auto") },
                            { key: "none", label: AetherI18n.t("clock_silhouette_none") },
                            { key: "scallop", label: AetherI18n.t("clock_silhouette_scallop") },
                            { key: "seal", label: AetherI18n.t("clock_silhouette_seal") },
                            { key: "prism", label: AetherI18n.t("clock_silhouette_prism") },
                            { key: "pixel_bubble", label: AetherI18n.t("clock_silhouette_pixel_bubble") }
                        ]

                        AetherButton {
                            id: silBtn
                            required property var modelData
                            text: silBtn.modelData.label
                            active: AetherBridge.clockWidgetSilhouette === silBtn.modelData.key
                            implicitHeight: 28
                            fontSize: 10
                            horizontalPadding: 10
                            onClicked: AetherBridge.requestUpdateDesktopWidgets({
                                clock_silhouette: silBtn.modelData.key
                            })
                        }
                    }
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
                        text: sectionRoot.clockQuoteDraft
                        onTextEdited: sectionRoot.clockQuoteDraft = text
                        onAccepted: AetherBridge.requestUpdateDesktopWidgets({
                            clock_quote_source_kind: "custom_override",
                            clock_quote: sectionRoot.clockQuoteDraft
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
                        clock_quote: sectionRoot.clockQuoteDraft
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
                    model: sectionRoot.anchorChoices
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
                    model: sectionRoot.anchorChoices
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
}
