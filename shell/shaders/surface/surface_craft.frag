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
    p = fract(p * vec2(123.34, 456.21) + vec2(u_seed * 0.023, u_seed * 0.041));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec2 hash22(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973) + vec3(u_seed * 0.017));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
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

float bayer4x4(vec2 pos) {
    float x = floor(mod(pos.x, 4.0));
    float y = floor(mod(pos.y, 4.0));
    float idx = y * 4.0 + x;
    if (idx < 0.5) return 0.0 / 16.0;
    if (idx < 1.5) return 8.0 / 16.0;
    if (idx < 2.5) return 2.0 / 16.0;
    if (idx < 3.5) return 10.0 / 16.0;
    if (idx < 4.5) return 12.0 / 16.0;
    if (idx < 5.5) return 4.0 / 16.0;
    if (idx < 6.5) return 14.0 / 16.0;
    if (idx < 7.5) return 6.0 / 16.0;
    if (idx < 8.5) return 3.0 / 16.0;
    if (idx < 9.5) return 11.0 / 16.0;
    if (idx < 10.5) return 1.0 / 16.0;
    if (idx < 11.5) return 9.0 / 16.0;
    if (idx < 12.5) return 15.0 / 16.0;
    if (idx < 13.5) return 7.0 / 16.0;
    if (idx < 14.5) return 13.0 / 16.0;
    return 5.0 / 16.0;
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
    float isPixelLike = step(5.5, u_variant) * step(u_variant, 7.5);
    float effRadius = mix(u_radius, min(u_radius, 4.0), isPixelLike);
    float sdf = roundedBoxSdf(px - halfSize, halfSize, effRadius);
    float shapeMask = mix(1.0 - smoothstep(-0.75, 0.75, sdf), step(0.0, -sdf), isPixelLike);
    if (shapeMask <= 0.001) {
        fragColor = vec4(0.0);
        return;
    }

    float vert = step(0.5, u_orientation);
    vec2 uv = mix(qt_TexCoord0, qt_TexCoord0.yx, vert);
    vec2 aspectPx = mix(px, px.yx, vert) / max(min(res.x, res.y), 12.0);
    float edgeZone = clamp(exp(sdf * 0.095), 0.0, 1.0);
    float endZone = clamp(pow(abs(uv.x - 0.5) * 2.0, 1.8), 0.0, 1.0);
    float t = u_time;

    vec3 baseGrad = mix(u_surface_top.rgb, u_surface_color.rgb, uv.y);
    vec3 fxColor = vec3(0.0);
    float fxAlpha = 0.0;
    vec3 borderCol = mix(u_color_a.rgb, u_color_b.rgb, uv.x);
    float borderW = mix(1.35, 2.0, isPixelLike);
    float allowTopSpec = 1.0;

    if (u_variant < 0.5) {
        vec2 vor = voronoi(aspectPx * 1.55 + vec2(0.3, 0.7));
        float vein = 1.0 - smoothstep(0.012, 0.055, vor.y);
        float shine = 0.78 + 0.22 * sin(uv.x * 12.0 + t * 0.7);
        vec3 gold = mix(vec3(0.84, 0.66, 0.20), vec3(0.99, 0.89, 0.52), shine);
        fxColor = mix(gold, u_color_a.rgb, 0.22);
        fxAlpha = vein * (0.48 + endZone * 0.45);
        borderCol = mix(vec3(0.92, 0.72, 0.24), vec3(0.62, 0.41, 0.08), uv.y);
    } else if (u_variant < 1.5) {
        float brush = hash21(vec2(floor(mix(px.y, px.x, vert) * 0.8), 2.0)) * 0.24;
        float sheen = 0.5 + 0.5 * sin(uv.x * 3.14159 + t * 0.25);
        float inset = 7.0;
        vec2 cDist = min(px, res - px) - vec2(inset);
        float rDist = length(cDist);
        float rivet = 1.0 - smoothstep(1.8, 2.7, rDist);
        float rivetSpec = 1.0 - smoothstep(0.4, 1.2, length(cDist + vec2(0.6, 0.6)));
        vec3 brass = mix(vec3(0.64, 0.46, 0.18), vec3(0.90, 0.72, 0.36), clamp(sheen + brush, 0.0, 1.0));
        fxColor = mix(brass, vec3(1.0, 0.94, 0.76), rivetSpec * 0.7);
        fxAlpha = clamp(0.24 + brush * 0.45 + rivet * 0.68, 0.0, 0.75);
        borderCol = mix(vec3(0.86, 0.66, 0.30), vec3(0.48, 0.32, 0.10), uv.y);
    } else if (u_variant < 2.5) {
        float grain = hash21(floor(px));
        float fiber = hash21(vec2(floor(px.x * 0.25), floor(px.y * 0.9)));
        float paper = mix(grain, fiber, 0.35);
        fxColor = mix(vec3(0.18, 0.15, 0.12), vec3(0.96, 0.94, 0.89), mix(paper, 1.0 - paper, u_dark_mode));
        fxAlpha = 0.20 + abs(paper - 0.5) * 0.22;
        borderCol = mix(vec3(0.25, 0.22, 0.18), vec3(0.84, 0.80, 0.72), u_dark_mode);
        allowTopSpec = 0.0;
    } else if (u_variant < 3.5) {
        float stepPx = 6.0;
        vec2 gCoord = floor(px / stepPx);
        vec2 loc = fract(px / stepPx) - vec2(0.5);
        float d = length(loc);
        float weight = clamp(endZone * 1.25 + edgeZone * 0.45, 0.0, 1.0);
        float dotMask = (1.0 - smoothstep(0.12 + weight * 0.22, 0.18 + weight * 0.24, d)) * step(0.18, weight);
        fxColor = mix(u_color_a.rgb, vec3(0.08, 0.09, 0.12), (1.0 - u_dark_mode) * 0.6);
        fxAlpha = dotMask * 0.58;
        borderCol = mix(vec3(0.08, 0.09, 0.12), u_color_a.rgb, u_dark_mode);
        borderW = 1.6;
    } else if (u_variant < 4.5) {
        float scan = step(1.5, mod(px.y + t * 8.0, 3.0));
        float vig = 0.22 + endZone * 0.35;
        fxColor = mix(vec3(0.0), u_color_a.rgb, (1.0 - scan) * 0.35);
        fxAlpha = clamp(scan * 0.42 + vig * 0.26, 0.0, 0.62);
        borderCol = u_color_a.rgb;
    } else if (u_variant < 5.5) {
        float gx = step(mod(px.x, 8.0), 1.0);
        float gy = step(mod(px.y, 8.0), 1.0);
        float mx = step(mod(px.x, 32.0), 1.0);
        float my = step(mod(px.y, 32.0), 1.0);
        float grid = max(gx, gy) * 0.36 + max(mx, my) * 0.48;
        fxColor = mix(u_color_a.rgb, vec3(0.86, 0.95, 1.0), max(mx, my) * 0.45);
        fxAlpha = clamp(grid, 0.0, 0.62);
        borderCol = u_color_a.rgb;
    } else if (u_variant < 6.5) {
        vec2 block = floor(px / 2.0);
        float bay = bayer4x4(block);
        float edgeWeight = clamp(edgeZone * 0.85 + endZone * 0.45, 0.0, 1.0);
        float dith = step(bay, edgeWeight * 0.62);
        fxColor = mix(u_color_b.rgb, u_color_a.rgb, edgeZone);
        fxAlpha = dith * 0.52;
        borderCol = u_color_a.rgb;
    } else if (u_variant < 7.5) {
        vec2 cell = mod(px, vec2(4.0));
        float pixelDot = step(1.0, cell.x) * step(1.0, cell.y);
        float bezel = edgeZone * 0.35;
        fxColor = mix(vec3(0.14, 0.22, 0.12), u_color_a.rgb, pixelDot * 0.65);
        fxAlpha = clamp((1.0 - pixelDot) * 0.36 + bezel, 0.0, 0.58);
        borderCol = mix(vec3(0.24, 0.34, 0.18), u_color_a.rgb, 0.55);
        allowTopSpec = 0.0;
    } else {
        float rule = 1.0 - smoothstep(0.0, 1.2, abs(mix(px.y, px.x, vert) - 2.0));
        fxColor = u_surface_color.rgb;
        fxAlpha = rule * 0.22;
        borderCol = mix(u_color_a.rgb, vec3(0.12, 0.12, 0.12), (1.0 - u_dark_mode) * 0.55);
        borderW = 1.2;
        allowTopSpec = 0.0;
    }

    float intensityScale = clamp(u_intensity, 0.0, 1.0);
    float scrimProtect = mix(1.0, 0.48, clamp((u_scrim - 0.5) / 0.45, 0.0, 1.0) * (1.0 - edgeZone * 0.72));
    vec3 bodyRgb = mix(baseGrad, fxColor, clamp(fxAlpha * intensityScale * scrimProtect, 0.0, 0.78));

    float borderMask = mix(
        smoothstep(-borderW - 0.75, -borderW + 0.35, sdf),
        step(-borderW, sdf),
        isPixelLike
    ) * shapeMask;
    float topSpec = allowTopSpec
        * (1.0 - smoothstep(0.0, 1.6, abs(mix(px.y, px.x, vert) - 1.5)))
        * (1.0 - smoothstep(-1.0, 0.2, sdf))
        * mix(0.42, 0.16, u_dark_mode);
    float glowAmt = clamp(u_glow, 0.0, 1.0);

    vec3 outRgb = mix(bodyRgb, borderCol, clamp(borderMask * (0.36 + glowAmt * 0.62), 0.0, 0.98));
    outRgb += vec3(1.0) * topSpec * (0.4 + glowAmt * 0.6);

    float outAlpha = clamp(max(u_scrim, borderMask * (0.60 + glowAmt * 0.38)), 0.0, 0.98) * shapeMask;
    fragColor = vec4(outRgb * outAlpha, outAlpha) * qt_Opacity;
}
