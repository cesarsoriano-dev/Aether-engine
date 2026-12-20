#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float warmth;
};

layout(binding = 1) uniform sampler2D source;

void main() {
    vec4 color = texture(source, qt_TexCoord0);
    // Subtle organic green-amber tone curve; auditable GLSL source compiled in CI to .qsb.
    vec3 tinted = vec3(
        color.r * (1.0 + 0.03 * warmth),
        color.g * (1.0 + 0.04 * warmth),
        color.b * (1.0 - 0.02 * warmth)
    );
    fragColor = vec4(clamp(tinted, 0.0, 1.0), color.a) * qt_Opacity;
}
