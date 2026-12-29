#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float progress;
    float aspect;
    vec4 accentColor;
};

layout(binding = 1) uniform sampler2D source;

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.5);
    return fract(p.x * p.y);
}

float valueNoise(vec2 p) {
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
    float amp = 0.55;
    for (int i = 0; i < 3; ++i) {
        v += amp * valueNoise(p);
        p = p * 2.03 + vec2(5.2, 2.9);
        amp *= 0.5;
    }
    return v;
}

void main() {
    float p = clamp(progress, 0.0, 1.0);
    if (p <= 0.0001) {
        fragColor = vec4(0.0);
        return;
    }
    if (p >= 0.9999) {
        fragColor = texture(source, qt_TexCoord0) * qt_Opacity;
        return;
    }

    vec2 centered = (qt_TexCoord0 - vec2(0.5, 0.42)) * vec2(max(aspect, 0.5), 1.0);
    float radial = clamp(length(centered) * 0.72, 0.0, 1.0);
    float organic = fbm(qt_TexCoord0 * vec2(max(aspect, 1.0) * 4.0, 4.0));
    float field = mix(radial, organic, 0.34);

    float softness = 0.16;
    float cutoff = p * (1.0 + softness * 2.0) - softness;
    float mask = clamp(smoothstep(field - softness, field + softness, cutoff), 0.0, 1.0);
    float rim = mask * (1.0 - mask) * 4.0;

    vec4 col = texture(source, qt_TexCoord0);
    vec3 inked = mix(col.rgb, accentColor.rgb * 0.65, rim * 0.25 * col.a);
    fragColor = vec4(inked, col.a) * mask * qt_Opacity;
}
