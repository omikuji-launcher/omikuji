#version 440
#extension GL_GOOGLE_include_directive : enable

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    vec2 resolution;
    vec4 accentColor;
    vec4 coreColor;
} ubuf;

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

#include "moyu.glsl"

const vec2 RR = vec2(0.640, 0.235);

vec2 orbit(float a) {
    return vec2(cos(a) * RR.x, sin(a) * RR.y + sin(ubuf.time * 1.35) * 0.08);
}

vec2 heading(float a) {
    return normalize(vec2(-sin(a) * RR.x, cos(a) * RR.y));
}

float speed(float a) {
    return length(vec2(-sin(a) * RR.x, cos(a) * RR.y)) / RR.x;
}

void main() {
    float aspect = ubuf.resolution.x / max(ubuf.resolution.y, 1.0);
    vec2 p = qt_TexCoord0 - 0.5;
    p.x *= aspect;
    p.y = -p.y;

    float a = ubuf.time * 4.6;

    float v = 0.0;
    for (int i = 0; i < MOYU_TRAIL; i++) {
        float fi = float(i);
        float ai = a - fi * 0.160;
        float near = (1.0 - sin(ai)) * 0.5;
        float taper = exp(-fi * MOYU_TAPER);
        float scale = mix(0.80, 1.15, near);
        float fade = mix(0.40, 1.0, near);
        float stretch = 1.0 + (speed(ai) - 0.55) * 0.62;

        vec2 blobCenter = orbit(ai);
        blobCenter.y += sin(ai * 2.4 + ubuf.time * 3.0) * 0.035 * (1.0 - taper);

        v += moyuBlob(p, blobCenter, MOYU_RADIUS * scale * taper, heading(ai), stretch) * fade * taper;
    }

    float near = (1.0 - sin(a)) * 0.5;
    float hs = mix(0.80, 1.15, near);
    vec2 head = orbit(a);
    vec2 hd = heading(a);
    vec2 swept = head - hd * (0.030 * speed(a));
    v += moyuArms(p, swept, hs) * mix(0.55, 1.0, near);

    vec3 col = moyuBody(v, ubuf.accentColor.rgb, ubuf.coreColor.rgb);

    float farSquish = mix(3.5, 1.0, smoothstep(0.1, 0.6, near));
    float ySquish = max(farSquish, moyuBlink(ubuf.time) * 8.0);
    col = moyuFace(col, p, head + hd * 0.042, hs, ySquish, mix(0.3, 1.0, near), smoothstep(0.3, 1.0, near));

    fragColor = vec4(col, 1.0) * moyuMask(v) * ubuf.qt_Opacity;
}
