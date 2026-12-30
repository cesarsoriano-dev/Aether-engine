pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: assetsCol

    property string wallpaperPath: ""
    property string liveWallpaperPath: ""
    property string petPath: ""
    property string fetchPath: ""
    property bool reusePetForFetch: true
    property bool pixelArt: false

    signal wallpaperSelected(string localPath)
    signal liveWallpaperSelected(string localPath)
    signal petSelected(string localPath)
    signal fetchSelected(string localPath)
    signal reusePetForFetchToggled(bool enabled)
    signal pixelArtToggled(bool enabled)

    function cleanFileUrl(rawUrl) {
        let s = String(rawUrl || "").trim()
        if (s.indexOf("file://") === 0) {
            s = decodeURIComponent(s.slice(7))
        }
        return s
    }

    function fileBasename(localPath) {
        const s = String(localPath || "")
        if (s.length === 0) return ""
        const idx = s.lastIndexOf("/")
        return idx >= 0 ? s.slice(idx + 1) : s
    }

    Layout.fillHeight: true
    Layout.preferredWidth: 320
    Layout.minimumWidth: 270

    FileDialog {
        id: wallpaperDialog
        title: AetherI18n.t("studio_drop_wallpaper")
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.gif)"]
        onAccepted: assetsCol.wallpaperSelected(assetsCol.cleanFileUrl(wallpaperDialog.selectedFile))
    }

    FileDialog {
        id: liveWallpaperDialog
        title: AetherI18n.t("studio_drop_live_wallpaper")
        nameFilters: ["WebM Video (*.webm)"]
        onAccepted: assetsCol.liveWallpaperSelected(assetsCol.cleanFileUrl(liveWallpaperDialog.selectedFile))
    }

    FileDialog {
        id: petDialog
        title: AetherI18n.t("studio_drop_pet")
        nameFilters: ["WebP Mascot (*.webp *.png *.gif)"]
        onAccepted: assetsCol.petSelected(assetsCol.cleanFileUrl(petDialog.selectedFile))
    }

    FileDialog {
        id: fetchDialog
        title: AetherI18n.t("studio_drop_fetch")
        nameFilters: ["WebP Mascot (*.webp *.png *.gif)"]
        onAccepted: assetsCol.fetchSelected(assetsCol.cleanFileUrl(fetchDialog.selectedFile))
    }

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: assetsBody.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: assetsBody
            width: parent.width
            spacing: 10

            Text {
                text: AetherI18n.t("studio_col_assets")
                color: AetherBridge.safeAccent
                font.pixelSize: 12
                font.bold: true
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 92
                radius: Math.min(10, AetherBridge.effectiveRounding)
                color: wpDrop.containsDrag
                    ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                    : AetherBridge.glassPillBg
                border.width: wpDrop.containsDrag ? 2 : 1
                border.color: wpDrop.containsDrag
                    ? AetherBridge.safeAccent
                    : (assetsCol.wallpaperPath.length > 0 ? AetherBridge.safeAccent : AetherBridge.outline)

                DropArea {
                    id: wpDrop
                    anchors.fill: parent
                    onDropped: function (drop) {
                        if (drop.hasUrls && drop.urls.length > 0) {
                            assetsCol.wallpaperSelected(assetsCol.cleanFileUrl(drop.urls[0]))
                        } else if (drop.hasText) {
                            assetsCol.wallpaperSelected(assetsCol.cleanFileUrl(drop.text))
                        }
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("studio_drop_wallpaper")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: true
                            elide: Text.ElideRight
                        }
                        Rectangle {
                            implicitHeight: 22
                            implicitWidth: wpBrowseLbl.implicitWidth + 14
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: AetherBridge.safeAccent

                            Text {
                                id: wpBrowseLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("studio_browse")
                                color: AetherBridge.accentLabel
                                font.pixelSize: 10
                                font.bold: true
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: wallpaperDialog.open()
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: assetsCol.wallpaperPath.length > 0
                            ? assetsCol.fileBasename(assetsCol.wallpaperPath)
                            : AetherI18n.t("studio_drop_hint")
                        color: assetsCol.wallpaperPath.length > 0 ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 74
                radius: Math.min(10, AetherBridge.effectiveRounding)
                color: liveDrop.containsDrag
                    ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                    : AetherBridge.glassPillBg
                border.width: liveDrop.containsDrag ? 2 : 1
                border.color: liveDrop.containsDrag ? AetherBridge.safeAccent : AetherBridge.outline

                DropArea {
                    id: liveDrop
                    anchors.fill: parent
                    onDropped: function (drop) {
                        if (drop.hasUrls && drop.urls.length > 0) {
                            assetsCol.liveWallpaperSelected(assetsCol.cleanFileUrl(drop.urls[0]))
                        }
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("studio_drop_live_wallpaper")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: true
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            visible: assetsCol.liveWallpaperPath.length > 0
                            implicitHeight: 22
                            implicitWidth: liveClearLbl.implicitWidth + 10
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: liveClearLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("studio_clear")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: assetsCol.liveWallpaperSelected("")
                            }
                        }

                        Rectangle {
                            implicitHeight: 22
                            implicitWidth: liveBrowseLbl.implicitWidth + 12
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: liveBrowseLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("studio_browse")
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: liveWallpaperDialog.open()
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: assetsCol.liveWallpaperPath.length > 0
                            ? assetsCol.fileBasename(assetsCol.liveWallpaperPath)
                            : AetherI18n.t("studio_drop_hint")
                        color: assetsCol.liveWallpaperPath.length > 0 ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 74
                radius: Math.min(10, AetherBridge.effectiveRounding)
                color: petDrop.containsDrag
                    ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                    : AetherBridge.glassPillBg
                border.width: petDrop.containsDrag ? 2 : 1
                border.color: petDrop.containsDrag ? AetherBridge.safeAccent : AetherBridge.outline

                DropArea {
                    id: petDrop
                    anchors.fill: parent
                    onDropped: function (drop) {
                        if (drop.hasUrls && drop.urls.length > 0) {
                            assetsCol.petSelected(assetsCol.cleanFileUrl(drop.urls[0]))
                        }
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("studio_drop_pet")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: true
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            visible: assetsCol.petPath.length > 0
                            implicitHeight: 22
                            implicitWidth: petClearLbl.implicitWidth + 10
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: petClearLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("studio_clear")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: assetsCol.petSelected("")
                            }
                        }

                        Rectangle {
                            implicitHeight: 22
                            implicitWidth: petBrowseLbl.implicitWidth + 12
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: petBrowseLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("studio_browse")
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: petDialog.open()
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: assetsCol.petPath.length > 0
                            ? assetsCol.fileBasename(assetsCol.petPath)
                            : AetherI18n.t("studio_drop_hint")
                        color: assetsCol.petPath.length > 0 ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("studio_reuse_pet_fetch")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }

                AetherSwitch {
                    checked: assetsCol.reusePetForFetch
                    onToggled: function (nextValue) {
                        assetsCol.reusePetForFetchToggled(nextValue)
                    }
                }
            }

            Rectangle {
                visible: !assetsCol.reusePetForFetch
                Layout.fillWidth: true
                implicitHeight: 70
                radius: Math.min(10, AetherBridge.effectiveRounding)
                color: fetchDrop.containsDrag
                    ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                    : AetherBridge.glassPillBg
                border.width: fetchDrop.containsDrag ? 2 : 1
                border.color: fetchDrop.containsDrag ? AetherBridge.safeAccent : AetherBridge.outline

                DropArea {
                    id: fetchDrop
                    anchors.fill: parent
                    onDropped: function (drop) {
                        if (drop.hasUrls && drop.urls.length > 0) {
                            assetsCol.fetchSelected(assetsCol.cleanFileUrl(drop.urls[0]))
                        }
                    }
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("studio_drop_fetch")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: true
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            implicitHeight: 22
                            implicitWidth: fetchBrowseLbl.implicitWidth + 12
                            radius: Math.min(6, AetherBridge.effectiveRounding)
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: fetchBrowseLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("studio_browse")
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: fetchDialog.open()
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: assetsCol.fetchPath.length > 0
                            ? assetsCol.fileBasename(assetsCol.fetchPath)
                            : AetherI18n.t("studio_drop_hint")
                        color: assetsCol.fetchPath.length > 0 ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: AetherBridge.outline
                opacity: 0.45
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("studio_pixel_art_toggle")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }

                AetherSwitch {
                    checked: assetsCol.pixelArt
                    onToggled: function (nextValue) {
                        assetsCol.pixelArtToggled(nextValue)
                    }
                }
            }
        }
    }
}
