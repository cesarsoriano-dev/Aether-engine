.pragma library

function srgbToLinear(channel) {
    if (channel <= 0.04045) {
        return channel / 12.92
    }
    return Math.pow((channel + 0.055) / 1.055, 2.4)
}

function linearToSrgb(linear) {
    const clamped = Math.max(0.0, Math.min(1.0, linear))
    if (clamped <= 0.0031308) {
        return 12.92 * clamped
    }
    return 1.055 * Math.pow(clamped, 1.0 / 2.4) - 0.055
}

function rgbToOklch(r, g, b) {
    const lr = srgbToLinear(r)
    const lg = srgbToLinear(g)
    const lb = srgbToLinear(b)

    const l = 0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb
    const m = 0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb
    const s = 0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb

    const lCube = Math.cbrt(Math.max(0.0, l))
    const mCube = Math.cbrt(Math.max(0.0, m))
    const sCube = Math.cbrt(Math.max(0.0, s))

    const L = 0.2104542553 * lCube + 0.7936177850 * mCube - 0.0040720468 * sCube
    const a = 1.9779984951 * lCube - 2.4285922050 * mCube + 0.4505937099 * sCube
    const ob = 0.0259040371 * lCube + 0.7827717662 * mCube - 0.8086757660 * sCube

    const C = Math.sqrt(a * a + ob * ob)
    let H = Math.atan2(ob, a) * (180.0 / Math.PI)
    if (H < 0.0) {
        H += 360.0
    }
    return { l: L, c: C, h: H }
}

function oklchToRgb(l, c, h) {
    const rad = h * (Math.PI / 180.0)
    const a = c * Math.cos(rad)
    const ob = c * Math.sin(rad)

    const lCube = l + 0.3963377774 * a + 0.2158037573 * ob
    const mCube = l - 0.1055613458 * a - 0.0638541728 * ob
    const sCube = l - 0.0894841775 * a - 1.2914855480 * ob

    const lv = lCube * lCube * lCube
    const mv = mCube * mCube * mCube
    const sv = sCube * sCube * sCube

    const lr = 4.0767416621 * lv - 3.3077115913 * mv + 0.2309699292 * sv
    const lg = -1.2684380046 * lv + 2.6097574011 * mv - 0.3413193965 * sv
    const lb = -0.0041960863 * lv - 0.7034186147 * mv + 1.7076147010 * sv

    return {
        r: linearToSrgb(lr),
        g: linearToSrgb(lg),
        b: linearToSrgb(lb)
    }
}

function interpolateRgbaOklch(fromColor, toColor, progress) {
    const t = Math.max(0.0, Math.min(1.0, Number(progress)))
    if (t <= 0.0001) {
        return { r: fromColor.r, g: fromColor.g, b: fromColor.b, a: fromColor.a }
    }
    if (t >= 0.9999) {
        return { r: toColor.r, g: toColor.g, b: toColor.b, a: toColor.a }
    }

    const a = rgbToOklch(fromColor.r, fromColor.g, fromColor.b)
    const b = rgbToOklch(toColor.r, toColor.g, toColor.b)
    const aAchromatic = a.c < 0.004
    const bAchromatic = b.c < 0.004

    let hue = a.h
    if (aAchromatic && !bAchromatic) {
        hue = b.h
    } else if (!aAchromatic && bAchromatic) {
        hue = a.h
    } else if (!aAchromatic && !bAchromatic) {
        let deltaH = ((b.h - a.h) % 360.0 + 360.0) % 360.0
        if (deltaH > 180.0) {
            deltaH -= 360.0
        }
        hue = ((a.h + deltaH * t) % 360.0 + 360.0) % 360.0
    }

    const l = a.l + (b.l - a.l) * t
    const c = a.c + (b.c - a.c) * t
    const rgb = oklchToRgb(l, c, hue)
    const alpha = fromColor.a + (toColor.a - fromColor.a) * t
    return { r: rgb.r, g: rgb.g, b: rgb.b, a: alpha }
}

function deriveSurfaceRgba(accentColor, mode, elevated) {
    const ok = rgbToOklch(accentColor.r, accentColor.g, accentColor.b)
    const isLight = String(mode) === "light"
    const lightness = isLight ? (elevated ? 0.915 : 0.955) : (elevated ? 0.242 : 0.192)
    const chroma = isLight ? (elevated ? 0.014 : 0.010) : (elevated ? 0.015 : 0.011)
    const rgb = oklchToRgb(lightness, ok.c < 0.004 ? 0.0 : chroma, ok.h)
    return { r: rgb.r, g: rgb.g, b: rgb.b, a: 1.0 }
}

function isPixelArtThemeId(themeId) {
    const id = String(themeId || "").toLowerCase()
    return id.startsWith("pixel-")
        || id === "gameboy-sage"
        || id === "cyber-bit"
}
