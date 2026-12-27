import QtQuick
import Quickshell
import Quickshell.Io
import "StateDiff.js" as StateDiff

QtObject {
    id: transport

    readonly property int protocolVersion: 1
    readonly property int minBackoffMs: 250
    readonly property int maxBackoffMs: 8000

    readonly property bool connected: socketClient.connected
    property int stateRevision: 0
    property int backoffMs: minBackoffMs

    signal frameReceived(var envelope)

    function sendCommand(commandObj) {
        if (!socketClient.connected) {
            return
        }
        const frame = JSON.stringify({
            protocol_version: transport.protocolVersion,
            command: commandObj
        }) + "\n"
        socketClient.write(frame)
    }

    function requestFullSnapshot() {
        transport.sendCommand({ type: "get_state" })
        transport.sendCommand({ type: "get_system_metrics" })
        transport.sendCommand({ type: "get_bluetooth_state" })
        transport.sendCommand({ type: "get_network_state", rescan: false })
        transport.sendCommand({ type: "get_audio_mixer_state" })
    }

    function parseIncomingFrame(rawLine) {
        const trimmed = String(rawLine || "").trim()
        if (trimmed.length === 0) {
            return
        }
        let envelope = null
        try {
            envelope = JSON.parse(trimmed)
        } catch (_err) {
            return
        }
        if (!envelope || !envelope.payload) {
            return
        }
        const nextRev = Number(envelope.state_revision || transport.stateRevision)
        StateDiff.setScalar(transport, "stateRevision", nextRev)
        transport.frameReceived(envelope)
    }

    readonly property Socket ipcSocket: Socket {
        id: socketClient
        path: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/aether/aether.sock"
        connected: true

        onConnectionStateChanged: {
            if (socketClient.connected) {
                backoffTimer.stop()
                transport.backoffMs = transport.minBackoffMs
                transport.requestFullSnapshot()
            } else {
                backoffTimer.interval = transport.backoffMs
                backoffTimer.start()
                transport.backoffMs = Math.min(transport.backoffMs * 2, transport.maxBackoffMs)
            }
        }

        parser: SplitParser {
            onRead: function (data) {
                transport.parseIncomingFrame(data)
            }
        }
    }

    readonly property Timer reconnectTimer: Timer {
        id: backoffTimer
        repeat: false
        running: false
        interval: transport.minBackoffMs
        onTriggered: {
            if (!socketClient.connected) {
                socketClient.connected = true
            }
        }
    }
}
