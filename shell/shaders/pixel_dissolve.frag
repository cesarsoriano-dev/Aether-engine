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

float bayer4x4(vec2 pos) {
    float x = floor(mod(pos.x, 4.0));
    float y = floor(mod(pos.y, 4.0));
    float index = y * 4.0 + x;
    if (index < 0.5) return 0.0 / 16.0;
    if (index < 1.5) return 8.0 / 16.0;
    if (index < 2.5) return 2.0 / 16.0;
    if (index < 3.5) return 10.0 / 16.0;
    if (index < 4.5) return 12.0 / 16.0;
    if (index < 5.5) return 4.0 / 16.0;
    if (index < 6.5) return 14.0 / 16.0;
    if (index < 7.5) return 6.0 / 16.0;
    if (index < 8.5) return 3.0 / 16.0;
    if (index < 9.5) return 11.0 / 16.0;
    if (index < 10.5) return 1.0 / 16.0;
    if (index < 11.5) return 9.0 / 16.0;
    if (index < 12.5) return 15.0 / 16.0;
    if (index < 13.5) return 7.0 / 16.0;
    if (index < 14.5) return 13.0 / 16.0;
    return 5.0 / 16.0;
}

void main() {
    float rows = 96.0;
    vec2 cellCount = vec2(max(1.0, floor(rows * max(aspect, 0.5))), rows);
    vec2 cellCoord = floor(qt_TexCoord0 * cellCount);

    float dither = bayer4x4(cellCoord);
    float bandBias = (cellCoord.x / cellCount.x) * 0.22;
    float threshold = clamp(dither * 0.78 + bandBias, 0.0, 0.999);

    float mask = step(threshold, progress);
    if (progress <= 0.0001) {
        mask = 0.0;
    } else if (progress >= 0.9999) {
        mask = 1.0;
    }

    vec4 prevColor = texture(sourcePrevious, qt_TexCoord0);
    vec4 nextColor = texture(sourceCurrent, qt_TexCoord0);
    fragColor = mix(prevColor, nextColor, mask) * qt_Opacity;
}
