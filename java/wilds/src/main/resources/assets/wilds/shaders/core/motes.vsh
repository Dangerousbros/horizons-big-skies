#version 330
#extension GL_ARB_separate_shader_objects : require

// The motes (data/motes.wgsl's vertex stage): every one a small picture facing the camera, but foam, which lies flat on
// the water, stretched along the way it drifts. No vertex buffer: six corners a mote, each mote three texels of
// MotesSampler (MotesPass writes them, render.rs's `Mote`: `at`, `color`, `more`), 64 motes a row.

#include <wilds:common.glsl>

uniform sampler2D MotesSampler;

// across its own cell of the sheet, 0 to 1
layout(location = 0) out vec2 uv;
layout(location = 1) out vec4 color;
// x: its cell; y: how it is lit; z: lying flat (> 0) or facing the camera
layout(location = 2) flat out vec3 more;
// how far it is from the camera
layout(location = 3) out float away;
// where it is from the camera, and (facing the camera) which way its corner is: the vapour's shape
layout(location = 4) out vec3 at;
layout(location = 5) out vec2 corner_out;
// (vapour in a cave) the light about it, gathered once for the whole of it (`caught_light`)
layout(location = 6) flat out vec3 caught;
// the clip position (the pixel's place on the picture is worked out from it in the fragment stage)
layout(location = 7) out vec4 clip;

// The light round a wisp of vapour in a cave (James 1.0, the vents' steam catching the copper bulbs' light): the
// picture about it, out to a little past its edge, its brightest the most; once for the whole wisp, so it takes the
// light's colour and never the pattern of what lies behind it.
vec3 caught_light(vec3 p, float size) {
    vec4 c = g.view_proj * vec4(p, 1.0);
    if (c.w <= 0.05) {
        return vec3(0.0);
    }
    vec2 ndc = c.xy / c.w;
    vec2 middle = vec2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    float reach = clamp(1.2 * size / c.w, 0.01, 0.2);
    vec3 gathered = vec3(0.0);
    float weight = 0.001;
    for (int k = 0; k < 16; k++) {
        float a = float(k) * 2.39996;
        float r = reach * sqrt((float(k) + 0.5) / 16.0);
        vec2 at_uv = clamp(middle + vec2(cos(a), sin(a) * g.screen.x / g.screen.y) * r, vec2(0.0), vec2(1.0));
        vec3 near = textureLod(SceneSampler, tex_uv(at_uv), 0.0).rgb;
        float l = dot(near, vec3(0.3, 0.6, 0.1));
        gathered += near * l;
        weight += l;
    }
    // (the brightest-weighted colour, as bright as the light round it is on the whole)
    float mean = weight / 16.0;
    return gathered / weight * min(2.0 * mean / max(dot(gathered / weight, vec3(0.3, 0.6, 0.1)), 0.001), 1.0);
}

void main() {
    int index = gl_VertexIndex;
    int mote = index / 6;
    ivec2 base = ivec2((mote % 64) * 3, mote / 64);
    // xyz: where it is from the camera; w: its width in blocks
    vec4 mote_at = texelFetch(MotesSampler, base, 0);
    vec4 mote_color = texelFetch(MotesSampler, base + ivec2(1, 0), 0);
    // x: its cell of the sheet; y: how it is lit; z: its turn about the view, radians (lying flat, the way it points:
    // radians from east toward south); w: 0 facing the camera, above 0 lying flat, that many times longer than wide,
    // below 0 facing the camera and as wide across as its negative (a leaf turning edge on)
    vec4 mote_more = texelFetch(MotesSampler, base + ivec2(2, 0), 0);

    vec2 corners[6] = vec2[6](vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
                              vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
    vec2 corner = corners[index % 6];
    float c = cos(mote_more.z);
    float s = sin(mote_more.z);
    // (a leaf fluttering: narrower across, before it turns)
    float narrow = mote_more.w < 0.0 ? -mote_more.w : 1.0;
    vec2 flat_at = (corner - 0.5) * mote_at.w * vec2(narrow, 1.0);
    vec2 turned = vec2(flat_at.x * c - flat_at.y * s, flat_at.x * s + flat_at.y * c);
    vec3 p = mote_at.xyz + g.right.xyz * turned.x + g.up.xyz * turned.y;
    if (mote_more.w > 0.0) {
        // (flat on the water: long along its heading, its width across)
        vec3 along_ = vec3(c, 0.0, s);
        vec3 across = vec3(-s, 0.0, c);
        p = mote_at.xyz + along_ * flat_at.x * mote_more.w + across * flat_at.y;
    }
    gl_Position = g.view_proj * vec4(p, 1.0);
    clip = gl_Position;
    // (across its own cell, 0 to 1: the fragment keeps it off the cells beside it)
    uv = vec2(corner.x, 1.0 - corner.y);
    color = mote_color;
    more = vec3(mote_more.xy, mote_more.w);
    away = length(p);
    at = mote_at.xyz;
    corner_out = (corner - 0.5) * 2.0;
    caught = vec3(0.0);
    float mode = mote_more.y;
    if (mode > 1.5 && mode < 2.5 && mode - floor(mode + 0.5) > 0.0) {
        caught = caught_light(mote_at.xyz, mote_at.w);
    }
}
