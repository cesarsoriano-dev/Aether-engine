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

float cornerBracketMask(vec2 uv) {
    vec2 mirrored = min(uv, vec2(1.0) - uv);
    float arm = 0.09;
    float thick = 0.012;
    float horiz = step(mirrored.y, thick) * step(mirrored.x, arm);
    float vert = step(mirrored.x, thick) * step(mirrored.y, arm);
    return clamp(horiz + vert, 0.0, 1.0);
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

    float lockPhase = smoothstep(0.0, 0.36, p);
    float scanPhase = smoothstep(0.28, 1.0, p);

    float reveal = smoothstep(qt_TexCoord0.y - 0.04, qt_TexCoord0.y + 0.04, scanPhase);
    float scanLine = exp(-abs(qt_TexCoord0.y - scanPhase) * 42.0) * (1.0 - smoothstep(0.9, 1.0, p));
    float scanStripe = 0.94 + 0.06 * sin(qt_TexCoord0.y * 160.0);

    vec4 col = texture(source, qt_TexCoord0);
    vec3 bodyRgb = col.rgb * mix(scanStripe, 1.0, scanPhase) + accentColor.rgb * scanLine * 0.45 * col.a;
    vec4 body = vec4(bodyRgb, col.a) * reveal;

    float bracket = cornerBracketMask(qt_TexCoord0) * lockPhase * (1.0 - smoothstep(0.65, 1.0, p));
    vec4 bracketCol = vec4(accentColor.rgb * bracket * 0.85, bracket * 0.85);

    fragColor = clamp(body + bracketCol * (1.0 - body.a), 0.0, 1.0) * qt_Opacity;
}
