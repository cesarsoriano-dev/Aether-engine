pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../components"

AetherGlassCard {
    id: catalogCard

    Layout.fillWidth: true
    padding: 14

    readonly property int defaultThemeBytes: 16 * 1024 * 1024
    readonly property string registryFilePath: {
        const raw = String(Qt.resolvedUrl("../../themes/registry.json"))
        return raw.startsWith("file://") ? raw.slice(7) : raw
    }

    property var catalogThemes: []
    property var selectedMap: ({})
    property string searchQuery: ""
    property string statusMessage: ""
    property bool statusIsError: false

    readonly property var installedMap: {
        const map = ({})
        const list = Array.isArray(AetherBridge.availableThemes) ? AetherBridge.availableThemes : []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (item && item.id) {
                map[String(item.id)] = true
            }
        }
        return map
    }

    readonly property var packsModel: [
        {
            id: "essentials",
            labelKey: "catalog_pack_essentials",
            ids: ["evergreen", "biolum-mycelium", "glacial", "sakura-cherry", "synthwave-84"]
        },
        {
            id: "dark-editorial",
            labelKey: "catalog_pack_dark",
            mode: "dark"
        },
        {
            id: "light-paper",
            labelKey: "catalog_pack_light",
            mode: "light"
        },
        {
            id: "pixel-art",
            labelKey: "catalog_pack_pixel",
            ids: ["cyber-bit", "gameboy-sage", "pixel-arcade", "pixel-dungeon", "pixel-lofi", "pixel-valley"]
        },
        {
            id: "cyber-synth",
            labelKey: "catalog_pack_cyber",
            ids: ["acid-mandala", "chroma-flow", "crt-phosphor", "cyber-bit", "deep-cosmos", "event-horizon", "prog-prism", "synthwave-84"]
        },
        {
            id: "all-50",
            labelKey: "catalog_pack_all",
            all: true
        }
    ]

    readonly property var filteredCatalog: {
        const q = catalogCard.searchQuery.trim().toLowerCase()
        const out = []
        for (let i = 0; i < catalogCard.catalogThemes.length; i++) {
            const item = catalogCard.catalogThemes[i]
            if (!item) continue
            if (q.length > 0) {
                const hay = (String(item.id || "") + " " + String(item.name || "") + " " + String(item.mode || "")).toLowerCase()
                if (hay.indexOf(q) === -1) continue
            }
            out.push(item)
        }
        return out
    }

    readonly property var diskMetrics: {
        let selectedCount = 0
        let installedCount = 0
        let pendingCount = 0
        let downloadBytes = 0
        let unpackedBytes = 0
        for (let i = 0; i < catalogCard.catalogThemes.length; i++) {
            const item = catalogCard.catalogThemes[i]
            if (!item || !catalogCard.selectedMap[item.id]) continue
            selectedCount += 1
            const bytes = Number(item.bundle_bytes || catalogCard.defaultThemeBytes)
            if (catalogCard.installedMap[item.id]) {
                installedCount += 1
            } else {
                pendingCount += 1
                downloadBytes += bytes
                unpackedBytes += Math.round(bytes * 1.25)
            }
        }
        return {
            selectedCount: selectedCount,
            installedCount: installedCount,
            pendingCount: pendingCount,
            downloadBytes: downloadBytes,
            unpackedBytes: unpackedBytes
        }
    }

    function formatBytes(bytes) {
        if (bytes >= 1024 * 1024 * 1024) {
            return (bytes / (1024 * 1024 * 1024)).toFixed(2) + " GiB"
        }
        if (bytes >= 1024 * 1024) {
            return (bytes / (1024 * 1024)).toFixed(1) + " MiB"
        }
        if (bytes >= 1024) {
            return (bytes / 1024).toFixed(1) + " KiB"
        }
        return String(bytes) + " B"
    }

    function parseRegistry(rawText) {
        if (!rawText || rawText.length === 0) return
        try {
            const parsed = JSON.parse(rawText)
            if (parsed && Array.isArray(parsed.themes)) {
                catalogCard.catalogThemes = parsed.themes
            }
        } catch (_err) {
        }
    }

    function toggleThemeId(themeId) {
        const next = Object.assign({}, catalogCard.selectedMap)
        if (next[themeId]) {
            delete next[themeId]
        } else {
            next[themeId] = true
        }
        catalogCard.selectedMap = next
    }

    function applyPack(packDef) {
        const next = Object.assign({}, catalogCard.selectedMap)
        for (let i = 0; i < catalogCard.catalogThemes.length; i++) {
            const item = catalogCard.catalogThemes[i]
            if (!item || !item.id) continue
            const include = packDef.all === true
                || (packDef.mode && String(item.mode || "").toLowerCase() === packDef.mode)
                || (Array.isArray(packDef.ids) && packDef.ids.indexOf(item.id) !== -1)
            if (include) {
                next[item.id] = true
            }
        }
        catalogCard.selectedMap = next
    }

    function selectedCsv() {
        const ids = Object.keys(catalogCard.selectedMap)
        ids.sort()
        return ids.join(",")
    }

    function runSelector(dryRun) {
        const csv = catalogCard.selectedCsv()
        if (csv.length === 0 || installerProc.running) return
        catalogCard.statusIsError = false
        catalogCard.statusMessage = AetherI18n.t("catalog_running")
        const args = ["aetherctl", "theme", "select", "--themes", csv, "--json"]
        if (dryRun) {
            args.push("--dry-run")
        }
        installerProc.command = args
        installerProc.running = true
    }

    FileView {
        id: registryView
        path: catalogCard.registryFilePath
        blockLoading: true
        onLoaded: catalogCard.parseRegistry(registryView.text())
    }

    Process {
        id: installerProc
        running: false
        onExited: function (exitCode) {
            if (exitCode === 0) {
                catalogCard.statusIsError = false
                catalogCard.statusMessage = AetherI18n.t("catalog_done")
            } else {
                catalogCard.statusIsError = true
                catalogCard.statusMessage = AetherI18n.t("catalog_failed")
            }
        }
    }

    Component.onCompleted: {
        catalogCard.parseRegistry(registryView.text())
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                AetherIconLabel {
                    icon: "\uf019"
                    text: AetherI18n.t("catalog_title") + " (" + catalogCard.catalogThemes.length + ")"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.accentLabel
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Text {
                    text: AetherI18n.t("catalog_subtitle")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }

            AetherSearchField {
                Layout.preferredWidth: 200
                text: catalogCard.searchQuery
                placeholderText: AetherI18n.t("themes_search_ph")
                onQueryEdited: function (newText) {
                    catalogCard.searchQuery = newText
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: catalogCard.packsModel

                delegate: AetherButton {
                    id: packBtn
                    required property var modelData
                    text: AetherI18n.t(String(modelData.labelKey))
                    variant: "secondary"
                    implicitHeight: 26
                    horizontalPadding: 10
                    fontSize: 11
                    onClicked: catalogCard.applyPack(packBtn.modelData)
                }
            }

            AetherButton {
                text: AetherI18n.t("catalog_clear_selection")
                variant: "ghost"
                implicitHeight: 26
                horizontalPadding: 10
                fontSize: 11
                enabledState: catalogCard.diskMetrics.selectedCount > 0
                onClicked: catalogCard.selectedMap = ({})
            }
        }

        GridView {
            id: catalogGrid
            Layout.fillWidth: true
            implicitHeight: 168
            clip: true
            cellWidth: Math.max(175, Math.floor(width / 3))
            cellHeight: 42
            model: catalogCard.filteredCatalog

            delegate: Item {
                id: itemHost
                required property var modelData
                readonly property string tid: String(modelData && modelData.id ? modelData.id : "")
                readonly property string tname: String(modelData && modelData.name ? modelData.name : tid)
                readonly property bool isSelected: Boolean(catalogCard.selectedMap[tid])
                readonly property bool isInstalled: Boolean(catalogCard.installedMap[tid])

                width: catalogGrid.cellWidth
                height: catalogGrid.cellHeight

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 3
                    radius: 8
                    color: itemHost.isSelected ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: itemHost.isSelected ? AetherBridge.primary : AetherBridge.outline

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: catalogCard.toggleThemeId(itemHost.tid)
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        spacing: 6

                        Rectangle {
                            Layout.preferredWidth: 10
                            Layout.preferredHeight: 10
                            radius: 5
                            color: String(itemHost.modelData && itemHost.modelData.seed_hex ? itemHost.modelData.seed_hex : AetherBridge.primary)
                        }

                        Text {
                            Layout.fillWidth: true
                            text: itemHost.tname
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: itemHost.isSelected
                            elide: Text.ElideRight
                        }

                        Text {
                            text: itemHost.isInstalled
                                ? AetherI18n.t("catalog_status_installed")
                                : AetherI18n.t("catalog_status_available")
                            color: itemHost.isInstalled ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            font.bold: itemHost.isInstalled
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("catalog_disk_summary")
                    .replace("{selected}", String(catalogCard.diskMetrics.selectedCount))
                    .replace("{pending}", String(catalogCard.diskMetrics.pendingCount))
                    .replace("{download}", catalogCard.formatBytes(catalogCard.diskMetrics.downloadBytes))
                    .replace("{unpacked}", catalogCard.formatBytes(catalogCard.diskMetrics.unpackedBytes))
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                font.features: ({ "tnum": 1 })
                elide: Text.ElideRight
            }

            AetherButton {
                text: AetherI18n.t("store_open_button")
                variant: "secondary"
                implicitHeight: 28
                horizontalPadding: 10
                fontSize: 11
                onClicked: {
                    AetherBridge.requestCloseSettingsHub()
                    AetherBridge.requestToggleStore()
                }
            }

            AetherButton {
                text: AetherI18n.t("catalog_preview_plan")
                variant: "secondary"
                implicitHeight: 28
                horizontalPadding: 10
                fontSize: 11
                enabledState: catalogCard.diskMetrics.selectedCount > 0 && !installerProc.running
                onClicked: catalogCard.runSelector(true)
            }

            AetherButton {
                text: AetherI18n.t("catalog_install_selected")
                variant: "primary"
                implicitHeight: 28
                horizontalPadding: 12
                fontSize: 11
                enabledState: catalogCard.diskMetrics.pendingCount > 0 && !installerProc.running
                onClicked: catalogCard.runSelector(false)
            }
        }

        Text {
            visible: catalogCard.statusMessage.length > 0
            Layout.fillWidth: true
            text: catalogCard.statusMessage
            color: catalogCard.statusIsError ? "#ef4444" : AetherBridge.primary
            font.pixelSize: 11
            elide: Text.ElideRight
        }
    }
}
