pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../bridge/i18n/I18nRuntime.js" as I18nRuntime
import "../components"

ColumnLayout {
    id: langStep

    property color safeAccent: AetherBridge.accentLabel
    property color safeAccentSubtle: Qt.rgba(AetherBridge.accentLabel.r, AetherBridge.accentLabel.g, AetherBridge.accentLabel.b, 0.14)
    property color accentBadgeBg: AetherBridge.primary
    property color accentBadgeFg: AetherBridge.surfaceColor
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 10

    readonly property var sampleDate: new Date(2026, 11, 24, 21, 30, 0)
    readonly property bool isRegionalAuto: AetherBridge.regionalTimeFormat === "auto"
        && AetherBridge.regionalTempUnit === "auto"
        && AetherBridge.regionalWeekStart === "auto"
    readonly property string livePreviewText: {
        const weekLabel = AetherBridge.effectiveWeekStart === "sunday"
            ? AetherI18n.t("regional_sunday")
            : AetherI18n.t("regional_monday")
        const dayPart = AetherI18n.formatDateLong(langStep.sampleDate)
        const timePart = AetherBridge.formatClockShort(langStep.sampleDate)
        const tempPart = AetherBridge.formatTemp(22)
        return dayPart + "  ·  " + timePart + "  ·  " + tempPart + "  ·  " + weekLabel
    }

    spacing: 16

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.lang_heading")
            font.pixelSize: 18
            font.bold: true
            color: AetherBridge.onSurface
        }

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.lang_subtitle")
            font.pixelSize: 12
            color: AetherBridge.onSurfaceMuted
            wrapMode: Text.WordWrap
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 4
        columnSpacing: 10
        rowSpacing: 10

        Repeater {
            model: I18nRuntime.FALLBACK_LANG_CODES

            delegate: AetherGlassCard {
                id: langCard
                required property var modelData
                readonly property string code: String(modelData || "")
                readonly property bool selected: AetherI18n.activeCode === I18nRuntime.normalizeLangCode(code)

                Layout.fillWidth: true
                implicitHeight: 62
                interactive: true
                active: langCard.selected
                cardRadius: langStep.rowRadius
                padding: 12
                onClicked: AetherBridge.requestSetUiLanguage(langCard.code)

                RowLayout {
                    anchors.fill: parent
                    spacing: 9

                    Rectangle {
                        Layout.preferredWidth: 40
                        Layout.preferredHeight: 26
                        radius: Math.max(3, langStep.rowRadius - 3)
                        color: langCard.selected ? langStep.accentBadgeBg : langStep.safeAccentSubtle

                        Text {
                            anchors.centerIn: parent
                            text: langCard.code.toUpperCase()
                            font.pixelSize: 9
                            font.bold: true
                            color: langCard.selected ? langStep.accentBadgeFg : langStep.safeAccent
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: I18nRuntime.languageDisplayName(langCard.code)
                        font.pixelSize: 12
                        font.bold: langCard.selected
                        color: AetherBridge.onSurface
                        elide: Text.ElideRight
                    }

                    Text {
                        visible: langCard.selected
                        text: "\uf00c"
                        font.pixelSize: 11
                        color: langStep.safeAccent
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: regionalCol.implicitHeight + 32
        cardRadius: langStep.rowRadius
        padding: 16

        ColumnLayout {
            id: regionalCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf0ac"
                    text: AetherI18n.t("regional_title")
                    iconColor: langStep.safeAccent
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }

                AetherButton {
                    implicitHeight: 28
                    fontSize: 10
                    horizontalPadding: 12
                    active: langStep.isRegionalAuto
                    text: AetherI18n.t("welcome.regional_auto_btn")
                    onClicked: AetherBridge.requestSetRegionalFormat("auto", "auto", "auto")
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 46
                radius: langStep.rowRadius
                color: langStep.safeAccentSubtle
                border.width: 1
                border.color: Qt.rgba(langStep.safeAccent.r, langStep.safeAccent.g, langStep.safeAccent.b, 0.34)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    spacing: 10

                    Text {
                        text: AetherI18n.t("welcome.regional_preview_label")
                        color: langStep.safeAccent
                        font.pixelSize: 11
                        font.bold: true
                    }

                    Text {
                        Layout.fillWidth: true
                        text: langStep.livePreviewText
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                        font.features: ({ "tnum": 1 })
                        elide: Text.ElideRight
                    }
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 3
                columnSpacing: 16
                rowSpacing: 6

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: AetherI18n.t("regional_clock_format")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.bold: true
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        AetherButton {
                            Layout.fillWidth: true; implicitHeight: 30; fontSize: 11
                            text: "12h"
                            active: AetherBridge.effectiveTimeFormat === "hour12"
                            onClicked: AetherBridge.requestSetRegionalFormat("hour12", AetherBridge.regionalTempUnit, AetherBridge.regionalWeekStart)
                        }
                        AetherButton {
                            Layout.fillWidth: true; implicitHeight: 30; fontSize: 11
                            text: "24h"
                            active: AetherBridge.effectiveTimeFormat === "hour24"
                            onClicked: AetherBridge.requestSetRegionalFormat("hour24", AetherBridge.regionalTempUnit, AetherBridge.regionalWeekStart)
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: AetherI18n.t("regional_temp_unit")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.bold: true
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        AetherButton {
                            Layout.fillWidth: true; implicitHeight: 30; fontSize: 11
                            text: "°C"
                            active: AetherBridge.effectiveTempUnit === "celsius"
                            onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, "celsius", AetherBridge.regionalWeekStart)
                        }
                        AetherButton {
                            Layout.fillWidth: true; implicitHeight: 30; fontSize: 11
                            text: "°F"
                            active: AetherBridge.effectiveTempUnit === "fahrenheit"
                            onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, "fahrenheit", AetherBridge.regionalWeekStart)
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: AetherI18n.t("regional_week_start")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.bold: true
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        AetherButton {
                            Layout.fillWidth: true; implicitHeight: 30; fontSize: 11
                            text: AetherI18n.t("regional_monday")
                            active: AetherBridge.effectiveWeekStart === "monday"
                            onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, AetherBridge.regionalTempUnit, "monday")
                        }
                        AetherButton {
                            Layout.fillWidth: true; implicitHeight: 30; fontSize: 11
                            text: AetherI18n.t("regional_sunday")
                            active: AetherBridge.effectiveWeekStart === "sunday"
                            onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, AetherBridge.regionalTempUnit, "sunday")
                        }
                    }
                }
            }
        }
    }
}
