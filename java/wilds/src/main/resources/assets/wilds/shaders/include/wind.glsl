// Horizon Wilds: the wind in plants, for Sodium's terrain vertex shader (no shader pack).
//
// Included by Sodium's blocks/block_layer_opaque.vsh after Wilds patches it (ShaderPatcher.java). Needs Sodium's
// globals.glsl (with Wilds' three vec4s added to u_Globals) and chunk_vertex.glsl (_material_params,
// _vert_tex_diffuse_coord_bias) to come first.
//
// Which vertices move is set when the chunk mesh is built (PlantKinds.java): bits 3-5 of the material byte say what
// kind of plant the quad belongs to, bits 6-7 how stiff it is. Whether a vertex is a plant's foot or its top comes
// from the texture: a plant's sprite has its top at the low v, so a vertex whose v is below its quad's mean is a top.
//
// The maths is Wilds' flora.wgsl (Horizon), ported line for line; WindMath.java is the same in Java for the tests.
//
//   u_WildsWind   = (wind dir x, wind dir z, strength 0..1, gust of the moment 0..1)
//   u_WildsClock  = (seconds, gust travel in blocks, enabled 0/1, the sway's phase)
//   u_WildsCamera = (camera x mod 1024, camera y, camera z mod 1024, the flutter's phase)
//
// The sway's and the flutter's phases are run up on the CPU at the rate the wind's strength gives (Wind.java):
// flora.wgsl's clock times the rate spins the plants whenever the strength changes (RC2, after landing from a flight).

const float WILDS_TRAVEL_WRAP = 7920.0;

float wilds_hash2(int x, int y) {
    uint h = (uint(x) * 0x8DA6B343u) ^ (uint(y) * 0xD8163841u) ^ 0x2C1B3C6Du;
    h ^= h >> 13u;
    h *= 0x5bd1e995u;
    h ^= h >> 15u;
    return float(h & 0xFFFFu) / 65535.0;
}

// Smooth value noise on a lattice whose first coordinate repeats every `period` cells.
float wilds_vnoise(vec2 p, int period) {
    vec2 f = floor(p);
    vec2 t = p - f;
    vec2 s = t * t * (3.0 - 2.0 * t);
    int ix = int(f.x);
    int iy = int(f.y);
    float fp = float(period);
    int x0 = int(mod(float(ix), fp));
    int x1 = int(mod(float(ix + 1), fp));
    float a = mix(wilds_hash2(x0, iy), wilds_hash2(x1, iy), s.x);
    float b = mix(wilds_hash2(x0, iy + 1), wilds_hash2(x1, iy + 1), s.x);
    return mix(a, b, s.y);
}

// The gusts (Wilds' wind.rs gust_field): patches of stronger air, wider across the wind than along it, carried
// downwind by `travel`. 0 the lull between, 1 the heart of one.
float wilds_gust(vec2 p, vec2 dir, float travel, float seconds) {
    float along = dot(p, dir) - travel;
    float across = -p.x * dir.y + p.y * dir.x;
    float a = wilds_vnoise(vec2(along / 11.0, across / 17.0 + seconds * 0.12), 720);
    float b = wilds_vnoise(vec2(along / 4.5 + 37.0, across / 6.0 - seconds * 0.13), 1760);
    return smoothstep(0.34, 0.76, 0.68 * a + 0.32 * b);
}

// How far each kind bends, as Horizon's undergrowth (habitat.rs Species.sway): grass 1, a fern 0.8, a flower 0.5, a bush,
// a berry bush, a dead bush or a sapling 0.3 (PlantKinds.java sorts the blocks).
float wilds_stiffness(uint stiff) {
    return stiff == 0u ? 1.0 : (stiff == 1u ? 0.8 : (stiff == 2u ? 0.5 : 0.3));
}

// Out of the wind under the land (Horizon's plants grow only under the open sky, and its leaves shed none under the
// land): by the sky's light at the vertex, 0 to 15. Still from 5 down (a cave, under an overhang), the whole sway
// from 11 (the open, or the shade of a few leaves).
float wilds_open(float sky) {
    return smoothstep(5.0, 11.0, sky);
}

// How far a vertex moves, in blocks. `world` is its place (x and z wrapped by 1024), `kind` and `stiff` from the
// material bits, `top` 1 for the top of a plant's sprite and 0 for its foot.
vec3 wilds_sway(vec3 world, uint kind, uint stiff, float top) {
    vec2 dir = u_WildsWind.xy;
    float strength = u_WildsWind.z;
    float seconds = u_WildsClock.x;
    vec2 place = world.xz;
    float gust = wilds_gust(place, dir, u_WildsClock.y, seconds);
    float amp = wilds_stiffness(stiff);

    if (kind == 4u) {
        // leaves: the whole block trembles, more in a gust, and leans a touch downwind. A function of the place
        // alone, so the corners two leaf blocks share move together and no cracks open.
        float n = wilds_vnoise(place * 0.37 + world.y * 0.21, 65536);
        float shake = (0.012 + 0.045 * strength * (0.5 + gust)) * amp;
        // (the clock times 2 + 6 strength, run up: exactly that mix of the sway's and the flutter's phases)
        float q = -10.0 / 3.0 * u_WildsClock.w + 34.0 / 27.0 * u_WildsCamera.w;
        float ph = dot(world, vec3(1.3, 0.9, 1.7)) + n * 6.2832;
        vec3 tremble = vec3(sin(q + ph), 0.5 * sin(q * 1.3 + ph * 1.7),
                            cos(q * 0.9 + ph * 1.1)) * shake;
        vec2 lean = dir * 0.04 * strength * (0.5 + gust) * amp;
        return tremble + vec3(lean.x, 0.0, lean.y);
    }

    // how far up the stem this vertex is (0 the foot, 1 the top) and how tall the plant is
    float t;
    float height;
    if (kind == 2u) {          // a two-block plant's lower half
        t = 0.5 * top;
        height = 1.6;
    } else if (kind == 3u) {   // its upper half
        t = 0.5 + 0.5 * top;
        height = 1.6;
    } else {                   // a one-block plant
        t = top;
        height = 1.0;
    }
    if (t <= 0.0) {
        return vec3(0.0);      // the foot stays rooted
    }

    // flora.wgsl: leaning downwind as hard as it blows, the gusts crossing the field as they travel, swaying about
    // its lean, a flutter that quickens with the wind; in still air only a faint sway of its own
    float n = wilds_vnoise(place * 0.73 + 0.5, 65536);
    float mean = 0.42 * pow(strength, 1.1) * (0.8 + 0.4 * u_WildsWind.w);
    float lean = mean * (0.65 + 0.7 * gust) + 0.07 * strength * gust;
    float sway = (0.02 + 0.07 * strength) * (0.6 + 0.6 * gust)
        * sin(u_WildsClock.w * 6.2832 * (0.85 + 0.3 * n) + n * 40.0 - dot(place, dir) * 0.35);
    float flutter = (0.006 + 0.05 * strength * (0.4 + 0.8 * gust)) * sin(u_WildsCamera.w * (0.8 + 0.4 * n) + n * 97.0);
    vec2 across = vec2(-dir.y, dir.x) * (0.4 * flutter + 0.25 * sway * strength * sin(seconds * 0.9 + n * 13.0));
    float still = 1.0 - smoothstep(0.0, 0.3, strength);
    vec2 idle = vec2(sin(seconds * 0.73 + n * 21.0), cos(seconds * 0.57 + n * 34.0)) * 0.03 * still;
    vec2 bend = dir * (lean + sway + flutter) + across + idle;
    // (a quad can only lean, not curve: never further than a storm's grass goes, and lower as it leans, so it keeps
    // its length rather than stretching)
    float reach = length(bend);
    bend *= min(reach, 0.62) / max(reach, 0.0001);
    float over = min(reach, 0.62);
    float curve = pow(t, 1.6) * amp;
    return vec3(bend.x, -0.5 * over * over * t, bend.y) * curve * height;
}

// The offset for the current vertex; `position` is Sodium's camera-relative position.
vec3 wilds_offset(vec3 position) {
    uint kind = (_material_params >> 3u) & 7u;
#ifdef WILDS_DEBUG
    // debug (-Dwilds.debug=1): lift every tagged plant vertex by half a block, whatever the uniforms say
    if (kind != 0u) {
        return vec3(0.0, 0.5, 0.0);
    }
#endif
    if (kind == 0u || u_WildsClock.z < 0.5) {
        return vec3(0.0);
    }
    // (the sky's light, 0 to 15: Sodium's light coordinate is the game's lightmap one, sixteen to a level, over 256)
    float open = wilds_open(_vert_tex_light_coord.y * 16.0);
    if (open <= 0.0) {
        return vec3(0.0);
    }
    uint stiff = (_material_params >> 6u) & 3u;
    float top = _vert_tex_diffuse_coord_bias.y < 0.0 ? 1.0 : 0.0;
    return wilds_sway(position + u_WildsCamera.xyz, kind, stiff, top) * open;
}

#ifdef WILDS_DEBUG
// debug: red = the material carries plant bits, green = the enabled flag reached u_WildsClock.z,
// blue = the strength in u_WildsWind.z
#define WILDS_DEBUG_TINT(c) c = vec4(((_material_params >> 3u) & 7u) != 0u ? 1.0 : 0.15, u_WildsClock.z > 0.5 ? 1.0 : 0.15, clamp(u_WildsWind.z, 0.0, 1.0), 1.0)
#endif
