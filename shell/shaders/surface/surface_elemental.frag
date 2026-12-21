#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 u_resolution;
    float u_radius;
    float u_orientation;
    float u_variant;
    float u_intensity;
    float u_scrim;
    float u_glow;
    float u_time;
    float u_seed;
    float u_dark_mode;
    vec4 u_color_a;
    vec4 u_color_b;
    vec4 u_color_c;
    vec4 u_surface_color;
    vec4 u_surface_top;
};

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7) + vec2(u_seed * 0.0173, u_seed * 0.0291));
    p += dot(p, p + 34.53);
    return fract(p.x * p.y);
}

vec2 hash22(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973) + vec3(u_seed * 0.013));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm(vec2 p) {
    float v = 0.0;
    float amp = 0.52;
    for (int i = 0; i < 4; ++i) {
        v += amp * vnoise(p);
        p = p * 2.03 + vec2(5.2, 1.7);
        amp *= 0.5;
    }
    return v;
}

vec2 voronoi(vec2 x) {
    vec2 n = floor(x);
    vec2 f = fract(x);
    float md = 8.0;
    float sd = 8.0;
    for (int j = -1; j <= 1; ++j) {
        for (int i = -1; i <= 1; ++i) {
            vec2 g = vec2(float(i), float(j));
            vec2 o = hash22(n + g);
            vec2 r = g + o - f;
            float d = dot(r, r);
            if (d < md) {
                sd = md;
                md = d;
            } else if (d < sd) {
                sd = d;
            }
        }
    }
    return vec2(sqrt(md), sqrt(sd) - sqrt(md));
}

float roundedBoxSdf(vec2 p, vec2 b, float r) {
    float cr = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + vec2(cr);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - cr;
}

void main() {
    vec2 res = max(u_resolution, vec2(4.0));
    vec2 px = qt_TexCoord0 * res;
    vec2 halfSize = res * 0.5;
    float sdf = roundedBoxSdf(px - halfSize, halfSize, u_radius);
    float shapeMask = 1.0 - smoothstep(-0.75, 0.75, sdf);
    if (shapeMask <= 0.001) {
        fragColor = vec4(0.0);
        return;
    }

    float vert = step(0.5, u_orientation);
    vec2 uv = mix(qt_TexCoord0, qt_TexCoord0.yx, vert);
    vec2 aspectPx = mix(px, px.yx, vert) / max(min(res.x, res.y), 12.0);
    float edgeZone = clamp(exp(sdf * 0.095), 0.0, 1.0);
    float cornerBias = clamp(pow(abs(uv.x - 0.5) * 2.0, 1.8) * 0.65 + edgeZone * 0.55, 0.0, 1.0);
    float t = u_time;

    vec3 baseGrad = mix(u_surface_top.rgb, u_surface_color.rgb, uv.y);
    vec3 fxColor = vec3(0.0);
    float fxAlpha = 0.0;
    vec3 borderCol = mix(u_color_a.rgb, u_color_b.rgb, uv.x);

    if (u_variant < 0.5) {
        vec2 vor = voronoi(aspectPx * 2.4 + vec2(t * 0.08, 0.0));
        float crystalEdge = 1.0 - smoothstep(0.02, 0.14, vor.y);
        float sheen = smoothstep(0.35, 0.9, vnoise(aspectPx * 1.4 + vec2(0.0, t * 0.05)));
        float frostMask = clamp((crystalEdge * 0.65 + sheen * 0.45) * (0.35 + cornerBias * 0.85), 0.0, 1.0);
        fxColor = mix(u_color_a.rgb, vec3(0.88, 0.96, 1.0), 0.55 + crystalEdge * 0.35);
        fxAlpha = frostMask * 0.55;
        borderCol = mix(vec3(0.75, 0.93, 1.0), u_color_a.rgb, 0.45);
    } else if (u_variant < 1.5) {
        float flame = fbm(vec2(aspectPx.x * 1.7, aspectPx.y * 2.3 + t * 0.75));
        float rise = smoothstep(0.18, 0.92, uv.y) * smoothstep(0.34, 0.78, flame);
        vec2 sparkCell = floor(aspectPx * 4.5 + vec2(0.0, t * 1.8));
        vec2 sparkLocal = fract(aspectPx * 4.5 + vec2(0.0, t * 1.8)) - vec2(0.5);
        float sparkProb = step(0.84, hash21(sparkCell));
        float spark = sparkProb * (1.0 - smoothstep(0.06, 0.24, length(sparkLocal)));
        float fireMask = clamp(rise * (0.45 + edgeZone * 0.75) + spark * 0.9, 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, clamp(flame + spark * 0.4, 0.0, 1.0));
        fxColor = mix(fxColor, vec3(1.0, 0.94, 0.72), spark * 0.6);
        fxAlpha = fireMask * 0.62;
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, 0.5 + 0.5 * sin(uv.x * 6.2831 + t));
    } else if (u_variant < 2.5) {
        vec2 vor = voronoi(aspectPx * 2.0 + vec2(t * 0.04, -t * 0.03));
        float crack = 1.0 - smoothstep(0.015, 0.11, vor.y);
        float pulse = 0.72 + 0.28 * sin(t * 1.4 + vor.x * 6.0);
        float heat = clamp(crack * pulse * (0.42 + edgeZone * 0.78), 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, clamp(crack * 1.15, 0.0, 1.0));
        fxAlpha = heat * 0.65;
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, clamp(crack, 0.0, 1.0));
    } else if (u_variant < 3.5) {
        float leaf = fbm(aspectPx * 2.2 + vec2(t * 0.07, 0.0));
        float dapple = smoothstep(0.58, 0.85, fbm(aspectPx * 3.8 - vec2(t * 0.05, t * 0.03)));
        float mask = clamp((leaf * 0.45 + dapple * 0.65) * (0.30 + cornerBias * 0.75), 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, dapple * 0.75 + 0.2);
        fxAlpha = mask * 0.48;
        borderCol = mix(u_color_a.rgb, u_color_c.rgb, 0.35 + 0.35 * uv.x);
    } else if (u_variant < 4.5) {
        vec2 vor = voronoi(aspectPx * 2.8 + vec2(t * 0.06, -t * 0.04));
        float filament = (1.0 - smoothstep(0.01, 0.08, vor.y)) * 0.55;
        float spore = (1.0 - smoothstep(0.04, 0.18, vor.x)) * (0.65 + 0.35 * sin(t * 1.6 + vor.x * 10.0));
        float mask = clamp((filament + spore * 0.9) * (0.35 + cornerBias * 0.8), 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, clamp(spore * 1.2, 0.0, 1.0));
        fxAlpha = mask * 0.58;
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, 0.5 + 0.5 * sin(uv.x * 5.0 + t * 0.8));
    } else if (u_variant < 5.5) {
        vec2 c1 = voronoi(aspectPx * 2.5 + vec2(t * 0.22, t * 0.10));
        vec2 c2 = voronoi(aspectPx * 3.1 - vec2(t * 0.16, -t * 0.14));
        float web = pow(clamp(1.0 - min(c1.y, c2.y) * 2.4, 0.0, 1.0), 2.2);
        float mask = clamp(web * (0.40 + edgeZone * 0.75), 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, mix(u_color_a.rgb, vec3(0.85, 0.98, 1.0), 0.4), web);
        fxAlpha = mask * 0.54;
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, uv.x);
    } else if (u_variant < 6.5) {
        vec2 grid = vec2(aspectPx.x * 2.6, aspectPx.y * 1.35 - t * 0.35);
        vec2 cell = floor(grid);
        vec2 loc = fract(grid) - vec2(0.5);
        vec2 rnd = hash22(cell);
        vec2 dropPos = (rnd - vec2(0.5)) * 0.55;
        float dDrop = length((loc - dropPos) * vec2(1.15, 0.85));
        float drop = 1.0 - smoothstep(0.08, 0.17, dDrop);
        float spec = 1.0 - smoothstep(0.01, 0.06, length(loc - dropPos + vec2(0.04, 0.05)));
        float streak = (1.0 - smoothstep(0.015, 0.055, abs(loc.x - dropPos.x))) * smoothstep(dropPos.y, 0.5, loc.y) * 0.45;
        float mask = clamp((drop * 0.65 + spec * 0.9 + streak) * (0.35 + cornerBias * 0.75), 0.0, 1.0);
        fxColor = mix(u_color_a.rgb, vec3(0.92, 0.97, 1.0), clamp(spec + 0.35, 0.0, 1.0));
        fxAlpha = mask * 0.55;
        borderCol = mix(u_color_a.rgb, vec3(0.82, 0.92, 1.0), 0.35);
    } else if (u_variant < 7.5) {
        float m1 = fbm(vec2(aspectPx.x * 0.9 + t * 0.12, aspectPx.y * 1.4));
        float m2 = fbm(vec2(aspectPx.x * 1.5 - t * 0.09, aspectPx.y * 1.9 + 2.3));
        float fog = smoothstep(0.30, 0.82, mix(m1, m2, 0.5));
        float mask = clamp(fog * (0.35 + cornerBias * 0.65), 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, mix(u_color_a.rgb, vec3(0.92, 0.95, 0.98), 0.45), fog);
        fxAlpha = mask * 0.45;
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, fog);
    } else {
        float wave = sin(aspectPx.x * 2.8 + fbm(aspectPx * 1.3 + vec2(t * 0.08, 0.0)) * 3.5 + aspectPx.y * 1.6);
        float ridge = smoothstep(-0.2, 0.85, wave);
        float grain = hash21(floor(px * 0.5)) * 0.14;
        float mask = clamp((ridge * 0.6 + grain) * (0.35 + cornerBias * 0.7), 0.0, 1.0);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, ridge);
        fxAlpha = mask * 0.48;
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, ridge);
    }

    float intensityScale = clamp(u_intensity, 0.0, 1.0);
    float scrimProtect = mix(1.0, 0.42, clamp((u_scrim - 0.5) / 0.45, 0.0, 1.0) * (1.0 - edgeZone * 0.75));
    vec3 bodyRgb = mix(baseGrad, fxColor, clamp(fxAlpha * intensityScale * scrimProtect, 0.0, 0.78));

    float borderW = 1.35;
    float borderMask = smoothstep(-borderW - 0.75, -borderW + 0.35, sdf) * shapeMask;
    float topSpec = (1.0 - smoothstep(0.0, 1.6, abs(mix(px.y, px.x, vert) - 1.5)))
        * (1.0 - smoothstep(-1.0, 0.2, sdf))
        * mix(0.42, 0.18, u_dark_mode);
    float glowAmt = clamp(u_glow, 0.0, 1.0);

    vec3 outRgb = mix(bodyRgb, borderCol, clamp(borderMask * (0.35 + glowAmt * 0.62), 0.0, 0.96));
    outRgb += vec3(1.0) * topSpec * (0.4 + glowAmt * 0.6);

    float outAlpha = clamp(max(u_scrim, borderMask * (0.55 + glowAmt * 0.42)), 0.0, 0.98) * shapeMask;
    fragColor = vec4(outRgb * outAlpha, outAlpha) * qt_Opacity;
}
