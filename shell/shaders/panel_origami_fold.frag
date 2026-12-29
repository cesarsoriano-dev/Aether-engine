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

    float foldX = smoothstep(0.0, 0.65, p);
    float foldY = smoothstep(0.25, 1.0, p);

    float halfW = mix(0.18, 0.5, foldX);
    float halfH = mix(0.22, 0.5, foldY);

    vec2 delta = qt_TexCoord0 - vec2(0.5);
    if (abs(delta.x) > halfW || abs(delta.y) > halfH) {
        fragColor = vec4(0.0);
        return;
    }

    vec2 unfoldedUv = vec2(
        0.5 + (delta.x / max(halfW, 0.001)) * 0.5,
        0.5 + (delta.y / max(halfH, 0.001)) * 0.5
    );

    float creaseX = exp(-abs(delta.x) * 28.0) * (1.0 - foldX);
    float creaseY = exp(-abs(delta.y) * 24.0) * (1.0 - foldY);
    float shade = 1.0 - clamp((creaseX + creaseY) * 0.32, 0.0, 0.45);
    float highlight = (creaseX * 0.12 + creaseY * 0.08) * (1.0 - p);

    vec4 col = texture(source, clamp(unfoldedUv, 0.0, 1.0));
    vec3 shaded = col.rgb * shade + accentColor.rgb * highlight * col.a;
    float alphaFade = smoothstep(0.0, 0.25, p);
    fragColor = vec4(shaded, col.a) * alphaFade * qt_Opacity;
}
