pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: searchPanel

    property bool open: false
    property string mode: "local"
    property bool busy: false
    property var results: null
    property color safeAccent: AetherBridge.accentLabel
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8
    readonly property bool inputActiveFocus: searchField.activeFocus || extField.activeFocus || minSizeField.activeFocus

    signal localQueryChanged(string text)
    signal recursiveSearchRequested(string query, bool contentMode, string extText, string minKibText)
    signal cancelSearchRequested()
    signal resultActivated(var matchItem)
    signal resultQuickLookRequested(var matchItem)
    signal escapePressed()

    function focusInput() {
        searchField.forceActiveFocus()
    }

    function clearInput() {
        searchField.text = ""
        extField.text = ""
        minSizeField.text = ""
    }

    function submitSearch() {
        if (searchPanel.mode === "local") {
            searchPanel.localQueryChanged(searchField.text)
        } else {
            searchPanel.recursiveSearchRequested(
                searchField.text,
                searchPanel.mode === "content",
                extField.text,
                minSizeField.text
            )
        }
    }

    visible: searchPanel.open
    Layout.fillWidth: true
    spacing: 6

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 30
            radius: searchPanel.rowRadius
            color: AetherBridge.surfaceContainer
            border.width: 1
            border.color: searchField.activeFocus ? searchPanel.safeAccent : AetherBridge.outline

            Controls.TextField {
                id: searchField
                anchors.fill: parent
                anchors.leftMargin: 8
                anchors.rightMargin: 8
                placeholderText: searchPanel.mode === "content"
                    ? AetherI18n.t("files_search_content_ph")
                    : AetherI18n.t("files_filter_ph")
                color: AetherBridge.onSurface
                placeholderTextColor: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                background: null
                onTextChanged: {
                    if (searchPanel.mode === "local") {
                        searchPanel.localQueryChanged(text)
                    }
                }
                onAccepted: searchPanel.submitSearch()
                Keys.onEscapePressed: searchPanel.escapePressed()
            }
        }

        AetherButton {
            implicitHeight: 28; horizontalPadding: 8; fontSize: 10; variant: "ghost"
            active: searchPanel.mode === "local"
            text: AetherI18n.t("files_search_mode_local")
            onClicked: {
                searchPanel.mode = "local"
                searchPanel.cancelSearchRequested()
                searchPanel.localQueryChanged(searchField.text)
            }
        }
        AetherButton {
            implicitHeight: 28; horizontalPadding: 8; fontSize: 10; variant: "ghost"
            active: searchPanel.mode === "recursive"
            text: AetherI18n.t("files_search_mode_sub")
            onClicked: searchPanel.mode = "recursive"
        }
        AetherButton {
            implicitHeight: 28; horizontalPadding: 8; fontSize: 10; variant: "ghost"
            active: searchPanel.mode === "content"
            text: AetherI18n.t("files_search_mode_content")
            onClicked: searchPanel.mode = "content"
        }

        Rectangle {
            visible: searchPanel.mode !== "local"
            Layout.preferredWidth: 82
            implicitHeight: 28
            radius: searchPanel.rowRadius
            color: AetherBridge.surfaceContainer
            border.width: 1
            border.color: extField.activeFocus ? searchPanel.safeAccent : AetherBridge.outline

            Controls.TextField {
                id: extField
                anchors.fill: parent
                anchors.leftMargin: 6
                anchors.rightMargin: 6
                placeholderText: AetherI18n.t("files_search_ext_ph")
                color: AetherBridge.onSurface
                placeholderTextColor: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                background: null
                onAccepted: searchPanel.submitSearch()
                Keys.onEscapePressed: searchPanel.escapePressed()
            }
        }

        Rectangle {
            visible: searchPanel.mode !== "local"
            Layout.preferredWidth: 74
            implicitHeight: 28
            radius: searchPanel.rowRadius
            color: AetherBridge.surfaceContainer
            border.width: 1
            border.color: minSizeField.activeFocus ? searchPanel.safeAccent : AetherBridge.outline

            Controls.TextField {
                id: minSizeField
                anchors.fill: parent
                anchors.leftMargin: 6
                anchors.rightMargin: 6
                placeholderText: AetherI18n.t("files_search_min_ph")
                color: AetherBridge.onSurface
                placeholderTextColor: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                background: null
                onAccepted: searchPanel.submitSearch()
                Keys.onEscapePressed: searchPanel.escapePressed()
            }
        }

        AetherButton {
            visible: searchPanel.mode !== "local" && !searchPanel.busy
            implicitHeight: 28; horizontalPadding: 10; fontSize: 10; variant: "primary"
            icon: "\uf002"; text: AetherI18n.t("files_search_go")
            onClicked: searchPanel.submitSearch()
        }

        AetherButton {
            visible: searchPanel.busy
            implicitHeight: 28; horizontalPadding: 10; fontSize: 10; variant: "danger"
            icon: "\uf00d"; text: AetherI18n.t("files_search_cancel")
            onClicked: searchPanel.cancelSearchRequested()
        }
    }

    Rectangle {
        visible: searchPanel.mode !== "local" && (searchPanel.busy || searchPanel.results !== null)
        Layout.fillWidth: true
        implicitHeight: {
            if (searchPanel.busy && !searchPanel.results) return 32
            const cnt = searchPanel.results && Array.isArray(searchPanel.results.matches)
                ? searchPanel.results.matches.length
                : 0
            return Math.min(180, Math.max(36, cnt * 34 + 28))
        }
        radius: searchPanel.rowRadius
        color: AetherBridge.surfaceContainer
        border.width: 1
        border.color: Qt.rgba(searchPanel.safeAccent.r, searchPanel.safeAccent.g, searchPanel.safeAccent.b, 0.34)
        clip: true

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 6
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Text {
                    Layout.fillWidth: true
                    text: {
                        if (searchPanel.busy) return AetherI18n.t("files_search_running")
                        if (!searchPanel.results) return ""
                        const n = Number(searchPanel.results.total_matches || 0)
                        const tag = searchPanel.results.used_ripgrep ? " · rg" : ""
                        return String(n) + " " + AetherI18n.t("files_search_hits") + tag
                    }
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }
            }

            ListView {
                visible: searchPanel.results !== null && Array.isArray(searchPanel.results.matches) && searchPanel.results.matches.length > 0
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 2
                model: searchPanel.results && Array.isArray(searchPanel.results.matches) ? searchPanel.results.matches : []

                delegate: Rectangle {
                    id: hitRow
                    required property var modelData
                    width: ListView.view.width
                    height: 30
                    radius: Math.max(2, searchPanel.rowRadius - 3)
                    color: hitMouse.containsMouse
                        ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.08)
                        : Qt.rgba(0, 0, 0, 0)

                    MouseArea {
                        id: hitMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: searchPanel.resultActivated(hitRow.modelData)
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 6
                        anchors.rightMargin: 6
                        spacing: 6

                        Text {
                            text: hitRow.modelData.is_dir ? "\uf07b" : "\uf15b"
                            color: searchPanel.safeAccent
                            font.pixelSize: 10
                        }
                        Text {
                            Layout.preferredWidth: 160
                            elide: Text.ElideMiddle
                            text: String(hitRow.modelData.rel_path || hitRow.modelData.name || "")
                            color: AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: true
                        }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: hitRow.modelData.line_number
                                ? ("L" + String(hitRow.modelData.line_number) + ": " + String(hitRow.modelData.snippet || ""))
                                : ""
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                        }
                        AetherButton {
                            visible: !hitRow.modelData.is_dir
                            implicitWidth: 22; implicitHeight: 20; horizontalPadding: 2; fontSize: 9; variant: "ghost"
                            icon: "\uf06e"
                            onClicked: searchPanel.resultQuickLookRequested(hitRow.modelData)
                        }
                    }
                }
            }
        }
    }
}
