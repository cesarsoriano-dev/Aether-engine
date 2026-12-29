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

float bayer4(vec2 p) {
    ivec2 c = ivec2(mod(floor(p), 4.0));
    int idx = c.y * 4 + c.x;
    if (idx == 0) return 0.0 / 16.0;
    if (idx == 1) return 8.0 / 16.0;
    if (idx == 2) return 2.0 / 16.0;
    if (idx == 3) return 10.0 / 16.0;
    if (idx == 4) return 12.0 / 16.0;
    if (idx == 5) return 4.0 / 16.0;
    if (idx == 6) return 14.0 / 16.0;
    if (idx == 7) return 6.0 / 16.0;
    if (idx == 8) return 3.0 / 16.0;
    if (idx == 9) return 11.0 / 16.0;
    if (idx == 10) return 1.0 / 16.0;
    if (idx == 11) return 9.0 / 16.0;
    if (idx == 12) return 15.0 / 16.0;
    if (idx == 13) return 7.0 / 16.0;
    if (idx == 14) return 13.0 / 16.0;
    return 5.0 / 16.0;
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

    vec2 grid = vec2(max(aspect, 0.5) * 32.0, 32.0);
    vec2 cell = floor(qt_TexCoord0 * grid);
    vec2 snappedUv = (cell + vec2(0.5)) / grid;
    vec2 uv = mix(snappedUv, qt_TexCoord0, smoothstep(0.55, 0.95, p));

    float threshold = bayer4(cell);
    float mask = step(threshold, p * 1.08);
    float edge = smoothstep(0.0, 0.14, p - threshold) * (1.0 - smoothstep(0.14, 0.28, p - threshold));

    vec4 col = texture(source, uv);
    vec3 tinted = mix(col.rgb, accentColor.rgb, edge * 0.28 * col.a);
    fragColor = vec4(tinted, col.a) * mask * qt_Opacity;
}
