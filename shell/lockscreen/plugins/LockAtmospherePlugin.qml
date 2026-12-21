pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Services.UPower

Rectangle {
    id: atmospherePill

    required property var weather
    required property color pillBg
    required property color glassBorder
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color secondary
    required property color warningColor
    required property color dangerColor

    readonly property bool hasWeather: atmospherePill.weather !== null
        && atmospherePill.weather !== undefined
        && atmospherePill.weather.temperature_c !== undefined
    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging
    readonly property bool batteryCritical: atmospherePill.hasBattery
        && !atmospherePill.batteryCharging
        && atmospherePill.batteryPercent < 20
    readonly property color batteryTint: atmospherePill.batteryCritical
        ? atmospherePill.dangerColor
        : (atmospherePill.batteryCharging ? atmospherePill.primary : atmospherePill.surfaceText)

    function weatherIcon(code) {
        const c = Number(code || 0)
        if (c === 0) return "\uf185"
        if (c >= 1 && c <= 3) return "\uf6c4"
        if (c === 45 || c === 48) return "\uf75f"
        if ((c >= 51 && c <= 67) || (c >= 80 && c <= 82)) return "\uf73d"
        if ((c >= 71 && c <= 77) || c === 85 || c === 86) return "\uf2dc"
        if (c >= 95 && c <= 99) return "\uf76c"
        return "\uf0c2"
    }

    function batteryIcon(pct, charging) {
        if (charging) return "\uf0e7"
        if (pct >= 85) return "\uf240"
        if (pct >= 60) return "\uf241"
        if (pct >= 35) return "\uf242"
        if (pct >= 15) return "\uf243"
        return "\uf244"
    }

    visible: atmospherePill.hasWeather || atmospherePill.hasBattery
    implicitWidth: contentRow.implicitWidth + 26
    implicitHeight: 38
    radius: 19
    color: atmospherePill.pillBg
    border.width: 1
    border.color: atmospherePill.batteryCritical
        ? Qt.rgba(atmospherePill.dangerColor.r, atmospherePill.dangerColor.g, atmospherePill.dangerColor.b, 0.55)
        : atmospherePill.glassBorder

    RowLayout {
        id: contentRow
        anchors.centerIn: parent
        spacing: 10

        RowLayout {
            visible: atmospherePill.hasWeather
            spacing: 7

            Text {
                text: atmospherePill.hasWeather
                    ? atmospherePill.weatherIcon(atmospherePill.weather.weather_code)
                    : ""
                color: atmospherePill.primary
                font.pixelSize: 14
            }

            Text {
                text: atmospherePill.hasWeather
                    ? Math.round(Number(atmospherePill.weather.temperature_c)) + "°"
                    : ""
                color: atmospherePill.surfaceText
                font.pixelSize: 13
                font.weight: Font.Bold
                font.features: ({ "tnum": 1 })
            }

            Text {
                visible: atmospherePill.hasWeather && String(atmospherePill.weather.condition || "").length > 0
                text: atmospherePill.hasWeather ? String(atmospherePill.weather.condition || "") : ""
                color: atmospherePill.mutedText
                font.pixelSize: 12
                elide: Text.ElideRight
                Layout.maximumWidth: 130
            }

            Text {
                visible: atmospherePill.hasWeather && atmospherePill.weather.apparent_temperature_c !== undefined
                text: atmospherePill.hasWeather
                    ? "(" + Math.round(Number(atmospherePill.weather.apparent_temperature_c)) + "°)"
                    : ""
                color: atmospherePill.mutedText
                font.pixelSize: 11
                font.features: ({ "tnum": 1 })
            }
        }

        Rectangle {
            visible: atmospherePill.hasWeather && atmospherePill.hasBattery
            implicitWidth: 1
            implicitHeight: 16
            color: atmospherePill.glassBorder
        }

        RowLayout {
            visible: atmospherePill.hasBattery
            spacing: 6

            Text {
                text: atmospherePill.batteryIcon(atmospherePill.batteryPercent, atmospherePill.batteryCharging)
                color: atmospherePill.batteryTint
                font.pixelSize: 13
            }

            Text {
                text: atmospherePill.batteryPercent + "%"
                color: atmospherePill.batteryTint
                font.pixelSize: 12
                font.weight: Font.DemiBold
                font.features: ({ "tnum": 1 })
            }
        }
    }
}
