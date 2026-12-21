.pragma library

const BUILTIN_EFFECTS = [
    { id: "glass_clean", category: "minimal", shader: "", variant: 0, nativeA: "#4c9a6e", nativeB: "#63b3ed", nativeC: "#f6ad55", sharp: false },
    { id: "frost_ice", category: "nature", shader: "surface_elemental.frag.qsb", variant: 0, nativeA: "#7dd3fc", nativeB: "#bae6fd", nativeC: "#38bdf8", sharp: false },
    { id: "ember_fire", category: "nature", shader: "surface_elemental.frag.qsb", variant: 1, nativeA: "#fb923c", nativeB: "#dc2626", nativeC: "#fde047", sharp: false },
    { id: "lava_magma", category: "nature", shader: "surface_elemental.frag.qsb", variant: 2, nativeA: "#f97316", nativeB: "#991b1b", nativeC: "#facc15", sharp: false },
    { id: "forest_canopy", category: "nature", shader: "surface_elemental.frag.qsb", variant: 3, nativeA: "#4ade80", nativeB: "#15803d", nativeC: "#bef264", sharp: false },
    { id: "mycelium_spores", category: "nature", shader: "surface_elemental.frag.qsb", variant: 4, nativeA: "#2dd4bf", nativeB: "#6366f1", nativeC: "#a7f3d0", sharp: false },
    { id: "ocean_caustics", category: "nature", shader: "surface_elemental.frag.qsb", variant: 5, nativeA: "#22d3ee", nativeB: "#0284c7", nativeC: "#67e8f9", sharp: false },
    { id: "rain_glass", category: "nature", shader: "surface_elemental.frag.qsb", variant: 6, nativeA: "#93c5fd", nativeB: "#64748b", nativeC: "#e2e8f0", sharp: false },
    { id: "mist_fog", category: "nature", shader: "surface_elemental.frag.qsb", variant: 7, nativeA: "#cbd5e1", nativeB: "#64748b", nativeC: "#94a3b8", sharp: false },
    { id: "sand_dune", category: "nature", shader: "surface_elemental.frag.qsb", variant: 8, nativeA: "#f59e0b", nativeB: "#b45309", nativeC: "#fde68a", sharp: false },
    { id: "prism_spectrum", category: "optical", shader: "surface_optical.frag.qsb", variant: 0, nativeA: "#ec4899", nativeB: "#38bdf8", nativeC: "#a855f7", sharp: false },
    { id: "aurora_veil", category: "optical", shader: "surface_optical.frag.qsb", variant: 1, nativeA: "#34d399", nativeB: "#38bdf8", nativeC: "#c084fc", sharp: false },
    { id: "plasma_arc", category: "optical", shader: "surface_optical.frag.qsb", variant: 2, nativeA: "#60a5fa", nativeB: "#a855f7", nativeC: "#e0f2fe", sharp: false },
    { id: "nebula_cosmos", category: "optical", shader: "surface_optical.frag.qsb", variant: 3, nativeA: "#a855f7", nativeB: "#3b82f6", nativeC: "#f472b6", sharp: false },
    { id: "solar_eclipse", category: "optical", shader: "surface_optical.frag.qsb", variant: 4, nativeA: "#fb923c", nativeB: "#7c2d12", nativeC: "#fef08a", sharp: false },
    { id: "aero_gloss", category: "optical", shader: "surface_optical.frag.qsb", variant: 5, nativeA: "#38bdf8", nativeB: "#0ea5e9", nativeC: "#e0f2fe", sharp: false },
    { id: "laser_horizon", category: "optical", shader: "surface_optical.frag.qsb", variant: 6, nativeA: "#f43f5e", nativeB: "#8b5cf6", nativeC: "#22d3ee", sharp: false },
    { id: "stained_lead", category: "optical", shader: "surface_optical.frag.qsb", variant: 7, nativeA: "#f43f5e", nativeB: "#2563eb", nativeC: "#f59e0b", sharp: false },
    { id: "kintsugi_veins", category: "craft", shader: "surface_craft.frag.qsb", variant: 0, nativeA: "#eab308", nativeB: "#92400e", nativeC: "#fef08a", sharp: false },
    { id: "brass_rivets", category: "craft", shader: "surface_craft.frag.qsb", variant: 1, nativeA: "#d97706", nativeB: "#78350f", nativeC: "#fde68a", sharp: false },
    { id: "paper_grain", category: "craft", shader: "surface_craft.frag.qsb", variant: 2, nativeA: "#a8a29e", nativeB: "#78716c", nativeC: "#e7e5e4", sharp: false },
    { id: "halftone_ink", category: "craft", shader: "surface_craft.frag.qsb", variant: 3, nativeA: "#f43f5e", nativeB: "#facc15", nativeC: "#38bdf8", sharp: false },
    { id: "scanline_crt", category: "craft", shader: "surface_craft.frag.qsb", variant: 4, nativeA: "#22c55e", nativeB: "#15803d", nativeC: "#86efac", sharp: false },
    { id: "cad_grid", category: "craft", shader: "surface_craft.frag.qsb", variant: 5, nativeA: "#38bdf8", nativeB: "#0284c7", nativeC: "#bae6fd", sharp: false },
    { id: "pixel_dither", category: "craft", shader: "surface_craft.frag.qsb", variant: 6, nativeA: "#a855f7", nativeB: "#ec4899", nativeC: "#38bdf8", sharp: true },
    { id: "lcd_matrix", category: "craft", shader: "surface_craft.frag.qsb", variant: 7, nativeA: "#84cc16", nativeB: "#3f6212", nativeC: "#bef264", sharp: true },
    { id: "swiss_flat", category: "craft", shader: "surface_craft.frag.qsb", variant: 8, nativeA: "#ef4444", nativeB: "#18181b", nativeC: "#e4e4e7", sharp: true }
]

const EFFECT_MAP = {}
for (let i = 0; i < BUILTIN_EFFECTS.length; i++) {
    EFFECT_MAP[BUILTIN_EFFECTS[i].id] = BUILTIN_EFFECTS[i]
}

function allEffects() {
    return BUILTIN_EFFECTS
}

function effectMeta(effectId) {
    const key = String(effectId || "glass_clean").toLowerCase()
    if (key === "custom_shader") {
        return {
            id: "custom_shader",
            category: "custom",
            shader: "",
            variant: 0,
            nativeA: "#4c9a6e",
            nativeB: "#63b3ed",
            nativeC: "#f6ad55",
            sharp: false
        }
    }
    return EFFECT_MAP[key] || EFFECT_MAP.glass_clean
}

function labelKeyForEffect(effectId) {
    const key = String(effectId || "glass_clean").toLowerCase()
    if (key === "custom_shader") {
        return "bar_fx_custom_shader"
    }
    return EFFECT_MAP[key] ? ("bar_fx_" + key) : "bar_fx_glass_clean"
}

function isValidHex6(value) {
    return /^#[0-9a-fA-F]{6}$/.test(String(value || "").trim())
}

function resolveColors(spec, themeA, themeB, themeC) {
    const eff = spec && spec.effect ? String(spec.effect) : "glass_clean"
    const source = spec && spec.color_source ? String(spec.color_source) : "theme_palette"
    const meta = effectMeta(eff)

    if (source === "element_native") {
        return { a: meta.nativeA, b: meta.nativeB, c: meta.nativeC }
    }
    if (source === "custom_hex") {
        const a = isValidHex6(spec.custom_primary) ? String(spec.custom_primary).trim() : themeA
        const b = isValidHex6(spec.custom_secondary) ? String(spec.custom_secondary).trim() : themeB
        return { a: a, b: b, c: themeC }
    }
    return { a: themeA, b: themeB, c: themeC }
}

function buildFilteredCards(category, query, customShaderIds, translateFn) {
    const cat = String(category || "all").toLowerCase()
    const q = String(query || "").trim().toLowerCase()
    const out = []

    if (cat !== "custom") {
        for (let i = 0; i < BUILTIN_EFFECTS.length; i++) {
            const item = BUILTIN_EFFECTS[i]
            if (cat !== "all" && item.category !== cat) {
                continue
            }
            const label = translateFn ? String(translateFn("bar_fx_" + item.id)) : item.id
            if (q.length > 0 && item.id.indexOf(q) < 0 && label.toLowerCase().indexOf(q) < 0) {
                continue
            }
            out.push({
                id: item.id,
                category: item.category,
                customShaderId: "",
                label: label
            })
        }
    }

    if ((cat === "all" || cat === "custom") && Array.isArray(customShaderIds)) {
        for (let j = 0; j < customShaderIds.length; j++) {
            const cid = String(customShaderIds[j] || "")
            if (cid.length === 0) {
                continue
            }
            if (q.length > 0 && cid.toLowerCase().indexOf(q) < 0) {
                continue
            }
            out.push({
                id: "custom_shader",
                category: "custom",
                customShaderId: cid,
                label: cid
            })
        }
    }

    return out
}
