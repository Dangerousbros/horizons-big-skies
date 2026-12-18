#version 330
#extension GL_ARB_separate_shader_objects : require

// Distant Horizons' depth as its land left it, just before it draws its water (DistantWater.beforeWater): copied
// texel for texel, as it is stored, so the far water's pass can tell DH's water by where its depth came nearer.

uniform sampler2D DhDepthSampler;

layout(location = 0) out vec4 fragColor;

void main() {
    fragColor = vec4(texelFetch(DhDepthSampler, ivec2(gl_FragCoord.xy), 0).r, 0.0, 0.0, 1.0);
}
