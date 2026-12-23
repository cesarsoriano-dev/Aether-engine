.pragma library

.import "../bridge/OklchTransition.js" as OklchTransition

function clamp(v, lo, hi) {
    return Math.max(lo, Math.min(hi, v))
}

function detectMode(rawQuery) {
    const q = String(rawQuery || "").trim()
    if (q.length === 0) {
        return { mode: "apps", arg: "" }
    }
    if (q.startsWith(">")) {
        return { mode: "commands", arg: q.slice(1).trim() }
    }
    if (q.startsWith("@")) {
        return { mode: "jump", arg: q.slice(1).trim() }
    }
    if (q.startsWith("=")) {
        return { mode: "calc", arg: q.slice(1).trim() }
    }
    if (parseColorInput(q) !== null) {
        return { mode: "color", arg: q }
    }
    if (looksLikeMathExpression(q)) {
        const res = evaluateMath(q)
        if (res.ok) {
            return { mode: "calc", arg: q }
        }
    }
    return { mode: "apps", arg: q }
}

function fuzzyScore(text, queryLower) {
    const haystack = String(text || "").toLowerCase()
    if (queryLower.length === 0) {
        return 1
    }
    const exactIdx = haystack.indexOf(queryLower)
    if (exactIdx === 0) {
        return 1000 - haystack.length
    }
    if (exactIdx > 0) {
        return 700 - exactIdx * 4 - haystack.length
    }
    let qi = 0
    let streak = 0
    let score = 0
    for (let i = 0; i < haystack.length && qi < queryLower.length; i++) {
        if (haystack.charCodeAt(i) === queryLower.charCodeAt(qi)) {
            qi += 1
            streak += 1
            score += 12 + streak * 8
        } else {
            streak = 0
        }
    }
    if (qi < queryLower.length) {
        return 0
    }
    return Math.max(1, score - (haystack.length - queryLower.length))
}

function looksLikeMathExpression(raw) {
    const s = String(raw || "").trim()
    if (s.length < 3 || s.startsWith("#")) {
        return false
    }
    if (!/^[0-9a-fA-FxXbB.\s+\-*/%^(),a-zA-Z]+$/.test(s)) {
        return false
    }
    if (!/[+\-*/%^()]/.test(s)) {
        return false
    }
    return /^[0-9+\-(]/.test(s) || /^(sqrt|abs|round|floor|ceil|sin|cos|tan|log|ln|min|max|pi|e)\b/i.test(s)
}

function tokenizeMath(expr) {
    const tokens = []
    let i = 0
    const src = String(expr || "")
    while (i < src.length) {
        const ch = src.charAt(i)
        if (ch === " " || ch === "\t") {
            i += 1
            continue
        }
        if ("+-*/%^(),".indexOf(ch) !== -1) {
            tokens.push({ type: "op", value: ch })
            i += 1
            continue
        }
        if (ch === "0" && i + 1 < src.length && (src.charAt(i + 1) === "x" || src.charAt(i + 1) === "X")) {
            let j = i + 2
            while (j < src.length && /[0-9a-fA-F]/.test(src.charAt(j))) {
                j += 1
            }
            if (j === i + 2) {
                return null
            }
            tokens.push({ type: "num", value: parseInt(src.slice(i + 2, j), 16) })
            i = j
            continue
        }
        if (ch === "0" && i + 1 < src.length && (src.charAt(i + 1) === "b" || src.charAt(i + 1) === "B")) {
            let j = i + 2
            while (j < src.length && (src.charAt(j) === "0" || src.charAt(j) === "1")) {
                j += 1
            }
            if (j === i + 2) {
                return null
            }
            tokens.push({ type: "num", value: parseInt(src.slice(i + 2, j), 2) })
            i = j
            continue
        }
        if ((ch >= "0" && ch <= "9") || ch === ".") {
            let j = i
            let seenDot = false
            while (j < src.length) {
                const c = src.charAt(j)
                if (c === ".") {
                    if (seenDot) {
                        return null
                    }
                    seenDot = true
                    j += 1
                } else if (c >= "0" && c <= "9") {
                    j += 1
                } else {
                    break
                }
            }
            const parsed = Number(src.slice(i, j))
            if (!isFinite(parsed)) {
                return null
            }
            tokens.push({ type: "num", value: parsed })
            i = j
            continue
        }
        if (/[a-zA-Z_]/.test(ch)) {
            let j = i + 1
            while (j < src.length && /[a-zA-Z0-9_]/.test(src.charAt(j))) {
                j += 1
            }
            tokens.push({ type: "id", value: src.slice(i, j).toLowerCase() })
            i = j
            continue
        }
        return null
    }
    return tokens
}

function applyMathFunction(name, args) {
    if (args.length === 1) {
        const x = args[0]
        if (name === "sqrt") return x < 0 ? NaN : Math.sqrt(x)
        if (name === "abs") return Math.abs(x)
        if (name === "round") return Math.round(x)
        if (name === "floor") return Math.floor(x)
        if (name === "ceil") return Math.ceil(x)
        if (name === "sin") return Math.sin(x)
        if (name === "cos") return Math.cos(x)
        if (name === "tan") return Math.tan(x)
        if (name === "ln") return x <= 0 ? NaN : Math.log(x)
        if (name === "log") return x <= 0 ? NaN : (Math.log(x) / Math.LN10)
    }
    if (args.length >= 2) {
        if (name === "min") return Math.min.apply(null, args)
        if (name === "max") return Math.max.apply(null, args)
        if (name === "pow" && args.length === 2) return Math.pow(args[0], args[1])
    }
    return NaN
}

function evaluateMath(rawExpr) {
    const cleaned = String(rawExpr || "").replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-").trim()
    if (cleaned.length === 0) {
        return { ok: false, error: "empty" }
    }
    const tokens = tokenizeMath(cleaned)
    if (!tokens || tokens.length === 0) {
        return { ok: false, error: "invalid_token" }
    }
    let pos = 0

    function peek() {
        return pos < tokens.length ? tokens[pos] : null
    }

    function consume() {
        const t = tokens[pos]
        pos += 1
        return t
    }

    function parseExpr() {
        let left = parseTerm()
        while (true) {
            const t = peek()
            if (t && t.type === "op" && (t.value === "+" || t.value === "-")) {
                consume()
                const right = parseTerm()
                left = t.value === "+" ? (left + right) : (left - right)
            } else {
                break
            }
        }
        return left
    }

    function parseTerm() {
        let left = parsePower()
        while (true) {
            const t = peek()
            if (t && t.type === "op" && (t.value === "*" || t.value === "/")) {
                consume()
                const right = parsePower()
                left = t.value === "*" ? (left * right) : (right === 0 ? NaN : left / right)
            } else if (t && t.type === "op" && t.value === "%") {
                const next = pos + 1 < tokens.length ? tokens[pos + 1] : null
                if (next && (next.type === "num" || next.type === "id" || (next.type === "op" && next.value === "("))) {
                    consume()
                    const right = parsePower()
                    left = right === 0 ? NaN : (left % right)
                } else {
                    break
                }
            } else {
                break
            }
        }
        return left
    }

    function parsePower() {
        let base = parseUnary()
        const t = peek()
        if (t && t.type === "op" && t.value === "^") {
            consume()
            const exp = parsePower()
            base = Math.pow(base, exp)
        }
        return base
    }

    function parseUnary() {
        const t = peek()
        if (t && t.type === "op" && t.value === "+") {
            consume()
            return parseUnary()
        }
        if (t && t.type === "op" && t.value === "-") {
            consume()
            return -parseUnary()
        }
        return parsePostfix()
    }

    function parsePostfix() {
        let val = parsePrimary()
        while (true) {
            const t = peek()
            if (t && t.type === "op" && t.value === "%") {
                const next = pos + 1 < tokens.length ? tokens[pos + 1] : null
                if (!next || (next.type === "op" && "+-*/^),".indexOf(next.value) !== -1)) {
                    consume()
                    val = val / 100.0
                    continue
                }
            }
            break
        }
        return val
    }

    function parsePrimary() {
        const t = peek()
        if (!t) {
            return NaN
        }
        if (t.type === "num") {
            consume()
            return t.value
        }
        if (t.type === "op" && t.value === "(") {
            consume()
            const inner = parseExpr()
            const close = peek()
            if (!close || close.type !== "op" || close.value !== ")") {
                return NaN
            }
            consume()
            return inner
        }
        if (t.type === "id") {
            consume()
            if (t.value === "pi") return Math.PI
            if (t.value === "e") return Math.E
            const next = peek()
            if (next && next.type === "op" && next.value === "(") {
                consume()
                const args = []
                const maybeClose = peek()
                if (!maybeClose || maybeClose.type !== "op" || maybeClose.value !== ")") {
                    while (true) {
                        args.push(parseExpr())
                        const sep = peek()
                        if (sep && sep.type === "op" && sep.value === ",") {
                            consume()
                        } else {
                            break
                        }
                    }
                }
                const close = peek()
                if (!close || close.type !== "op" || close.value !== ")") {
                    return NaN
                }
                consume()
                return applyMathFunction(t.value, args)
            }
            return NaN
        }
        return NaN
    }

    const value = parseExpr()
    if (pos !== tokens.length || !isFinite(value)) {
        return { ok: false, error: "invalid_expr" }
    }
    const clean = Math.abs(value) < 1e-12 ? 0 : value
    const rounded = Math.abs(clean - Math.round(clean)) < 1e-10
        ? Math.round(clean)
        : Number(clean.toPrecision(12))
    const formatted = String(rounded)
    const isInt = Math.floor(rounded) === rounded && Math.abs(rounded) <= 4294967295
    return {
        ok: true,
        value: rounded,
        formatted: formatted,
        hex: isInt ? ("0x" + (rounded >>> 0).toString(16).toUpperCase()) : "",
        bin: (isInt && rounded >= 0 && rounded <= 65535) ? ("0b" + rounded.toString(2)) : ""
    }
}

function byteToHex(b) {
    const clamped = Math.round(clamp(b, 0, 255))
    return (clamped < 16 ? "0" : "") + clamped.toString(16)
}

function rgbToHex(r255, g255, b255) {
    return "#" + byteToHex(r255) + byteToHex(g255) + byteToHex(b255)
}

function rgbToHsl(r255, g255, b255) {
    const r = r255 / 255.0
    const g = g255 / 255.0
    const b = b255 / 255.0
    const max = Math.max(r, g, b)
    const min = Math.min(r, g, b)
    const l = (max + min) / 2.0
    let h = 0
    let s = 0
    if (max !== min) {
        const d = max - min
        s = l > 0.5 ? d / (2.0 - max - min) : d / (max + min)
        if (max === r) h = (g - b) / d + (g < b ? 6 : 0)
        else if (max === g) h = (b - r) / d + 2
        else h = (r - g) / d + 4
        h /= 6.0
    }
    return {
        h: Math.round(h * 360),
        s: Math.round(s * 100),
        l: Math.round(l * 100)
    }
}

function apcaContrast(txtR, txtG, txtB, bgR, bgG, bgB) {
    function lum(r, g, b) {
        return 0.2126729 * Math.pow(r / 255.0, 2.4)
            + 0.7151522 * Math.pow(g / 255.0, 2.4)
            + 0.0721750 * Math.pow(b / 255.0, 2.4)
    }
    function soft(y) {
        return y >= 0.022 ? y : y + Math.pow(0.022 - y, 1.414)
    }
    const yt = soft(lum(txtR, txtG, txtB))
    const yb = soft(lum(bgR, bgG, bgB))
    if (Math.abs(yb - yt) < 0.0005) {
        return 0
    }
    let sapc = 0
    if (yb > yt) {
        sapc = (Math.pow(yb, 0.56) - Math.pow(yt, 0.57)) * 1.14
        return sapc < 0.1 ? 0 : (sapc - 0.027) * 100.0
    }
    sapc = (Math.pow(yb, 0.65) - Math.pow(yt, 0.62)) * 1.14
    return sapc > -0.1 ? 0 : (sapc + 0.027) * 100.0
}

function buildColorConversion(r255, g255, b255, inputKind) {
    const ok = OklchTransition.rgbToOklch(r255 / 255.0, g255 / 255.0, b255 / 255.0)
    const hex = rgbToHex(r255, g255, b255)
    const hsl = rgbToHsl(r255, g255, b255)
    const lStr = ok.l.toFixed(4).replace(/\.?0+$/, "")
    const cStr = ok.c.toFixed(4).replace(/\.?0+$/, "")
    const hStr = ok.h.toFixed(1).replace(/\.0$/, "")
    const oklchCss = "oklch(" + lStr + " " + cStr + " " + hStr + ")"
    const oklchPct = "oklch(" + (ok.l * 100).toFixed(1).replace(/\.0$/, "") + "% " + cStr + " " + hStr + "deg)"
    const rgbCss = "rgb(" + r255 + ", " + g255 + ", " + b255 + ")"
    const hslCss = "hsl(" + hsl.h + " " + hsl.s + "% " + hsl.l + "%)"
    const lcWhite = Math.abs(apcaContrast(255, 255, 255, r255, g255, b255))
    const lcBlack = Math.abs(apcaContrast(0, 0, 0, r255, g255, b255))
    return {
        inputKind: inputKind,
        r: r255,
        g: g255,
        b: b255,
        hex: hex,
        oklchCss: oklchCss,
        oklchPct: oklchPct,
        rgbCss: rgbCss,
        hslCss: hslCss,
        lcWhite: Math.round(lcWhite),
        lcBlack: Math.round(lcBlack),
        bestTextHex: lcWhite >= lcBlack ? "#ffffff" : "#111111"
    }
}

function parseColorInput(raw) {
    const s = String(raw || "").trim()
    const hex3 = /^#?([0-9a-fA-F]{3})$/.exec(s)
    if (hex3 && s.startsWith("#")) {
        const h = hex3[1]
        const r = parseInt(h.charAt(0) + h.charAt(0), 16)
        const g = parseInt(h.charAt(1) + h.charAt(1), 16)
        const b = parseInt(h.charAt(2) + h.charAt(2), 16)
        return buildColorConversion(r, g, b, "hex")
    }
    const hex6 = /^#([0-9a-fA-F]{6})$/.exec(s)
    if (hex6) {
        const h = hex6[1]
        const r = parseInt(h.slice(0, 2), 16)
        const g = parseInt(h.slice(2, 4), 16)
        const b = parseInt(h.slice(4, 6), 16)
        return buildColorConversion(r, g, b, "hex")
    }
    const okMatch = /^oklch\(\s*([0-9.]+)(%?)\s+([0-9.]+)\s+([0-9.]+)(?:deg)?\s*\)$/i.exec(s)
    if (okMatch) {
        const rawL = Number(okMatch[1])
        const l = okMatch[2] === "%" ? (rawL / 100.0) : rawL
        const c = Number(okMatch[3])
        const h = Number(okMatch[4])
        if (!isFinite(l) || !isFinite(c) || !isFinite(h)) {
            return null
        }
        const rgb = OklchTransition.oklchToRgb(clamp(l, 0, 1), Math.max(0, c), ((h % 360) + 360) % 360)
        return buildColorConversion(
            Math.round(clamp(rgb.r, 0, 1) * 255),
            Math.round(clamp(rgb.g, 0, 1) * 255),
            Math.round(clamp(rgb.b, 0, 1) * 255),
            "oklch"
        )
    }
    const okBare = /^oklch\s+([0-9.]+)(%?)\s+([0-9.]+)\s+([0-9.]+)(?:deg)?$/i.exec(s)
    if (okBare) {
        const rawL = Number(okBare[1])
        const l = okBare[2] === "%" ? (rawL / 100.0) : rawL
        const c = Number(okBare[3])
        const h = Number(okBare[4])
        if (!isFinite(l) || !isFinite(c) || !isFinite(h)) {
            return null
        }
        const rgb = OklchTransition.oklchToRgb(clamp(l, 0, 1), Math.max(0, c), ((h % 360) + 360) % 360)
        return buildColorConversion(
            Math.round(clamp(rgb.r, 0, 1) * 255),
            Math.round(clamp(rgb.g, 0, 1) * 255),
            Math.round(clamp(rgb.b, 0, 1) * 255),
            "oklch"
        )
    }
    return null
}
