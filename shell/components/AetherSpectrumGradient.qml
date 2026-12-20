pragma ComponentBehavior: Bound

import QtQuick
import "../bridge"

// Zero-RAM 12-stop reactive Gradient driven by AetherBridge's harmonic N-accent slots.
// Renders uniformly for 1-accent mono themes, smoothly for 2-3 hybrid themes,
// and as a full 12-stop GPU spectrum for multihybrid themes at ~0 MB extra RAM.
Gradient {
    id: spectrumGrad
    property real alphaScale: 1.0

    orientation: Gradient.Horizontal

    GradientStop { position: 0.000; color: AetherBridge.spectrumStopColor(0.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.091; color: AetherBridge.spectrumStopColor(1.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.182; color: AetherBridge.spectrumStopColor(2.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.273; color: AetherBridge.spectrumStopColor(3.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.364; color: AetherBridge.spectrumStopColor(4.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.455; color: AetherBridge.spectrumStopColor(5.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.545; color: AetherBridge.spectrumStopColor(6.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.636; color: AetherBridge.spectrumStopColor(7.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.727; color: AetherBridge.spectrumStopColor(8.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.818; color: AetherBridge.spectrumStopColor(9.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 0.909; color: AetherBridge.spectrumStopColor(10.0 / 11.0, spectrumGrad.alphaScale) }
    GradientStop { position: 1.000; color: AetherBridge.spectrumStopColor(11.0 / 11.0, spectrumGrad.alphaScale) }
}
