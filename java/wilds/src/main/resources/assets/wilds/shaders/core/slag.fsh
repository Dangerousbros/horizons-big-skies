#version 330
#extension GL_ARB_separate_shader_objects : require

// Slag: the lava of the overworld's deep copper caves drawn as molten metal, over the game's own picture (Slag.java,
// slag.rs; data/slag.wgsl with the 1.0.1 fix, dddb89b). A dark crust in plates drifting slowly down the channel, bright
// seams glowing between them and breathing, the crust thinner and the glow hotter in the channel's middle, and over it
// the air shimmering with the heat. Only where the map has slag: every other pixel is left as the game drew it.
//
// Ported line for line. GLSL wants a function declared before it is called, and the WGSL calls `crust_at` before it
// defines it: it is declared ahead, so the order stays the WGSL's.

#include <wilds:common.glsl>

// the slag round the player (Slag.SlagMap's cells): [the surface's y in the world, way x, way z, heat] a column
uniform sampler2D SlagMapSampler;
layout(std140) uniform WildsSlag {
    // xy: the map's corner from the camera (x, z); z: the map's side (0: no map); w: seconds
    vec4 map;
    // xy: the map's corner in the world, modulo 1024 (for the patterns: they keep their place as the map moves); z:
    // the camera's y in the world
    vec4 world;
} slag;

layout(location = 0) in vec2 texCoord;

layout(location = 0) out vec4 fragColor;

const float NONE = -1.0e3;
// how fast the crust drifts, blocks a second
const float DRIFT = 0.22;
// how high over the slag the air shimmers, blocks
const float HOT_AIR = 3.5;

vec3 crust_at(vec2 q, float heat, float t, float away);

// The map's column under `u` (from the map's corner, blocks): [the surface's y in the world, way x, way z, heat]; x
// NONE outside the map or where there is no slag.
vec4 column(vec2 u) {
    int side = int(slag.map.z);
    ivec2 c = ivec2(floor(u));
    if (side <= 0 || any(lessThan(c, ivec2(0))) || any(greaterThanEqual(c, ivec2(side)))) {
        return vec4(-1.0e4, 0.0, 0.0, 0.0);
    }
    return texelFetch(SlagMapSampler, c, 0);
}

vec2 hash2(vec2 p) {
    vec2 q = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}
float hash1(vec2 p) {
    return fract(sin(dot(p, vec2(41.3, 289.1))) * 15731.743);
}
float value_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 s = f * f * (3.0 - 2.0 * f);
    float a = hash1(i);
    float b = hash1(i + vec2(1.0, 0.0));
    float c = hash1(i + vec2(0.0, 1.0));
    float d = hash1(i + vec2(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}
// The crust's plates: (the distance to the nearest plate's middle, to the second nearest, the nearest's own number)
vec3 plates(vec2 p, float t) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    float f1 = 8.0;
    float f2 = 8.0;
    float id = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 o = vec2(float(x), float(y));
            vec2 h = hash2(i + o);
            // (each plate's middle wanders a little: the crust heaving)
            vec2 m = o + 0.5 + 0.38 * sin(t * 0.35 + 6.2831 * h);
            float d = length(m - f);
            if (d < f1) {
                f2 = f1;
                f1 = d;
                id = hash1(i + o);
            } else if (d < f2) {
                f2 = d;
            }
        }
    }
    return vec3(f1, f2, id);
}

// The slag's look at `q` (the world's x, z, wrapped), drifting along `way`, its `heat` (1 mid-channel), `away` from
// the camera (blocks).
vec3 molten(vec2 q, vec2 way, float heat, float t, float away) {
    // (drifting down the channel the way water's flow maps do: the pattern held in the world, slid along the way by
    // at most a couple of blocks and started over, two such slides half a cycle apart blended so the start never
    // shows. Never the world turned to the channel's way: where the way bends, the pattern would tear)
    float cycle = 8.0;
    float a = fract(t / cycle);
    float b = fract(t / cycle + 0.5);
    float weight = 1.0 - abs(2.0 * a - 1.0);
    vec3 first = crust_at(q - way * DRIFT * cycle * a, heat, t, away);
    vec3 second = crust_at(q - way * DRIFT * cycle * b + vec2(5.3, 2.9), heat, t, away);
    return mix(second, first, weight);
}

// The slag's look at `q` (the world's x, z, wrapped, as the crust has drifted), its `heat`, `away` from the camera.
vec3 crust_at(vec2 q, float heat, float t, float away) {
    vec3 big = plates(q * 0.9, t);
    vec3 small = plates(q * 2.3 + vec2(17.0, 3.0), t * 1.3);
    // seams: the gap between plates, wider (and hotter) mid-channel; the small cracks only in the hottest
    float width = mix(0.05, 0.16, heat);
    float seam = 1.0 - smoothstep(0.0, width, big.y - big.x);
    float crack = (1.0 - smoothstep(0.0, 0.05, small.y - small.x)) * smoothstep(0.35, 0.9, heat);
    // (blurred far off, where a seam is thinner than a pixel: the glow spread over the crust instead)
    float far_ = smoothstep(18.0, 48.0, away);
    float glow_line = max(seam, 0.6 * crack) * (1.0 - far_) + far_ * (0.22 + 0.25 * heat);
    // the glow breathing, slowly, plate by plate
    float pulse = 0.75 + 0.25 * sin(t * 1.1 + big.z * 6.2831 + 0.8 * value_noise(q * 0.4 + t * 0.05));
    // the crust: dark slag with a dull red in it, a plate here and there still bright from the melt; the surface
    // stirring under it (a slow pattern the light moves over)
    float stir = value_noise(q * 0.55 + vec2(t * 0.08, -t * 0.05));
    float warm = smoothstep(0.75, 1.0, big.z) * heat;
    vec3 crust = mix(vec3(0.075, 0.045, 0.04), vec3(0.24, 0.07, 0.03), 0.35 * stir + 0.65 * warm);
    // (thinner near the plate's edge: it glows through it)
    crust += vec3(0.55, 0.13, 0.02) * smoothstep(0.32, 0.02, big.y - big.x) * (0.35 + 0.65 * heat);
    vec3 hot = mix(vec3(1.25, 0.42, 0.08), vec3(1.6, 1.05, 0.45), 0.55 * heat * pulse);
    return mix(crust, hot * pulse, clamp(glow_line, 0.0, 1.0));
}

void main() {
    // (the WGSL's uv: x to the right, y down from the top)
    vec2 uv = vec2(texCoord.x, 1.0 - texCoord.y);
    float t = slag.map.w;
    bool sky = depth_at(uv) <= 0.0;
    vec3 p = seen_at(uv);
    float away = length(p);
    vec3 dx = dFdx(p);
    vec3 dy = dFdy(p);
    vec3 facing = normalize(cross(dy, dx));
    if (dot(facing, p) > 0.0) {
        facing = -facing;
    }

    // the air over the slag shimmering: how much of the way to what is seen runs through it (a few samples along
    // the line of sight, near ones only)
    float hot = 0.0;
    float reach = min(sky ? 40.0 : away, 40.0);
    vec3 dir = p / max(away, 0.001);
    for (int k = 0; k < 10; k++) {
        float s = (float(k) + 0.5) / 10.0 * reach;
        vec3 q = dir * s;
        vec4 c = column(q.xz - slag.map.xy);
        if (c.x > NONE) {
            float over = q.y + slag.world.z - c.x;
            hot += (1.0 - smoothstep(0.0, HOT_AIR, over)) * step(-0.3, over) * (0.4 + 0.6 * c.w);
        }
    }
    hot = clamp(hot / 3.0, 0.0, 1.0);

    // the slag's own surface: a top at the map's height there
    vec3 color = vec3(0.0);
    bool drawn = false;
    if (!sky) {
        vec2 u = p.xz - slag.map.xy;
        vec4 c = column(u);
        float y = p.y + slag.world.z;
        if (c.x > NONE && facing.y > 0.5 && y > c.x - 0.35 && y < c.x + 0.12) {
            // the way and the heat, smoothly across the columns (no seam where one column hands over to the next)
            vec2 f = fract(u - 0.5);
            vec2 base = floor(u - 0.5);
            vec2 way = vec2(0.0);
            float heat = 0.0;
            float weight = 0.0;
            for (int k = 0; k < 4; k++) {
                vec2 o = vec2(float(k & 1), float(k >> 1));
                vec4 n = column(base + o + 0.5);
                float w = mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y) * step(NONE, n.x);
                way += n.yz * w;
                heat += n.w * w;
                weight += w;
            }
            way = length(way) > 0.01 ? way / max(length(way), 0.001) : c.yz;
            heat = heat / max(weight, 0.001);
            vec2 q = u + slag.world.xy;
            color = molten(q, way, heat, t, away);
            drawn = true;
        }
    }
    if (!drawn && hot < 0.02) {
        discard;
    }
    // the shimmer: the picture read back a little out of place, rippling upward (never something near pulled over
    // something far)
    float a = sin(uv.y * 310.0 - t * 5.0 + 2.0 * sin(uv.x * 47.0 + t * 1.7));
    float b = sin(uv.y * 190.0 - t * 3.6 + uv.x * 71.0);
    vec2 look_uv = clamp(uv + vec2(a + 0.5 * b, 0.7 * b) * 0.0022 * hot, vec2(0.0), vec2(1.0));
    if (length(seen_at(look_uv)) < away - 1.0) {
        look_uv = uv;
    }
    if (drawn) {
        // (the slag itself wavers too, a little, under the hot air over it)
        fragColor = vec4(color, 1.0);
        return;
    }
    // (blended over what the passes before it drew: the picture's wavering copy laid in by how hot the air is)
    fragColor = vec4(textureLod(SceneSampler, tex_uv(look_uv), 0.0).rgb, clamp(1.5 * hot, 0.0, 0.85));
}
