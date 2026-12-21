.pragma library

function clamp01(v) {
    return Math.max(0.0, Math.min(1.0, Number(v || 0.0)))
}

function rgbaStr(r, g, b, a) {
    const cr = Math.max(0, Math.min(255, Math.round(r)))
    const cg = Math.max(0, Math.min(255, Math.round(g)))
    const cb = Math.max(0, Math.min(255, Math.round(b)))
    const ca = clamp01(a).toFixed(3)
    return "rgba(" + cr + "," + cg + "," + cb + "," + ca + ")"
}

function colorRgba(col, alpha) {
    return rgbaStr(col.r * 255.0, col.g * 255.0, col.b * 255.0, alpha)
}

function needsCanvasTexture(material) {
    const m = String(material || "glass_clean")
    return m !== "glass_clean" && m !== "prism_spectrum"
}

function materialLabelKey(material) {
    const m = String(material || "glass_clean")
    const map = {
        glass_clean: "bar_mat_glass_clean",
        frost_crystal: "bar_mat_frost_crystal",
        prism_spectrum: "bar_mat_prism_spectrum",
        aero_gloss: "bar_mat_aero_gloss",
        pixel_dither: "bar_mat_pixel_dither",
        halftone_ink: "bar_mat_halftone_ink",
        paper_grain: "bar_mat_paper_grain",
        scanline_crt: "bar_mat_scanline_crt",
        cad_grid: "bar_mat_cad_grid",
        kintsugi_veins: "bar_mat_kintsugi_veins",
        brass_rivets: "bar_mat_brass_rivets",
        stained_lead: "bar_mat_stained_lead"
    }
    return map[m] || "bar_mat_glass_clean"
}

function paintFrostCrystal(ctx, w, h, vertical, light, primary, alpha) {
    const iceHi = light ? rgbaStr(190, 232, 255, 0.30 * alpha) : rgbaStr(220, 245, 255, 0.22 * alpha)
    const iceLine = light ? rgbaStr(140, 204, 240, 0.36 * alpha) : rgbaStr(210, 242, 255, 0.28 * alpha)

    const diag = ctx.createLinearGradient(0, 0, w, h)
    diag.addColorStop(0.0, iceHi)
    diag.addColorStop(0.35, rgbaStr(255, 255, 255, 0.0))
    diag.addColorStop(0.68, colorRgba(primary, 0.08 * alpha))
    diag.addColorStop(1.0, iceHi)
    ctx.fillStyle = diag
    ctx.fillRect(0, 0, w, h)

    const span = Math.min(w, h)
    const facets = [
        [[0, 0], [span * 1.4, 0], [span * 0.55, span * 0.72]],
        [[w, h], [w - span * 1.35, h], [w - span * 0.52, h - span * 0.75]],
        [[w, 0], [w - span * 0.95, 0], [w, span * 0.65]],
        [[0, h], [span * 0.9, h], [0, h - span * 0.62]]
    ]
    ctx.fillStyle = rgbaStr(232, 248, 255, (light ? 0.20 : 0.12) * alpha)
    ctx.strokeStyle = iceLine
    ctx.lineWidth = 1.0
    for (let i = 0; i < facets.length; i++) {
        const tri = facets[i]
        ctx.beginPath()
        ctx.moveTo(tri[0][0], tri[0][1])
        ctx.lineTo(tri[1][0], tri[1][1])
        ctx.lineTo(tri[2][0], tri[2][1])
        ctx.closePath()
        ctx.fill()
        ctx.stroke()
    }

    ctx.strokeStyle = rgbaStr(255, 255, 255, (light ? 0.34 : 0.20) * alpha)
    ctx.beginPath()
    if (vertical) {
        ctx.moveTo(w * 0.2, h * 0.18)
        ctx.lineTo(w * 0.85, h * 0.28)
        ctx.moveTo(w * 0.15, h * 0.72)
        ctx.lineTo(w * 0.82, h * 0.81)
    } else {
        ctx.moveTo(w * 0.14, 0)
        ctx.lineTo(w * 0.21, h)
        ctx.moveTo(w * 0.79, 0)
        ctx.lineTo(w * 0.85, h)
    }
    ctx.stroke()
}

function paintAeroGloss(ctx, w, h, vertical, light, primary, alpha) {
    const gloss = vertical
        ? ctx.createLinearGradient(0, 0, w * 0.55, 0)
        : ctx.createLinearGradient(0, 0, 0, h * 0.54)
    gloss.addColorStop(0.0, rgbaStr(255, 255, 255, (light ? 0.42 : 0.26) * alpha))
    gloss.addColorStop(0.75, rgbaStr(255, 255, 255, (light ? 0.14 : 0.08) * alpha))
    gloss.addColorStop(1.0, rgbaStr(255, 255, 255, 0.0))

    ctx.fillStyle = gloss
    ctx.beginPath()
    if (vertical) {
        ctx.moveTo(0, 0)
        ctx.lineTo(w * 0.52, 0)
        ctx.quadraticCurveTo(w * 0.42, h * 0.5, w * 0.52, h)
        ctx.lineTo(0, h)
    } else {
        ctx.moveTo(0, 0)
        ctx.lineTo(w, 0)
        ctx.lineTo(w, h * 0.46)
        ctx.quadraticCurveTo(w * 0.5, h * 0.58, 0, h * 0.46)
    }
    ctx.closePath()
    ctx.fill()

    const caustic = vertical
        ? ctx.createLinearGradient(w * 0.5, 0, w, 0)
        : ctx.createLinearGradient(0, h * 0.55, 0, h)
    caustic.addColorStop(0.0, rgbaStr(255, 255, 255, 0.0))
    caustic.addColorStop(1.0, colorRgba(primary, 0.18 * alpha))
    ctx.fillStyle = caustic
    ctx.fillRect(0, 0, w, h)

    const bubbles = vertical
        ? [
            [w * 0.34, Math.min(26, h * 0.12), 4.2],
            [w * 0.66, Math.min(40, h * 0.18), 2.6],
            [w * 0.62, Math.max(h - 32, h * 0.86), 3.6]
        ]
        : [
            [Math.min(26, w * 0.14), h * 0.68, 4.0],
            [Math.min(40, w * 0.22), h * 0.34, 2.4],
            [Math.max(w - 28, w * 0.86), h * 0.64, 3.8],
            [Math.max(w - 44, w * 0.78), h * 0.32, 2.2]
        ]
    for (let i = 0; i < bubbles.length; i++) {
        const bx = bubbles[i][0]
        const by = bubbles[i][1]
        const br = bubbles[i][2]
        ctx.beginPath()
        ctx.arc(bx, by, br, 0, Math.PI * 2.0)
        ctx.fillStyle = rgbaStr(230, 252, 255, 0.14 * alpha)
        ctx.fill()
        ctx.strokeStyle = rgbaStr(255, 255, 255, 0.28 * alpha)
        ctx.lineWidth = 0.8
        ctx.stroke()
    }
}

function paintPixelDither(ctx, w, h, light, primary, alpha) {
    const step = 4
    const cols = Math.ceil(w / step)
    const rows = Math.ceil(h / step)
    const edgeTone = colorRgba(primary, (light ? 0.22 : 0.19) * alpha)
    const subtleTone = light ? rgbaStr(20, 26, 22, 0.08 * alpha) : rgbaStr(255, 255, 255, 0.07 * alpha)

    for (let y = 0; y < rows; y++) {
        for (let x = 0; x < cols; x++) {
            const onCheck = ((x + y) % 2) === 0
            if (!onCheck) {
                continue
            }
            const edgeBand = x < 3 || x >= cols - 3 || y === 0 || y === rows - 1
            if (edgeBand) {
                ctx.fillStyle = edgeTone
                ctx.fillRect(x * step, y * step, 2, 2)
            } else if (((x % 4) === 0) && ((y % 4) === 0)) {
                ctx.fillStyle = subtleTone
                ctx.fillRect(x * step, y * step, 2, 2)
            }
        }
    }
}

function paintHalftoneInk(ctx, w, h, vertical, light, primary, alpha) {
    const spacing = 6
    const cols = Math.ceil(w / spacing)
    const rows = Math.ceil(h / spacing)
    const inkColor = light
        ? rgbaStr(18, 22, 30, 0.16 * alpha)
        : colorRgba(primary, 0.22 * alpha)
    ctx.fillStyle = inkColor

    for (let y = 0; y < rows; y++) {
        const py = y * spacing + spacing * 0.5
        for (let x = 0; x < cols; x++) {
            const px = x * spacing + spacing * 0.5 + ((y % 2) * (spacing * 0.5))
            const norm = vertical
                ? Math.min(py / Math.max(1, h), (h - py) / Math.max(1, h))
                : Math.min(px / Math.max(1, w), (w - px) / Math.max(1, w))
            if (norm > 0.24) {
                continue
            }
            const weight = 1.0 - (norm / 0.24)
            const radius = 0.7 + weight * 1.45
            ctx.beginPath()
            ctx.arc(px, py, radius, 0, Math.PI * 2.0)
            ctx.fill()
        }
    }
}

function paintPaperGrain(ctx, w, h, light, alpha) {
    let seed = 1337
    function nextRand() {
        seed = (seed * 1664525 + 1013904223) & 0x7fffffff
        return seed / 2147483647.0
    }

    const grainCount = Math.min(340, Math.max(60, Math.floor((w * h) / 140)))
    const darkDot = light ? rgbaStr(52, 44, 34, 0.11 * alpha) : rgbaStr(240, 232, 215, 0.08 * alpha)
    const lightDot = light ? rgbaStr(255, 250, 240, 0.18 * alpha) : rgbaStr(10, 12, 14, 0.12 * alpha)

    for (let i = 0; i < grainCount; i++) {
        const gx = nextRand() * w
        const gy = nextRand() * h
        ctx.fillStyle = (i % 3 === 0) ? lightDot : darkDot
        ctx.fillRect(gx, gy, 1.5, 1.5)
    }

    ctx.strokeStyle = light ? rgbaStr(90, 78, 62, 0.09 * alpha) : rgbaStr(236, 228, 210, 0.07 * alpha)
    ctx.lineWidth = 0.75
    const fibers = Math.min(28, Math.max(8, Math.floor(Math.max(w, h) / 28)))
    for (let f = 0; f < fibers; f++) {
        const fx = nextRand() * w
        const fy = nextRand() * h
        const len = 8 + nextRand() * 14
        const ang = (nextRand() - 0.5) * 0.45
        ctx.beginPath()
        ctx.moveTo(fx, fy)
        ctx.lineTo(fx + Math.cos(ang) * len, fy + Math.sin(ang) * len)
        ctx.stroke()
    }
}

function paintScanlineCrt(ctx, w, h, light, primary, alpha) {
    const lineTone = light
        ? rgbaStr(12, 22, 16, 0.10 * alpha)
        : rgbaStr(0, 0, 0, 0.24 * alpha)
    ctx.fillStyle = lineTone
    for (let y = 1; y < h; y += 3) {
        ctx.fillRect(0, y, w, 1)
    }

    const phosphor = ctx.createLinearGradient(0, 0, 0, h)
    phosphor.addColorStop(0.0, colorRgba(primary, 0.14 * alpha))
    phosphor.addColorStop(0.5, rgbaStr(0, 0, 0, 0.0))
    phosphor.addColorStop(1.0, colorRgba(primary, 0.12 * alpha))
    ctx.fillStyle = phosphor
    ctx.fillRect(0, 0, w, h)
}

function paintCadGrid(ctx, w, h, light, primary, alpha) {
    const minor = colorRgba(primary, (light ? 0.14 : 0.11) * alpha)
    const major = colorRgba(primary, (light ? 0.28 : 0.23) * alpha)
    ctx.lineWidth = 1.0

    for (let x = 8; x < w; x += 8) {
        ctx.strokeStyle = (x % 32 === 0) ? major : minor
        ctx.beginPath()
        ctx.moveTo(x + 0.5, 0)
        ctx.lineTo(x + 0.5, h)
        ctx.stroke()
    }
    for (let y = 8; y < h; y += 8) {
        ctx.strokeStyle = (y % 32 === 0) ? major : minor
        ctx.beginPath()
        ctx.moveTo(0, y + 0.5)
        ctx.lineTo(w, y + 0.5)
        ctx.stroke()
    }

    ctx.strokeStyle = major
    const m = 6
    ctx.beginPath()
    ctx.moveTo(4, m)
    ctx.lineTo(10, m)
    ctx.moveTo(7, m - 3)
    ctx.lineTo(7, m + 3)
    ctx.moveTo(w - 10, h - m)
    ctx.lineTo(w - 4, h - m)
    ctx.moveTo(w - 7, h - m - 3)
    ctx.lineTo(w - 7, h - m + 3)
    ctx.stroke()
}

function paintKintsugiVeins(ctx, w, h, vertical, alpha) {
    const goldShadow = rgbaStr(166, 124, 24, 0.24 * alpha)
    const goldCore = rgbaStr(234, 189, 54, 0.34 * alpha)
    const goldShine = rgbaStr(255, 242, 184, 0.38 * alpha)

    const veins = vertical
        ? [
            [[0, h * 0.12], [w * 0.42, h * 0.16], [w * 0.68, h * 0.22], [w, h * 0.25]],
            [[w, h * 0.74], [w * 0.56, h * 0.79], [w * 0.24, h * 0.85], [0, h * 0.90]]
        ]
        : [
            [[w * 0.04, 0], [w * 0.09, h * 0.42], [w * 0.15, h * 0.66], [w * 0.21, h]],
            [[w * 0.15, h * 0.66], [w * 0.19, h * 0.36], [w * 0.24, h * 0.20]],
            [[w * 0.82, h], [w * 0.87, h * 0.55], [w * 0.92, h * 0.30], [w * 0.97, 0]]
        ]

    for (let i = 0; i < veins.length; i++) {
        const pts = veins[i]
        ctx.beginPath()
        ctx.moveTo(pts[0][0], pts[0][1])
        for (let p = 1; p < pts.length; p++) {
            ctx.lineTo(pts[p][0], pts[p][1])
        }
        ctx.strokeStyle = goldShadow
        ctx.lineWidth = 2.6
        ctx.stroke()
        ctx.strokeStyle = goldCore
        ctx.lineWidth = 1.25
        ctx.stroke()
        ctx.strokeStyle = goldShine
        ctx.lineWidth = 0.55
        ctx.stroke()
    }
}

function paintBrassRivets(ctx, w, h, vertical, light, alpha) {
    const brush = vertical
        ? ctx.createLinearGradient(0, 0, w, 0)
        : ctx.createLinearGradient(0, 0, 0, h)
    brush.addColorStop(0.0, rgbaStr(228, 182, 92, (light ? 0.18 : 0.14) * alpha))
    brush.addColorStop(0.5, rgbaStr(170, 126, 52, 0.05 * alpha))
    brush.addColorStop(1.0, rgbaStr(110, 78, 28, 0.14 * alpha))
    ctx.fillStyle = brush
    ctx.fillRect(0, 0, w, h)

    ctx.strokeStyle = rgbaStr(242, 206, 130, 0.09 * alpha)
    ctx.lineWidth = 0.7
    const step = 5
    if (vertical) {
        for (let x = 3; x < w; x += step) {
            ctx.beginPath()
            ctx.moveTo(x, 0)
            ctx.lineTo(x, h)
            ctx.stroke()
        }
    } else {
        for (let y = 3; y < h; y += step) {
            ctx.beginPath()
            ctx.moveTo(0, y)
            ctx.lineTo(w, y)
            ctx.stroke()
        }
    }

    const inset = 7
    const rivets = [
        [inset, inset],
        [w - inset, inset],
        [inset, h - inset],
        [w - inset, h - inset]
    ]
    for (let i = 0; i < rivets.length; i++) {
        const rx = rivets[i][0]
        const ry = rivets[i][1]
        if (rx < 3 || ry < 3 || rx > w - 3 || ry > h - 3) {
            continue
        }
        ctx.beginPath()
        ctx.arc(rx, ry, 2.2, 0, Math.PI * 2.0)
        ctx.fillStyle = rgbaStr(204, 156, 74, 0.34 * alpha)
        ctx.fill()
        ctx.strokeStyle = rgbaStr(42, 28, 10, 0.42 * alpha)
        ctx.lineWidth = 0.8
        ctx.stroke()
        ctx.beginPath()
        ctx.arc(rx - 0.6, ry - 0.6, 0.8, 0, Math.PI * 2.0)
        ctx.fillStyle = rgbaStr(255, 240, 200, 0.48 * alpha)
        ctx.fill()
    }
}

function paintStainedLead(ctx, w, h, vertical, primary, secondary, tertiary, alpha) {
    const leftGrad = vertical
        ? ctx.createLinearGradient(0, 0, 0, h * 0.26)
        : ctx.createLinearGradient(0, 0, w * 0.26, 0)
    leftGrad.addColorStop(0.0, colorRgba(primary, 0.22 * alpha))
    leftGrad.addColorStop(0.55, colorRgba(secondary, 0.14 * alpha))
    leftGrad.addColorStop(1.0, rgbaStr(0, 0, 0, 0.0))
    ctx.fillStyle = leftGrad
    ctx.fillRect(0, 0, w, h)

    const rightGrad = vertical
        ? ctx.createLinearGradient(0, h, 0, h * 0.74)
        : ctx.createLinearGradient(w, 0, w * 0.74, 0)
    rightGrad.addColorStop(0.0, colorRgba(tertiary, 0.20 * alpha))
    rightGrad.addColorStop(0.55, colorRgba(secondary, 0.12 * alpha))
    rightGrad.addColorStop(1.0, rgbaStr(0, 0, 0, 0.0))
    ctx.fillStyle = rightGrad
    ctx.fillRect(0, 0, w, h)

    ctx.strokeStyle = rgbaStr(14, 16, 22, 0.34 * alpha)
    ctx.lineWidth = 1.3
    const cell = 26
    ctx.beginPath()
    if (vertical) {
        for (let y = 0; y < h + cell; y += cell) {
            ctx.moveTo(0, y)
            ctx.lineTo(w, y + cell * 0.5)
            ctx.moveTo(w, y)
            ctx.lineTo(0, y + cell * 0.5)
        }
    } else {
        for (let x = 0; x < w + cell; x += cell) {
            ctx.moveTo(x, 0)
            ctx.lineTo(x + cell * 0.55, h)
            ctx.moveTo(x + cell * 0.55, 0)
            ctx.lineTo(x, h)
        }
    }
    ctx.stroke()
}

function paintTexture(ctx, w, h, material, orientation, themeMode, primary, secondary, tertiary, intensity) {
    ctx.clearRect(0, 0, w, h)
    if (w < 4 || h < 4) {
        return
    }
    const alpha = clamp01(intensity)
    if (alpha <= 0.01) {
        return
    }
    const vertical = String(orientation) === "vertical"
    const light = String(themeMode) === "light"
    const m = String(material || "glass_clean")

    if (m === "frost_crystal") {
        paintFrostCrystal(ctx, w, h, vertical, light, primary, alpha)
    } else if (m === "aero_gloss") {
        paintAeroGloss(ctx, w, h, vertical, light, primary, alpha)
    } else if (m === "pixel_dither") {
        paintPixelDither(ctx, w, h, light, primary, alpha)
    } else if (m === "halftone_ink") {
        paintHalftoneInk(ctx, w, h, vertical, light, primary, alpha)
    } else if (m === "paper_grain") {
        paintPaperGrain(ctx, w, h, light, alpha)
    } else if (m === "scanline_crt") {
        paintScanlineCrt(ctx, w, h, light, primary, alpha)
    } else if (m === "cad_grid") {
        paintCadGrid(ctx, w, h, light, primary, alpha)
    } else if (m === "kintsugi_veins") {
        paintKintsugiVeins(ctx, w, h, vertical, alpha)
    } else if (m === "brass_rivets") {
        paintBrassRivets(ctx, w, h, vertical, light, alpha)
    } else if (m === "stained_lead") {
        paintStainedLead(ctx, w, h, vertical, primary, secondary, tertiary, alpha)
    }
}
