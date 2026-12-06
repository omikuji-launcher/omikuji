float hash(float n) { return fract(sin(n) * 43758.5453); }

float hash2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

float noise(float x) {
    float i = floor(x);
    float f = fract(x);
    return mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f));
}

float starField(vec2 p, float t) {
    vec2 grid = p * 140.0;
    vec2 cell = floor(grid);
    vec2 offset = vec2(hash2(cell + 1.3), hash2(cell + 7.1)) * 0.6 - 0.3;
    float spot = length(fract(grid) - 0.5 - offset);
    float star = step(0.993, hash2(cell)) * (smoothstep(0.3, 0.0, spot) + 0.4 * exp(-spot * spot * 30.0));
    return star * (0.5 + 0.5 * sin(t * 1.3 + hash2(cell + 3.7) * 40.0));
}
