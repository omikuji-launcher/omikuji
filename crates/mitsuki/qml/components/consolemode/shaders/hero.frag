#version 440

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 cropScale;
} ubuf;

layout(binding = 1) uniform sampler2D src;

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

void main() {
    vec2 screen = qt_TexCoord0;
    vec4 color = texture(src, (screen - 0.5) * ubuf.cropScale + 0.5);

    float bottomMask = smoothstep(0.45, 1.0, screen.y) * 0.8;

    float fromCenter = abs(screen.x - 0.5) * 2.0;
    float sideMask = smoothstep(0.55, 1.0, fromCenter) * smoothstep(0.0, 0.8, screen.y) * 0.4;

    float darken = pow(max(bottomMask, sideMask), 1.2);
    color.rgb = mix(color.rgb, vec3(0.0), darken);

    fragColor = color * ubuf.qt_Opacity;
}
