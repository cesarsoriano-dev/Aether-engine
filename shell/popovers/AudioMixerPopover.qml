pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

AetherPopoverHost {
    id: audioPopup

    horizontalAlign: "end"
    verticalAlign: "end"
    cardWidth: 404
    cardHeight: Math.min(620, Math.max(240, audioCol.implicitHeight + 36))
    cardPadding: 16
    cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(16, Math.min(22, AetherBridge.geometryRounding))

    function nextSinkAfter(currentSinkId) {
        const sinks = AetherBridge.audioSinks
        if (!Array.isArray(sinks) || sinks.length <= 1) {
            return null
        }
        let idx = 0
        for (let i = 0; i < sinks.length; i++) {
            if (sinks[i] && Number(sinks[i].id) === Number(currentSinkId)) {
                idx = i
                break
            }
        }
        return sinks[(idx + 1) % sinks.length]
    }

    function sinkLabelById(sinkId) {
        const sinks = AetherBridge.audioSinks
        if (!Array.isArray(sinks)) {
            return ""
        }
        for (let i = 0; i < sinks.length; i++) {
            if (sinks[i] && Number(sinks[i].id) === Number(sinkId)) {
                return String(sinks[i].description || sinks[i].name || "")
            }
        }
        return ""
    }

    Component.onCompleted: {
        AetherBridge.requestAudioMixerWatch(true)
    }

    onCloseRequested: {
        AetherBridge.requestAudioMixerWatch(false)
    }

    Component.onDestruction: {
        AetherBridge.requestAudioMixerWatch(false)
    }

    ColumnLayout {
        id: audioCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                implicitWidth: 30
                implicitHeight: 30
                radius: AetherBridge.isPixelArtTheme ? 3 : 9
                color: AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.primary

                Text {
                    anchors.centerIn: parent
                    text: "\uf028"
                    color: AetherBridge.primary
                    font.pixelSize: 13
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("audio_mixer_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 14
                    font.weight: Font.Bold
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherBridge.audioAvailable
                        ? AetherI18n.t("audio_mixer_subtitle")
                        : AetherI18n.t("audio_unavailable")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
            }

            AetherButton {
                icon: "\uf021"
                variant: "ghost"
                implicitHeight: 28
                horizontalPadding: 8
                onClicked: AetherBridge.requestAudioMixerState()
            }

            AetherButton {
                icon: "\uf00d"
                variant: "ghost"
                implicitHeight: 28
                horizontalPadding: 8
                onClicked: audioPopup.closeRequested()
            }
        }

        AetherGlassCard {
            visible: !AetherBridge.audioAvailable || AetherBridge.audioError.length > 0
            Layout.fillWidth: true
            implicitHeight: errRow.implicitHeight + 16
            cardRadius: 10
            padding: 8
            customBorderColor: AetherBridge.dangerColor

            RowLayout {
                id: errRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 8

                Text {
                    text: "\uf071"
                    color: AetherBridge.dangerColor
                    font.pixelSize: 12
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherBridge.audioError.length > 0 ? AetherBridge.audioError : AetherI18n.t("audio_unavailable")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
        }

        Flickable {
            visible: AetherBridge.audioAvailable
            Layout.fillWidth: true
            implicitHeight: Math.min(500, Math.max(120, scrollCol.implicitHeight))
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            contentWidth: width
            contentHeight: scrollCol.implicitHeight

            ColumnLayout {
                id: scrollCol
                width: parent.width
                spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("audio_outputs_section")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.weight: Font.Bold
                }

                Repeater {
                    model: AetherBridge.audioSinks

                    AetherGlassCard {
                        id: sinkCard
                        required property var modelData
                        readonly property int devId: sinkCard.modelData ? Number(sinkCard.modelData.id || 0) : 0
                        readonly property string devName: sinkCard.modelData ? String(sinkCard.modelData.name || "") : ""
                        readonly property int devVol: sinkCard.modelData ? Number(sinkCard.modelData.volume_percent || 0) : 0
                        readonly property bool devMuted: Boolean(sinkCard.modelData && sinkCard.modelData.muted)
                        readonly property bool isDefault: Boolean(sinkCard.modelData && sinkCard.modelData.is_default)

                        Layout.fillWidth: true
                        implicitHeight: sinkCol.implicitHeight + 16
                        cardRadius: 10
                        padding: 8
                        active: sinkCard.isDefault

                        ColumnLayout {
                            id: sinkCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 6

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                AetherButton {
                                    icon: sinkCard.devMuted ? "\uf6a9" : "\uf028"
                                    variant: "ghost"
                                    implicitHeight: 24
                                    horizontalPadding: 6
                                    onClicked: AetherBridge.requestSetAudioDeviceMute("sink", sinkCard.devId, !sinkCard.devMuted)
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: sinkCard.modelData
                                        ? String(sinkCard.modelData.description || sinkCard.devName)
                                        : sinkCard.devName
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.weight: sinkCard.isDefault ? Font.Bold : Font.Normal
                                    elide: Text.ElideRight
                                }

                                AetherButton {
                                    visible: !sinkCard.isDefault
                                    text: AetherI18n.t("audio_set_default")
                                    implicitHeight: 22
                                    fontSize: 9
                                    horizontalPadding: 7
                                    onClicked: AetherBridge.requestSetDefaultAudioDevice("sink", sinkCard.devName)
                                }

                                Text {
                                    text: sinkCard.devMuted ? AetherI18n.t("audio_muted_badge") : (sinkCard.devVol + "%")
                                    color: sinkCard.devMuted ? AetherBridge.dangerColor : AetherBridge.primary
                                    font.pixelSize: 10
                                    font.bold: true
                                    font.features: ({ "tnum": 1 })
                                }
                            }

                            AetherSlider {
                                Layout.fillWidth: true
                                from: 0
                                to: 150
                                stepSize: 5
                                value: sinkCard.devVol
                                onMoved: function (val) {
                                    AetherBridge.requestSetAudioDeviceVolume("sink", sinkCard.devId, Math.round(val))
                                }
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: AetherBridge.outline
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("audio_inputs_section")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.weight: Font.Bold
                }

                Repeater {
                    model: AetherBridge.audioSources

                    AetherGlassCard {
                        id: srcCard
                        required property var modelData
                        readonly property int devId: srcCard.modelData ? Number(srcCard.modelData.id || 0) : 0
                        readonly property string devName: srcCard.modelData ? String(srcCard.modelData.name || "") : ""
                        readonly property int devVol: srcCard.modelData ? Number(srcCard.modelData.volume_percent || 0) : 0
                        readonly property bool devMuted: Boolean(srcCard.modelData && srcCard.modelData.muted)
                        readonly property bool isDefault: Boolean(srcCard.modelData && srcCard.modelData.is_default)

                        Layout.fillWidth: true
                        implicitHeight: srcCol.implicitHeight + 16
                        cardRadius: 10
                        padding: 8
                        active: srcCard.isDefault

                        ColumnLayout {
                            id: srcCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 6

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                AetherButton {
                                    icon: srcCard.devMuted ? "\uf131" : "\uf130"
                                    variant: "ghost"
                                    implicitHeight: 24
                                    horizontalPadding: 6
                                    onClicked: AetherBridge.requestSetAudioDeviceMute("source", srcCard.devId, !srcCard.devMuted)
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: srcCard.modelData
                                        ? String(srcCard.modelData.description || srcCard.devName)
                                        : srcCard.devName
                                    color: AetherBridge.onSurface
                                    font.pixelSize: 11
                                    font.weight: srcCard.isDefault ? Font.Bold : Font.Normal
                                    elide: Text.ElideRight
                                }

                                AetherButton {
                                    visible: !srcCard.isDefault
                                    text: AetherI18n.t("audio_set_default")
                                    implicitHeight: 22
                                    fontSize: 9
                                    horizontalPadding: 7
                                    onClicked: AetherBridge.requestSetDefaultAudioDevice("source", srcCard.devName)
                                }

                                Text {
                                    text: srcCard.devMuted ? AetherI18n.t("audio_muted_badge") : (srcCard.devVol + "%")
                                    color: srcCard.devMuted ? AetherBridge.dangerColor : AetherBridge.primary
                                    font.pixelSize: 10
                                    font.bold: true
                                    font.features: ({ "tnum": 1 })
                                }
                            }

                            AetherSlider {
                                Layout.fillWidth: true
                                from: 0
                                to: 150
                                stepSize: 5
                                value: srcCard.devVol
                                onMoved: function (val) {
                                    AetherBridge.requestSetAudioDeviceVolume("source", srcCard.devId, Math.round(val))
                                }
                            }
                        }
                    }
                }

                AetherGlassCard {
                    readonly property bool rnAvail: Boolean(AetherBridge.rnnoiseState && AetherBridge.rnnoiseState.available)
                    readonly property bool rnActive: Boolean(AetherBridge.rnnoiseState && AetherBridge.rnnoiseState.active)
                    readonly property string rnReason: AetherBridge.rnnoiseState && AetherBridge.rnnoiseState.reason
                        ? String(AetherBridge.rnnoiseState.reason)
                        : ""
                    id: rnCard
                    Layout.fillWidth: true
                    implicitHeight: rnRow.implicitHeight + 16
                    cardRadius: 10
                    padding: 8
                    active: rnCard.rnActive

                    RowLayout {
                        id: rnRow
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        spacing: 8

                        Text {
                            text: "\uf58e"
                            color: rnCard.rnActive ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1

                            Text {
                                Layout.fillWidth: true
                                text: AetherI18n.t("audio_rnnoise_title")
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }

                            Text {
                                Layout.fillWidth: true
                                text: rnCard.rnAvail
                                    ? (rnCard.rnActive ? AetherI18n.t("audio_rnnoise_active") : AetherI18n.t("audio_rnnoise_desc"))
                                    : (AetherI18n.t("audio_rnnoise_unavailable") + (rnCard.rnReason.length > 0 ? " (" + rnCard.rnReason + ")" : ""))
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 9
                                wrapMode: Text.WordWrap
                            }
                        }

                        AetherSwitch {
                            enabledState: rnCard.rnAvail
                            checked: rnCard.rnActive
                            onToggled: function (checked) {
                                AetherBridge.requestSetRnnoiseEnabled(checked)
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: AetherBridge.outline
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("audio_apps_section") + " (" + AetherBridge.audioStreams.length + ")"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.weight: Font.Bold
                }

                AetherGlassCard {
                    visible: AetherBridge.audioStreams.length === 0
                    Layout.fillWidth: true
                    implicitHeight: 42
                    cardRadius: 10
                    padding: 8

                    Text {
                        anchors.centerIn: parent
                        text: AetherI18n.t("audio_apps_empty")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                Repeater {
                    model: AetherBridge.audioStreams

                    AetherGlassCard {
                        id: appCard
                        required property var modelData
                        readonly property int streamId: appCard.modelData ? Number(appCard.modelData.id || 0) : 0
                        readonly property int sinkId: appCard.modelData ? Number(appCard.modelData.sink_id || 0) : 0
                        readonly property int streamVol: appCard.modelData ? Number(appCard.modelData.volume_percent || 0) : 0
                        readonly property bool streamMuted: Boolean(appCard.modelData && appCard.modelData.muted)
                        readonly property string mediaName: (appCard.modelData && appCard.modelData.media_name) ? String(appCard.modelData.media_name) : ""

                        Layout.fillWidth: true
                        implicitHeight: appCol.implicitHeight + 16
                        cardRadius: 10
                        padding: 8

                        ColumnLayout {
                            id: appCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 6

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                AetherButton {
                                    icon: appCard.streamMuted ? "\uf6a9" : "\uf001"
                                    variant: "ghost"
                                    implicitHeight: 24
                                    horizontalPadding: 6
                                    onClicked: AetherBridge.requestSetStreamMute(appCard.streamId, !appCard.streamMuted)
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 0

                                    Text {
                                        Layout.fillWidth: true
                                        text: appCard.modelData ? String(appCard.modelData.app_name || "App") : "App"
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 11
                                        font.weight: Font.Bold
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        visible: appCard.mediaName.length > 0
                                        Layout.fillWidth: true
                                        text: appCard.mediaName
                                        color: AetherBridge.onSurfaceMuted
                                        font.pixelSize: 9
                                        elide: Text.ElideRight
                                    }
                                }

                                AetherButton {
                                    visible: AetherBridge.audioSinks.length > 1
                                    icon: "\uf0ec"
                                    text: audioPopup.sinkLabelById(appCard.sinkId)
                                    implicitHeight: 22
                                    fontSize: 9
                                    horizontalPadding: 6
                                    onClicked: {
                                        const target = audioPopup.nextSinkAfter(appCard.sinkId)
                                        if (target && target.name) {
                                            AetherBridge.requestMoveStreamToSink(appCard.streamId, String(target.name))
                                        }
                                    }
                                }

                                Text {
                                    text: appCard.streamMuted ? AetherI18n.t("audio_muted_badge") : (appCard.streamVol + "%")
                                    color: appCard.streamMuted ? AetherBridge.dangerColor : AetherBridge.primary
                                    font.pixelSize: 10
                                    font.bold: true
                                    font.features: ({ "tnum": 1 })
                                }
                            }

                            AetherSlider {
                                Layout.fillWidth: true
                                from: 0
                                to: 150
                                stepSize: 5
                                value: appCard.streamVol
                                onMoved: function (val) {
                                    AetherBridge.requestSetStreamVolume(appCard.streamId, Math.round(val))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
