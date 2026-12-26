const float MOYU_TALL = 1.18;
const float MOYU_RADIUS = 0.180;
const float MOYU_TAPER = 0.46;
const int MOYU_TRAIL = 8;
const vec3 MOYU_EYE = vec3(0.15, 0.12, 0.16);
const vec3 MOYU_BLUSH = vec3(0.9, 0.35, 0.45);

float moyuBlob(vec2 p, vec2 c, float r, vec2 tang, float stretch) {
    vec2 d = p - c;
    d.y /= MOYU_TALL;
    vec2 n = vec2(-tang.y, tang.x);
    vec2 dl = vec2(dot(d, tang) / stretch, dot(d, n) * stretch);
    return (r * r) / (dot(dl, dl) + 1e-5);
}

float moyuLimb(vec2 p, vec2 a, vec2 b, float r) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    vec2 d = pa - ba * h;
    return (r * r) / (dot(d, d) + 1e-5);
}

float moyuArms(vec2 p, vec2 swept, float hs) {
    return moyuLimb(p, swept + vec2(-0.105, -0.020) * hs, swept + vec2(-0.178, -0.086) * hs, 0.046 * hs)
         + moyuLimb(p, swept + vec2( 0.105, -0.020) * hs, swept + vec2( 0.178, -0.086) * hs, 0.046 * hs);
}

float moyuMask(float v) {
    float aa = clamp(fwidth(v), 0.02, 0.9);
    return smoothstep(1.0 - aa, 1.0 + aa, v);
}

vec3 moyuBody(float v, vec3 accent, vec3 core) {
    return mix(accent, core, smoothstep(1.15, 3.20, v));
}

float moyuBlink(float time) {
    return step(0.96, sin(time * 4.5));
}

vec3 moyuFace(vec3 col, vec2 p, vec2 face, float hs, float ySquish, float eyeFade, float blushFade) {
    vec2 eyeOffset = vec2(0.075, 0.035) * hs;

    vec2 leftEye = p - face - vec2(-eyeOffset.x, eyeOffset.y);
    leftEye.y *= ySquish;
    vec2 rightEye = p - face - vec2(eyeOffset.x, eyeOffset.y);
    rightEye.y *= ySquish;
    float de = min(length(leftEye), length(rightEye));
    float eyeR = 0.048 * hs;
    col = mix(col, MOYU_EYE, (1.0 - smoothstep(eyeR * 0.5, eyeR, de)) * eyeFade);

    vec2 leftBlush = p - face - vec2(-eyeOffset.x * 1.3, eyeOffset.y - 0.045 * hs);
    vec2 rightBlush = p - face - vec2(eyeOffset.x * 1.3, eyeOffset.y - 0.045 * hs);
    float dBlush = min(length(leftBlush), length(rightBlush));
    return mix(col, MOYU_BLUSH, (1.0 - smoothstep(0.0, 0.07 * hs, dBlush)) * blushFade * 0.45);
}
