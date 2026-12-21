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

vec2 hash22(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

void main() {
    vec2 grid = qt_TexCoord0 * vec2(max(aspect, 1.0) * 6.0, 6.0);
    vec2 cell = floor(grid);
    vec2 local = fract(grid);

    float minDist = 10.0;
    float secondDist = 10.0;
    vec2 bestSeed = vec2(0.5);

    for (int y = -1; y <= 1; ++y) {
        for (int x = -1; x <= 1; ++x) {
            vec2 neighbor = vec2(float(x), float(y));
            vec2 jitter = hash22(cell + neighbor);
            vec2 diff = neighbor + jitter - local;
            float d = length(diff);
            if (d < minDist) {
                secondDist = minDist;
                minDist = d;
                bestSeed = jitter;
            } else if (d < secondDist) {
                secondDist = d;
            }
        }
    }

    float facetBorder = secondDist - minDist;
    float sweepBias = qt_TexCoord0.x * 0.52 + qt_TexCoord0.y * 0.24;
    float tileOrder = clamp(sweepBias * 0.65 + bestSeed.x * 0.35, 0.0, 1.0);

    float edge = 0.09;
    float threshold = progress * (1.0 + edge * 2.0) - edge;
    float mask = smoothstep(tileOrder - edge, tileOrder + edge, threshold);

    float activeEnvelope = sin(clamp(progress, 0.0, 1.0) * 3.14159265);
    float shardEdge = (1.0 - smoothstep(0.0, 0.08, facetBorder))
        * exp(-pow((tileOrder - threshold) / 0.18, 2.0))
        * activeEnvelope;

    vec2 refractShift = (bestSeed - vec2(0.5)) * (0.012 * shardEdge);
    vec4 prevColor = texture(sourcePrevious, clamp(qt_TexCoord0 + refractShift, vec2(0.0), vec2(1.0)));
    vec4 nextColor = texture(sourceCurrent, clamp(qt_TexCoord0 - refractShift, vec2(0.0), vec2(1.0)));

    vec3 glint = mix(vec3(0.88, 0.96, 1.0), accentColor.rgb, 0.4) * (shardEdge * 0.28);
    vec3 rgb = mix(prevColor.rgb, nextColor.rgb, clamp(mask, 0.0, 1.0)) + glint;

    if (progress <= 0.0001) {
        rgb = texture(sourcePrevious, qt_TexCoord0).rgb;
    } else if (progress >= 0.9999) {
        rgb = texture(sourceCurrent, qt_TexCoord0).rgb;
    }

    float alpha = mix(prevColor.a, nextColor.a, clamp(mask, 0.0, 1.0));
    fragColor = vec4(rgb, alpha) * qt_Opacity;
}
