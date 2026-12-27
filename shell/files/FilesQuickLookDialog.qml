pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherGlassCard {
    id: qlCard

    property var payload: null
    property bool markdownFormatted: true
    property color safeAccent: AetherBridge.accentLabel
    cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal closeRequested()
    signal openExternalRequested(string pathStr)

    readonly property string kindStr: payload ? String(payload.kind || "binary") : ""
    readonly property bool isMedia: kindStr === "image" || kindStr === "video" || kindStr === "audio"
    readonly property bool isCode: kindStr === "code"
    readonly property bool isMarkdown: kindStr === "markdown"
    readonly property bool isPlainText: kindStr === "text"
    readonly property string rawText: payload && payload.text_preview ? String(payload.text_preview) : ""
    readonly property string numberedLines: {
        if (!qlCard.isCode || qlCard.rawText.length === 0) return ""
        const lines = qlCard.rawText.split("\n")
        const nums = []
        for (let i = 0; i < lines.length; i++) {
            nums.push(String(i + 1))
        }
        return nums.join("\n")
    }

    function formatSize(bytes) {
        const val = Math.max(0, Number(bytes || 0))
        if (val < 1024) return String(val) + " B"
        if (val < 1048576) return (val / 1024).toFixed(1) + " KiB"
        if (val < 1073741824) return (val / 1048576).toFixed(1) + " MiB"
        return (val / 1073741824).toFixed(2) + " GiB"
    }

    function formatDuration(secs) {
        const s = Math.max(0, Math.round(Number(secs || 0)))
        const m = Math.floor(s / 60)
        const r = s % 60
        return String(m) + ":" + (r < 10 ? "0" : "") + String(r)
    }

    function metaSummary() {
        if (!qlCard.payload || !qlCard.payload.media_meta) return ""
        const mm = qlCard.payload.media_meta
        const parts = []
        if (mm.width && mm.height) parts.push(String(mm.width) + "×" + String(mm.height))
        if (mm.duration_secs !== undefined && mm.duration_secs !== null) parts.push(qlCard.formatDuration(mm.duration_secs))
        if (mm.codec) parts.push(String(mm.codec))
        if (mm.bitrate_kbps) parts.push(String(mm.bitrate_kbps) + " kbps")
        if (mm.sample_rate_hz) parts.push(String(mm.sample_rate_hz) + " Hz")
        if (mm.channels) parts.push(String(mm.channels) + " ch")
        return parts.join("  ·  ")
    }

    visible: qlCard.payload !== null
    anchors.fill: parent
    anchors.margins: 18
    padding: 14
    popoverSurface: true
    showGlow: true

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherIconLabel {
                icon: qlCard.kindStr === "video" ? "\uf03d"
                    : (qlCard.kindStr === "audio" ? "\uf001"
                    : (qlCard.kindStr === "code" ? "\uf121"
                    : (qlCard.kindStr === "markdown" ? "\uf15c" : "\uf06e")))
                text: qlCard.payload ? String(qlCard.payload.name || AetherI18n.t("files_quicklook")) : ""
                iconColor: qlCard.safeAccent
                textColor: AetherBridge.onSurface
                fontSize: 13
                bold: true
                fillText: true
                Layout.fillWidth: true
            }

            Rectangle {
                visible: Boolean(qlCard.payload && qlCard.payload.language)
                implicitHeight: 22
                implicitWidth: langTxt.implicitWidth + 12
                radius: Math.max(3, qlCard.rowRadius - 3)
                color: Qt.rgba(qlCard.safeAccent.r, qlCard.safeAccent.g, qlCard.safeAccent.b, 0.16)
                border.width: 1
                border.color: Qt.rgba(qlCard.safeAccent.r, qlCard.safeAccent.g, qlCard.safeAccent.b, 0.42)

                Text {
                    id: langTxt
                    anchors.centerIn: parent
                    text: qlCard.payload && qlCard.payload.language ? String(qlCard.payload.language) : ""
                    color: qlCard.safeAccent
                    font.pixelSize: 10
                    font.bold: true
                }
            }

            AetherButton {
                visible: qlCard.isMarkdown
                implicitHeight: 26; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                active: qlCard.markdownFormatted
                text: qlCard.markdownFormatted ? AetherI18n.t("files_ql_raw") : AetherI18n.t("files_ql_formatted")
                onClicked: qlCard.markdownFormatted = !qlCard.markdownFormatted
            }

            AetherButton {
                implicitHeight: 28; horizontalPadding: 10; fontSize: 11; variant: "primary"
                icon: "\uf08e"; text: AetherI18n.t("files_open")
                onClicked: {
                    if (qlCard.payload && qlCard.payload.path) {
                        qlCard.openExternalRequested(String(qlCard.payload.path))
                    }
                }
            }

            AetherButton {
                implicitWidth: 28; implicitHeight: 28; horizontalPadding: 4; variant: "ghost"
                icon: "\uf00d"
                onClicked: qlCard.closeRequested()
            }
        }

        Text {
            visible: qlCard.payload !== null
            text: qlCard.payload
                ? (String(qlCard.payload.mime_hint || "")
                    + "  ·  " + qlCard.formatSize(qlCard.payload.size_bytes)
                    + "  ·  " + String(qlCard.payload.permissions_octal || "")
                    + (qlCard.metaSummary().length > 0 ? ("  ·  " + qlCard.metaSummary()) : ""))
                : ""
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
            font.features: ({ "tnum": 1 })
        }

        Text {
            visible: Boolean(qlCard.payload && qlCard.payload.truncated)
            Layout.fillWidth: true
            elide: Text.ElideRight
            text: AetherI18n.t("files_quicklook_limit_notice")
            color: AetherBridge.warningColor
            font.pixelSize: 10
            font.bold: true
        }

        Image {
            visible: (qlCard.kindStr === "image" && !(qlCard.payload && qlCard.payload.truncated))
                || (qlCard.kindStr === "video" && Boolean(qlCard.payload && qlCard.payload.thumbnail_path))
            Layout.fillWidth: true
            Layout.fillHeight: true
            source: qlCard.payload
                ? ("file://" + String(qlCard.payload.thumbnail_path || (qlCard.kindStr === "image" ? qlCard.payload.path : "")))
                : ""
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            smooth: !AetherBridge.isPixelArtTheme
            sourceSize: Qt.size(640, 480)
        }

        Rectangle {
            visible: qlCard.isMedia && qlCard.metaSummary().length > 0 && qlCard.kindStr === "audio"
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: qlCard.rowRadius
            color: AetherBridge.surfaceContainer
            border.width: 1
            border.color: AetherBridge.outline

            ColumnLayout {
                anchors.centerIn: parent
                spacing: 8
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: "\uf001"
                    color: qlCard.safeAccent
                    font.pixelSize: 42
                }
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: qlCard.metaSummary()
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                }
            }
        }

        Controls.ScrollView {
            visible: qlCard.isCode
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            Rectangle {
                width: Math.max(codeRow.implicitWidth + 16, qlCard.width - 36)
                height: codeRow.implicitHeight + 16
                radius: qlCard.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                Row {
                    id: codeRow
                    x: 8
                    y: 8
                    spacing: 12

                    Text {
                        text: qlCard.numberedLines
                        color: AetherBridge.onSurfaceMuted
                        font.family: "monospace"
                        font.pixelSize: 11
                        horizontalAlignment: Text.AlignRight
                    }
                    Text {
                        text: qlCard.rawText
                        color: AetherBridge.onSurface
                        font.family: "monospace"
                        font.pixelSize: 11
                    }
                }
            }
        }

        Controls.ScrollView {
            visible: qlCard.isMarkdown && qlCard.markdownFormatted
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            Rectangle {
                width: qlCard.width - 36
                implicitHeight: mdText.implicitHeight + 24
                radius: qlCard.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline

                Text {
                    id: mdText
                    x: 12
                    y: 12
                    width: parent.width - 24
                    text: qlCard.rawText
                    textFormat: Text.MarkdownText
                    wrapMode: Text.WordWrap
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                }
            }
        }

        Controls.ScrollView {
            visible: qlCard.isPlainText || (qlCard.isMarkdown && !qlCard.markdownFormatted)
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            Controls.TextArea {
                readOnly: true
                wrapMode: Text.NoWrap
                text: qlCard.rawText
                color: AetherBridge.onSurface
                font.family: "monospace"
                font.pixelSize: 11
                background: Rectangle {
                    radius: qlCard.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline
                }
            }
        }

        Text {
            visible: qlCard.kindStr === "binary" || qlCard.kindStr === "directory"
                || (qlCard.kindStr === "audio" && qlCard.metaSummary().length === 0)
                || (qlCard.kindStr === "image" && Boolean(qlCard.payload && qlCard.payload.truncated))
            Layout.fillWidth: true
            Layout.fillHeight: true
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: qlCard.metaSummary().length > 0 ? qlCard.metaSummary() : AetherI18n.t("files_binary_preview")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 12
        }
    }
}
