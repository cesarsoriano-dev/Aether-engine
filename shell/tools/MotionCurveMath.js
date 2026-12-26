.pragma library

function clamp(v, lo, hi) {
    return Math.max(lo, Math.min(hi, v))
}

function cubicAxis(p1, p2, u) {
    const inv = 1.0 - u
    return 3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

function cubicDeriv(p1, p2, u) {
    const inv = 1.0 - u
    return 3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

function evaluateCubicBezier(x1, y1, x2, y2, t) {
    const cx1 = clamp(Number(x1), 0.0, 1.0)
    const cx2 = clamp(Number(x2), 0.0, 1.0)
    const cy1 = clamp(Number(y1), -1.0, 2.0)
    const cy2 = clamp(Number(y2), -1.0, 2.0)
    const clamped = clamp(Number(t), 0.0, 1.0)
    if (clamped <= 0.0) return 0.0
    if (clamped >= 1.0) return 1.0

    let u = clamped
    let converged = false
    for (let i = 0; i < 8; i++) {
        const err = cubicAxis(cx1, cx2, u) - clamped
        if (Math.abs(err) < 1e-7) {
            converged = true
            break
        }
        const deriv = cubicDeriv(cx1, cx2, u)
        if (Math.abs(deriv) < 1e-6) {
            break
        }
        const next = u - (err / deriv)
        if (next < 0.0 || next > 1.0) {
            break
        }
        u = next
    }
    if (!converged) {
        let lo = 0.0
        let hi = 1.0
        u = 0.5
        for (let i = 0; i < 24; i++) {
            const x = cubicAxis(cx1, cx2, u)
            if (Math.abs(x - clamped) < 1e-7) {
                break
            }
            if (x < clamped) {
                lo = u
            } else {
                hi = u
            }
            u = 0.5 * (lo + hi)
        }
    }
    return cubicAxis(cy1, cy2, u)
}

function evaluateSpringAnalytical(stiffness, damping, mass, elapsedSecs) {
    const k = clamp(Number(stiffness), 1.0, 1000.0)
    const c = clamp(Number(damping), 1.0, 100.0)
    const m = clamp(Number(mass), 0.1, 10.0)
    const t = Number(elapsedSecs)
    if (!isFinite(t) || t <= 0.0) return 0.0

    const omega0 = Math.sqrt(k / m)
    const zeta = c / (2.0 * Math.sqrt(k * m))
    if (zeta < 1.0 - 1e-6) {
        const omegaD = omega0 * Math.sqrt(1.0 - zeta * zeta)
        const decay = Math.exp(-zeta * omega0 * t)
        return 1.0 - decay * (Math.cos(omegaD * t) + (zeta * omega0 / omegaD) * Math.sin(omegaD * t))
    }
    if (zeta > 1.0 + 1e-6) {
        const gamma = omega0 * Math.sqrt(zeta * zeta - 1.0)
        const r1 = -zeta * omega0 + gamma
        const r2 = -zeta * omega0 - gamma
        return 1.0 - (r2 * Math.exp(r1 * t) - r1 * Math.exp(r2 * t)) / (r2 - r1)
    }
    const decay = Math.exp(-omega0 * t)
    return 1.0 - decay * (1.0 + omega0 * t)
}

function evaluateMotion(mode, x1, y1, x2, y2, stiffness, damping, mass, durationMs, phase) {
    const p = clamp(Number(phase), 0.0, 1.0)
    if (String(mode) === "spring") {
        const secs = (clamp(Number(durationMs || 420), 50, 3000) / 1000.0) * p
        return evaluateSpringAnalytical(stiffness, damping, mass, secs)
    }
    return evaluateCubicBezier(x1, y1, x2, y2, p)
}

function buildCurveSvgPath(mode, x1, y1, x2, y2, stiffness, damping, mass, durationMs, width, height) {
    const w = Math.max(80, Number(width || 220))
    const h = Math.max(40, Number(height || 68))
    const padY = 12
    const spanY = Math.max(16, h - padY * 2)
    const steps = 40
    let path = ""
    for (let i = 0; i <= steps; i++) {
        const t = i / steps
        const val = evaluateMotion(mode, x1, y1, x2, y2, stiffness, damping, mass, durationMs, t)
        const px = (t * w).toFixed(1)
        const py = clamp(h - padY - (val * spanY), 2, h - 2).toFixed(1)
        path += (i === 0 ? "M " : " L ") + px + " " + py
    }
    return path
}
