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

void main() {
    vec2 centered = qt_TexCoord0 - vec2(0.5);
    vec2 scaled = vec2(centered.x * max(aspect, 0.5), centered.y);
    float maxRadius = length(vec2(0.5 * max(aspect, 0.5), 0.5));
    float radius = length(scaled) / max(maxRadius, 0.001);

    float eased = progress * progress * (3.0 - 2.0 * progress);
    float feather = 0.055;
    float irisRadius = eased * (1.0 + feather * 2.0) - feather;
    float mask = smoothstep(irisRadius + feather, irisRadius - feather, radius);

    float activeEnvelope = sin(clamp(progress, 0.0, 1.0) * 3.14159265);
    float corona = exp(-pow((radius - irisRadius) / 0.045, 2.0)) * activeEnvelope;
    float innerShadow = exp(-pow((radius - (irisRadius + 0.04)) / 0.06, 2.0)) * activeEnvelope;

    vec4 prevColor = texture(sourcePrevious, qt_TexCoord0);
    vec4 nextColor = texture(sourceCurrent, qt_TexCoord0);

    vec3 rgb = mix(prevColor.rgb * (1.0 - innerShadow * 0.28), nextColor.rgb, clamp(mask, 0.0, 1.0));
    vec3 halo = mix(accentColor.rgb, vec3(1.0), 0.25) * (corona * 0.34);
    rgb += halo;

    if (progress <= 0.0001) {
        rgb = prevColor.rgb;
    } else if (progress >= 0.9999) {
        rgb = nextColor.rgb;
    }

    float alpha = mix(prevColor.a, nextColor.a, clamp(mask, 0.0, 1.0));
    fragColor = vec4(rgb, alpha) * qt_Opacity;
}
