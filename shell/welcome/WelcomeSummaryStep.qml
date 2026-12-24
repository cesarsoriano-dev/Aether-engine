pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../bridge/i18n/I18nRuntime.js" as I18nRuntime
import "../components"

ColumnLayout {
    id: summaryStep

    property string selectedPreset: "daily"
    property string selectedActiveTheme: ""
    property int selectedThemeCount: 0
    property var selectedFileManager: ({ kind: "aether_files" })
    property var selectedTerminal: ({ kind: "auto" })
    property bool enableDevHud: false
    property string devRepoPath: ""
    property color safeAccent: AetherBridge.accentLabel
    property color safeAccentSubtle: Qt.rgba(AetherBridge.accentLabel.r, AetherBridge.accentLabel.g, AetherBridge.accentLabel.b, 0.14)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 10

    readonly property bool isNativeFm: !summaryStep.selectedFileManager || summaryStep.selectedFileManager.kind === "aether_files"
    readonly property string fmLabel: summaryStep.isNativeFm
        ? "AetherFiles"
        : String(summaryStep.selectedFileManager.name || summaryStep.selectedFileManager.desktop_id || "External")
    readonly property string termLabel: (summaryStep.selectedTerminal && summaryStep.selectedTerminal.kind === "command")
        ? String(summaryStep.selectedTerminal.command || "Auto")
        : AetherI18n.t("regional_auto")
    readonly property string presetLabel: {
        if (summaryStep.selectedPreset === "eco") return AetherI18n.t("welcome.profile_eco")
        if (summaryStep.selectedPreset === "developer") return AetherI18n.t("welcome.profile_dev")
        return AetherI18n.t("welcome.profile_daily")
    }
    readonly property string displayThemeName: {
        const target = summaryStep.selectedActiveTheme.length > 0
            ? summaryStep.selectedActiveTheme
            : String(AetherBridge.activeTheme || "")
        const avail = Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : []
        for (let i = 0; i < avail.length; i++) {
            const item = avail[i]
            if (item && String(item.id) === target && item.name) {
                return String(item.name)
            }
        }
        return target
    }

    readonly property var shortcutCards: summaryStep.isNativeFm
        ? [
            { keys: "Super + E", desc: AetherI18n.t("welcome.sc_files_native") },
            { keys: "Space", desc: AetherI18n.t("welcome.sc_quicklook") },
            { keys: "F3 / F4", desc: AetherI18n.t("welcome.sc_dual_term") },
            { keys: "Ctrl + Shift + V", desc: AetherI18n.t("welcome.sc_clipboard") }
        ]
        : [
            { keys: "Super + E", desc: summaryStep.fmLabel },
            { keys: "Super + Space", desc: AetherI18n.t("welcome.sc_palette") },
            { keys: "Ctrl + Shift + V", desc: AetherI18n.t("welcome.sc_clipboard") },
            { keys: "F3 / F4", desc: AetherI18n.t("welcome.sc_files_overlay") }
        ]

    spacing: 16

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.summary_heading")
            font.pixelSize: 18
            font.bold: true
            color: AetherBridge.onSurface
        }

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.summary_subtitle")
            font.pixelSize: 12
            color: AetherBridge.onSurfaceMuted
            wrapMode: Text.WordWrap
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10
        rowSpacing: 10

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: sum1.implicitHeight + 26
            cardRadius: summaryStep.rowRadius
            padding: 13
            ColumnLayout {
                id: sum1
                anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                spacing: 4
                Text { text: AetherI18n.t("welcome.step_language"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                Text {
                    Layout.fillWidth: true; elide: Text.ElideRight
                    text: I18nRuntime.languageDisplayName(AetherI18n.activeCode)
                        + " · " + (AetherBridge.effectiveTimeFormat === "hour12" ? "12h" : "24h")
                        + " · " + (AetherBridge.effectiveTempUnit === "fahrenheit" ? "°F" : "°C")
                    color: AetherBridge.onSurface; font.pixelSize: 13; font.bold: true
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: sum2.implicitHeight + 26
            cardRadius: summaryStep.rowRadius
            padding: 13
            ColumnLayout {
                id: sum2
                anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                spacing: 4
                Text { text: AetherI18n.t("welcome.step_theme"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                Text {
                    Layout.fillWidth: true; elide: Text.ElideRight
                    text: summaryStep.displayThemeName
                        + " · " + summaryStep.presetLabel
                        + (summaryStep.selectedThemeCount > 0
                            ? (" · " + AetherI18n.t("welcome.themes_count_label").replace("{count}", String(summaryStep.selectedThemeCount)))
                            : "")
                    color: AetherBridge.onSurface; font.pixelSize: 13; font.bold: true
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: sum3.implicitHeight + 26
            cardRadius: summaryStep.rowRadius
            padding: 13
            ColumnLayout {
                id: sum3
                anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                spacing: 4
                Text { text: AetherI18n.t("welcome.step_apps"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                Text {
                    Layout.fillWidth: true; elide: Text.ElideRight
                    text: summaryStep.fmLabel + " · " + summaryStep.termLabel
                    color: AetherBridge.onSurface; font.pixelSize: 13; font.bold: true
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: sum4.implicitHeight + 26
            cardRadius: summaryStep.rowRadius
            padding: 13
            ColumnLayout {
                id: sum4
                anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                spacing: 4
                Text { text: AetherI18n.t("welcome.step_modules"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10; font.bold: true }
                Text {
                    Layout.fillWidth: true; elide: Text.ElideRight
                    text: (summaryStep.enableDevHud ? "Dev HUD ON" : "Dev HUD OFF")
                        + " · " + AetherBridge.barPosition + " · " + AetherBridge.dockMode
                    color: AetherBridge.onSurface; font.pixelSize: 13; font.bold: true
                }
            }
        }
    }

    Text {
        Layout.fillWidth: true
        Layout.topMargin: 2
        text: AetherI18n.t("welcome.shortcuts_heading")
        font.pixelSize: 13
        font.bold: true
        color: AetherBridge.onSurface
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10
        rowSpacing: 10

        Repeater {
            model: summaryStep.shortcutCards

            delegate: Rectangle {
                id: scCard
                required property var modelData
                Layout.fillWidth: true
                implicitHeight: scRow.implicitHeight + 20
                radius: summaryStep.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                RowLayout {
                    id: scRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 10

                    Rectangle {
                        implicitHeight: 24
                        implicitWidth: kLbl.implicitWidth + 14
                        radius: Math.max(3, summaryStep.rowRadius - 3)
                        color: summaryStep.safeAccentSubtle
                        border.width: 1
                        border.color: Qt.rgba(summaryStep.safeAccent.r, summaryStep.safeAccent.g, summaryStep.safeAccent.b, 0.42)

                        Text {
                            id: kLbl
                            anchors.centerIn: parent
                            text: String(scCard.modelData.keys)
                            color: summaryStep.safeAccent
                            font.pixelSize: 10
                            font.bold: true
                            font.family: "monospace"
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: String(scCard.modelData.desc)
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }
            }
        }
    }
}
