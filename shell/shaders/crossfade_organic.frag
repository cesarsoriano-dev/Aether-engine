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

layout(binding = 1) uniform sampler2D sourcePrevious;
layout(binding = 2) uniform sampler2D sourceCurrent;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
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
        p = p * 2.04 + vec2(7.1, 3.7);
        amp *= 0.5;
    }
    return v;
}

void main() {
    vec4 prevColor = texture(sourcePrevious, qt_TexCoord0);
    vec4 nextColor = texture(sourceCurrent, qt_TexCoord0);

    vec2 centered = (qt_TexCoord0 - vec2(0.5)) * vec2(max(aspect, 0.5), 1.0);
    float radial = clamp(length(centered) * 0.65, 0.0, 1.0);
    float organic = fbm(qt_TexCoord0 * vec2(max(aspect, 1.0) * 3.5, 3.5));
    float field = mix(organic, radial, 0.42);

    float softness = 0.22;
    float threshold = progress * (1.0 + softness * 2.0) - softness;
    float mask = smoothstep(field - softness, field + softness, threshold);
    mask = clamp(mask, 0.0, 1.0);
    if (progress <= 0.0001) {
        mask = 0.0;
    } else if (progress >= 0.9999) {
        mask = 1.0;
    }

    fragColor = mix(prevColor, nextColor, mask) * qt_Opacity;
}
