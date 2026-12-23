pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: inputDevTab

    signal closeRequested()
    signal openToolRequested(string toolUrl)

    spacing: 12

    property string customLayoutInput: ""
    property string languageSearchQuery: ""
    readonly property var xkbPresets: ["latam", "es", "us", "de", "br", "fr"]

    readonly property var filteredLanguages: {
        const list = Array.isArray(AetherI18n.availableLanguages) ? AetherI18n.availableLanguages : []
        const q = inputDevTab.languageSearchQuery.trim().toLowerCase()
        if (q.length === 0) {
            return list
        }
        const out = []
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (!item) continue
            const hay = (String(item.label || "") + " " + String(item.code || "")).toLowerCase()
            if (hay.indexOf(q) !== -1) {
                out.push(item)
            }
        }
        return out
    }

    Text {
        text: AetherI18n.t("nav_input_dev")
        color: AetherBridge.onSurface
        font.pixelSize: 16
        font.bold: true
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: langCol.implicitHeight + 28
        padding: 14

        ColumnLayout {
            id: langCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf1ab"
                    text: AetherI18n.t("ui_language")
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.accentLabel
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    implicitWidth: activeLangRow.implicitWidth + 16
                    implicitHeight: 24
                    radius: 12
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.primary

                    RowLayout {
                        id: activeLangRow
                        anchors.centerIn: parent
                        spacing: 6

                        Text {
                            text: "\uf00c"
                            color: AetherBridge.accentLabel
                            font.pixelSize: 10
                        }

                        Text {
                            text: AetherI18n.languageDisplayName(AetherI18n.activeCode)
                                + " · " + AetherI18n.activeCode.toUpperCase()
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                    }
                }
            }

            AetherSearchField {
                Layout.fillWidth: true
                text: inputDevTab.languageSearchQuery
                placeholderText: AetherI18n.t("lang_search_ph")
                onQueryEdited: function (newText) {
                    inputDevTab.languageSearchQuery = newText
                }
                onEscapePressed: inputDevTab.closeRequested()
            }

            Text {
                visible: inputDevTab.filteredLanguages.length === 0
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                padding: 10
                text: AetherI18n.t("no_results")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
            }

            Flickable {
                visible: inputDevTab.filteredLanguages.length > 0
                Layout.fillWidth: true
                implicitHeight: Math.min(136, langResultsGrid.implicitHeight)
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                flickableDirection: Flickable.VerticalFlick
                contentWidth: width
                contentHeight: langResultsGrid.implicitHeight

                GridLayout {
                    id: langResultsGrid
                    width: parent.width
                    columns: 2
                    columnSpacing: 8
                    rowSpacing: 8

                    Repeater {
                        model: inputDevTab.filteredLanguages

                        AetherGlassCard {
                            id: langCard
                            required property var modelData
                            readonly property string codeStr: String(langCard.modelData.code || "")
                            readonly property bool isCurrent: AetherI18n.activeCode === langCard.codeStr

                            Layout.fillWidth: true
                            implicitHeight: 40
                            cardRadius: 10
                            interactive: true
                            active: langCard.isCurrent
                            padding: 8
                            onClicked: AetherBridge.requestSetUiLanguage(langCard.codeStr)

                            RowLayout {
                                anchors.fill: parent
                                spacing: 8

                                Text {
                                    Layout.fillWidth: true
                                    text: String(langCard.modelData.label || langCard.codeStr)
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 12
                                    font.weight: langCard.isCurrent ? Font.Bold : Font.Medium
                                    elide: Text.ElideRight
                                }

                                Rectangle {
                                    implicitWidth: codeBadge.implicitWidth + 10
                                    implicitHeight: 18
                                    radius: 9
                                    color: langCard.isCurrent ? AetherBridge.primary : AetherBridge.glassPillBg
                                    border.width: 1
                                    border.color: langCard.isCurrent ? AetherBridge.primary : AetherBridge.outline

                                    Text {
                                        id: codeBadge
                                        anchors.centerIn: parent
                                        text: langCard.codeStr.toUpperCase()
                                        color: langCard.isCurrent ? AetherBridge.surfaceColor : AetherBridge.onSurfaceMuted
                                        font.pixelSize: 9
                                        font.bold: true
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: kbSectionCol.implicitHeight + 28
        padding: 14

        ColumnLayout {
            id: kbSectionCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf11c"
                text: AetherI18n.t("keyboard_layout")
                    + ": " + AetherBridge.keyboardLayout.toUpperCase()
                iconColor: AetherBridge.primary
                textColor: AetherBridge.accentLabel
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: inputDevTab.xkbPresets

                    AetherButton {
                        id: xkbBtn
                        required property string modelData
                        Layout.fillWidth: true
                        text: xkbBtn.modelData.toUpperCase()
                        active: AetherBridge.keyboardLayout === xkbBtn.modelData
                        onClicked: AetherBridge.requestSetKeyboardLayout(xkbBtn.modelData)
                    }
                }
            }

            KeyboardLayoutPreview {
                layoutCode: AetherBridge.keyboardLayout
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherSearchField {
                    Layout.fillWidth: true
                    text: inputDevTab.customLayoutInput
                    placeholderText: AetherI18n.t("custom_layout_ph")
                    onQueryEdited: function (newText) {
                        inputDevTab.customLayoutInput = newText
                    }
                    onAccepted: {
                        AetherBridge.requestSetKeyboardLayout(inputDevTab.customLayoutInput)
                        inputDevTab.customLayoutInput = ""
                    }
                    onEscapePressed: inputDevTab.closeRequested()
                }

                AetherButton {
                    text: AetherI18n.t("apply")
                    variant: "primary"
                    onClicked: {
                        AetherBridge.requestSetKeyboardLayout(inputDevTab.customLayoutInput)
                        inputDevTab.customLayoutInput = ""
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: serialCol.implicitHeight + 28
        padding: 14

        ColumnLayout {
            id: serialCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 8

            AetherIconLabel {
                icon: "\uf287"
                text: AetherI18n.t("serial_and_guard")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.accentLabel
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            Text {
                text: AetherBridge.serialPorts.length > 0
                    ? AetherBridge.serialPorts.join(", ")
                    : AetherI18n.t("no_serial")
                color: AetherBridge.onSurface
                font.pixelSize: 12
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            RowLayout {
                Layout.fillWidth: true

                Text {
                    text: AetherI18n.t("ssh_guard_active")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                AetherButton {
                    icon: "\uf188"
                    text: AetherI18n.t("open_inspector")
                    onClicked: inputDevTab.openToolRequested("tools/DevInspector.qml")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: regionalCol.implicitHeight + 28
        padding: 14

        ColumnLayout {
            id: regionalCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf0ac"
                text: AetherI18n.t("regional_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.accentLabel
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("regional_clock_format")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                AetherButton {
                    text: AetherI18n.t("regional_auto")
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalTimeFormat === "auto"
                    onClicked: AetherBridge.requestSetRegionalFormat("auto", AetherBridge.regionalTempUnit, AetherBridge.regionalWeekStart)
                }

                AetherButton {
                    text: "12h"
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalTimeFormat === "hour12"
                    onClicked: AetherBridge.requestSetRegionalFormat("hour12", AetherBridge.regionalTempUnit, AetherBridge.regionalWeekStart)
                }

                AetherButton {
                    text: "24h"
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalTimeFormat === "hour24"
                    onClicked: AetherBridge.requestSetRegionalFormat("hour24", AetherBridge.regionalTempUnit, AetherBridge.regionalWeekStart)
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("regional_temp_unit")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                AetherButton {
                    text: AetherI18n.t("regional_auto")
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalTempUnit === "auto"
                    onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, "auto", AetherBridge.regionalWeekStart)
                }

                AetherButton {
                    text: "°C"
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalTempUnit === "celsius"
                    onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, "celsius", AetherBridge.regionalWeekStart)
                }

                AetherButton {
                    text: "°F"
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalTempUnit === "fahrenheit"
                    onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, "fahrenheit", AetherBridge.regionalWeekStart)
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("regional_week_start")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                AetherButton {
                    text: AetherI18n.t("regional_auto")
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalWeekStart === "auto"
                    onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, AetherBridge.regionalTempUnit, "auto")
                }

                AetherButton {
                    text: AetherI18n.t("regional_monday")
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalWeekStart === "monday"
                    onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, AetherBridge.regionalTempUnit, "monday")
                }

                AetherButton {
                    text: AetherI18n.t("regional_sunday")
                    implicitHeight: 26
                    fontSize: 10
                    active: AetherBridge.regionalWeekStart === "sunday"
                    onClicked: AetherBridge.requestSetRegionalFormat(AetherBridge.regionalTimeFormat, AetherBridge.regionalTempUnit, "sunday")
                }
            }
        }
    }
}
