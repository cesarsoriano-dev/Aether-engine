#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float progress;
};

layout(binding = 1) uniform sampler2D sourcePrevious;
layout(binding = 2) uniform sampler2D sourceCurrent;

void main() {
    vec4 prevColor = texture(sourcePrevious, qt_TexCoord0);
    vec4 nextColor = texture(sourceCurrent, qt_TexCoord0);

    // Smooth radial organic wipe centered on the viewport, active only during 350 ms transitions.
    float dist = length(qt_TexCoord0 - vec2(0.5, 0.5)) * 1.41421356;
    float edge = smoothstep(dist - 0.18, dist + 0.18, progress * 1.36 - 0.18);

    fragColor = mix(prevColor, nextColor, clamp(edge, 0.0, 1.0)) * qt_Opacity;
}
