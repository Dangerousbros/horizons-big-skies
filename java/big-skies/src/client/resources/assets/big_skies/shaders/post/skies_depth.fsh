#version 330
#extension GL_ARB_separate_shader_objects : require

// The world's depth with Distant Horizons' far land in it (Java only: Horizon has no DH). DH draws its far land into
// the picture's colour alone, from its own depth and projection, and leaves Minecraft's depth as sky there; the sky's
// passes would then draw sky over it. This writes one depth for them, reversed as Minecraft's (1 near, 0 far and sky),
// over a projection whose far plane reaches DH's: Minecraft's own depth where it drew, DH's where only DH drew (the
// nearer of the two where both did), each turned into a distance first.

layout(std140) uniform SkiesDepth {
    // Minecraft's near and far planes, and the merged depth's far plane
    vec4 Planes;
    // DH's: 1 when its depth is reversed (1 near), 1 when it runs 0..1 (else -1..1 stored as 0..1), and its
    // projection's depth row a and b (clip z = a * view z + b, clip w = -view z)
    vec4 DhPlanes;
};

uniform sampler2D DepthSampler;
uniform sampler2D DhDepthSampler;

layout(location = 0) out vec4 merged;

void main() {
    float n = Planes.x;
    float f = Planes.y;
    float big = Planes.z;
    float d = texelFetch(DepthSampler, ivec2(gl_FragCoord.xy), 0).r;
    // the distance along the view, in blocks; 0 for none
    float u = d > 0.0 ? n * f / (d * (f - n) + n) : 0.0;
    // (DH's target may be another size: the same place on it, by its own texel grid, which runs as Minecraft's does)
    vec2 at = gl_FragCoord.xy / vec2(textureSize(DepthSampler, 0));
    ivec2 ds = textureSize(DhDepthSampler, 0);
    float dh = texelFetch(DhDepthSampler, clamp(ivec2(at * vec2(ds)), ivec2(0), ds - 1), 0).r;
    bool reversed = DhPlanes.x > 0.5;
    bool drawn = reversed ? dh != 0.0 : dh != 1.0;
    if (drawn) {
        // DH's perspective undone through its own projection's depth row: stored z = -a + b / d
        float z = DhPlanes.y > 0.5 ? dh : dh * 2.0 - 1.0;
        float ud = DhPlanes.w / (z + DhPlanes.z);
        ud = max(ud, n);
        u = u > 0.0 ? min(u, ud) : ud;
    }
    // reversed again, over the near plane and the merged far plane
    float out_d = u > 0.0 ? clamp(n * (big - u) / (u * (big - n)), 1.0e-7, 1.0) : 0.0;
    merged = vec4(out_d, 0.0, 0.0, 1.0);
}
