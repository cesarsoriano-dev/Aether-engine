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
    p = fract(p * vec2(234.34, 435.345) + vec2(u_seed * 0.019, u_seed * 0.031));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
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
        p = p * 2.02 + vec2(3.7, 6.1);
        amp *= 0.5;
    }
    return v;
}

vec3 rainbow(float h) {
    vec3 k = vec3(1.0, 2.0 / 3.0, 1.0 / 3.0);
    vec3 p = abs(fract(vec3(h) + k) * 6.0 - vec3(3.0));
    return clamp(p - vec3(1.0), vec3(0.0), vec3(1.0));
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
    float endZone = clamp(pow(abs(uv.x - 0.5) * 2.0, 1.7), 0.0, 1.0);
    float t = u_time;

    vec3 baseGrad = mix(u_surface_top.rgb, u_surface_color.rgb, uv.y);
    vec3 fxColor = vec3(0.0);
    float fxAlpha = 0.0;
    vec3 borderCol = mix(u_color_a.rgb, u_color_b.rgb, uv.x);
    float borderW = 1.35;

    if (u_variant < 0.5) {
        float phase = fract(uv.x * 0.95 + uv.y * 0.14 + t * 0.08 + u_seed * 0.003);
        vec3 specCol = rainbow(phase);
        fxColor = mix(mix(u_color_a.rgb, u_color_b.rgb, uv.x), specCol, 0.62);
        fxAlpha = (0.18 + edgeZone * 0.38);
        borderCol = mix(specCol, mix(u_color_a.rgb, u_color_c.rgb, uv.x), 0.25);
        borderW = 1.75;
    } else if (u_variant < 1.5) {
        float wave = sin(uv.x * 6.5 + t * 0.55 + fbm(aspectPx * 1.4) * 3.0);
        float curtain = exp(-pow((uv.y - (0.42 + wave * 0.22)) / 0.34, 2.0));
        float ribbons = 0.5 + 0.5 * sin(uv.x * 16.0 - t * 0.9 + wave * 2.0);
        fxColor = mix(u_color_a.rgb, u_color_b.rgb, clamp(uv.x * 0.65 + ribbons * 0.35, 0.0, 1.0));
        fxColor = mix(fxColor, u_color_c.rgb, ribbons * 0.28);
        fxAlpha = clamp(curtain * (0.36 + edgeZone * 0.52), 0.0, 0.68);
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, 0.5 + 0.5 * wave);
    } else if (u_variant < 2.5) {
        float bolt = abs(uv.y - (0.5 + (fbm(vec2(aspectPx.x * 2.6 + t * 1.2, 1.7)) - 0.5) * 0.72));
        float arc = exp(-bolt * 14.0) * (0.45 + endZone * 0.75);
        float halo = exp(-bolt * 4.5) * 0.35;
        fxColor = mix(u_color_b.rgb, mix(u_color_a.rgb, vec3(0.92, 0.97, 1.0), 0.55), clamp(arc * 1.4, 0.0, 1.0));
        fxAlpha = clamp(arc + halo, 0.0, 0.72);
        borderCol = mix(u_color_a.rgb, vec3(0.88, 0.96, 1.0), clamp(arc, 0.0, 0.7));
    } else if (u_variant < 3.5) {
        float neb = fbm(aspectPx * 1.5 + vec2(t * 0.05, -t * 0.03));
        vec2 starCell = floor(px / 10.0);
        vec2 starLoc = fract(px / 10.0) - vec2(0.5);
        float isStar = step(0.92, hash21(starCell));
        float twinkle = 0.65 + 0.35 * sin(t * 2.2 + hash21(starCell + 5.0) * 6.2831);
        float star = isStar * twinkle * (1.0 - smoothstep(0.04, 0.22, length(starLoc)));
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, neb);
        fxColor = mix(fxColor, u_color_c.rgb, smoothstep(0.55, 0.85, neb) * 0.45);
        fxColor += vec3(0.96, 0.98, 1.0) * star * 0.85;
        fxAlpha = clamp(neb * 0.42 * (0.45 + endZone * 0.6) + star * 0.9, 0.0, 0.75);
        borderCol = mix(u_color_a.rgb, u_color_c.rgb, neb);
    } else if (u_variant < 4.5) {
        vec2 center = vec2(0.16, 0.5);
        float asp = max(res.x, res.y) / max(min(res.x, res.y), 1.0);
        vec2 dVec = (uv - center) * vec2(min(asp, 7.0), 1.0);
        float r = length(dVec);
        float ring = exp(-pow((r - 0.52) / 0.14, 2.0));
        float flare = exp(-pow((r - 0.52) / 0.45, 2.0)) * 0.45;
        float coreShadow = 1.0 - smoothstep(0.36, 0.50, r);
        fxColor = mix(u_color_b.rgb, mix(u_color_a.rgb, vec3(1.0, 0.92, 0.76), 0.35), clamp(ring, 0.0, 1.0));
        fxColor *= (1.0 - coreShadow * 0.55);
        fxAlpha = clamp(ring * 0.78 + flare, 0.0, 0.75);
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, clamp(ring + uv.x * 0.4, 0.0, 1.0));
    } else if (u_variant < 5.5) {
        float horizon = 0.46 + 0.08 * sin(uv.x * 3.14159);
        float upperGloss = (1.0 - smoothstep(horizon - 0.05, horizon + 0.04, uv.y)) * (0.42 - uv.y * 0.55);
        float lowerCaustic = smoothstep(0.52, 1.0, uv.y) * 0.34;
        vec2 b1 = vec2(0.08, 0.65);
        vec2 b2 = vec2(0.92, 0.62);
        float asp = min(max(res.x, res.y) / max(min(res.x, res.y), 1.0), 10.0);
        float bub1 = 1.0 - smoothstep(0.12, 0.22, length((uv - b1) * vec2(asp, 1.0)));
        float bub2 = 1.0 - smoothstep(0.10, 0.19, length((uv - b2) * vec2(asp, 1.0)));
        float bub = clamp(bub1 + bub2, 0.0, 1.0) * 0.32;
        fxColor = mix(u_color_a.rgb, vec3(0.95, 0.99, 1.0), clamp(upperGloss * 2.2 + bub, 0.0, 1.0));
        fxAlpha = clamp(upperGloss + lowerCaustic + bub, 0.0, 0.64);
        borderCol = mix(vec3(0.86, 0.97, 1.0), u_color_a.rgb, 0.45);
    } else if (u_variant < 6.5) {
        float horizonLine = exp(-pow((uv.y - 0.48) / 0.08, 2.0));
        float gridY = 1.0 - smoothstep(0.02, 0.09, abs(fract((uv.y - 0.48) * 10.0 + t * 0.45) - 0.5));
        float perspX = (uv.x - 0.5) / max(0.25, uv.y - 0.32);
        float gridX = 1.0 - smoothstep(0.02, 0.08, abs(fract(perspX * 1.4) - 0.5));
        float laserGrid = step(0.48, uv.y) * clamp(gridY + gridX * 0.75, 0.0, 1.0) * (0.4 + endZone * 0.6);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, clamp(horizonLine + laserGrid * 0.5, 0.0, 1.0));
        fxAlpha = clamp(horizonLine * 0.46 + laserGrid * 0.42, 0.0, 0.68);
        borderCol = mix(u_color_a.rgb, u_color_b.rgb, uv.x);
    } else {
        vec2 cell = fract(aspectPx * 1.65);
        float d1 = abs(cell.x - cell.y);
        float d2 = abs((1.0 - cell.x) - cell.y);
        float lead = 1.0 - smoothstep(0.02, 0.075, min(d1, d2));
        vec3 jewel = mix(mix(u_color_a.rgb, u_color_b.rgb, uv.x), u_color_c.rgb, uv.y * 0.6);
        fxColor = mix(jewel, vec3(0.06, 0.07, 0.10), lead * 0.78);
        fxAlpha = clamp(endZone * 0.44 + lead * 0.46, 0.0, 0.68);
        borderCol = mix(vec3(0.08, 0.10, 0.14), u_color_b.rgb, 0.38);
    }

    float intensityScale = clamp(u_intensity, 0.0, 1.0);
    float scrimProtect = mix(1.0, 0.45, clamp((u_scrim - 0.5) / 0.45, 0.0, 1.0) * (1.0 - edgeZone * 0.72));
    vec3 bodyRgb = mix(baseGrad, fxColor, clamp(fxAlpha * intensityScale * scrimProtect, 0.0, 0.78));

    float borderMask = smoothstep(-borderW - 0.75, -borderW + 0.35, sdf) * shapeMask;
    float topSpec = (1.0 - smoothstep(0.0, 1.6, abs(mix(px.y, px.x, vert) - 1.5)))
        * (1.0 - smoothstep(-1.0, 0.2, sdf))
        * mix(0.48, 0.20, u_dark_mode);
    float glowAmt = clamp(u_glow, 0.0, 1.0);

    vec3 outRgb = mix(bodyRgb, borderCol, clamp(borderMask * (0.38 + glowAmt * 0.60), 0.0, 0.98));
    outRgb += vec3(1.0) * topSpec * (0.45 + glowAmt * 0.55);

    float outAlpha = clamp(max(u_scrim, borderMask * (0.60 + glowAmt * 0.38)), 0.0, 0.98) * shapeMask;
    fragColor = vec4(outRgb * outAlpha, outAlpha) * qt_Opacity;
}
