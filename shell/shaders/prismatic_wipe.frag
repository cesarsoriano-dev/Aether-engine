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
    float diag = (qt_TexCoord0.x * 0.72 + qt_TexCoord0.y * 0.28);
    float bandWidth = 0.14;
    float sweep = progress * (1.0 + bandWidth * 2.0) - bandWidth;
    float dist = diag - sweep;

    float mask = smoothstep(bandWidth, -bandWidth, dist);
    float edgeBand = exp(-pow(dist / 0.065, 2.0)) * sin(clamp(progress, 0.0, 1.0) * 3.14159265);
    vec2 chromaShift = vec2(0.0075 / max(aspect, 0.5), 0.003) * edgeBand;

    vec4 prevColor = texture(sourcePrevious, qt_TexCoord0);
    float nextR = texture(sourceCurrent, clamp(qt_TexCoord0 + chromaShift, vec2(0.0), vec2(1.0))).r;
    float nextG = texture(sourceCurrent, qt_TexCoord0).g;
    float nextB = texture(sourceCurrent, clamp(qt_TexCoord0 - chromaShift, vec2(0.0), vec2(1.0))).b;
    float nextA = texture(sourceCurrent, qt_TexCoord0).a;
    vec4 nextColor = vec4(nextR, nextG, nextB, nextA);

    vec3 prismGlow = mix(vec3(0.85, 0.95, 1.0), accentColor.rgb, 0.55) * (edgeBand * 0.16);
    vec3 rgb = mix(prevColor.rgb, nextColor.rgb, clamp(mask, 0.0, 1.0)) + prismGlow;

    if (progress <= 0.0001) {
        rgb = prevColor.rgb;
    } else if (progress >= 0.9999) {
        rgb = texture(sourceCurrent, qt_TexCoord0).rgb;
    }

    float alpha = mix(prevColor.a, nextA, clamp(mask, 0.0, 1.0));
    fragColor = vec4(rgb, alpha) * qt_Opacity;
}
