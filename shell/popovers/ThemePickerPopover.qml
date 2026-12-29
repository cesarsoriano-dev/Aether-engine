pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell.Widgets
import "../bridge"
import "../components"

AetherPopoverHost {
    id: themePopup

    panelShaderEnabled: true
    property string searchQuery: ""
    property string modeFilter: "all"
    property int selectedIndex: 0

    readonly property var allThemes: Array.isArray(AetherBridge.availableThemes)
        ? AetherBridge.availableThemes
        : []
    readonly property var filteredThemes: {
        const q = themePopup.normalizeText(themePopup.searchQuery).trim()
        const filterMode = themePopup.modeFilter
        const darkLabel = themePopup.normalizeText(AetherI18n.t("store_badge_dark"))
        const lightLabel = themePopup.normalizeText(AetherI18n.t("store_badge_light"))
        const out = []
        for (let i = 0; i < themePopup.allThemes.length; i++) {
            const t = themePopup.allThemes[i]
            if (!t) {
                continue
            }
            const rawMode = String(t.mode || "dark").toLowerCase()
            const isLight = rawMode === "light"
            if (filterMode === "dark" && isLight) {
                continue
            }
            if (filterMode === "light" && !isLight) {
                continue
            }
            if (q.length > 0) {
                const nameText = themePopup.normalizeText(t.name)
                const idText = themePopup.normalizeText(t.id)
                const authorText = themePopup.normalizeText(t.author)
                const modeText = rawMode + " " + (isLight ? lightLabel : darkLabel)
                if (
                    nameText.indexOf(q) < 0
                    && idText.indexOf(q) < 0
                    && authorText.indexOf(q) < 0
                    && modeText.indexOf(q) < 0
                ) {
                    continue
                }
            }
            out.push(t)
        }
        return out
    }

    function normalizeText(raw) {
        const s = String(raw || "").toLowerCase()
        return s.normalize ? s.normalize("NFD").replace(/[\u0300-\u036f]/g, "") : s
    }

    function resetScrollAndSelection() {
        themePopup.selectedIndex = 0
        themesList.positionViewAtBeginning()
    }

    function clearFilters() {
        themePopup.searchQuery = ""
        themePopup.modeFilter = "all"
        themePopup.resetScrollAndSelection()
        searchField.focusInput()
    }

    function moveSelection(delta) {
        const count = themePopup.filteredThemes.length
        if (count <= 0) {
            themePopup.selectedIndex = 0
            return
        }
        const next = Math.max(0, Math.min(count - 1, themePopup.selectedIndex + delta))
        themePopup.selectedIndex = next
        themesList.positionViewAtIndex(next, ListView.Contain)
    }

    function applySelectedTheme() {
        const count = themePopup.filteredThemes.length
        if (count <= 0) {
            return
        }
        const idx = Math.max(0, Math.min(count - 1, themePopup.selectedIndex))
        const entry = themePopup.filteredThemes[idx]
        if (entry && entry.id) {
            AetherBridge.requestApplyTheme(String(entry.id))
            themePopup.closeRequested()
        }
    }

    onSearchQueryChanged: themePopup.resetScrollAndSelection()
    onModeFilterChanged: themePopup.resetScrollAndSelection()
    onFilteredThemesChanged: {
        const count = themePopup.filteredThemes.length
        if (count <= 0) {
            themePopup.selectedIndex = 0
        } else if (themePopup.selectedIndex >= count) {
            themePopup.selectedIndex = count - 1
        }
    }

    Component.onCompleted: {
        themePopup.searchQuery = ""
        themePopup.modeFilter = "all"
        themePopup.selectedIndex = 0
        Qt.callLater(function () {
            searchField.focusInput()
        })
    }

    horizontalAlign: "start"
    verticalAlign: "start"
    cardWidth: 388
    cardHeight: 460
    cardPadding: 16

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                implicitWidth: 28
                implicitHeight: 28
                radius: 9
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: "\uf53f"
                    color: AetherBridge.primary
                    font.pixelSize: 13
                }
            }

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("installed_themes")
                color: AetherBridge.onSurface
                font.pixelSize: 14
                font.weight: Font.Bold
                elide: Text.ElideRight
            }

            Rectangle {
                implicitWidth: countLabel.implicitWidth + 12
                implicitHeight: 22
                radius: 11
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: countLabel
                    anchors.centerIn: parent
                    text: themePopup.filteredThemes.length + "/" + themePopup.allThemes.length
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                }
            }

            AetherButton {
                icon: "\uf00d"
                variant: "ghost"
                implicitHeight: 28
                horizontalPadding: 8
                onClicked: themePopup.closeRequested()
            }
        }

        AetherSearchField {
            id: searchField
            Layout.fillWidth: true
            implicitHeight: 34
            debounceMs: 0
            text: themePopup.searchQuery
            placeholderText: AetherI18n.t("themes_search_ph")
            onQueryEdited: function (newText) {
                themePopup.searchQuery = newText
            }
            onAccepted: themePopup.applySelectedTheme()
            onEscapePressed: {
                if (themePopup.searchQuery.length > 0) {
                    themePopup.searchQuery = ""
                    searchField.focusInput()
                } else {
                    themePopup.closeRequested()
                }
            }
            onNavigationKeyPressed: function (key) {
                if (key === Qt.Key_Down) {
                    themePopup.moveSelection(1)
                } else if (key === Qt.Key_Up) {
                    themePopup.moveSelection(-1)
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            AetherButton {
                text: AetherI18n.t("themes_filter_all")
                implicitHeight: 26
                horizontalPadding: 10
                fontSize: 11
                active: themePopup.modeFilter === "all"
                onClicked: {
                    themePopup.modeFilter = "all"
                    searchField.focusInput()
                }
            }

            AetherButton {
                icon: "\uf186"
                text: AetherI18n.t("themes_filter_dark")
                implicitHeight: 26
                horizontalPadding: 10
                fontSize: 11
                active: themePopup.modeFilter === "dark"
                onClicked: {
                    themePopup.modeFilter = "dark"
                    searchField.focusInput()
                }
            }

            AetherButton {
                icon: "\uf185"
                text: AetherI18n.t("themes_filter_light")
                implicitHeight: 26
                horizontalPadding: 10
                fontSize: 11
                active: themePopup.modeFilter === "light"
                onClicked: {
                    themePopup.modeFilter = "light"
                    searchField.focusInput()
                }
            }

            Item { Layout.fillWidth: true }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: themePopup.filteredThemes.length === 0

            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 24, 300)
                spacing: 10

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf002"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 22
                    opacity: 0.7
                }

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    text: themePopup.searchQuery.trim().length > 0
                        ? AetherI18n.t("no_results") + " \"" + themePopup.searchQuery.trim() + "\""
                        : AetherI18n.t("no_results")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 12
                }

                AetherButton {
                    Layout.alignment: Qt.AlignHCenter
                    visible: themePopup.searchQuery.length > 0 || themePopup.modeFilter !== "all"
                    text: AetherI18n.t("launcher_clear_search")
                    implicitHeight: 28
                    horizontalPadding: 12
                    fontSize: 11
                    onClicked: themePopup.clearFilters()
                }
            }
        }

        ListView {
            id: themesList
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: themePopup.filteredThemes.length > 0
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            spacing: 8
            model: themePopup.filteredThemes

            ScrollBar.vertical: ScrollBar {
                policy: ScrollBar.AsNeeded
            }

            delegate: AetherGlassCard {
                id: themeCard
                required property var modelData
                required property int index
                readonly property bool isCurrent: Boolean(
                    themeCard.modelData
                    && String(themeCard.modelData.id) === AetherBridge.activeTheme
                )
                readonly property bool isHighlighted: themeCard.index === themePopup.selectedIndex
                readonly property bool isLightTheme: Boolean(
                    themeCard.modelData
                    && String(themeCard.modelData.mode || "dark").toLowerCase() === "light"
                )

                width: themesList.width - (themesList.contentHeight > themesList.height ? 8 : 0)
                implicitHeight: 68
                cardRadius: 12
                interactive: true
                active: themeCard.isCurrent || themeCard.isHighlighted
                padding: 9
                onClicked: {
                    themePopup.selectedIndex = themeCard.index
                    if (themeCard.modelData && themeCard.modelData.id) {
                        AetherBridge.requestApplyTheme(String(themeCard.modelData.id))
                        themePopup.closeRequested()
                    }
                }

                RowLayout {
                    anchors.fill: parent
                    spacing: 11

                    ClippingRectangle {
                        implicitWidth: 74
                        implicitHeight: 48
                        radius: 8
                        color: AetherBridge.glassPillBg
                        contentUnderBorder: true
                        border.width: 1
                        border.color: themeCard.isCurrent
                            ? AetherBridge.primary
                            : (themeCard.isHighlighted ? AetherBridge.outlineHover : AetherBridge.outline)

                        Image {
                            anchors.fill: parent
                            asynchronous: true
                            cache: false
                            smooth: true
                            mipmap: true
                            fillMode: Image.PreserveAspectCrop
                            sourceSize.width: 148
                            sourceSize.height: 96
                            source: themeCard.modelData
                                && themeCard.modelData.default_wallpaper_thumb
                                ? "file://" + String(themeCard.modelData.default_wallpaper_thumb)
                                : ""
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3

                        Text {
                            text: themeCard.modelData && themeCard.modelData.name
                                ? String(themeCard.modelData.name)
                                : ""
                            color: AetherBridge.onSurface
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Rectangle {
                                implicitWidth: modeLabel.implicitWidth + 10
                                implicitHeight: 16
                                radius: 8
                                color: AetherBridge.glassPillBg
                                border.width: 1
                                border.color: AetherBridge.outline

                                Text {
                                    id: modeLabel
                                    anchors.centerIn: parent
                                    text: themeCard.isLightTheme
                                        ? AetherI18n.t("store_badge_light")
                                        : AetherI18n.t("store_badge_dark")
                                    color: AetherBridge.accentLabel
                                    font.pixelSize: 9
                                    font.weight: Font.DemiBold
                                }
                            }

                            Text {
                                text: themeCard.modelData ? String(themeCard.modelData.author || "") : ""
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }

                    Rectangle {
                        visible: themeCard.isCurrent
                        implicitWidth: 24
                        implicitHeight: 24
                        radius: 12
                        color: AetherBridge.safeAccent

                        Text {
                            anchors.centerIn: parent
                            text: "\uf00c"
                            color: AetherBridge.safeAccentText
                            font.pixelSize: 11
                            font.bold: true
                        }
                    }
                }
            }
        }
    }
}
