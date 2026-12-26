#version 440
#extension GL_GOOGLE_include_directive : enable

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    vec2 resolution;
    vec4 accentColor;
    vec4 baseColor;
    vec4 coreColor;
    float moyuSize;
    float period;
} ubuf;

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

#include "../../spirit/shaders/moyu.glsl"

const float STAR_CELL = 46.0;
const float STAR_CHANCE = 0.16;
const float FLIGHT = 3.2;
const float TRAIL_SPACING = 0.10;
const float TRAIL_STRETCH = 1.28;
const float REACH = 1.6;
const float STREAK_LENGTH = 5.0;
const float STREAK_WIDTH = 0.07;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float hash(float n) {
    return fract(sin(n * 91.345) * 43758.5453);
}

vec3 stars(vec3 col, vec2 px) {
    vec2 cell = floor(px / STAR_CELL);
    if (hash(cell) > STAR_CHANCE) return col;
    vec2 centre = (cell + 0.2 + 0.6 * vec2(hash(cell + 3.1), hash(cell + 7.7))) * STAR_CELL;
    float radius = mix(0.6, 1.5, hash(cell + 11.3));
    float twinkle = 0.55 + 0.45 * sin(ubuf.time * mix(0.6, 1.8, hash(cell + 5.9)) + hash(cell + 2.3) * 6.28318);
    float glow = 1.0 - smoothstep(radius - 0.6, radius + 0.6, length(px - centre));
    return mix(col, mix(vec3(1.0), ubuf.accentColor.rgb, 0.45), glow * twinkle * 0.7);
}

void main() {
    vec2 px = qt_TexCoord0 * ubuf.resolution;
    vec3 col = stars(ubuf.baseColor.rgb * 0.7, px);

    float flight = floor(ubuf.time / ubuf.period);
    float progress = (ubuf.time - flight * ubuf.period) / FLIGHT;
    if (progress < 1.0) {
        float unit = ubuf.moyuSize / (2.0 * MOYU_RADIUS * MOYU_TALL);
        vec2 dir = normalize(vec2(-1.0, 0.65 + 0.3 * hash(flight + 7.0)));
        vec2 start = vec2(ubuf.resolution.x * (0.6 + 0.5 * hash(flight)), -ubuf.moyuSize * 2.0);
        vec2 headPx = start + dir * length(ubuf.resolution) * progress;

        vec2 p = (px - headPx) / unit;
        p.y = -p.y;
        vec2 hd = normalize(vec2(dir.x, -dir.y));

        float along = -dot(p, hd);
        float across = dot(p, vec2(-hd.y, hd.x));
        float tail = clamp(along / STREAK_LENGTH, 0.0, 1.0);
        float streak = step(0.0, along) * (1.0 - tail) * (1.0 - tail)
            * exp(-across * across / (STREAK_WIDTH * STREAK_WIDTH * (1.0 + tail * 4.0)));
        col = mix(col, ubuf.accentColor.rgb, streak * 0.45);

        if (length(p + hd * float(MOYU_TRAIL) * TRAIL_SPACING * 0.5) < float(MOYU_TRAIL) * TRAIL_SPACING * 0.5 + REACH) {
            vec2 normal = vec2(-hd.y, hd.x);
            float v = 0.0;
            for (int i = 0; i < MOYU_TRAIL; i++) {
                float fi = float(i);
                float taper = exp(-fi * MOYU_TAPER);
                vec2 centre = -hd * fi * TRAIL_SPACING
                    + normal * sin(fi * 2.4 + ubuf.time * 3.0) * 0.035 * (1.0 - taper);
                v += moyuBlob(p, centre, MOYU_RADIUS * taper, hd, TRAIL_STRETCH) * taper;
            }
            v += moyuArms(p, -hd * 0.030, 1.0);

            vec3 body = moyuBody(v, ubuf.accentColor.rgb, ubuf.coreColor.rgb);
            body = moyuFace(body, p, hd * 0.042, 1.0, max(1.0, moyuBlink(ubuf.time) * 8.0), 1.0, 1.0);

            float halo = clamp((v - 0.2) * 0.35, 0.0, 0.3);
            col = mix(col, ubuf.accentColor.rgb, halo);
            col = mix(col, body, moyuMask(v));
        }
    }

    fragColor = vec4(col, 1.0) * ubuf.qt_Opacity;
}
