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
    float dist = length(scaled) / max(maxRadius, 0.001);

    float feather = 0.26;
    float front = progress * (1.0 + feather * 2.0) - feather;
    float mask = smoothstep(front + feather, front - feather, dist);

    vec2 dir = length(scaled) > 0.0001 ? normalize(centered) : vec2(0.0);
    float wave = exp(-pow((dist - front) / 0.14, 2.0)) * sin(clamp(progress, 0.0, 1.0) * 3.14159265);
    vec2 uvOffset = dir * (wave * 0.008);

    vec4 prevColor = texture(sourcePrevious, clamp(qt_TexCoord0 + uvOffset, vec2(0.0), vec2(1.0)));
    vec4 nextColor = texture(sourceCurrent, clamp(qt_TexCoord0 - uvOffset * 0.6, vec2(0.0), vec2(1.0)));

    vec3 blended = mix(prevColor.rgb, nextColor.rgb, clamp(mask, 0.0, 1.0));
    vec3 mistTint = mix(vec3(1.0), accentColor.rgb, 0.45);
    blended += mistTint * (wave * 0.11);

    if (progress <= 0.0001) {
        blended = texture(sourcePrevious, qt_TexCoord0).rgb;
    } else if (progress >= 0.9999) {
        blended = texture(sourceCurrent, qt_TexCoord0).rgb;
    }

    float alpha = mix(prevColor.a, nextColor.a, clamp(mask, 0.0, 1.0));
    fragColor = vec4(blended, alpha) * qt_Opacity;
}
