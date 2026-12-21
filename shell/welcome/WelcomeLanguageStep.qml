pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../bridge/i18n/I18nRuntime.js" as I18nRuntime
import "../components"

ColumnLayout {
    id: langStep

    spacing: 14

    property var languageCodes: I18nRuntime.FALLBACK_LANG_CODES.slice()

    function applyDiscoveredFiles(rawOutput) {
        const lines = String(rawOutput || "").split(/\r?\n/)
        const discovered = []
        for (let i = 0; i < lines.length; i++) {
            const name = lines[i].trim()
            if (name.endsWith(".json")) {
                const code = name.slice(0, name.length - 5)
                if (code.length > 0 && discovered.indexOf(code) < 0) {
                    discovered.push(code)
                }
            }
        }
        if (discovered.length > 0) {
            discovered.sort(function (a, b) {
                const ia = I18nRuntime.FALLBACK_LANG_CODES.indexOf(a)
                const ib = I18nRuntime.FALLBACK_LANG_CODES.indexOf(b)
                if (ia >= 0 && ib >= 0) {
                    return ia - ib
                }
                if (ia >= 0) {
                    return -1
                }
                if (ib >= 0) {
                    return 1
                }
                return a.localeCompare(b)
            })
            langStep.languageCodes = discovered
        }
    }

    Process {
        id: langScanner
        running: true
        command: ["ls", "-1", I18nRuntime.langDirectoryPath(AetherI18n.i18nBaseUrl)]
        stdout: StdioCollector {
            onStreamFinished: langStep.applyDiscoveredFiles(this.text)
        }
    }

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
        font.pixelSize: 13
        color: AetherBridge.onSurfaceMuted
        wrapMode: Text.WordWrap
    }

    GridView {
        id: langGrid
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        cellWidth: Math.max(180, Math.floor(width / 2))
        cellHeight: 68
        model: langStep.languageCodes

        delegate: Item {
            id: langDelegate
            required property var modelData
            readonly property string code: String(modelData || "")
            readonly property bool selected: AetherI18n.activeCode === I18nRuntime.normalizeLangCode(code)
            width: langGrid.cellWidth
            height: langGrid.cellHeight

            AetherGlassCard {
                anchors.fill: parent
                anchors.margins: 6
                interactive: true
                active: langDelegate.selected
                padding: 12
                onClicked: AetherBridge.requestSetUiLanguage(langDelegate.code)

                RowLayout {
                    anchors.fill: parent
                    spacing: 10

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 26
                        radius: 6
                        color: langDelegate.selected ? AetherBridge.primary : AetherBridge.primarySubtle
                        Text {
                            anchors.centerIn: parent
                            text: langDelegate.code.toUpperCase()
                            font.pixelSize: 10
                            font.bold: true
                            color: langDelegate.selected ? AetherBridge.surfaceColor : AetherBridge.primary
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: I18nRuntime.languageDisplayName(langDelegate.code)
                        font.pixelSize: 13
                        font.bold: langDelegate.selected
                        color: AetherBridge.onSurface
                        elide: Text.ElideRight
                    }

                    Text {
                        visible: langDelegate.selected
                        text: "✓"
                        font.pixelSize: 14
                        font.bold: true
                        color: AetherBridge.primary
                    }
                }
            }
        }
    }
}
