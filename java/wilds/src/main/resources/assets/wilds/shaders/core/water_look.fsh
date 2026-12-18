#version 330
#extension GL_ARB_separate_shader_objects : require

// Every water pixel the moving surface doesn't draw (data/look.wgsl), over the game's own, in one pass over the
// picture: running water, still water past the moving surface (out to the horizon, past the map too: the game's
// water's top lies 8/9 up its block), the face of a fall and the mist at its foot, and from under the water its
// surface's underside and the light on the bed. The surface stays where the game has it: only its light changes.
//
// With the water's look off (the waves on), the water is lit as the waves always lit it, over the game's own colour.

#include <wilds:common.glsl>
#include <wilds:water.glsl>
#include <wilds:sea.glsl>

layout(location = 0) in vec2 texCoord;
layout(location = 1) flat in vec3 gain;

layout(location = 0) out vec4 fragColor;

// (declared ahead: main calls them, and they come after it, as in the WGSL)
vec3 still_water(vec3 p, vec2 u, vec2 uv, float footprint, bool mapped, Far far_);

#ifdef WILDS_FAR
// Distant Horizons' far water (RC4, DistantWater.java): drawn with the look, as still water past the map is. DH's
// depth is read through its own projection's depth row; a pixel is DH's water where its depth came nearer while DH
// drew its water (DH's land's depth, copied before, against its depth after) and the game drew nothing there.
layout(std140) uniform WildsDh {
    // x: 1 when DH's depth is reversed (1 near); y: 1 when it runs 0..1; zw: its projection's depth row (clip z =
    // a view z + b, clip w = -view z)
    vec4 planes;
    // xyz: the view's forward way (from the camera); w: how far DH's land reaches, blocks
    vec4 forward;
} dh;
uniform sampler2D DhDepthSampler;
uniform sampler2D DhLandSampler;

// A depth of DH's as a distance along the view, in blocks; 0 for nothing drawn.
float dh_along(float raw) {
    bool reversed = dh.planes.x > 0.5;
    if (reversed ? raw <= 0.0 : raw >= 1.0) {
        return 0.0;
    }
    float z = dh.planes.y > 0.5 ? raw : raw * 2.0 - 1.0;
    return max(dh.planes.w / (z + dh.planes.z), 0.0);
}

void far_main() {
    sky_gain_now = gain;
    vec2 uv = vec2(texCoord.x, 1.0 - texCoord.y);
    ivec2 ds = textureSize(DhDepthSampler, 0);
    ivec2 t = clamp(ivec2(tex_uv(uv) * vec2(ds)), ivec2(0), ds - 1);
    float now = dh_along(texelFetch(DhDepthSampler, t, 0).r);
    float land = dh_along(texelFetch(DhLandSampler, t, 0).r);
    vec3 dir = way_at(uv);
    float along = max(dot(dir, dh.forward.xyz), 0.05);
    vec3 p = dir * now / along;
    // (how wide a pixel is on the water there, from its neighbours'; before any pixel is let go)
    float footprint = clamp(max(length(dFdx(p.xz)), length(dFdy(p.xz))), 0.02, 64.0);
    // (and which way it faces: water's top, level, not a waterfall's face)
    vec3 facing = normalize(cross(dFdy(p), dFdx(p)) + vec3(0.0, 1e-6, 0.0));
    if (now <= 0.0 || depth_at(uv) > 0.0) {
        discard;
    }
    // (DH's water: its depth came nearer as it drew it, or it has nothing under it)
    if (!(land <= 0.0 || now < land - 0.05 - 0.002 * land)) {
        discard;
    }
    vec3 seen = picture(uv);
    cave_now = 0.0;
    cave_seen_now = seen;
    cave_at_now = p;
    cave_light_now = luma(seen);
    far_now = true;
    // the water as still water past the map has it: the far map's where it reaches, else the map's tint, its depth
    // DH's land under it
    Far f = far_at(p);
    if (f.wet <= 0.0) {
        f.tint = water.tint.rgb;
        f.bed = 0.45;
        f.depth = land > 0.0 ? clamp(p.y - (dir * land / along).y, 0.3, 40.0) : 24.0;
    }
    vec2 u = p.xz - water.map.xy;
    vec3 color = still_water(p, u, uv, footprint, false, f);
    // (over the far half of DH's reach, DH's own water as drawn, hazed by the sky)
    float keep = 1.0 - smoothstep(0.5, 1.0, length(p.xz) / max(dh.forward.w, 64.0));
    keep *= smoothstep(0.5, 0.8, abs(facing.y));
    fragColor = vec4(mix(seen, color, keep), 1.0);
}
#endif
vec3 running_water(vec3 p, vec2 u, vec4 a, vec2 uv, float footprint);

// How the water runs at `u` (columns from the map's corner), from the running columns round it only: its current
// (x, z, blocks a second), how rough, and how much running water there is to go by (0 none).
vec4 running_at(vec2 u) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    // (blended smoothly, not straight, between the columns' middles: a straight blend bends the current's slope at
    // every column's middle, and the ripples it carries would show the bend as a crease in the light)
    vec2 g_ = p - floor(p);
    vec2 f = g_ * g_ * (3.0 - 2.0 * g_);
    vec4 sum = vec4(0.0);
    ivec2 corners[4] = ivec2[4](ivec2(0, 0), ivec2(1, 0), ivec2(0, 1), ivec2(1, 1));
    for (int c = 0; c < 4; c++) {
        ivec2 o = corners[c];
        vec4 b = load_b(i + o);
        float w = mix(1.0 - f.x, f.x, float(o.x)) * mix(1.0 - f.y, f.y, float(o.y)) * (abs(b.w - RUNNING) < 0.5 ? 1.0 : 0.0);
        sum += vec4(b.xyz * w, w);
    }
    if (sum.w < 0.001) {
        return vec4(0.0);
    }
    return vec4(sum.xyz / sum.w, sum.w);
}

// The way along the current at `flow`, and across it.
vec2 along(vec2 flow) {
    float speed = length(flow);
    return speed > 0.01 ? flow / speed : vec2(1.0, 0.0);
}

// `dir` turned `angle` radians.
vec2 turned(vec2 dir, float angle) {
    float c = cos(angle);
    float s = sin(angle);
    return vec2(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
}

// A river's water carried by its current `flow` (blocks a second): two copies of a pattern sliding along it,
// taking turns, each fading out before it has gone far (`period` seconds), so the pattern moves with the water but
// never stretches, and how far it has slid is never more than the current carries it in a period: the same current
// read a little differently (the map made again as the player goes) moves it a little, not across the river. The
// phase (0 to 1) and weight of copy `k` now, and where at `x` it reads its pattern from.
struct Carried {
    vec2 at[2];
    float w[2];
};
Carried carried(vec2 x, vec2 flow, float period, float seed) {
    Carried c;
    float t = water.sea.w;
    for (int k = 0; k < 2; k++) {
        float phase = fract(t / period + 0.5 * float(k));
        c.w[k] = 1.0 - abs(2.0 * phase - 1.0);
        // (each turn of a copy starts its pattern somewhere new, so no stretch of it is seen to slide back)
        float turn = floor(t / period + 0.5 * float(k));
        vec2 start = vec2(hash(vec2(turn, seed + float(k))), hash(vec2(seed + float(k), turn + 7.1))) * 37.0;
        c.at[k] = x - flow * phase * period + start;
    }
    return c;
}

// How big a river is, 0 (a brook) to 1 (a river forty blocks across or more), from its breadth (water.rs: running
// water's fourth entry).
float river_size(float breadth) {
    return smoothstep(4.0, 40.0, breadth);
}

// The water's height (as far as the light is concerned) at x: ripples carried by the current and drawn out along
// it (`run`: its current and roughness), the longer and stronger the faster it runs, and larger on a big river; slow
// water nearly still (a pool mirrors); standing waves where it runs rough, staying where they are; the foot of a fall
// `near_` (0 to 1) boiling. A pixel `footprint` blocks across.
float river_height(vec2 x, vec4 run, float size, float near_, float footprint) {
    float t = water.sea.w;
    vec2 flow = run.xy;
    float speed = length(flow);
    vec2 dir = along(flow);
    float fast = smoothstep(0.15, 1.6, speed);
    float long_ = 1.0 + (1.5 + 2.0 * size) * fast;
    float scale = mix(1.0, 0.55, size);
    float h = 0.0;
    Carried c = carried(x, flow, 2.4, 3.0);
    for (int k = 0; k < 2; k++) {
        vec2 y = c.at[k] * scale;
        h += c.w[k] * (noise_along(y * 0.8, dir, long_, true) + 0.5 * shown(0.6 / scale, footprint) * noise_along(y * 1.9 + 5.3, dir, long_, true)
            + 0.25 * shown(0.3 / scale, footprint) * noise_along(y * 3.7 + 9.1, dir, long_, true));
    }
    h *= (0.012 + 0.07 * fast) / scale * mix(1.0, 1.3, size);
    // standing waves where it runs rough: crests across the current that stay where they are, their shapes changing
    // as one set fades into the next
    float rough = smoothstep(0.3, 1.0, run.z);
    if (rough > 0.0) {
        vec2 across = vec2(-dir.y, dir.x);
        for (int k = 0; k < 2; k++) {
            float phase = fract(t / 1.7 + 0.5 * float(k));
            float w = 1.0 - abs(2.0 * phase - 1.0);
            float turn = floor(t / 1.7 + 0.5 * float(k));
            vec2 o = vec2(hash(vec2(turn, 1.3 + float(k))), hash(vec2(2.9 + float(k), turn))) * 29.0;
            h += rough * 0.16 * w * shown(1.2, footprint) * (noise_along(x * 0.9 + o, across, 3.0, true) - 0.5);
        }
    }
    // the foot of a fall, boiling
    h += near_ * 0.1 * (gnoise(x * 1.6 + vec2(t * 1.1, -t * 0.7)) + 0.6 * shown(0.3, footprint) * gnoise(x * 3.3 - vec2(t * 1.7, t * 0.4)));
    return h;
}

// Whether the moving surface draws the still water at `u` (water_sea's cell there: sea.glsl's `cell_drawn`).
bool meshed(vec2 u) {
    return cell_drawn(floor((u - 0.25) * 2.0) * 0.5 + 0.25);
}

// The mist at a fall's foot between the camera and `p` (the way `dir`, `far_` away): a cloud round the pool, lying
// low over it, drifting; as much of it as the way to `p` passes through (so ground inside it takes only the
// little in front of it, and nothing has an edge). 0 to 1.
float mist(vec3 dir, float far_) {
    vec4 fall = water.fall;
    if (fall.w <= 0.0 || !look_on()) {
        return 0.0;
    }
    // (a pool's width and a little: thick there, not a veil over the whole view)
    float r = min(water.more.x * 0.5 + 1.5, 6.0);
    vec3 squash = vec3(1.0, 2.0, 1.0);
    vec3 centre = (fall.xyz + vec3(0.0, 0.6, 0.0)) * squash;
    vec3 way = dir * squash;
    float stretch = length(way);
    vec3 e = way / stretch;
    float along_ = dot(centre, e);
    float aside = max(dot(centre, centre) - along_ * along_, 0.0);
    // (a gaussian cloud summed along the way, to `far_`: erf as tanh, near enough)
    float passed = 0.5 * (tanh(1.2 * (far_ * stretch - along_) / r) + tanh(1.2 * along_ / r));
    float t = water.sea.w;
    vec2 x = (dir * clamp(along_ / stretch, 0.0, far_) - fall.xyz).xz + water.sea.xy;
    float drift = 0.65 + 0.35 * noise(x * 0.5 + vec2(t * 0.4, -t * 0.25));
    return min(clamp(fall.w, 0.0, 1.0) * 0.8 * exp(-aside / (r * r)) * clamp(passed, 0.0, 1.0) * drift, 0.4);
}

// A face of water standing up at `p` (facing `facing`): a fall pouring down it, or a step in a stream. `falls` 0 for
// a step a block high, 1 for a fall several blocks high; `below` how far under the lip the point is; `edge` how near
// the point is to an edge of the fall the water doesn't go on past (0 none, 1 at it). The sheet poured over the lip
// clear and dark, breaking up and whitening as it falls, a narrow mountain fall mostly white, in broken wavy streaks
// carried down at the speed the water has fallen to (faster lower down); ragged and thin at its edges, so a fall a
// block wide is a ribbon of water, not a box; lit the same on every side (the game's own shade on a block's sides,
// darker one way than the other, taken out), so its corners don't show. Texel by texel, sixteen a block.
vec3 fall_face(vec3 p, vec3 facing, vec2 uv, vec2 u, float falls, float below, float edge, float footprint) {
    vec2 side = normalize(vec2(-facing.z, facing.x) + vec2(0.0001, 0.0));
    vec2 x = p.xz - water.map.xy + water.sea.xy;
    float t = water.sea.w;
    float across = floor(dot(x, side) * 16.0) / 16.0;
    float y = floor((p.y + water.map.z) * 16.0) / 16.0;
    // (blocks a second: falling from rest at the lip, as a body does, though slowed by the air)
    float speed = 2.0 + 0.8 * sqrt(19.6 * max(below, 0.0));
    float streak = 0.0;
    float clump = 0.0;
    float period = 0.7;
    for (int k = 0; k < 2; k++) {
        float phase = fract(t / period + 0.5 * float(k));
        float w = 1.0 - abs(2.0 * phase - 1.0);
        float turn = floor(t / period + 0.5 * float(k));
        float start = hash(vec2(turn, 5.0 + float(k))) * 41.0;
        float yy = y + speed * phase * period + start;
        // (each streak wandering a little side to side as it falls)
        float wave = across + 0.1 * (noise(vec2(across * 1.5, yy * 0.4)) - 0.5);
        // (threads down it, broken into clots and gaps, not ruled lines)
        float thread = noise(vec2(wave * 9.0, yy * 0.5 + 3.0 * hash(vec2(floor(wave * 9.0), 2.0))));
        streak += w * mix(thread, noise(vec2(wave * 4.5 + 2.0, yy * 1.7)), 0.45);
        clump += w * noise(vec2(wave * 3.0 + 7.0, yy * 1.4));
    }
    Body body = body_none();
    vec4 c = smooth_c(u);
    body.tint = c.rgb;
    body.bed = 0.0;
    body.depth = 1.0;
    body.paw = 0.0;
    body.glint = 0.0;
    body.white = 0.0;
    // (the water itself, as it faces: what is behind it through it, the sky and the shore mirrored a little; turned
    // toward the eye, so a fall's sides are lit as its front is)
    vec3 toward = -from_eye(p);
    vec3 n = normalize(vec3(facing.x, 0.08, facing.z) + vec3(toward.x, 0.0, toward.z) * 0.8);
    vec3 water_seen = shade_water(p, n, uv, uv, body, footprint);
    // (smooth and glassy where it curves over the lip, but light, the sky on it, never a dark band; white within a
    // block, even a short step's; the bigger the fall the whiter, only a few darker streaks of water left through it)
    float lip = 1.0 - smoothstep(0.0, 0.7, below);
    float aerated = mix(0.5, 1.0, smoothstep(0.0, 0.8, below)) * mix(0.8, 0.97, falls);
    float white = aerated * (0.28 + 0.85 * streak + 0.22 * clump) - 0.08 * (1.0 - aerated);
    // (ragged and thin at an edge, gaps through it, the water behind showing)
    float rag = noise(vec2(across * 5.0 + 3.0, y * 0.9 + t * speed * 0.5));
    white *= 1.0 - edge * smoothstep(0.3, 0.8, rag) * 0.5;
    white = clamp(white, 0.0, 0.96);
    // (the game shades a block's x sides darker than its z sides: lit as if all one, not a box's faces)
    float shade = abs(facing.x) > abs(facing.z) ? 0.6 : 0.8;
    vec3 seen = picture(uv) * (0.7 / shade);
    // (and the white itself rushing down, texel by texel: droplets and threads in it, carried at the water's speed)
    float rush = noise(vec2(across * 16.0, (y + t * speed) * 2.2)) * shown(0.1, footprint);
    vec3 lit = foam_light(seen) * (0.72 + 0.14 * streak + 0.28 * rush);
    // (the water between the white light, not dark: lit through, the sky on its curve at the lip; in a cave only
    // what light is there)
    vec3 glassy = mix(water_seen, foam_light(seen) * 0.82, 0.3 + 0.25 * lip) + vec3(0.1, 0.11, 0.12) * lip * (1.0 - smoothstep(0.0, 0.25, below)) * (1.0 - cave_now);
    vec3 color = mix(glassy, lit, white);
    // (where the water thins at an edge, what is behind it through it more than the water)
    color = mix(color, glassy, edge * (1.0 - white) * 0.3);
    return color;
}

// The four points a hair either side of `u`, along x then along z (the WGSL's `select`s in on_fall and fall_facing).
vec2 fall_off(int k) {
    return k < 2 ? vec2(k == 1 ? 0.04 : -0.04, 0.0) : vec2(0.0, k == 3 ? 0.04 : -0.04);
}

// Whether `q` (from the camera) is on a fall's water: on or just inside a falling column, between its top and its
// bed. (The column a face of it belongs to may be either side of the face.)
bool on_fall(vec3 q) {
    vec2 u = q.xz - water.map.xy;
    for (int k = 0; k < 4; k++) {
        vec2 off = fall_off(k);
        ivec2 cell = ivec2(floor(u + off));
        if (load_d(cell).y > 0.9) {
            vec4 a = load_a(cell);
            float top = a.x - water.map.z;
            if (q.y < top + 0.15 && q.y > top - a.z - 0.05) {
                return true;
            }
        }
    }
    return false;
}

// The way a fall's side faces at `p`, where `p` is on one: its column's side nearest the point, level (the faces
// are the game's blocks', upright and square). At a fall's outline the slope read from the neighbouring pixels runs
// off onto what is behind, and says nothing; this doesn't. w 0 off a fall's sides.
vec4 fall_facing(vec3 p) {
    vec2 u = p.xz - water.map.xy;
    for (int k = 0; k < 4; k++) {
        vec2 off = fall_off(k);
        ivec2 cell = ivec2(floor(u + off));
        if (load_d(cell).y > 0.9) {
            vec4 a = load_a(cell);
            float top = a.x - water.map.z;
            vec2 local = u - (vec2(cell) + 0.5);
            if (p.y < top - 0.02 && p.y > top - a.z - 0.05 && max(abs(local.x), abs(local.y)) > 0.45) {
                vec2 n = abs(local.x) > abs(local.y) ? vec2(sign(local.x), 0.0) : vec2(0.0, sign(local.y));
                return vec4(n.x, 0.0, n.y, 1.0);
            }
        }
    }
    return vec4(0.0);
}

// What is behind a fall at the picture's `uv` (its water at `p`, `footprint` blocks a pixel), where the water frays
// away and the fall is narrower than the block it stands in: the nearest thing beside it in the picture, across the
// screen either way, that is further off and is neither the fall's water nor any other water (the game's own,
// whose colour the look hasn't given it yet); the rock or the sky beside the fall. w 0 where nothing is found within
// a block or so.
vec4 behind_fall(vec2 uv, vec3 p, float footprint) {
    float far_ = length(p);
    float step_ = max(0.06 / max(footprint, 0.0005), 1.0) / g.screen.x;
    for (int k = 1; k <= 24; k++) {
        for (int s = -1; s <= 1; s += 2) {
            vec2 uv2 = uv + vec2(float(s * k) * step_, 0.0);
            if (uv2.x < 0.0 || uv2.x > 1.0) {
                continue;
            }
            if (depth_at(uv2) <= 0.0) {
                return vec4(picture(uv2), 1.0);
            }
            vec3 q = seen_at(uv2);
            // (the rock a fall stands against may be as far off as the back of its side: not nearer than that)
            if (length(q) < far_ - 0.25 || on_fall(q)) {
                continue;
            }
            vec2 u2 = q.xz - water.map.xy;
            vec4 b2 = load_b(ivec2(floor(u2)));
            bool wet2 = abs(b2.w - STILL) < 0.5 || abs(b2.w - RUNNING) < 0.5;
            if (wet2 && abs(q.y - (load_a(ivec2(floor(u2))).x - water.map.z)) < 0.2) {
                continue;
            }
            return vec4(picture(uv2), 1.0);
        }
    }
    return vec4(0.0);
}

// Whether the picture's colour `seen` is the game's water's, tinted `tint` (its hue, whatever the light; over a pale
// bed too), not stone, sand, snow or grass: past the map, where the far map can't tell the water from the land
// beside it at its height (by a far shore, along a stream).
bool game_water_seen(vec3 seen, vec3 tint) {
    return dot(normalize(seen + vec3(0.001)), normalize(tint + vec3(0.001))) > 0.94;
}

// The game's water in a cave: as `tint` (the map's), or as the cave's own biome's water where the player is
// (`water.cave`: a crystal cave's lavender, a copper cave's verdigris).
bool cave_water_seen(vec3 seen, vec3 tint) {
    return game_water_seen(seen, tint) || (water.cave.w > 0.5 && game_water_seen(seen, water.cave.rgb));
}

// The game's water far off past the map at `p`, seen so low its slope can't be read from its neighbours: its top
// 8/9 up a block; or, so far off the depth no longer holds a ninth of a block, at the sea's level.
bool past_map(vec3 p, bool mapped, bool low) {
    if (mapped || p.y >= 0.0 || (low && -p.y > 0.1 * length(p))) {
        return false;
    }
    float sea = water.tint.w;
    return abs(fract(p.y + water.look.w) - 8.0 / 9.0) < 0.006 || (sea > -1000.0 && abs(p.y - sea) < 0.0002 * length(p));
}

void main() {
#ifdef WILDS_FAR
    far_main();
    return;
#endif
    sky_gain_now = gain;
    vec2 uv = vec2(texCoord.x, 1.0 - texCoord.y);
    vec3 p = seen_at(uv);
    // (the surface's slope from its neighbours, and blocks across a pixel, before anything is left out)
    vec3 dx = dFdx(p);
    vec3 dy = dFdy(p);
    float footprint = max(length(dx.xz), length(dy.xz));
    bool sky = depth_at(uv) <= 0.0;
    vec3 seen = picture(uv);
    cave_seen_now = seen;
    cave_at_now = p;
    cave_light_now = luma(seen);
    vec3 dir = way_at(uv);
    float haze = mist(dir, sky ? 1000.0 : length(p));
    vec3 facing = normalize(cross(dy, dx));
    if (dot(facing, p) > 0.0) {
        facing = -facing;
    }
    float t = water.sea.w;
    vec2 u = p.xz - water.map.xy;
    vec2 x = u + water.sea.xy;
    bool mapped = inside_map(u);
    // (in a cave, the water lit by the light there, not the sky's: 0 off the map)
    cave_now = mapped ? cave_at(u) : 0.0;
    vec4 a = load_a(ivec2(floor(u)));
    vec4 b = load_b(ivec2(floor(u)));
    float level = a.x - water.map.z;
    float under = water.look.x;
    vec3 color = seen;
    bool drawn = false;
    // (what is behind a fall where it frays, shown in its place: the rock's, hazed as the rock is)
    bool beside = false;

    if (sky) {
        // (only the mist)
    } else if (under > 0.0) {
        // under the water: its surface's underside, and the light on the bed
        if (!look_on()) {
            discard;
        }
        float fade = smoothstep(0.0, 0.3, under);
        float day = day_here();
        float cover = clamp(water.look.z, 0.0, 1.0);
        float light = mix(0.04, 1.0, day) * (1.0 - 0.45 * cover);
        vec3 tint = mapped ? smooth_c(u).rgb : water.tint.rgb;
        float murk = clamp((max(tint.r, tint.g) - tint.b) / max(tint.b, 0.05) * 2.5 + 0.25, 0.0, 1.0);
        vec3 deep = mix(vec3(0.03, 0.13, 0.2), vec3(0.07, 0.08, 0.03), murk) * light;
        if (abs(p.y - under) < 0.15 && facing.y < -0.5) {
            // the surface from under it: the waves' underside; the sky through it inside the window straight up
            // (Snell's), beyond it the depths mirrored; foam on it dark against the sky, the light rippling on it
            // (not read texel by texel from below: the window's rim would break into blocks)
            float smooth_print = max(footprint, 0.072);
            vec2 slope = ripple_slope(x, smooth_print, 0.5 + 1.2 * water.wind.z);
            float foam = 0.0;
            if (mapped && water.more.y > 0.5) {
                Here here = here_at(u);
                Surface s = surface_at(u, here, footprint);
                vec3 n = still_normal(u, here, s, smooth_print).xyz;
                slope = vec2(-n.x, -n.z) / max(n.y, 0.2);
                foam = s.foam;
            } else {
                vec2 sea = wind_sea();
                WindWaves w = wind_waves(x, sea.x, sea.y, footprint);
                slope += w.slope;
                foam = w.foam;
            }
            vec3 n = normalize(vec3(-slope.x, 1.0, -slope.y));
            vec3 up = from_eye(p);
            vec3 out_ = refract(up, -n, 1.33);
            vec3 c = deep * 1.3;
            if (dot(out_, out_) > 0.0) {
                float f = 0.02 + 0.98 * pow(1.0 - clamp(dot(up, n), 0.0, 1.0), 5.0);
                vec3 window = sky_model(out_) * sky_gain() * (1.0 - f) * 1.1;
                c = mix(c, window, smoothstep(0.0, 0.25, out_.y));
            }
            c *= 0.85 + 0.35 * caustics(x * 0.8);
            float foam_seen = foam_texel(floor(x * 16.0), foam) * (1.0 - smoothstep(0.045, 0.11, footprint)) + foam_cover(x, foam, footprint) * smoothstep(0.045, 0.11, footprint);
            c = mix(c, vec3(0.72, 0.78, 0.8) * light * 0.8, clamp(foam_seen, 0.0, 1.0) * 0.85);
            // (the water's own fog over it, as far off as it is: the game's, as its picture has it there)
            c = mix(c, seen, smoothstep(0.0, 1.0, 1.0 - exp(-length(p) / 28.0)));
            color = mix(seen, c, fade);
            drawn = true;
        } else if (p.y < under - 0.1 && facing.y > 0.5 && day > 0.01) {
            // the bed, light lines playing on it, fading with depth and distance
            float lines = caustics(x) * day * (1.0 - 0.8 * cover) * exp(-(under - p.y) * 0.12) * exp(-length(p) / 30.0);
            color = seen * (1.0 + 0.9 * lines * fade * (1.0 - murk));
            drawn = true;
        }
    } else {
        // what the map has here: water (still or running) whose surface is this pixel's, or a block of it under
        float kind = b.w;
        bool is_running = abs(kind - RUNNING) < 0.5;
        bool wet = mapped && (is_running || abs(kind - STILL) < 0.5 || abs(kind - GUESSED) < 0.1);
        // (up to a block's top: the game raises a corner of water to it where water stands over a neighbour, a fall's
        // foot in its pool; not so high as a lily pad lying on it)
        bool in_water = wet && p.y < level + 0.117 && p.y > level - 1.0;
        // a face of water standing up: a fall, or a step in a stream (the column behind it holding water above here)
        float face_of = -1.0;
        float below = 0.0;
        float edge = 0.0;
        // (how far in from the nearest edge the water doesn't go on past, blocks along the face, and which way it is)
        float open = 9.0;
        float open_way = 0.0;
        vec2 column = vec2(0.0);
        // (the way the fall pours: to the lowest water beside its column; and how far back from its front a point on
        // a side of it is, 0 at the front, 1 at the back)
        vec2 down = vec2(0.0);
        float back = 0.0;
        // (on a fall's side, its own way, whatever the neighbouring pixels say at its outline)
        if (look_on() && mapped && facing.y < 0.9) {
            vec4 snapped = fall_facing(p);
            if (snapped.w > 0.5) {
                facing = snapped.xyz;
            }
        }
        if (abs(facing.y) < 0.35 && look_on()) {
            vec2 behind = p.xz - facing.xz * 0.05 - water.map.xy;
            // (at a fall's corner the point is on two of its faces at once: its column the one either way along)
            if (load_d(ivec2(floor(behind))).y < 0.9) {
                vec2 tangent = vec2(-facing.z, facing.x) * 0.06;
                if (load_d(ivec2(floor(behind + tangent))).y > 0.9) {
                    behind += tangent;
                } else if (load_d(ivec2(floor(behind - tangent))).y > 0.9) {
                    behind -= tangent;
                }
            }
            if (inside_map(behind)) {
                ivec2 cell = ivec2(floor(behind));
                vec4 ka = load_a(cell);
                float kb = load_b(cell).w;
                bool wet_behind = abs(kb - STILL) < 0.5 || abs(kb - RUNNING) < 0.5;
                // (right up to its top, where the game raises the column's corners a little over the water behind;
                // and no lower than its bed: a cave's walls under a river are rock, not a fall down from it)
                float top_behind = ka.x - water.map.z;
                if (wet_behind && top_behind > p.y - 0.12 && p.y > top_behind - ka.z - 0.1 && (ka.z >= 1.5 || top_behind > p.y + 0.1)) {
                    // (how much it falls: a column of water standing several blocks, not a step one block high)
                    face_of = smoothstep(1.5, 4.0, ka.z);
                    column = vec2(cell);
                    // (a fall's own: its lip's at its lip, its foot's a block and a half under it and on down: down a
                    // shaft into a cave the game lights it with the shaft's full sky light, the cave round it dark)
                    vec2 caves = cave_of(cell);
                    cave_now = mix(caves.x, caves.y, smoothstep(0.0, 1.5, ka.x - water.map.z - p.y));
                    cave_light_now = -1.0;
                    float low = 1.0e9;
                    for (int r = 0; r < 4; r++) {
                        ivec2 way = r < 2 ? ivec2(r == 1 ? 1 : -1, 0) : ivec2(0, r == 3 ? 1 : -1);
                        vec4 na = load_a(cell + way);
                        float nk = load_b(cell + way).w;
                        if ((abs(nk - STILL) < 0.5 || abs(nk - RUNNING) < 0.5) && na.x < low && na.x < ka.x - 0.9) {
                            low = na.x;
                            down = vec2(way);
                        }
                    }
                    back = 0.5 - dot(behind - (vec2(cell) + 0.5), down);
                    below = max(ka.x - water.map.z - p.y, 0.0);
                    // (its edges: either way along the face, where the column beside holds no water at this height)
                    vec2 along_ = vec2(-facing.z, facing.x);
                    ivec2 step_ = ivec2(round(along_ / max(abs(along_.x), abs(along_.y))));
                    float q = dot(behind - (vec2(cell) + 0.5), vec2(step_));
                    for (int e = -1; e <= 1; e += 2) {
                        vec4 n = load_a(cell + step_ * e);
                        float nb = load_b(cell + step_ * e).w;
                        bool holds = (abs(nb - STILL) < 0.5 || abs(nb - RUNNING) < 0.5) && n.x - water.map.z > p.y && n.x - water.map.z - n.z < p.y;
                        if (!holds) {
                            edge = max(edge, 1.0 - smoothstep(0.0, 0.4, 0.5 - q * float(e)));
                            if (0.5 - q * float(e) < open) {
                                open = 0.5 - q * float(e);
                                open_way = float(e);
                            }
                        }
                    }
                }
            }
        }
        // (a fall is a sheet poured off the front of its lip, not a block: seen from the side only a thin edge of
        // water at the front, wavering; seen from the front narrower than its block, a ribbon, frayed away at its open
        // edges in long ragged lobes carried down with the water, so its sides are never a box's; whole at the lip,
        // where it pours over, and fraying the more the further it has fallen)
        bool frayed = false;
        float poured = smoothstep(0.0, 0.6, face_of) * mix(0.3, 1.0, smoothstep(0.0, 1.2, below));
        float speed = 2.0 + 0.8 * sqrt(19.6 * below);
        float yy = p.y + water.map.z;
        bool sheet_side = face_of >= 0.0 && dot(down, down) > 0.5 && abs(dot(facing.xz, down)) < 0.5;
        bool cut = false;
        if (sheet_side) {
            float seed = dot(column, vec2(1.7, 9.3)) + 11.0 + dot(facing.xz, vec2(3.1, 7.7));
            float thick = 0.1 + 0.16 * noise(vec2((yy + t * speed * 0.7) * 0.8, seed));
            cut = back > mix(1.0, thick, poured);
        } else if (face_of >= 0.0 && open < 0.5) {
            float seed = dot(column, vec2(1.7, 9.3)) + open_way * 5.3;
            float fray = 0.02 + 0.3 * noise(vec2((yy + t * speed * 0.8) * 0.55, seed)) + 0.1 * noise(vec2((yy + t * speed) * 1.6, seed + 3.1));
            fray = min(fray * poured * (1.0 + 0.4 * smoothstep(3.0, 12.0, below)), 0.36);
            cut = open < fray;
        }
        if (cut) {
            vec4 gap = behind_fall(uv, p, footprint);
            // (in a cave, not the game's own water past the ribbon: lit by a shaft's full sky light, it would stand
            // out against the cave as the fall did; toned as the cave's water is instead, `in_cave`)
            bool caved = cave_now > 0.004;
            if (gap.w > 0.5 && !(caved && game_water_seen(gap.rgb, smooth_c(u).rgb))) {
                color = gap.rgb;
                drawn = true;
                frayed = true;
                beside = true;
            } else if (caved && game_water_seen(seen, smooth_c(u).rgb)) {
                color = seen;
                drawn = true;
                frayed = true;
            }
        }
        if (frayed) {
            // (what is behind it, beside it)
        } else if (face_of >= 0.0) {
            color = fall_face(p, facing, uv, u, face_of, below, edge * face_of, footprint);
            drawn = true;
        } else if (facing.y > 0.55 || in_water || !mapped) {
            // (a top: by its slope, or wherever the map has water at this height, so no edge between blocks, no
            // flowing block's slope and no seam where two waters meet is left out; or past the map, where the far
            // map has the game's water at this height, or where nothing is known of it, the game's water's top)
            bool past = false;
            Far far_ = far_none();
            if (!mapped) {
                far_ = far_at(p);
                past = far_.known ? far_.water : ((past_map(p, mapped, false) && facing.y > 0.55) || past_map(p, mapped, true));
                if (past && far_.ask) {
                    past = game_water_seen(seen, far_.tint);
                }
            }
            if (in_water && is_running) {
                color = running_water(p, u, a, uv, footprint);
                drawn = true;
            } else if ((in_water && (!meshed(u) || p.y > level + 0.03)) || past) {
                color = still_water(p, u, uv, footprint, mapped, far_);
                drawn = true;
            }
        }
        // a pool or a stream in a cave under the land (not the map's water): the game's own, toned as the cave's water
        // is (`in_cave`)
        // (its top, or a side of it where it runs down a step: read in its own column, a hair behind a side)
        ivec2 pool_cell = ivec2(floor(u - (abs(facing.y) < 0.5 ? facing.xz * 0.05 : vec2(0.0))));
        float pool = cave_pool_of(pool_cell) - water.map.z;
        if (!drawn && mapped && look_on() && p.y > pool - 3.05 && p.y < pool + 1.02 && cave_water_seen(seen, smooth_c(u).rgb)) {
            cave_now = pool_cave_at(u, cave_pool_of(pool_cell));
            color = seen;
            drawn = cave_now > 0.004;
        }
        // water deep in a cave, under the land where the map has nothing of it (a lake, a river far down under the
        // rock), a block or more under the land's top: the game's own water, toned as the cave's water is. Its top, at
        // a height no block's top is (not a step of blue ice, a block of lapis); or a side of it, on a block's side
        // (not an amethyst's slanted crystals) and as deep a blue as the game's water (not ice's paler blue)
        if (!drawn && mapped && look_on()) {
            bool side = abs(facing.y) < 0.35;
            float roof = land_over(ivec2(floor(u - (side ? facing.xz * 0.05 : vec2(0.0))))) - water.map.z;
            float f = fract(p.y + water.look.w);
            float across = abs(facing.x) > abs(facing.z) ? fract(u.x) : fract(u.y);
            float hi = max(seen.r, max(seen.g, seen.b));
            float lo = min(seen.r, min(seen.g, seen.b));
            bool shaped = side ? (min(across, 1.0 - across) < 0.03 && hi - lo > 0.55 * hi) : (facing.y > 0.5 && f > 0.06 && f < 0.95);
            vec3 tint = smooth_c(u).rgb;
            if (dot(tint, tint) < 0.01) {
                tint = water.tint.rgb;
            }
            if (shaped && p.y < roof - 1.0 && cave_water_seen(seen, tint)) {
                cave_now = smoothstep(1.0, 2.5, roof - p.y);
                color = seen;
                drawn = cave_now > 0.004;
            }
        }
    }
    if (drawn && !beside) {
        if (cave_now > 0.004 && cave_light_now >= 0.0) {
            cave_light_now = pool_light(p, seen);
        }
        color = in_cave(color);
    }
    // (the mist hangs over the water and the fall; on the rock round it only faintly, never a halo)
    if (haze > 0.002) {
        float on = ((drawn && !beside) || sky) ? 1.0 : 0.3;
        color = mix(color, foam_light(seen) * 0.95, haze * on);
        drawn = true;
    }
    if (!drawn) {
        discard;
    }
    // (out by the game's last chunks, with Distant Horizons past them: the picture as drawn, to meet DH's water)
    if (!sky) {
        color = mix(color, seen, dh_fade(p));
    }
    fragColor = vec4(color, 1.0);
}

// Still water at `p` (the picture's `uv`), the moving surface's way but flat: its waves' light and foam (the map's,
// or past it the wind's on open water).
vec3 still_water(vec3 p, vec2 u, vec2 uv, float footprint, bool mapped, Far far_) {
    vec2 x = u + water.sea.xy;
    vec3 seen = picture(uv);
    bool waves = water.more.y > 0.5;
    vec3 n = vec3(0.0, 1.0, 0.0);
    float foam = 0.0;
    float spray = 0.0;
    float paw = 0.0;
    Body body = body_none();
    body.tint = water.tint.rgb;
    body.bed = 0.45;
    body.depth = 24.0;
    Here here = here_none();
    if (mapped) {
        here = here_at(u);
        vec4 c = smooth_c(u);
        body.tint = c.rgb;
        body.bed = c.w;
        body.depth = max(here.depth, 0.05);
        body = far_blend(p, u, body);
    } else {
        // (past the map: the far map's water, or where it has none, the map's on average, deep)
        body.tint = far_.tint;
        body.depth = far_.depth;
        body.bed = far_.bed;
    }
    if (waves && mapped) {
        Surface s = surface_at(u, here, footprint);
        vec4 tipped = still_normal(u, here, s, footprint);
        n = tipped.xyz;
        paw = tipped.w;
        foam = s.foam;
        spray = s.spray;
    } else if (waves) {
        vec2 sea = wind_sea();
        WindWaves w = wind_waves(x, sea.x, sea.y, footprint);
        paw = catspaw(x);
        vec2 slope = w.slope + ripple_slope(x, footprint, 0.35 + 1.2 * water.wind.z + 2.2 * paw);
        if (look_on()) {
            slope += rain_slope(x, footprint);
        }
        n = normalize(vec3(-slope.x, 1.0, -slope.y));
        foam = w.foam;
        spray = w.spray;
    } else {
        // (the waves off: only the light's shimmer, and the rain)
        vec2 slope = ripple_slope(x, footprint, 0.3 + 0.5 * water.wind.z) + rain_slope(x, footprint);
        n = normalize(vec3(-slope.x, 1.0, -slope.y));
    }
    body.paw = paw;
    body.white = 0.0;
    body.glint = 1.0;
    vec3 color;
    if (look_on()) {
        color = shade_water(p, n, uv, uv, body, footprint) * grain_at(p, uv, footprint);
    } else {
        color = water_light(seen, n, p);
    }
    // foam, as the moving surface has it: texel by texel near, the share it covers further off
    float fine = 1.0 - smoothstep(0.045, 0.11, footprint);
    vec2 texel = floor(x * 16.0);
    vec2 texel_foam = foam_texel_sea(texel, foam);
    float f = texel_foam.x * fine;
    float cover = foam_cover(x, foam, footprint) * (1.0 - fine) * (1.0 - 0.5 * smoothstep(0.3, 3.0, footprint));
    if (f > 0.0 || cover > 0.0) {
        float shade = 0.8 + 0.3 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) * (1.0 - cave_now) + 0.2;
        vec3 white = foam_light(seen) * clamp(shade, 0.6, 1.1);
        color = mix(f > 0.0 ? mix(color, white * f, fine * texel_foam.y) : color, white * 0.94, cover);
    }
    color = mix(color, foam_light(seen), clamp(spray, 0.0, 1.0) * 0.4);
    // (white water where a fall lands, churned)
    if (look_on() && mapped) {
        vec2 ch = churned(x, u, smooth_d(u).x, footprint);
        color = mix(color, foam_light(seen) * ch.y, ch.x);
    }
    return color;
}

// Running water at `p` (column entries `a`, the picture's `uv`): ripples carried by the current and drawn out along
// it, standing waves where it runs rough, the foot of a fall boiling; foam in lines along the banks, drawn out by the
// current, white water where it runs rough over a steep or narrow bed; with the look, slow water dark and mirroring,
// riffles bright, rapids white; a big river's features larger and its current plainer than a brook's. Everything
// read from where it is in the world and the current there, carried no further than the current takes it in a few
// seconds: as the map is made again round the player, the river's look goes on as it was.
// Java only, not look.wgsl's (James, RC1: the water looks better than Horizon's, but its flow should read more plainly):
// the current's lines twice as strong, and the foam along the banks 40 % fuller. Measured against
// Horizon's preview by RiverFlowGameTest and tools/RiverMeasure.java (java-wilds.md).
const float FLOW_LINES = 2.0;
const float FLOW_BANKS = 1.4;
// Java only (James, RC3: a brook by spawn, its banks foaming, showed no streaks at all): the current's fine lines, how
// pale at most (a brook's; a big river's half that), over the broad bands above.
const float FINE_LINES = 0.5;

vec3 running_water(vec3 p, vec2 u, vec4 a, vec2 uv, float footprint) {
    // (its running let in over a stretch, from 38 blocks off to 28: the current is known only round the player, out to
    // about 40, and a river first heard there would otherwise start running all at once as you walk toward it)
    float shown_run = 1.0 - smoothstep(28.0, 38.0, length(p.xz));
    vec4 run_heard = running_at(u);
    vec4 run = vec4(run_heard.xyz * shown_run, run_heard.w);
    float t = water.sea.w;
    vec2 x = u + water.sea.xy;
    vec4 fall = water.fall;
    float near_ = fall.w > 0.0 ? fall.w * (1.0 - smoothstep(water.more.x * 0.4, water.more.x + 2.0, length(p.xz - fall.xz))) : 0.0;
    vec4 round_about = smooth_a(u);
    float size = river_size(max(a.w, round_about.w));
    float speed = length(run.xy);
    float fast = smoothstep(0.15, 1.6, speed);
    vec2 dir = along(run.xy);
    // (its detail let go only as it gets finer than the pixels: not by how far off it is, which would change as you
    // walk)
    float far_ = 1.0 - smoothstep(0.6, 2.0, footprint);
    // the light, tipped by the ripples
    float e = 0.06;
    float h = river_height(x, run, size, near_, footprint);
    float hx = river_height(x + vec2(e, 0.0), run, size, near_, footprint);
    float hz = river_height(x + vec2(0.0, e), run, size, near_, footprint);
    vec2 slope = vec2(hx - h, hz - h) / e * far_;
    if (look_on()) {
        slope += rain_slope(x, footprint) * 0.6;
    }
    vec3 n = normalize(vec3(-slope.x, 1.0, -slope.y));
    // (what is under the water seen a little out of place through it, where that is water still)
    vec3 base = picture(uv);
    vec2 bent = uv + slope * vec2(0.004, -0.004);
    vec3 under = seen_at(bent);
    if (abs(under.y - p.y) < 0.15 && abs(load_b(ivec2(floor(under.xz - water.map.xy))).w - RUNNING) < 0.5) {
        base = picture(bent);
    }
    // the current's streaks: long, carried by it, a big river's longer and wider apart; what the lines on it and its
    // white water follow
    Carried c = carried(x, run.xy, 3.0, 11.0);
    float runs = smoothstep(0.04, 0.7, speed);
    float lines = 0.5;
    // the current's fine lines: thin and pale, where its pattern drawn out along it crosses its middle (so they are
    // lines along the current whatever its contrast), carried by it, a few to a brook's width; let go as they get
    // finer than the pixels, where the broad bands carry it
    float fine_lines = 0.0;
    if (runs > 0.0) {
        float scale = mix(0.5, 0.25, size);
        float fine_scale = mix(0.75, 0.35, size);
        // (the two copies cross-faded keeping the pattern's contrast: by the root of their weights' squares, not
        // their sum, or half way through the fade it would be flat, and the streaks fade out and in, Java RC3)
        float weights = max(sqrt(c.w[0] * c.w[0] + c.w[1] * c.w[1]), 0.001);
        lines = 0.0;
        for (int k = 0; k < 2; k++) {
            lines += c.w[k] * (noise_along(c.at[k] * scale, dir, 3.0 + 6.0 * runs, false) - 0.5);
            float m = noise_along(c.at[k] * fine_scale + vec2(5.3, 1.7), dir, 2.5 + 3.5 * runs, false);
            fine_lines += c.w[k] * smoothstep(0.72, 0.96, 1.0 - abs(2.0 * m - 1.0));
        }
        lines = clamp(0.5 + lines / weights, 0.0, 1.0);
        fine_lines = min(fine_lines / weights, 1.0) * runs * (1.0 - smoothstep(0.05, 0.22, footprint));
    }
    float streak = smoothstep(0.3, 0.75, lines);
    // foam: lines along both banks (the shore's distance, read smoothly), broken and carried by the current; white
    // water where it runs rough, the more where the bed is narrow, in streaks down the current; the foot of a fall; a
    // few flecks on slow water. Never the most of it, even running fast: broken, see-through at its edges.
    float s = round_about.y;
    float bank = smoothstep(0.12, 0.35, s) * (1.0 - smoothstep(0.7, 1.4 + 1.6 * size, s));
    float rapids = smoothstep(0.55, 1.0, run.z);
    float rough = smoothstep(0.1, 0.9, run.z);
    float narrow = 1.0 - smoothstep(3.0, 12.0, max(a.w, 1.0));
    float clumps = 0.0;
    for (int k = 0; k < 2; k++) {
        clumps += c.w[k] * noise_along(c.at[k] * vec2(0.45), dir, 1.0 + 2.5 * fast, false);
    }
    clumps = smoothstep(0.35, 0.75, clumps);
    float white_water = (rough * (0.14 + 0.26 * narrow) * (0.5 + 0.8 * clumps) + rapids * (0.1 + 0.3 * clumps)) * (0.55 + 0.75 * streak);
    float amount = min(0.03 * (1.0 - fast) + bank * (0.4 + 0.2 * fast) * (0.8 + 0.4 * clumps) * FLOW_BANKS + white_water, 0.5);
    // (a fall's lip: the water smooth and quick as it goes over, no foam lying on it; where a fall lands, churned
    // white, drawn below, not foam's clumps)
    vec4 falling = smooth_d(u);
    amount *= 1.0 - 0.85 * falling.y;
    amount *= 1.0 - smoothstep(0.2, 0.6, falling.x);
    amount += near_ * (0.12 + 0.2 * noise(x * 0.9 + vec2(t * 0.4, -t * 0.3)));
    vec3 color;
    if (look_on()) {
        Body body = body_none();
        vec4 tint = smooth_c(u);
        body.tint = tint.rgb;
        body.bed = tint.w;
        body.depth = max(a.z, 0.1);
        body = far_blend(p, u, body);
        // (shallow water running fast and rough: brighter, aerated, a little white showing through it in streaks)
        float shallow = 1.0 - smoothstep(0.6, 2.5, a.z);
        body.white = min(rough * (0.08 + 0.16 * shallow + 0.08 * narrow) * (0.5 + 0.5 * clumps) + rapids * 0.06, 0.24) * (0.3 + 0.9 * streak) + near_ * 0.35;
        body.paw = 0.0;
        // (slow water a mirror, its glitter whole; fast water's broken)
        body.glint = mix(0.9, 0.35, fast) * (1.0 - 0.7 * near_);
        // (the game's own texture's grain only on slow water: on running water it stands still under the current,
        // a lake's)
        color = shade_water(p, n, uv, uv, body, footprint) * mix(grain_at(p, uv, footprint), 1.0, 0.8 * fast);
    } else {
        color = water_light(base, n, p);
    }
    // the current's lines: paler water along the streaks and darker between, plain from the bank however far off its
    // ripples are finer than the pixels, so the water reads as running, not lying still
    if (look_on() && runs > 0.0) {
        float paler = smoothstep(0.5, 0.8, lines) * runs * (0.17 + 0.1 * size) * (1.0 - 0.6 * rapids) * FLOW_LINES;
        float darker = (1.0 - smoothstep(0.2, 0.45, lines)) * runs * 0.16 * FLOW_LINES;
        color = mix(color, foam_light(base) * 0.85, paler) * (1.0 - darker);
        color = mix(color, foam_light(base) * 0.9, fine_lines * FINE_LINES * (1.0 - 0.5 * size) * (1.0 - 0.6 * rapids));
    }
    // (texel by texel while a texel is a pixel or more, thin at a clump's rim; further off, the share of the water it
    // covers; drawn out along the current, the more the faster it runs, and longest along the banks)
    float fine = 1.0 - smoothstep(0.045, 0.11, footprint);
    float stretch = 1.4 + 2.2 * fast + 4.0 * bank * (0.4 + fast) + 1.5 * rapids * (1.0 - near_);
    float foam = 0.0;
    float cover = 0.0;
    for (int k = 0; k < 2; k++) {
        float w = smoothstep(0.0, 0.35, c.w[k]);
        if (fine > 0.0 && amount * w > 0.003) {
            vec2 d = foam_depth(floor(c.at[k] * 16.0), min(amount, 1.0) * w, dir, stretch);
            foam = max(foam, smoothstep(0.0, 0.08, d.x) * (0.75 + 0.22 * smoothstep(0.08, 0.25, d.x)));
        }
        cover += c.w[k] * foam_cover(c.at[k], min(amount, 1.0) * 0.85, footprint);
    }
    foam *= fine;
    cover = min(cover, 0.5) * (1.0 - fine) * (0.6 + 0.5 * streak);
    if (foam > 0.0 || cover > 0.0) {
        float shade = 1.0 + 0.6 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) * (1.0 - cave_now);
        vec3 white = foam_light(base) * clamp(shade, 0.6, 1.1);
        color = mix(mix(color, white, foam), white * 0.94, cover);
    }
    if (look_on()) {
        vec2 ch = churned(x, u, max(falling.x, near_ * 0.8), footprint);
        color = mix(color, foam_light(base) * ch.y, ch.x);
    }
    return color;
}
