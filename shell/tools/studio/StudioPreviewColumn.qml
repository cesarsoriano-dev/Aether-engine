pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: previewCol

    property string previewMode: "desktop"
    property string themeName: "Custom Theme"
    property string wallpaperPath: ""
    property string petPath: ""
    property string fetchPath: ""
    property bool reusePetForFetch: true
    property bool pixelArt: false
    property string surfaceGrain: "film_subtle"
    property color previewPrimary: AetherBridge.safeAccent
    property color previewSurface: AetherBridge.surfaceColor
    property color previewForeground: AetherBridge.onSurface
    property var quotaReport: ({
        total_bytes: 2048,
        max_bytes: 52428800,
        file_count: 2,
        max_files: 50,
        symlink_count: 0,
        within_budget: false,
        violations: [],
        error: ""
    })

    readonly property real usedMib: Number(quotaReport.total_bytes || 0) / (1024.0 * 1024.0)
    readonly property real maxMib: Math.max(1.0, Number(quotaReport.max_bytes || 52428800) / (1024.0 * 1024.0))
    readonly property real rawQuotaFraction: usedMib / maxMib
    readonly property real quotaFraction: Math.min(1.0, Math.max(0.0, rawQuotaFraction))
    readonly property int fileCount: Number(quotaReport.file_count || 0)
    readonly property int maxFiles: Number(quotaReport.max_files || 50)
    readonly property int symlinkCount: Number(quotaReport.symlink_count || 0)
    readonly property bool quotaOk: Boolean(quotaReport.within_budget)
    readonly property color quotaStatusColor: (!previewCol.quotaOk || previewCol.rawQuotaFraction >= 1.0)
        ? AetherBridge.dangerColor
        : (previewCol.rawQuotaFraction >= 0.85 ? AetherBridge.warningColor : AetherBridge.safeAccent)
    readonly property string quotaDetailText: {
        const list = previewCol.quotaReport.violations
        if (Array.isArray(list) && list.length > 0) {
            return list.join(" · ")
        }
        return String(previewCol.quotaReport.error || "")
    }
    readonly property string normalizedGrain: String(previewCol.surfaceGrain || "none").trim().toLowerCase()
    readonly property url previewGrainUrl: {
        const key = previewCol.normalizedGrain
        if (key === "none" || key === "") return ""
        if (key === "bayer_dither") return Qt.resolvedUrl("../../assets/textures/grain_bayer_dither.png")
        if (key === "paper_fiber") return Qt.resolvedUrl("../../assets/textures/grain_paper_fiber.png")
        return Qt.resolvedUrl("../../assets/textures/grain_film_subtle.png")
    }
    readonly property bool previewGrainVisible: previewCol.previewMode === "desktop"
        && !AetherBridge.ecoMode
        && previewCol.previewGrainUrl.toString().length > 0
    readonly property string effectiveFetchAsset: previewCol.reusePetForFetch ? previewCol.petPath : previewCol.fetchPath

    function toFileUrl(localPath) {
        const s = String(localPath || "")
        if (s.length === 0) return ""
        return s.indexOf("file://") === 0 ? s : ("file://" + s)
    }

    Layout.fillWidth: true
    Layout.fillHeight: true
    Layout.minimumWidth: 340

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: AetherI18n.t("studio_col_preview")
                color: AetherBridge.safeAccent
                font.pixelSize: 12
                font.bold: true
            }

            Rectangle {
                implicitHeight: 28
                implicitWidth: tabRow.implicitWidth + 6
                radius: Math.min(8, AetherBridge.effectiveRounding)
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.outline

                RowLayout {
                    id: tabRow
                    anchors.centerIn: parent
                    spacing: 4

                    Repeater {
                        model: [
                            { id: "desktop", labelKey: "studio_preview_desktop" },
                            { id: "terminal", labelKey: "studio_preview_terminal" }
                        ]

                        delegate: Rectangle {
                            id: tabChip
                            required property var modelData
                            readonly property bool active: previewCol.previewMode === tabChip.modelData.id
                            implicitHeight: 22
                            implicitWidth: tabLbl.implicitWidth + 14
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: tabChip.active ? AetherBridge.safeAccent : "transparent"

                            Text {
                                id: tabLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t(tabChip.modelData.labelKey)
                                color: tabChip.active ? AetherBridge.accentLabel : AetherBridge.onSurface
                                font.pixelSize: 10
                                font.bold: tabChip.active
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: previewCol.previewMode = tabChip.modelData.id
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 260
            radius: previewCol.pixelArt ? 2 : Math.min(14, AetherBridge.effectiveRounding)
            color: previewCol.previewSurface
            border.width: 1
            border.color: previewCol.previewPrimary
            clip: true

            Image {
                anchors.fill: parent
                visible: previewCol.previewMode === "desktop" && previewCol.wallpaperPath.length > 0
                source: previewCol.toFileUrl(previewCol.wallpaperPath)
                fillMode: Image.PreserveAspectCrop
                smooth: !previewCol.pixelArt
                asynchronous: true
                cache: false
            }

            Rectangle {
                anchors.fill: parent
                visible: previewCol.previewMode === "desktop"
                color: Qt.rgba(previewCol.previewSurface.r, previewCol.previewSurface.g, previewCol.previewSurface.b, 0.24)
            }

            Image {
                anchors.fill: parent
                visible: previewCol.previewGrainVisible
                source: previewCol.previewGrainVisible ? previewCol.previewGrainUrl : ""
                fillMode: Image.Tile
                smooth: previewCol.normalizedGrain !== "bayer_dither"
                cache: true
                asynchronous: true
                opacity: 0.05
            }

            Item {
                anchors.fill: parent
                visible: previewCol.previewMode === "desktop"

                Rectangle {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: 10
                    height: 26
                    radius: previewCol.pixelArt ? 2 : 10
                    color: Qt.rgba(previewCol.previewSurface.r, previewCol.previewSurface.g, previewCol.previewSurface.b, 0.86)
                    border.width: 1
                    border.color: previewCol.previewPrimary

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10

                        Row {
                            spacing: 4
                            Repeater {
                                model: 3
                                delegate: Rectangle {
                                    required property int index
                                    width: index === 0 ? 18 : 8
                                    height: 8
                                    radius: previewCol.pixelArt ? 1 : 4
                                    color: index === 0 ? previewCol.previewPrimary : previewCol.previewForeground
                                    opacity: index === 0 ? 1.0 : 0.45
                                }
                            }
                        }

                        Item { Layout.fillWidth: true }

                        Text {
                            text: previewCol.themeName.length > 0 ? previewCol.themeName : "Aether"
                            color: previewCol.previewForeground
                            font.pixelSize: 10
                            font.bold: true
                        }
                    }
                }

                Rectangle {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 48, 250)
                    height: 112
                    radius: previewCol.pixelArt ? 2 : 12
                    color: Qt.rgba(previewCol.previewSurface.r, previewCol.previewSurface.g, previewCol.previewSurface.b, 0.90)
                    border.width: 1
                    border.color: previewCol.previewPrimary

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 6

                        Text {
                            text: previewCol.themeName.length > 0 ? previewCol.themeName : "Aether Engine"
                            color: previewCol.previewForeground
                            font.pixelSize: 13
                            font.bold: true
                        }

                        Text {
                            Layout.fillWidth: true
                            text: "OKLCH · APCA · Zero-Idle"
                            color: previewCol.previewForeground
                            opacity: 0.78
                            font.pixelSize: 10
                        }

                        Rectangle {
                            implicitHeight: 24
                            implicitWidth: 86
                            radius: previewCol.pixelArt ? 2 : 8
                            color: previewCol.previewPrimary

                            Text {
                                anchors.centerIn: parent
                                text: "Accent"
                                color: previewCol.previewSurface
                                font.pixelSize: 10
                                font.bold: true
                            }
                        }
                    }
                }

                Image {
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 14
                    width: 68
                    height: 68
                    visible: previewCol.petPath.length > 0
                    source: previewCol.toFileUrl(previewCol.petPath)
                    fillMode: Image.PreserveAspectFit
                    smooth: !previewCol.pixelArt
                    asynchronous: true
                    cache: false
                }
            }

            Rectangle {
                anchors.fill: parent
                anchors.margins: 14
                visible: previewCol.previewMode === "terminal"
                radius: previewCol.pixelArt ? 2 : 10
                color: previewCol.previewSurface
                border.width: 1
                border.color: previewCol.previewPrimary

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 14

                    Image {
                        Layout.preferredWidth: 84
                        Layout.preferredHeight: 84
                        visible: previewCol.effectiveFetchAsset.length > 0
                        source: previewCol.toFileUrl(previewCol.effectiveFetchAsset)
                        fillMode: Image.PreserveAspectFit
                        smooth: !previewCol.pixelArt
                        asynchronous: true
                        cache: false
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            text: "$ aetherctl fetch"
                            color: previewCol.previewPrimary
                            font.family: "monospace"
                            font.pixelSize: 12
                            font.bold: true
                        }

                        Text {
                            text: "Theme   : " + (previewCol.themeName.length > 0 ? previewCol.themeName : "custom")
                            color: previewCol.previewForeground
                            font.family: "monospace"
                            font.pixelSize: 11
                        }

                        Text {
                            text: "Engine  : Rust 2024 · Qt6/QML"
                            color: previewCol.previewForeground
                            opacity: 0.85
                            font.family: "monospace"
                            font.pixelSize: 10
                        }

                        Text {
                            text: "Idle    : 0.0 wakeups/s"
                            color: previewCol.previewPrimary
                            font.family: "monospace"
                            font.pixelSize: 10
                        }

                        Row {
                            spacing: 6
                            Repeater {
                                model: [previewCol.previewPrimary, previewCol.previewForeground, AetherBridge.secondaryColor, AetherBridge.tertiaryColor]
                                delegate: Rectangle {
                                    required property var modelData
                                    width: 16
                                    height: 10
                                    radius: previewCol.pixelArt ? 0 : 4
                                    color: modelData
                                }
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: quotaCol.implicitHeight + 16
            radius: Math.min(10, AetherBridge.effectiveRounding)
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: previewCol.quotaOk ? AetherBridge.outline : previewCol.quotaStatusColor

            ColumnLayout {
                id: quotaCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.margins: 10
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("studio_quota_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: true
                    }

                    Text {
                        text: previewCol.usedMib.toFixed(2) + " / " + previewCol.maxMib.toFixed(0) + " MiB"
                        color: previewCol.quotaStatusColor
                        font.pixelSize: 10
                        font.family: "monospace"
                        font.bold: true
                    }

                    Text {
                        text: AetherI18n.t("studio_quota_files") + ": " + previewCol.fileCount + "/" + previewCol.maxFiles
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.family: "monospace"
                    }

                    Text {
                        text: AetherI18n.t("studio_quota_symlinks") + ": " + previewCol.symlinkCount
                        color: previewCol.symlinkCount === 0 ? AetherBridge.safeAccent : AetherBridge.dangerColor
                        font.pixelSize: 10
                        font.family: "monospace"
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 6
                    radius: 3
                    color: AetherBridge.surfaceContainer

                    Rectangle {
                        height: parent.height
                        width: Math.max(4, parent.width * previewCol.quotaFraction)
                        radius: 3
                        color: previewCol.quotaStatusColor
                    }
                }

                Text {
                    visible: previewCol.quotaDetailText.length > 0
                    Layout.fillWidth: true
                    text: previewCol.quotaDetailText
                    color: AetherBridge.dangerColor
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }
        }
    }
}
