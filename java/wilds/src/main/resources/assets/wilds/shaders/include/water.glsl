// Put before sea.glsl (after common.glsl): the water's map (water.rs) and what moves it. (data/water.wgsl)
//
// Ported line for line. GLSL wants a function declared before it is called, and the WGSL calls some before it
// defines them: those are declared at the top (the prototypes below), so the order stays the WGSL's.
uniform sampler2D WaterASampler;
uniform sampler2D WaterBSampler;
layout(std140) uniform WildsWater {
    // xy: the map's corner (x, z) from the camera; z: the camera's height; w: the map's side, in columns
    vec4 map;
    // xy: the way the wind blows (x, z); z: how hard, 0 to 1; w: the storm, 0 to 1
    vec4 wind;
    // xy: the map's corner, wrapped (for noise that keeps its place as the map moves); z: how strongly the sea's
    // swell comes in (0 to 1); w: seconds
    vec4 sea;
    // xyz: the foot of the nearest fall from the camera; w: how hard it falls (0 none); its pool's radius in more.x
    vec4 fall;
    // x: the fall's pool's radius; y: 1 when the moving surface is drawn; z: daylight; w: 1 when the water's look
    // is on
    vec4 more;
    // x: how far under the water's surface the camera is (0 over it); y: the rain, 0 to 1; z: the cloud cover, 0
    // clear to 1 overcast; w: the camera's height past the block it is in (for the game's water's top, 8/9 up a block)
    vec4 look;
    // rgb: the map's water's tint on average (for water past it); w: the level of its still water from the camera,
    // or far below
    vec4 tint;
    // the far map (water.rs `FarMap`): xy its corner (x, z) from the camera; z blocks to a cell; w cells across (0:
    // none)
    vec4 far;
    // rgb: deep in a cave, its biome's water colour (render.rs `Frame::cave_tint`); w: 1 then, else 0
    vec4 cave;
} water;
// the water's tint (the biome's) and how light its bed is (0 mud to 1 sand), each column's (water.rs `c`)
uniform sampler2D WaterCSampler;
// the water out to the render distance, coarsely (water.rs `FarMap`): surface y, depth, tint packed, drop * 256 +
// kind * 16 + bed
uniform sampler2D WaterFarSampler;
// the falls (water.rs `d`): how churned the water is where one lands, whether a column is a fall's lip, the drop
uniform sampler2D WaterDSampler;
// (`tally`, what the passes saw on Horizon (seen.wgsl), is not ported: the Java port has no `/wilds waves status`
// counts from the GPU)

const float TAU = 6.2831853;
const float STILL = 1.0;
const float RUNNING = 2.0;
const float SOFT = 3.0;
const float HARD = 4.0;
// (a column nothing was read of, taken for the open sea: still water, drawn only over the game's own; water.rs)
const float GUESSED = 1.25;

// (declared ahead: the WGSL calls these before it defines them)
float luma(vec3 c);
bool inside_map(vec2 u);
vec3 picture(vec2 uv);
bool on_picture(vec4 s);
float hash(vec2 p);
float noise(vec2 p);
float shown(float size, float footprint);
float gale();
vec2 wind_dir();
vec3 from_eye(vec3 p);

vec4 load_a(ivec2 t) {
    int side = int(water.map.w);
    return texelFetch(WaterASampler, clamp(t, ivec2(0), ivec2(side - 1)), 0);
}
vec4 load_b(ivec2 t) {
    int side = int(water.map.w);
    return texelFetch(WaterBSampler, clamp(t, ivec2(0), ivec2(side - 1)), 0);
}
// Between the columns' middles, at `u` (columns from the map's corner).
vec4 smooth_a(vec2 u) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    vec2 f = p - floor(p);
    vec4 a = mix(load_a(i), load_a(i + ivec2(1, 0)), f.x);
    vec4 b = mix(load_a(i + ivec2(0, 1)), load_a(i + ivec2(1, 1)), f.x);
    return mix(a, b, f.y);
}
vec4 smooth_b(vec2 u) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    vec2 f = p - floor(p);
    vec4 a = mix(load_b(i), load_b(i + ivec2(1, 0)), f.x);
    vec4 b = mix(load_b(i + ivec2(0, 1)), load_b(i + ivec2(1, 1)), f.x);
    return mix(a, b, f.y);
}
vec4 load_c(ivec2 t) {
    int side = int(water.map.w);
    return texelFetch(WaterCSampler, clamp(t, ivec2(0), ivec2(side - 1)), 0);
}
vec4 smooth_c(vec2 u) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    vec2 f = p - floor(p);
    vec4 a = mix(load_c(i), load_c(i + ivec2(1, 0)), f.x);
    vec4 b = mix(load_c(i + ivec2(0, 1)), load_c(i + ivec2(1, 1)), f.x);
    return mix(a, b, f.y);
}
vec4 load_d(ivec2 t) {
    int side = int(water.map.w);
    return texelFetch(WaterDSampler, clamp(t, ivec2(0), ivec2(side - 1)), 0);
}
// How far in under the land the water in column `t` is, 0 under the open sky to 1 in a cave (`WaterMap::d`'s
// fourth, water.rs's `caves`): at its top, and at its foot (a block over its bed) where it stands deep.
vec2 cave_of(ivec2 t) {
    float all_ = max(load_d(t).w, 0.0);
    float v = all_ - 1024.0 * floor(all_ / 1024.0 + 0.0001);
    float foot = floor(v / 32.0 + 0.001);
    return vec2(v - 32.0 * foot, foot) / 31.0;
}
// The y of the block of water in a cave under the land at column `t` (a pool or a stream under the rock, which the
// map doesn't take for its water: `WaterMap::d`'s fourth over 1024, water.rs's `caves`); below -1000 where none.
float cave_pool_of(ivec2 t) {
    float pool = floor(max(load_d(t).w, 0.0) / 1024.0 + 0.0001);
    return (pool > 0.5 && pool < 511.5) ? pool - 128.0 : -1.0e4;
}
// The y (the world's) under which column `t` is under the land: its ground's top (`cave::pack_ground`), a cave's
// pool's block, or the map's water's bed; far over everything where nothing is known of it.
float land_over(ivec2 t) {
    float n = floor(max(load_d(t).w, 0.0) / 1024.0 + 0.0001);
    if (n > 511.5) {
        return n - 640.0;
    }
    if (n > 0.5) {
        return n - 128.0;
    }
    float kind = load_b(t).w;
    if (abs(kind - STILL) < 0.5 || abs(kind - RUNNING) < 0.5) {
        vec4 a = load_a(t);
        return a.x - a.z;
    }
    return 1.0e4;
}
// Its top's, between the columns' middles at `u`.
float cave_at(vec2 u) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    vec2 f = p - floor(p);
    float a = mix(cave_of(i).x, cave_of(i + ivec2(1, 0)).x, f.x);
    float b = mix(cave_of(i + ivec2(0, 1)).x, cave_of(i + ivec2(1, 1)).x, f.x);
    return mix(a, b, f.y);
}

// The water this pixel is of: how far in a cave it is (`cave_at`), and the game's own water as the picture has it
// there, lit by whatever light is there (the sky's down a shaft, a torch's, lava's). Set by each pass's pixels; 0
// (the open sky) elsewhere, and then the water looks just as it does without it.
float cave_now = 0.0;
// Distant Horizons' far water (water_look's WILDS_FAR pass): past the game's own depth, so the sky it mirrors is never
// looked for along the game's depth
bool far_now = false;
vec3 cave_seen_now = vec3(0.0);
// (and where it is, from the camera: for the rock round it, `rock_round`)
vec3 cave_at_now = vec3(0.0);
// How bright it is to be in a cave, where the game's own light on it says (flat water, which the game lights with the
// light there); below 0 by the rock round it (a fall down a shaft, which the game lights with the shaft's sky light).
float cave_light_now = -1.0;
// How far in a cave a pool's water under the land is at `u`, eased between its columns' middles (each column's own is
// how much of the sky it sees: under a shaft open to the sky 0, under the rock round it 1), counting only columns of
// the same pool (its block's y `pool_y`): the land round it is no part of it, and would fade its edge toward the open
// sky. (RC2, an oasis cave's pool partly under a shaft: each column's own, unblended, toned the pool block by block,
// pale and dark patches on the block grid.)
float pool_cave_at(vec2 u, float pool_y) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    vec2 f = smoothstep(vec2(0.0), vec2(1.0), p - floor(p));
    float sum = 0.0;
    float weight = 0.0;
    for (int k = 0; k < 4; k++) {
        ivec2 c = i + ivec2(k & 1, k >> 1);
        float w = ((k & 1) == 1 ? f.x : 1.0 - f.x) * ((k >> 1) == 1 ? f.y : 1.0 - f.y);
        if (abs(cave_pool_of(c) - pool_y) < 0.5) {
            sum += w * cave_of(c).x;
            weight += w;
        }
    }
    return weight > 0.001 ? sum / weight : cave_of(ivec2(floor(u))).x;
}
// The day's light as the water here has it: none of it in a cave, where the light is the picture's.
float day_here() {
    return clamp(water.more.z, 0.0, 1.0) * (1.0 - cave_now);
}
// What water in a cave mirrors in place of the sky: the rock round it, lit as the water is.
vec3 cave_rock() {
    return vec3(0.9, 0.95, 1.0) * luma(cave_seen_now) * 1.4;
}
// Whether `q` (from the camera) is in water the map has: under a column's surface, no deeper than its water.
bool mapped_water_at(vec3 q) {
    vec2 u = q.xz - water.map.xy;
    if (!inside_map(u)) {
        return false;
    }
    ivec2 cell = ivec2(floor(u));
    float kind = load_b(cell).w;
    vec4 a = load_a(cell);
    float top = a.x - water.map.z;
    float pool = cave_pool_of(cell) - water.map.z;
    return ((abs(kind - STILL) < 0.5 || abs(kind - RUNNING) < 0.5) && q.y < top + 0.2 && q.y > top - a.z - 0.1)
        || (q.y > pool - 0.1 && q.y < pool + 1.1);
}

// How bright a pool's still water round `p` (from the camera, on its surface) is, as the picture has it: the mean of
// its own light (`seen`) and that of sixteen points on its surface round it, eight a block or so off and eight three,
// where the picture shows that water (the map's there, whatever its bed makes of the game's colour; else water of its
// colour), not something nearer in front of it. So a cave pool's light runs smoothly across its bed's blocks (pale
// sandstone beside dark mud, which the game's clear water shows block by block) and isn't each pixel's own alone.
// (RC2, an oasis cave's pool.)
float pool_light(vec3 p, vec3 seen) {
    float sum = luma(seen) * 2.0;
    float n = 2.0;
    for (int i = 0; i < 16; i++) {
        float a = float(i) * 0.7854 + (i < 8 ? 0.39 : 0.0);
        float r = i >= 8 ? 3.0 : ((i % 2 == 0) ? 0.9 : 1.6);
        vec3 q = p + vec3(cos(a) * r, 0.0, sin(a) * r);
        vec4 s = project(q);
        if (!on_picture(s) || depth_at(s.xy) <= 0.0 || length(seen_at(s.xy)) < length(q) - 0.3) {
            continue;
        }
        vec3 c = picture(s.xy);
        if (!mapped_water_at(q) && dot(normalize(c + vec3(0.001)), normalize(seen + vec3(0.001))) < 0.97) {
            continue;
        }
        sum += luma(c);
        n += 1.0;
    }
    return sum / n;
}

// How bright the rock round the water at `p` (from the camera) is, as the picture has it, lit as it is there: the
// mean of a few points a block or two to either side of it, above and below, that aren't water (the map's, or the
// game's own blue); where all of them are, the game's water's own light, dimmed.
float rock_round(vec3 p, vec3 seen) {
    vec3 toward = normalize(p);
    vec3 side = normalize(vec3(-toward.z, 0.0, toward.x) + vec3(0.0001, 0.0, 0.0));
    vec3 up = vec3(0.0, 1.0, 0.0);
    vec3 ways[8] = vec3[8](side * 1.3, -side * 1.3, side * 2.3, -side * 2.3, up * 1.5 + side * 0.7,
        up * 1.5 - side * 0.7, -up * 1.3 + side * 0.9, -up * 1.3 - side * 0.9);
    float sum = 0.0;
    float n = 0.0;
    for (int i = 0; i < 8; i++) {
        vec4 s = project(p + ways[i]);
        if (!on_picture(s) || depth_at(s.xy) <= 0.0) {
            continue;
        }
        vec3 c = picture(s.xy);
        if (mapped_water_at(seen_at(s.xy)) || dot(normalize(c + vec3(0.001)), normalize(water.tint.rgb + vec3(0.001))) > 0.94) {
            continue;
        }
        sum += luma(c);
        n += 1.0;
    }
    return n > 0.5 ? sum / max(n, 1.0) : luma(seen) * 0.6;
}

// Water in a cave: the game's own colour for it (the biome's: a crystal cave's lavender, a copper cave's verdigris),
// calmer, its hue kept and its saturation lowered (still water, never the cave's stone), its streaks and glints kept
// as the look has them over the game's water, softly; flat water (a pool) as bright as the game's own light on it and
// round it says (`cave_light_now`, `pool_light`), a fall as the rock round it (the game lights it with a
// shaft's full sky light, which stands out against the dark cave round it; and the rock read pixel by pixel would
// speckle a pool's surface with the rock's grain).
// (RC2, an oasis cave's pool: lit pixel by pixel, a third over the game's light and at 0.43 of its saturation, the
// pool was its bed's blocks in grey, pale sandstone near white beside dark mud; now it keeps more of the water's
// colour, no brighter than the game's light, that light the surface's round about, not one pixel's)
vec3 in_cave(vec3 c) {
    if (cave_now <= 0.004) {
        return c;
    }
    bool pool = cave_light_now >= 0.0;
    float rock = pool ? cave_light_now : rock_round(cave_at_now, cave_seen_now);
    float pattern = pool ? clamp(luma(c) / max(luma(cave_seen_now), 0.004), 0.85, 1.15)
        : clamp(luma(c) / max(luma(cave_seen_now), 0.004), 0.55, 1.5);
    // (the game's colour, each channel brought toward its brightest: the hue as it was, the saturation lowered;
    // then as bright as the light there)
    float top = max(cave_seen_now.r, max(cave_seen_now.g, cave_seen_now.b));
    vec3 calm = top - (top - cave_seen_now) * (pool ? 0.7 : 0.43);
    vec3 toned = calm / max(luma(calm), 0.004) * rock * (pool ? 1.0 : 1.1) * pattern;
    return mix(c, toned, cave_now);
}

vec4 smooth_d(vec2 u) {
    vec2 p = u - 0.5;
    ivec2 i = ivec2(floor(p));
    // (eased between the columns' middles, so the churn has no corners where they meet)
    vec2 f = smoothstep(vec2(0.0), vec2(1.0), p - floor(p));
    vec4 a = mix(load_d(i), load_d(i + ivec2(1, 0)), f.x);
    vec4 b = mix(load_d(i + ivec2(0, 1)), load_d(i + ivec2(1, 1)), f.x);
    return mix(a, b, f.y);
}

// White water where a fall lands (`churn` 0 to 1, water.rs `d`), at world columns `x` (the map's `u`): the water
// boiling, and white foam in broken streaks driven out from the plunge (down the churn's slope), thinning as it goes,
// a ring of disturbed, flecked water round its edge, and a fizz of bubbles texel by texel near; how white (0 to 1) and
// how bright its white is (about 1).
vec2 churned(vec2 x, vec2 u, float churn, float footprint) {
    if (churn <= 0.01) {
        return vec2(0.0, 1.0);
    }
    float t = water.sea.w;
    float boil = noise(x * 1.1 + vec2(t * 0.8, -t * 0.55)) * 0.6 + noise(x * 2.6 - vec2(t * 1.3, t * 0.45)) * 0.4;
    // (out from the plunge: down the churn's slope)
    float e = 0.6;
    vec2 slope = vec2(smooth_d(u + vec2(e, 0.0)).x - smooth_d(u - vec2(e, 0.0)).x, smooth_d(u + vec2(0.0, e)).x - smooth_d(u - vec2(0.0, e)).x);
    vec2 out_ = length(slope) > 0.004 ? -normalize(slope) : vec2(0.7071, 0.7071);
    // (streaks: the foam's pattern carried out along that way and drawn out along it, smeared over a block of its
    // way; in the world's own directions, so no whorls where the way turns)
    float streaks = 0.0;
    for (int k = 0; k < 2; k++) {
        float phase = fract(t / 1.3 + 0.5 * float(k));
        float w = 1.0 - abs(2.0 * phase - 1.0);
        vec2 xx = (x - out_ * (phase * 1.3 * 1.5)) * 1.7 + vec2(17.3, 5.1) * float(k);
        streaks += w * (noise(xx) + noise(xx + out_ * 0.6) + noise(xx - out_ * 0.6) + noise(xx + out_ * 1.2)) * 0.25;
    }
    float broken = smoothstep(0.32, 0.72, 0.7 * streaks + 0.4 * boil);
    float fizz = shown(0.12, footprint) * (hash(floor(x * 16.0) + vec2(floor(t * 6.0), 0.0)) - 0.5) * smoothstep(0.3, 0.7, churn);
    // (the ring past the white: the water still disturbed, flecked)
    float ring = smoothstep(0.03, 0.14, churn) * (1.0 - smoothstep(0.2, 0.45, churn));
    float flecks = smoothstep(0.66, 0.85, noise(x * 2.4 + out_ * t * 1.2)) * ring * 0.3;
    float white = clamp(churn * 1.3 * (0.35 + 0.72 * broken) + 0.12 * fizz + flecks - 0.05, 0.0, 0.94);
    return vec2(white, 0.86 + 0.16 * boil);
}

bool inside_map(vec2 u) {
    return all(greaterThanEqual(u, vec2(0.0))) && all(lessThan(u, vec2(water.map.w)));
}

// The far map's water about a point (from the camera): whether anything is known there, whether the game's water is
// at this height there, and the water's depth, tint and bed, blended over the cells of water about it.
struct Far {
    bool known;
    bool water;
    // (found where a cell can't tell the water from the land beside it at its height: by a far shore, where a cell
    // round it is dry, or at a stream's cells, at their level or down their drop, a stream being narrower than a
    // cell; the picture is asked which, look's `game_water_seen`)
    bool ask;
    float wet;
    float depth;
    vec3 tint;
    float bed;
};
Far far_none() {
    return Far(false, false, false, 0.0, 0.0, vec3(0.0), 0.0);
}
Far far_at(vec3 p) {
    Far out_ = far_none();
    out_.tint = water.tint.rgb;
    out_.depth = 24.0;
    out_.bed = 0.45;
    int side = int(water.far.w);
    if (side <= 0) {
        return out_;
    }
    vec2 q = (p.xz - water.far.xy) / water.far.z - 0.5;
    ivec2 i = ivec2(floor(q));
    vec2 f = q - floor(q);
    float known = 0.0;
    float wet = 0.0;
    float depth = 0.0;
    vec3 tint = vec3(0.0);
    float bed = 0.0;
    ivec2 offsets[4] = ivec2[4](ivec2(0, 0), ivec2(1, 0), ivec2(0, 1), ivec2(1, 1));
    // (a little more height allowed far off, where the depth holds it less exactly)
    float slack = 0.06 + 0.0005 * length(p);
    for (int c = 0; c < 4; c++) {
        ivec2 t = i + offsets[c];
        if (any(lessThan(t, ivec2(0))) || any(greaterThanEqual(t, ivec2(side)))) {
            continue;
        }
        vec4 v = texelFetch(WaterFarSampler, t, 0);
        uint packed_ = uint(v.w);
        float kind = float((packed_ >> 4u) & 15u);
        // (how far running water falls from here to its lowest neighbour: its surface lies anywhere between)
        float drop = float(packed_ >> 8u);
        float w = mix(1.0 - f.x, f.x, float(offsets[c].x)) * mix(1.0 - f.y, f.y, float(offsets[c].y)) + 0.0001;
        if (kind > 0.5) {
            known += w;
        }
        if (kind > 1.5) {
            float level = v.x - water.map.z;
            // (its surface here: a stream may step down a block within a cell)
            bool stream = abs(kind - RUNNING) < 0.5;
            if (p.y < level + slack && p.y > level - 1.0 - slack && !stream) {
                out_.water = true;
            } else if (p.y < level + slack && p.y > level - 1.0 - drop - slack) {
                out_.ask = true;
            }
            uint rgb = uint(v.z);
            wet += w;
            depth += v.y * w;
            tint += vec3(float((rgb >> 16u) & 255u), float((rgb >> 8u) & 255u), float(rgb & 255u)) / 255.0 * w;
            bed += float(packed_ & 15u) / 15.0 * w;
        }
    }
    out_.known = known > 0.0;
    out_.ask = (out_.ask && !out_.water) || (out_.water && wet < 0.999);
    out_.water = out_.water || out_.ask;
    out_.wet = wet;
    if (wet > 0.0) {
        out_.depth = depth / wet;
        out_.tint = tint / wet;
        out_.bed = bed / wet;
    }
    return out_;
}

float hash(vec2 p) {
    vec2 q = fract(p * vec2(0.1031, 0.1030));
    vec2 r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}
// Smooth noise, 0 to 1, a feature a unit apart. (Blended with a quintic, so its slope bends smoothly too: the
// waves' light is read from its slope, and a cubic blend shows the noise's lattice there as straight lines.)
float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = p - i;
    vec2 s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float a = hash(i);
    float b = hash(i + vec2(1.0, 0.0));
    float c = hash(i + vec2(0.0, 1.0));
    float d = hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// Smooth gradient noise, about 0 to 1, a feature a unit apart. For what the light is read from (a surface's slope):
// value noise's slope falls to nothing along every line of its lattice, and the light shows the lattice as lines.
float gnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = p - i;
    vec2 s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float ga = hash(i) * TAU;
    float gb = hash(i + vec2(1.0, 0.0)) * TAU;
    float gc = hash(i + vec2(0.0, 1.0)) * TAU;
    float gd = hash(i + vec2(1.0, 1.0)) * TAU;
    float a = dot(vec2(cos(ga), sin(ga)), f);
    float b = dot(vec2(cos(gb), sin(gb)), f - vec2(1.0, 0.0));
    float c = dot(vec2(cos(gc), sin(gc)), f - vec2(0.0, 1.0));
    float d = dot(vec2(cos(gd), sin(gd)), f - vec2(1.0, 1.0));
    return clamp(0.5 + 0.75 * mix(mix(a, b, s.x), mix(c, d, s.x), s.y), 0.0, 1.0);
}

// Noise (`noise`, or with `gradient` `gnoise`) drawn out `long_` times along `dir` (a unit vector), by averaging
// samples spread along it: a streak lies along the current (or the wind) wherever it turns, and the pattern keeps its
// place in the world. (Turning the world's coordinates to the current's way instead, about the far-off origin they're
// measured from, swept the whole pattern across the water at the smallest turn of the current, and a river's look
// started again whenever the current it was read with changed a little.)
float noise_along(vec2 p, vec2 dir, float long_, bool gradient) {
    if (long_ <= 1.05) {
        return gradient ? gnoise(p) : noise(p);
    }
    vec2 d = dir * (long_ - 1.0) * 0.5;
    float v = 0.0;
    float at_[4] = float[4](-1.0, -0.333, 0.333, 1.0);
    for (int i = 0; i < 4; i++) {
        vec2 q = p + d * at_[i];
        v += gradient ? gnoise(q) : noise(q);
    }
    // (an average of four is flatter than one: its contrast given back)
    return clamp(0.5 + (v * 0.25 - 0.5) * mix(1.0, 1.8, smoothstep(1.05, 2.5, long_)), 0.0, 1.0);
}

// What foam looks like at a texel of it (sixteen to a block, as the game's textures are): `amount` 0 to 1 of the
// texels show, in clumps a few texels across with ragged edges, the clumps' hearts the brightest, drawn out
// `stretch` times along `dir` (a unit vector: the way the water carries it). How far into a clump the texel lies
// (below 0 bare), and the amount as it is drawn. Even the thickest foam keeps a few holes in it.
vec2 foam_depth(vec2 texel, float amount_in, vec2 dir, float stretch) {
    // (in a gale, netted by veins and drawn into streaks down the wind: a lace over the darker water)
    float lacy = gale();
    float amount = min(amount_in, 0.78) * (1.0 - 0.3 * lacy);
    vec2 p = texel;
    float blobs = noise_along(p * 0.22, dir, stretch, false) * 0.62 + noise_along(p * 0.55 + 7.3, dir, stretch, false) * 0.25 + hash(texel) * 0.13;
    float clump = blobs;
    if (lacy > 0.0) {
        float vein = smoothstep(0.45, 0.9, 1.0 - abs(2.0 * noise_along(p * 0.06 + vec2(3.1, 8.7), dir, stretch, false) - 1.0));
        float streak = noise_along(p * 0.13 + vec2(1.3, 6.1), dir, 3.25 * stretch, false);
        clump = mix(blobs, vein * 0.45 + noise_along(p * 0.2, dir, stretch, false) * 0.32 + streak * 0.1 + hash(texel) * 0.13, lacy);
    }
    return vec2(clump - (1.0 - amount), amount);
}
// The same as a brightness: 0 bare, the heart of a clump white, its rim a little grey.
float foam_texel_along(vec2 texel, float amount_in, vec2 dir, float stretch) {
    if (amount_in <= 0.003) {
        return 0.0;
    }
    vec2 d = foam_depth(texel, amount_in, dir, stretch);
    if (d.x < 0.0) {
        return 0.0;
    }
    return d.x > 0.08 + 0.1 * (1.0 - d.y) ? 1.0 : 0.82;
}
float foam_texel(vec2 texel, float amount) {
    return foam_texel_along(texel, amount, vec2(1.0, 0.0), 1.0);
}
// The sea's foam at a texel: its brightness and how much of the water it hides. As `foam_texel`, but in a gale
// streaked down the wind and see-through: thin at a clump's rim, the water showing through it, thickest at its heart,
// and its edge breaking up into scattered bubbles rather than cut off.
vec2 foam_texel_sea(vec2 texel, float amount) {
    if (amount <= 0.003) {
        return vec2(0.0);
    }
    float lacy = gale();
    vec2 dir = lacy > 0.0 ? wind_dir() : vec2(1.0, 0.0);
    vec2 d = foam_depth(texel, amount, dir, 1.0 + 1.6 * lacy);
    if (d.x < 0.0) {
        if (lacy > 0.0 && d.x > -0.12 && hash(texel + vec2(11.3, 4.7)) > 0.6 + 2.5 * -d.x) {
            return vec2(1.0, 0.5 * lacy);
        }
        return vec2(0.0);
    }
    float bright = d.x > 0.08 + 0.1 * (1.0 - d.y) ? 1.0 : 0.82;
    float thick = smoothstep(0.0, 0.22, d.x);
    float hides = mix(1.0, (0.5 + 0.45 * thick) * (0.82 + 0.18 * hash(texel + vec2(5.9, 2.3))), lacy);
    return vec2(mix(bright, 1.0, lacy * 0.5), hides);
}
// Foam seen from far off, where its texels are smaller than a pixel: the share of the water it covers (about as
// `foam_texel` would cover it), broken up a little at the scale of a block while blocks are still a few pixels
// across. `x`: world columns (wrapped); `footprint`: blocks across a pixel.
float foam_cover(vec2 x, float amount, float footprint) {
    float share = smoothstep(0.12, 0.95, min(amount, 0.78)) * 0.9 * (1.0 - 0.2 * gale());
    // (broken up at every distance: finer patches near, coarser ones further off, never a flat sheet)
    float patches = mix(noise(x * 0.7), noise(x * 0.23 + vec2(3.7, 1.3)), smoothstep(0.25, 0.8, footprint));
    float broken = 0.5 + 0.9 * patches;
    return clamp(share * broken, 0.0, 0.85);
}

// How foam is lit: white in the day's light, dim at night, shaded where the picture under it is in shadow.
vec3 foam_light(vec3 under) {
    float day = day_here();
    float bright = dot(under, vec3(0.3, 0.6, 0.1));
    // (in a cave, only the light there: the picture's)
    float lit = clamp(mix(0.1, 0.72, day) * (1.0 - 0.7 * cave_now) + 1.1 * bright, 0.0, 1.0);
    return vec3(0.96, 0.98, 1.0) * lit;
}

// The sky's light as the water mirrors it, roughly: a pale blue by day, a deep one at night.
vec3 sky_light() {
    float day = clamp(water.more.z, 0.0, 1.0);
    return mix(mix(vec3(0.03, 0.04, 0.08), vec3(0.62, 0.74, 0.9), day), cave_rock(), cave_now);
}

// The light on water whose surface is tipped to `n`, seen from the camera at `p`, over `base` (the water's colour as
// the game drew it, flat): brighter where it faces the sun or mirrors more of the sky than flat water does, darker
// where it faces away, and the sun's glint.
vec3 water_light(vec3 base, vec3 n, vec3 p) {
    float day = day_here();
    vec3 v = -from_eye(p);
    vec3 sun = normalize(g.sun.xyz);
    vec3 up = vec3(0.0, 1.0, 0.0);
    float fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
    float flat_fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(up, v), 0.0, 1.0), 5.0);
    float diffuse = (max(dot(n, sun), 0.0) - max(sun.y, 0.0)) * 0.55 * day;
    vec3 c = base * (1.0 + diffuse) + sky_light() * (fresnel - flat_fresnel) * 0.7;
    float glint = pow(max(dot(reflect(-v, n), sun), 0.0), 220.0) * day * smoothstep(-0.02, 0.15, sun.y);
    c += vec3(1.0, 0.95, 0.85) * glint * 1.6;
    // (in a cave a wet glint off whatever light is there, from above)
    float wet = pow(max(dot(reflect(-v, n), up), 0.0), 60.0) * cave_now;
    c += cave_rock() * wet * 0.8;
    return max(c, vec3(0.0));
}

// ---- the water's look ---------------------------------------------------------------------------------------------
// (shared by the moving surface, water_sea, and the pass over every other water pixel, water_look: where one hands
// over to the other, both shade the water the same)

bool look_on() {
    return water.more.w > 0.5;
}
float luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}
// The way the picture's `uv` looks from the camera.
// (from two points along its ray, not from the camera: the point a depth of 0.5 lands on is a tenth of a block out,
// and the game's view bobbing moves the eye about as far off the camera, which would turn the way right round)
vec3 way_at(vec2 uv) {
    vec2 ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    vec4 near_ = g.inv_view_proj * vec4(ndc, ndc_z(0.5), 1.0);
    vec4 far_ = g.inv_view_proj * vec4(ndc, ndc_z(0.001), 1.0);
    return normalize(far_.xyz / far_.w - near_.xyz / near_.w);
}
// The way from the eye to `p` (a point from the camera).
vec3 from_eye(vec3 p) {
    return normalize(p - g.eye.xyz);
}
// What the picture has at `uv`.
vec3 picture(vec2 uv) {
    return textureLod(SceneSampler, tex_uv(clamp(uv, vec2(0.0), vec2(1.0))), 0.0).rgb;
}
bool on_picture(vec4 s) {
    return s.w > 0.0 && all(greaterThan(s.xy, vec2(0.0))) && all(lessThan(s.xy, vec2(1.0)));
}

// The sky the way `dir` (a unit vector) looks, roughly: a clear sky through the day, warm toward a low sun, deep blue
// at night, flat grey under cloud. (Its colour is the picture's own where the picture shows open sky: `sky_gain`.)
vec3 sky_model(vec3 dir) {
    float day = clamp(water.more.z, 0.0, 1.0);
    vec3 sun = normalize(g.sun.xyz);
    float up = clamp(dir.y, 0.0, 1.0);
    vec3 zenith = mix(vec3(0.01, 0.016, 0.04), vec3(0.25, 0.45, 0.86), day);
    vec3 horizon = mix(vec3(0.03, 0.04, 0.075), vec3(0.68, 0.79, 0.92), day);
    vec3 c = mix(horizon, zenith, pow(up, 0.55));
    float low = smoothstep(-0.18, 0.02, sun.y) * (1.0 - smoothstep(0.08, 0.42, sun.y));
    vec3 flat_dir = normalize(vec3(dir.x, 0.0, dir.z) + vec3(0.0001, 0.0, 0.0));
    vec3 flat_sun = normalize(vec3(sun.x, 0.0, sun.z) + vec3(0.0001, 0.0, 0.0));
    float toward = pow(max(dot(flat_dir, flat_sun), 0.0), 3.0);
    c = mix(c, vec3(1.0, 0.56, 0.32) * (0.35 + 0.65 * day), low * (0.25 + 0.75 * toward) * (1.0 - up) * 0.8);
    float cover = clamp(water.look.z, 0.0, 1.0);
    vec3 grey = vec3(0.56, 0.59, 0.63) * mix(0.05, 0.85, day);
    return mix(c, grey, cover * 0.85);
}
// The picture's open sky over the model's (so the sky the water mirrors is the one the game draws, Big Skies' or
// vanilla's): a few points along the picture's top, 1 where none of them is sky.
// Worked out once a frame, in the vertex shaders (`sky_gain_of_picture`), and handed on to the pixels as it is: the
// same for every pixel, and a dozen reads of the picture a pixel otherwise.
vec3 sky_gain_now = vec3(1.0);
vec3 sky_gain() {
    return sky_gain_now;
}
vec3 sky_gain_of_picture() {
    vec3 seen = vec3(0.0);
    vec3 model = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        vec2 uv = vec2(0.2 + 0.3 * float(i), 0.035);
        if (depth_at(uv) <= 0.0) {
            seen += picture(uv);
            model += sky_model(way_at(uv));
        }
    }
    if (luma(model) < 0.0001) {
        return vec3(1.0);
    }
    return clamp((seen + 0.01) / (model + 0.01), vec3(0.35), vec3(2.5));
}

// What the water at `p` mirrors the way `r` (a unit vector, upward): what the picture shows there, found by marching
// the ray across the world's depth (when `march`: little of it shows where the water is seen from high above); else
// the sky that way: the picture's own, at its edge where that way is off it (the sky barely changes along the
// picture's edge, and the model's would show as a seam), the model's past anything but sky.
vec3 mirrored(vec3 p, vec3 r_in, bool march) {
    vec3 r = normalize(vec3(r_in.x, max(r_in.y, 0.015), r_in.z));
    vec4 far_ = project(r * 600.0);
    // (off the picture's side, its edge there: the sky barely changes along it, and the model's would show as a seam;
    // off its top, the model's)
    vec2 held = vec2(clamp(far_.x, 0.002, 0.998), far_.y);
    float aside = max(-far_.x, far_.x - 1.0);
    vec3 sky;
    if (far_.w > 0.0 && far_.y > 0.0 && far_.y < 1.0 && aside < 0.4 && depth_at(held) <= 0.0) {
        sky = picture(held);
        if (aside > 0.1) {
            sky = mix(sky, sky_model(r) * sky_gain(), smoothstep(0.1, 0.4, aside));
        }
    } else {
        sky = sky_model(r) * sky_gain();
    }
    sky = mix(sky, cave_rock(), cave_now);
    if (!march) {
        return sky;
    }
    float t = 0.4 + 0.02 * length(p);
    float last = 0.0;
    for (int i = 0; i < 10; i++) {
        vec3 q = p + r * t;
        vec4 s = project(q);
        if (!on_picture(s)) {
            break;
        }
        float d = depth_at(s.xy);
        if (d > s.z) {
            // (behind what the picture shows there: found, unless far behind it; then closer in on it)
            float lo = last;
            float hi = t;
            for (int k = 0; k < 4; k++) {
                float mid = 0.5 * (lo + hi);
                vec4 m = project(p + r * mid);
                if (depth_at(m.xy) > m.z) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            vec4 at_ = project(p + r * hi);
            // (and not the water itself, flat: far off, where the depth no longer tells the water from just above it,
            // or from a wave's trough under the game's flat water, where the ray starts under it (by a wall, where
            // the waves stand high and low, the game's water would be mirrored in a wedge of its own blue). Nothing
            // flat under the camera can be: a flat face seen from above faces up, and the mirrored way goes up, to
            // its underside. The foot of a wall or a trunk standing in it is kept, and a ledge's underside overhead)
            vec3 hit = seen_at(at_.xy);
            float behind = length(p + r * hi) - length(hit);
            vec2 pixel = 1.0 / g.screen.xy;
            vec3 face = cross(seen_at(at_.xy + vec2(pixel.x, 0.0)) - hit, seen_at(at_.xy + vec2(0.0, pixel.y)) - hit);
            bool level = abs(face.y) > 0.8 * length(face) && hit.y < 0.0;
            if (behind < 0.8 + hi * 0.25 && !level) {
                float edge = smoothstep(0.0, 0.08, min(at_.y, 1.0 - at_.y)) * smoothstep(0.0, 0.01, min(at_.x, 1.0 - at_.x));
                return mix(sky, picture(at_.xy), edge);
            }
            break;
        }
        last = t;
        t *= 1.6;
    }
    return sky;
}

// Light lines on a sunlit bed under shallow water, at x (world columns).
float caustics(vec2 x) {
    float t = water.sea.w;
    float a = 1.0 - abs(2.0 * gnoise(x * 0.9 + vec2(t * 0.31, t * 0.17)) - 1.0);
    float b = 1.0 - abs(2.0 * gnoise(x * 1.3 - vec2(t * 0.23, -t * 0.29) + 4.7) - 1.0);
    return pow(a * b, 4.0);
}

// A storm with the wind to go with it, 0 to 1 (the game's rain alone counts for a little storm: not for this).
float gale() {
    return water.wind.w * smoothstep(0.3, 0.8, water.wind.z);
}

// The wind's way over the water, a unit.
vec2 wind_dir() {
    vec2 d = water.wind.xy;
    return length(d) > 0.01 ? normalize(d) : vec2(1.0, 0.0);
}

// The wind's own waves on open water: how high they stand (the sum of their heights, before anything near a shore
// lessens them), and the longest's length. A storm's are long and high, slow for their size as deep water's are.
vec2 wind_sea() {
    float wind = water.wind.z;
    float storm = water.wind.w;
    return vec2(0.03 + 0.24 * wind * wind + 0.12 * storm + 0.38 * gale(), 2.5 + 7.0 * wind + 5.0 * storm + 13.0 * gale());
}

// How much of a feature `size` blocks across can be shown where a pixel is `footprint` blocks across: all of it
// while it spans several pixels, none once it would be finer than two or three (it would only shimmer and band).
float shown(float size, float footprint) {
    return 1.0 - smoothstep(size / 10.0, size / 4.0, footprint);
}

struct WindWaves {
    float h;
    vec2 push;
    vec2 slope;
    // the whitecaps on their crests, and the foam left behind them, 0 to 1; the spray blown off them
    float foam;
    float spray;
};

// The wind's waves at x (world columns, wrapped), `height` high in all, the longest `length0`: a handful of
// trochoids round the way it blows, each left out once it would be finer than a pixel `footprint` blocks across.
WindWaves wind_waves(vec2 x, float height, float length0, float footprint) {
    WindWaves out_ = WindWaves(0.0, vec2(0.0), vec2(0.0), 0.0, 0.0);
    float t = water.sea.w;
    float wind = water.wind.z;
    float storm = gale();
    vec2 dir = wind_dir();
    float turns[5] = float[5](0.0, 0.5, -0.42, 0.95, -0.8);
    float lengths[5] = float[5](1.0, 0.67, 0.51, 0.36, 0.26);
    float shares[5] = float[5](0.42, 0.26, 0.16, 0.1, 0.06);
    float starts[5] = float[5](0.0, 1.7, 4.1, 2.6, 5.3);
    float capping = smoothstep(0.45, 0.95, wind + 0.4 * water.wind.w);
    // (whitecaps come and go along a crest: patches of it white, never a whole line)
    float patchy = mix(1.0, smoothstep(0.38, 0.72, noise(x / 5.5 + vec2(t * 0.15, 0.0)) * 0.7 + noise(x / 1.8) * 0.3), smoothstep(0.0, 0.3, storm));
    for (int i = 0; i < 5; i++) {
        float c = cos(turns[i]);
        float s = sin(turns[i]);
        vec2 d = vec2(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
        float l = length0 * lengths[i];
        float k = TAU / l;
        float w = sqrt(9.8 * k);
        float a = height * shares[i] * shown(l, footprint);
        float phase = k * dot(d, x) - w * t + starts[i];
        out_.h += a * sin(phase);
        out_.push += d * (0.75 * a * cos(phase));
        out_.slope += d * (a * k * cos(phase));
        // (the tops of the longest two whiten in a strong wind; in a storm the white is left behind them too,
        // thinning over the next part of the wave)
        if (i < 2) {
            float crest = smoothstep(0.82 - 0.27 * storm, 1.0, sin(phase));
            float since = fract((phase - 1.5707963) / TAU);
            float trail = storm * exp(-5.0 * since) * smoothstep(0.35, 0.7, noise(x / 3.0 + d * 1.7 + float(i) * 3.1));
            out_.foam = max(out_.foam, min(capping * (crest * (0.55 + 0.25 * storm) + 0.45 * trail) * (i == 0 ? 1.0 : 0.7 * storm) * patchy, 0.75));
            // (spray torn off the highest crests in a storm)
            if (i == 0) {
                out_.spray = storm * pow(crest, 3.0) * smoothstep(0.4, 0.8, noise(x / 4.0 + vec2(t * 0.9, 0.0))) * patchy;
            }
        }
    }
    // in a storm, streaks of foam drawn out down the wind, drifting with it
    if (storm > 0.01) {
        vec2 q = vec2(dot(x, dir), dot(x, vec2(-dir.y, dir.x)));
        vec2 drift = q - vec2(t * 1.2, 0.0);
        // (broken and wandering, in lanes that come and go: not ruled lines)
        vec2 bend = drift + vec2(0.0, 2.5 * noise(drift * 0.05 + 3.3));
        float streak = smoothstep(0.6, 0.85, 0.65 * noise(bend * vec2(0.11, 0.8)) + 0.35 * noise(bend * vec2(0.3, 2.1) + 7.0));
        float lanes = smoothstep(0.45, 0.75, noise(drift / 14.0 + 1.9));
        out_.foam = max(out_.foam, storm * 0.35 * streak * lanes);
    }
    return out_;
}

// Cat's-paws: where a gust touches the water, a patch of it ruffled dark, running on down the wind. 0 to 1.
float catspaw(vec2 x) {
    float wind = water.wind.z;
    float t = water.sea.w;
    vec2 dir = wind_dir();
    vec2 q = (x - dir * t * (2.0 + 4.0 * wind)) / 20.0;
    float gust = clamp(g.wind.w, 0.0, 1.0);
    float blot = noise(q) * 0.65 + noise(q * 2.7 + vec2(5.1, 1.7)) * 0.35;
    return smoothstep(0.62, 0.82, blot + 0.22 * gust) * smoothstep(0.08, 0.35, wind + water.wind.w);
}

// Small ripples (the light's shimmer on any water), as a slope: the wind's, ruffled more in a cat's-paw. Near the
// camera read texel by texel, sixteen to a block, as the game's textures are: each texel tipped its own way.
vec2 ripple_slope(vec2 x_in, float footprint, float strength) {
    float t = water.sea.w;
    vec2 dir = wind_dir();
    float texels = 1.0 - smoothstep(0.03, 0.07, footprint);
    vec2 x = texels > 0.5 ? (floor(x_in * 16.0) + 0.5) / 16.0 : x_in;
    vec2 slope = vec2(0.0);
    float scales[2] = float[2](1.1, 2.7);
    float weights[2] = float[2](1.0, 0.45);
    for (int i = 0; i < 2; i++) {
        vec2 q = x * scales[i] - dir * t * (0.5 + 0.4 * float(i)) + vec2(9.2, 3.3) * float(i);
        float e = 0.08;
        float h = gnoise(q);
        float gx = (gnoise(q + vec2(e, 0.0)) - h) / e;
        float gz = (gnoise(q + vec2(0.0, e)) - h) / e;
        slope += vec2(gx, gz) * weights[i] * shown(1.0 / scales[i], footprint);
    }
    return slope * strength * 0.07;
}

// Rain's rings: each drop's ring spreading and fading, as a slope; none where a pixel is too wide to hold one.
vec2 rain_slope(vec2 x, float footprint) {
    float rain = water.look.y;
    if (rain < 0.01 || footprint > 0.2) {
        return vec2(0.0);
    }
    float t = water.sea.w;
    vec2 slope = vec2(0.0);
    // (texel by texel near, as the game's textures are)
    vec2 at_ = footprint < 0.05 ? (floor(x * 16.0) + 0.5) / 16.0 : x;
    for (int layer = 0; layer < 2; layer++) {
        vec2 q = at_ * 1.1 + vec2(0.37, 0.71) * float(layer) * 3.0;
        vec2 cell = floor(q);
        vec2 side = vec2(fract(q.x) < 0.5 ? -1.0 : 0.0, fract(q.y) < 0.5 ? -1.0 : 0.0);
        for (int c = 0; c < 4; c++) {
            vec2 id = cell + side + vec2(float(c % 2), float(c / 2));
            float seed = hash(id + vec2(17.0, 5.0) * float(layer));
            if (seed > 0.25 + 0.75 * rain) {
                continue;
            }
            float life = fract(t * 1.1 + seed * 7.0);
            vec2 centre = id + vec2(hash(id + 3.1), hash(id + 7.7));
            vec2 d = q - centre;
            float r = length(d);
            float ring = (r - life * 0.8) * 8.0;
            float fade = (1.0 - life) * (1.0 - life);
            slope += d / max(r, 0.001) * sin(ring * 1.6) * exp(-ring * ring * 0.35) * fade * 0.9;
        }
    }
    return slope * rain * (1.0 - smoothstep(0.08, 0.2, footprint));
}

// What a body of water is to the look: its tint (the biome's), how light its bed is, how deep it is under the
// surface here, how much white water churns in it (0 to 1) and how far a cat's-paw darkens it.
struct Body {
    vec3 tint;
    float bed;
    float depth;
    float white;
    float paw;
    // how much of the sun's glitter it takes (running water, lumpy, less)
    float glint;
};
Body body_none() {
    return Body(vec3(0.0), 0.0, 0.0, 0.0, 0.0, 0.0);
}

// A body as the map has it at `u` (`p` from the camera), drawn toward the far map's over the map's last twenty
// blocks: so the water looks the same either side of where the map ends.
Body far_blend(vec3 p, vec2 u, Body body_in) {
    Body body = body_in;
    if (water.far.w <= 0.0) {
        return body;
    }
    float edge = min(min(u.x, u.y), min(water.map.w - u.x, water.map.w - u.y));
    float w = 1.0 - smoothstep(0.0, 20.0, edge);
    if (w <= 0.0) {
        return body;
    }
    Far f = far_at(p);
    if (f.wet <= 0.0) {
        return body;
    }
    body.depth = mix(body.depth, f.depth, w);
    body.tint = mix(body.tint, f.tint, w);
    body.bed = mix(body.bed, f.bed, w);
    return body;
}

// The game's water's own light at the picture's `uv`: its colour as lit there over the colour it has in full day
// (so torchlight, shade, night and whatever a shader pack does all carry over).
float light_of(vec3 seen) {
    return clamp(luma(seen) / 0.24, 0.015, 1.6);
}

// The water's look at `p` (from the camera) on the picture's `uv`, its surface tipped to `n`, a pixel `footprint`
// blocks across: clear in the shallows and the bed through it (turquoise over sand), deepening to navy (or a swamp's
// murk, as its tint has it) with depth; the sky and the shore mirrored as the angle lowers; the sun's (or the moon's)
// glitter; white water where it churns. `flat_uv`: where the water lies flat on the picture (the game's own).
vec3 shade_water(vec3 p, vec3 n_in, vec2 uv, vec2 flat_uv, Body body, float footprint) {
    vec3 v = -from_eye(p);
    vec3 n = n_in;
    if (dot(n, v) < 0.02) {
        n = normalize(n + v * (0.02 - dot(n, v)));
    }
    float day = day_here();
    float cover = clamp(water.look.z, 0.0, 1.0);
    vec3 seen = picture(flat_uv);
    float light = light_of(seen);
    // what is under the water, seen through it a little out of place (where that is still this water)
    vec3 through = seen;
    vec3 offset_ = vec3(n.x, 0.0, n.z) * min(body.depth, 3.0) * 0.35;
    vec4 bent = project(p - offset_);
    if (on_picture(bent) && abs(length(seen_at(bent.xy)) - length(p)) < 0.6 + 0.04 * length(p)) {
        through = picture(bent.xy);
    }
    // (clearer than the game's: its tint partly taken back out, so the bed shows its own colour, then turquoise over
    // a pale bed; light lines on it in the sun)
    float murk = clamp((max(body.tint.r, body.tint.g) - body.tint.b) / max(body.tint.b, 0.05) * 2.5 + 0.25, 0.0, 1.0);
    vec3 own_tint = body.tint / max(luma(body.tint), 0.05);
    through = through / mix(vec3(1.0), own_tint, 0.42 * (1.0 - murk)) * 1.12;
    vec3 hue = body.tint / max(max(body.tint.r, max(body.tint.g, body.tint.b)), 0.05);
    vec3 plain = vec3(0.276, 0.518, 1.0);
    vec3 toward_tint = clamp(mix(vec3(1.0), hue / plain, 0.6), vec3(0.4), vec3(2.6));
    vec2 x = p.xz - water.map.xy + water.sea.xy;
    float shallow = exp(-0.5 * body.depth);
    float lines = caustics(x - offset_.xz * 2.0) * day * (1.0 - 0.8 * cover) * body.bed * shallow * (1.0 - murk);
    through = through * mix(vec3(1.0), vec3(0.9, 1.14, 1.08), body.bed * (1.0 - murk)) * 1.08 + vec3(0.9, 0.95, 0.8) * lines * 0.35 * light;
    // the water's own colour, deeper with depth: navy out at sea (turquoise where the light still reaches the bed),
    // a swamp's green-brown murk
    vec3 scatter = mix(vec3(0.03, 0.16, 0.19), vec3(0.075, 0.08, 0.028), murk) * mix(vec3(1.0), toward_tint, 0.3);
    vec3 deep = mix(vec3(0.014, 0.05, 0.095) * toward_tint, vec3(0.04, 0.045, 0.016), murk * 0.85);
    vec3 colour = mix(scatter, deep, smoothstep(1.0, 14.0, body.depth)) * light;
    float path = min(body.depth / max(abs(v.y), 0.22), 48.0);
    float absorb = 1.0 - exp(-mix(0.3, 1.0, murk) * path);
    vec3 c = mix(through, colour, absorb);
    // (the game's texture's own grain kept on it, sixteen texels to a block)
    // the sky and the shore mirrored, more as the angle lowers (and less in a cat's-paw's ruffle)
    vec3 r = reflect(-v, n);
    float fresnel = (0.02 + 0.98 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0)) * (1.0 - 0.3 * body.paw);
    c = mix(c, mirrored(p, r, fresnel > 0.035 && !far_now), fresnel);
    // the sun's glitter on it, warm and long as the sun gets low, and the moon's at night; little under cloud
    vec3 sun = normalize(g.sun.xyz);
    float shine = mix(1200.0, 160.0, smoothstep(0.02, 1.2, footprint));
    vec3 sun_colour = mix(vec3(1.0, 0.52, 0.25), vec3(1.0, 0.95, 0.86), smoothstep(0.03, 0.4, sun.y))
        * smoothstep(-0.04, 0.05, sun.y) * day;
    vec3 moon = -sun;
    vec3 moon_colour = vec3(0.55, 0.62, 0.8) * 0.55 * smoothstep(-0.02, 0.12, moon.y) * (1.0 - day);
    float glint_sun = pow(max(dot(n, normalize(sun + v)), 0.0), shine);
    float glint_moon = pow(max(dot(n, normalize(moon + v)), 0.0), shine);
    float strength = (0.4 + shine / 260.0) * (1.0 - 0.93 * cover) * (0.35 + 0.65 * fresnel * 4.0);
    // (bright, but not blown out to a white blob where the ripples that would break it into glitter are finer than
    // a pixel, and the water a mirror: far off, a stream or a calm lake seen from high up toward the sun)
    float peak = mix(0.6, 3.5, shown(0.9, footprint));
    // (none in a cave: there the glint is off the light that is there, from above, as faint as it)
    float wet = pow(max(dot(n, normalize(vec3(0.0, 1.0, 0.0) + v)), 0.0), shine * 0.25);
    c += ((sun_colour * glint_sun + moon_colour * glint_moon) * (1.0 - cave_now) + cave_rock() * 1.5 * wet * cave_now) * min(strength, peak) * body.glint;
    // white water where it churns, lit as the water is
    c = mix(c, foam_light(seen) * 0.92, clamp(body.white, 0.0, 1.0) * 0.85);
    return max(c, vec3(0.0));
}

// The game's water's own grain at the picture's `uv` (its texture, sixteen texels to a block): the picture there
// over its mean round about, where its texels are still a pixel or more across; 1 elsewhere.
float grain_at(vec3 p, vec2 uv, float footprint) {
    float near_ = 1.0 - smoothstep(0.04, 0.1, footprint);
    if (near_ <= 0.0) {
        return 1.0;
    }
    float e = 1.5 / 16.0;
    float mean = 0.0;
    vec3 taps[4] = vec3[4](vec3(e, 0.0, 0.0), vec3(-e, 0.0, 0.0), vec3(0.0, 0.0, e), vec3(0.0, 0.0, -e));
    for (int i = 0; i < 4; i++) {
        mean += luma(picture(project(p + taps[i]).xy));
    }
    float here = luma(picture(uv));
    return mix(1.0, clamp(here / max(mean * 0.25, 0.004), 0.75, 1.3), near_ * 0.7);
}
