#version 330
#extension GL_ARB_separate_shader_objects : require

// The still water moving (data/mesh.wgsl's fragment stage): each pixel of the moving surface, shaded as water_look
// shades the flat water past it, with its foam, the swash on the sand and spray off a storm's crests.

#include <wilds:common.glsl>
#include <wilds:water.glsl>
#include <wilds:sea.glsl>

layout(location = 0) in vec3 at;
layout(location = 1) in vec3 flat_at;
layout(location = 2) in vec2 u_in;
layout(location = 3) in float shown_in;
layout(location = 4) flat in vec3 gain;
layout(location = 5) in vec4 clip;

layout(location = 0) out vec4 fragColor;

void main() {
    sky_gain_now = gain;
    // (blocks across a pixel here: where a texel of foam is smaller than a pixel or two, it is drawn as the share
    // of the water it covers, not texel by texel, so it can't shimmer or band)
    float footprint = max(length(dFdx(u_in)), length(dFdy(u_in)));
    // (and how far the cells are drawn out across the screen, the waves' push and all)
    float drawn_out = max(length(dFdx(at)) / max(length(dFdx(u_in)), 1e-5), length(dFdy(at)) / max(length(dFdy(u_in)), 1e-5));
    if (shown_in < 0.5) {
        discard;
    }
    // (the pixel's place on the picture, from its clip position: render.rs read it off the pixel's own position)
    vec2 uv = vec2(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
    Here here = here_at(u_in);
    Surface s = surface_at(u_in, here, footprint);
    // what the world has at this pixel: the game's water itself (drawn over, whatever the waves do), or something in
    // front of the waves (left be), or behind them
    vec3 seen = seen_at(uv);
    vec2 seen_u = seen.xz - water.map.xy;
    bool on_water = false;
    if (inside_map(seen_u)) {
        vec4 a = load_a(ivec2(floor(seen_u)));
        float kind = load_b(ivec2(floor(seen_u))).w;
        // (up to a block's top: the game raises a corner of its water there where water stands over a neighbour; not so
        // high as a lily pad lying on it)
        float over = seen.y - (a.x - water.map.z);
        on_water = abs(kind - STILL) < 0.5 && over > -0.08 && over < 0.117;
    }
    // (over the land: the swash; but where the game's water is what shows, water: a wave's trough by a block standing
    // in the sea is seen past the block's foot, under its face, through the game's water, which would show there in
    // a wedge of its own blue, or as wet sand)
    bool land = here.s <= 0.0 && !on_water;
    float me = length(at);
    // (over a column nothing was read of, or blended with one, only where the game's own water is, at the level the
    // sea was taken at: the four columns the surface is blended from, as smooth_a blends them)
    ivec2 blended = ivec2(floor(u_in - 0.5));
    bool guessed = false;
    for (int c = 0; c < 4; c++) {
        guessed = guessed || abs(load_b(blended + ivec2(c % 2, c / 2)).w - GUESSED) < 0.1;
    }
    if (!on_water && guessed) {
        discard;
    }
    if (!on_water && length(seen) < me - 0.04 - 0.002 * me) {
        discard;
    }
    // the game's water under it, as the game drew it, flat (or the picture here, where that is out of sight)
    vec4 flat_seen = project(flat_at);
    vec3 base = picture(uv);
    vec2 base_uv = uv;
    if (flat_seen.w > 0.0 && all(greaterThan(flat_seen.xy, vec2(0.0))) && all(lessThan(flat_seen.xy, vec2(1.0)))
        && abs(depth_at(flat_seen.xy) - flat_seen.z) < 0.0005 + 0.02 * flat_seen.z) {
        base = picture(flat_seen.xy);
        base_uv = flat_seen.xy;
    }
    // (in a cave, the water lit by the light there, not the sky's)
    cave_now = cave_at(u_in);
    cave_seen_now = base;
    cave_at_now = at;
    cave_light_now = cave_now > 0.004 && !land ? pool_light(at, base) : luma(base);
    vec3 color;
    vec3 n = vec3(0.0, 1.0, 0.0);
    if (land) {
        // the swash over the sand: a thin sheet, the sand darker for the water in it
        if (s.sheet < 0.02 && s.foam < 0.02 && s.wet < 0.02) {
            discard;
        }
        // (a sheet of water a finger deep: the sand through it, darker and bluer, the sky in it at a low look)
        vec3 sand = picture(uv);
        vec3 wet_sand = sand * mix(1.0, 0.72, s.wet);
        vec3 v = -from_eye(at);
        float fresnel = 0.02 + 0.98 * pow(1.0 - clamp(v.y, 0.0, 1.0), 5.0);
        vec3 through = wet_sand * vec3(0.66, 0.8, 0.86);
        float sheen = 0.9 + 0.2 * noise((u_in + water.sea.xy) * vec2(2.2, 2.6) + here.toward * water.sea.w * 0.8);
        color = mix(wet_sand, mix(through, sky_light() * mix(0.3, 1.0, water.more.z), clamp(fresnel * 1.4 * sheen, 0.0, 0.85)), s.sheet);
    } else {
        // the surface tipped by the waves, from the heights round it (as the water past the moving surface is: the
        // same light either side of where it stops)
        vec4 tipped = still_normal(u_in, here, s, footprint);
        n = tipped.xyz;
        if (look_on()) {
            Body body = body_none();
            vec4 c = smooth_c(u_in);
            body.tint = c.rgb;
            body.bed = c.w;
            body.depth = max(here.depth + s.h, 0.05);
            body.white = 0.0;
            body.paw = tipped.w;
            body.glint = 1.0;
            body = far_blend(flat_at, u_in, body);
            color = shade_water(at, n, uv, base_uv, body, footprint) * grain_at(flat_at, base_uv, footprint);
        } else {
            color = water_light(base, n, at);
        }
        // (a crest's thin water lets the light through, greener)
        color += vec3(0.01, 0.05, 0.04) * clamp(s.h * 3.0, 0.0, 1.0) * clamp(water.more.z, 0.0, 1.0);
        // (spray off a storm's crests)
        color = mix(color, foam_light(base), clamp(s.spray, 0.0, 1.0) * 0.4);
    }
    // foam, texel by texel, as it lies on the water there
    vec2 texel = floor((u_in + water.sea.xy) * 16.0);
    vec2 middle = (texel + 0.5) / 16.0 - water.sea.xy;
    // (and how far the waves stretch the water here as it is seen: on a wave's face, texels would stand in bars)
    vec3 v = -from_eye(at);
    float stretch = max(abs(dot(v, n)) / max(n.y * abs(v.y), 0.001), drawn_out);
    float fine = (1.0 - smoothstep(0.045, 0.11, footprint)) * (1.0 - smoothstep(1.3, 2.2, stretch));
    // (only where there is foam to place: working the surface out again everywhere would cost)
    float amount = s.foam;
    if (fine > 0.0 && s.foam > 0.0) {
        amount = surface_at(middle, here, footprint).foam;
    }
    vec2 texel_foam = foam_texel_sea(texel, amount);
    float foam = texel_foam.x;
    float cover = foam_cover(u_in + water.sea.xy, s.foam, footprint) * (1.0 - fine) * (1.0 - 0.5 * smoothstep(0.3, 3.0, footprint));
    if (foam > 0.0 || cover > 0.0) {
        // (lit as the water under it faces the sun)
        float shade = 0.8 + 0.3 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) * (1.0 - cave_now) + 0.2;
        vec3 white = foam_light(base) * clamp(shade, 0.6, 1.1);
        // (on the sand the swash leaves only a thin lace of it, broken and see-through, where its water still runs:
        // never solid white texels lying on the beach)
        float lay = 1.0;
        if (land) {
            float lace = smoothstep(0.35, 0.8, noise((u_in + water.sea.xy) * 3.1 + vec2(7.0, 2.0)));
            lay = (0.2 + 0.4 * lace) * smoothstep(0.03, 0.4, s.sheet);
        }
        // (the texels fading out as the cover fades in, never darkened)
        color = mix(foam > 0.0 ? mix(color, white * foam, fine * texel_foam.y * lay) : color, white * 0.94, cover * lay);
    }
    // (white water where a fall lands, churned: with the look)
    if (look_on() && !land) {
        vec2 ch = churned(u_in + water.sea.xy, u_in, smooth_d(u_in).x, footprint);
        color = mix(color, foam_light(base) * ch.y, ch.x);
    }
    // (in a cave, its water toned as the cave's; never the land it lies over by the water, which it draws as the
    // picture has it: toned, its quads would show)
    // (out by the game's last chunks, with Distant Horizons past them: the picture as drawn, to meet DH's water)
    fragColor = vec4(mix(land ? color : in_cave(color), picture(uv), dh_fade(at)), 1.0);
}
