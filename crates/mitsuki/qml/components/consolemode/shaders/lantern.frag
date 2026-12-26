#version 440
#extension GL_GOOGLE_include_directive : enable

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    vec2 resolution;
    vec4 accentColor;
    vec4 baseColor;
} ubuf;

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

const float HORIZON = 0.56;
const int LANTERNS = 16;
const vec3 WOOD = vec3(0.26, 0.15, 0.09);

#include "sky.glsl"

float box(vec2 p, vec2 extent, float soft) {
    vec2 d = abs(p) - extent;
    float dist = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
    return 1.0 - smoothstep(-soft, soft, dist);
}

void main() {
    vec2 uv = qt_TexCoord0;
    float aspect = ubuf.resolution.x / max(ubuf.resolution.y, 1.0);
    vec2 p = vec2(uv.x * aspect, uv.y);
    float t = ubuf.time;

    vec3 base = ubuf.baseColor.rgb;
    vec3 accent = ubuf.accentColor.rgb;
    vec3 warm = mix(vec3(1.0, 0.52, 0.22), accent, 0.15);
    vec3 hot = vec3(1.0, 0.86, 0.6);

    vec3 sky = mix(base * 0.35, base * 0.8 + accent * 0.06, smoothstep(0.0, HORIZON, uv.y));
    sky += starField(p, t) * 0.55 * (1.0 - smoothstep(0.0, HORIZON, uv.y));

    float ridge = HORIZON - 0.012 - 0.018 * noise(p.x * 3.0) - 0.008 * noise(p.x * 11.0 + 7.0);
    float shore = smoothstep(ridge - 0.002, ridge + 0.002, uv.y) * (1.0 - step(HORIZON, uv.y));
    sky = mix(sky, base * 0.42, shore);

    float depth = clamp((uv.y - HORIZON) / (1.0 - HORIZON), 0.0, 1.0);
    vec3 water = mix(base * 0.5 + accent * 0.05, base * 0.2, depth);
    water += accent * 0.07 * exp(-depth * 18.0);
    float shimmer = noise(p.x * 40.0 / (0.15 + depth) + t * 0.6) * noise(uv.y * 300.0 * (1.2 - depth) - t * 0.3);
    water += accent * 0.05 * smoothstep(0.75, 1.0, shimmer);

    vec3 color = mix(sky, water, smoothstep(HORIZON - 0.004, HORIZON + 0.012, uv.y));
    vec3 light = vec3(0.0);
    float capMask = 0.0;
    vec3 capColor = vec3(0.0);

    for (int i = 0; i < LANTERNS; i++) {
        float fi = float(i);
        float d = pow(hash(fi * 3.17 + 1.0), 1.4);
        float size = mix(0.012, 0.065, d);
        float speed = mix(0.004, 0.02, d);
        float x = fract(hash(fi * 7.31) + t * speed) * (aspect + 0.4) - 0.2;
        float waterline = HORIZON + 0.02 + 0.42 * pow(d, 1.6);
        float bob = sin(t * 0.9 + fi * 2.1) * 0.004 * (0.3 + d);
        vec2 center = vec2(x, waterline - size * 0.85 + bob);

        vec2 local = (p - center) / size;
        if (abs(local.x) > 6.0 || local.y < -6.0 || local.y > 14.0) continue;

        float dim = mix(0.35, 1.0, d);
        float flicker = 0.9 + 0.1 * noise(t * 3.0 + fi * 13.0);

        float body = box(local, vec2(0.5, 0.65), 0.08);
        float core = exp(-(local.x * local.x * 4.0 + (local.y - 0.3) * (local.y - 0.3) * 3.0));
        float edges = mix(0.55, 1.0, smoothstep(0.5, 0.3, abs(local.x)));
        float rib = 1.0 - 0.3 * (1.0 - smoothstep(0.0, 0.05, abs(local.x)));
        vec3 paper = mix(warm * 0.8, hot, core) * edges * rib;
        light += paper * body * dim * flicker;

        float caps = box(local - vec2(0.0, -0.74), vec2(0.6, 0.1), 0.04) + box(local - vec2(0.0, 0.74), vec2(0.6, 0.1), 0.04);
        caps = clamp(caps, 0.0, 1.0);
        if (caps > capMask) {
            capMask = caps;
            capColor = WOOD * mix(0.5, 1.0, d) + warm * 0.14 * dim * flicker;
        }

        light += warm * exp(-dot(local, local) * 0.3) * 0.28 * dim * flicker;

        vec2 pool = (p - vec2(x, waterline)) / size;
        float surface = smoothstep(waterline - size * 0.4, waterline + size * 0.8, uv.y);
        light += warm * exp(-(pool.x * pool.x * 0.9 + pool.y * pool.y * 5.0)) * 0.22 * dim * surface;

        float below = local.y - 0.9;
        if (below > 0.0) {
            float wobble = sin(below * 9.0 - t * 2.4 + fi) * 0.18 + sin(below * 23.0 + t * 1.7) * 0.07;
            float streak = exp(-pow((local.x + wobble) / 0.38, 2.0));
            float fade = exp(-below * 0.32);
            float broken = 0.55 + 0.45 * noise(below * 6.0 - t * 1.5 + fi * 5.0);
            float rise = smoothstep(0.0, 1.2, below) * surface;
            light += warm * streak * fade * rise * broken * 0.45 * dim * flicker;
        }
    }

    color = mix(color + light, capColor, capMask);
    fragColor = vec4(color, 1.0) * ubuf.qt_Opacity;
}
