// Big Skies' sky pass (skies/mod/shaders/skies.wgsl, ported to GLSL for Minecraft 26.4 line for line): what both
// stages share. Include after skies_frame.glsl. The half-size stage is post/skies_half.fsh, the join post/skies_join.fsh.
// Every `uv` here is WGSL's: 0,0 at the top left (see skies_frame.glsl).
//
// Big Skies: the weather over the world and Horizon's distant terrain, drawn at the real world's scale (a block
// is a metre): a physically based sky, volumetric clouds from fair-weather cumulus to ten-kilometre thunderstorms,
// distant rain shafts, cloud shadows, rainbows, lightning, valley fog, the sun, the moon and the stars, and the mist
// and spray rainbows of waterfalls; with the pack's terrain mod, fog and mist lying on the land's own valley floors, sea
// fog on cold coasts, and the steam of hot springs, vents and geysers.
//
// mod_data, from the mod (src/sim.rs):
//   a grid of 128 x 128 cells, 512 m each, centred on the player, three words a cell: [cloud cover, high cloud cover,
//   rain, storm] as bytes; [cloud base, cloud top] in metres, 16 bits each; [valley fog, layered (0 heaped cumulus
//   .. 1 stratus), high cloud height / 16 km, humidity] as bytes;
//   then sixteen floats: the sky past the grid's edge (cover, base, top, layered, rain, high cover, high cloud height,
//   humidity) and the tallest cloud top in the grid;
//   then a 32^3 cloud-noise volume that repeats in every direction (Perlin-Worley, and Worley at three frequencies);
//   then the waterfalls round the player (src/falls.rs): a count, three spare words, and for each of up to eight, eight
//   floats: the plunge point x, the pool's surface y, z; the drop; the width in columns; the mist's strength; a seed;
//   then the cover tops (COVER_AT);
//   then the land's valley floors (src/land.rs, empty without the terrain mod): a head (corner x, z, cell size, cells a
//   side, the sea fog's and the low mist's amounts, the highest fog top and the lowest floor), and a word for each of
//   64 x 64 cells: its floor + 64 (12 bits), how deep the fog over it may lie (8), its mist and sea-fog weights (6, 6);
//   then the geothermal vents near the player: a count, three spare words, and for each of up to sixteen, eight
//   floats: x, y, z, size across, kind (0 hot spring, 1 geyser, 2 steam vent, 3 fissure), how hard it plays now (a
//   geyser's eruption), a seed, and the site's kind (0 Yellowstone, 1 Iceland, 2 the Dead Sea).
// The grid's fourth word also carries the air's warmth (vanilla's biome temperature / 2) in its third byte, for the
// dust of hot dry country.
// mod_params:
//   [0] grid corner x, z; how far the wind has carried the air since the grid was drawn, x, z
//   [1] the wind's total drift x, z (for the clouds' noise); weather seconds (repeating every 20000); the moon's phase
//       (whole part, 0 full) plus the valley fog amount x 0.999
//   [2] the latest lightning strike x, z, its age in seconds, its seed
//   [3] valley fog lift (0..1); wind speed; quality 0..2 plus the lingering rainbow x 0.99; wind angle
//
// The costly part (sky, clouds, rain, fog, shadows) is drawn at half size into two pictures: the light laid over the
// world (already tone-mapped) with how much of the sky's lights still shows through, and the depth with how much of
// the world shows through (a colour, for the air reddens what it does not hide). The join brings them to full size
// against the world's edges and adds the sun, the moon, the stars and lightning bolts.
//
// The atmosphere follows Hillaire's "A Scalable and Production Ready Sky and Atmosphere Rendering Technique" (2020)
// for its constants, and Schuler's approximate Chapman function ("An Approximation to the Chapman Grazing-Incidence
// Function for Atmospheric Scattering", GPU Pro 3) for the light reaching each point; the clouds follow Schneider and
// Vos, "The real-time volumetric cloudscapes of Horizon: Zero Dawn" (SIGGRAPH 2015), with Wrenninge's multiple
// scattering approximation ("Oz: The Great and Volumetric", 2013). All written afresh for this pass.

const float PI = 3.14159265;
const int G = 128;
const float CELL = 512.0;
// (four words a cell)
const uint TAIL_AT = 65536u;
const uint NOISE_AT = 65552u;
const uint FALLS_AT = 98320u;
const uint MAX_FALLS = 8u;
const uint FLOORS_AT = 102488u;
const int FLOOR_N = 64;
const uint VENTS_AT = 106592u;
const uint MAX_VENTS = 16u;
const int VOL = 32;
const float SKY_LD = 1.0e7;

// the planet and its air, in metres
const float R_PLANET = 6360000.0;
const float R_ATMO = 6460000.0;
const vec3 BETA_R = vec3(5.802e-6, 13.558e-6, 33.1e-6);
const float BETA_M = 3.996e-6;
const vec3 BETA_O = vec3(0.650e-6, 1.881e-6, 0.085e-6);
// the heights over which Rayleigh and Mie scatterers halve
const float H50_R = 5545.0;
const float H50_M = 832.0;
// the full moon's light, as a share of the sun's (far brighter than the real moon's: the eye adapts at night)
const float MOON_E = 0.012;
// the eye adapts to a darker sky, up to so many times, towards this brightness of the sky overhead
const float ADAPT_MAX = 7.0;
const float ZENITH_REF = 0.008;
const float EXPOSURE = 9.0;
// the extinction of the thickest cloud, per metre
const float SIGMA = 0.045;
// the sun's and the moon's angular radii: a little larger than the real ones, so they read on screen
const float SUN_R = 0.0095;
const float MOON_R = 0.013;

vec4 P(uint i) {
    return FrameModParams[i];
}
// Towards the sun, in the world. Horizon (as of this writing) turns the sun about the X axis, (0, cos, -sin), where
// Minecraft turns its sky a quarter round first so the sun rises in the east and sets in the west: (-sin, cos, 0).
// Either way, this gives the sun where the game draws it.
vec3 sun_vec() {
    vec3 s = FrameSun.xyz;
    if (abs(s.x) < 1.0e-6) {
        return normalize(vec3(s.z, s.y, s.x) + vec3(0.0, 1.0e-6, 0.0));
    }
    return normalize(s);
}
vec3 drift3() {
    vec2 d = P(1u).xy;
    return vec3(d.x, 0.0, d.y);
}
float wtime() {
    return P(1u).z;
}
float fog_amount() {
    return min(fract(max(P(1u).w, 0.0)) / 0.999, 1.0);
}
float moon_phase() {
    return floor(max(P(1u).w, 0.0));
}
// The moon's light as a share of the sun's: brightest full, a little left at new moon.
float moon_e() {
    return MOON_E * (0.12 + 0.88 * (0.5 + 0.5 * cos(moon_phase() * PI / 4.0)));
}
uint quality() {
    return min(uint(max(P(3u).z, 0.0)), 2u);
}
float rainbow_amount() {
    return min(fract(max(P(3u).z, 0.0)) / 0.99, 1.0);
}
vec2 wind_vec() {
    float a = P(3u).w;
    return vec2(cos(a), sin(a)) * P(3u).y;
}

uint hash_u(uint x) {
    uint h = x;
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return h;
}
// (uint(int) keeps the bits, as WGSL's u32(i32) does)
float hash3i(int x, int y, int z) {
    uint h = hash_u((uint(x) * 0x9E3779B1u) ^ hash_u((uint(y) * 0x85EBCA77u) ^ hash_u(uint(z))));
    return float(h >> 8u) / 16777216.0;
}
float ign(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}
float remap(float v, float a, float b, float c, float d) {
    return c + (v - a) / (b - a) * (d - c);
}
// Henyey-Greenstein, normalised over the sphere
float hg(float mu, float g) {
    float g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * mu, 1.0e-4), 1.5));
}
vec4 unpack4(uint w) {
    return vec4(float(w & 255u), float((w >> 8u) & 255u), float((w >> 16u) & 255u), float(w >> 24u));
}
vec3 aces(vec3 x) {
    return clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), vec3(0.0), vec3(1.0));
}

// ---- the noise volume ----

vec4 vox(ivec3 i) {
    ivec3 w = i & ivec3(VOL - 1);
    uint k = min(NOISE_AT + uint((w.z * VOL + w.y) * VOL + w.x), mod_data_length() - 1u);
    return unpack4(mod_word(k)) / 255.0;
}
// The volume at `p`, in voxels, smoothly between them; it repeats every 32.
vec4 vol(vec3 p) {
    vec3 q = p - 0.5;
    vec3 fl = floor(q);
    vec3 f = q - fl;
    ivec3 i = ivec3(fl);
    vec4 a = mix(vox(i), vox(i + ivec3(1, 0, 0)), f.x);
    vec4 b = mix(vox(i + ivec3(0, 1, 0)), vox(i + ivec3(1, 1, 0)), f.x);
    vec4 c = mix(vox(i + ivec3(0, 0, 1)), vox(i + ivec3(1, 0, 1)), f.x);
    vec4 d = mix(vox(i + ivec3(0, 1, 1)), vox(i + ivec3(1, 1, 1)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}

// ---- the grid ----

struct Cell {
    float cov;
    float high;
    float precip;
    float storm;
    float base;
    float top;
    float fog;
    float layered;
    float high_y;
    float hum;
    // the freezing level (y): above it what falls is snow
    float freeze;
    // the air's warmth (vanilla's biome temperature / 2: desert 1)
    float warm;
};
struct Raw {
    vec4 a;
    vec4 b;
    vec4 c;
};
float tailf(uint k) {
    uint i = TAIL_AT + k;
    if (i >= mod_data_length()) {
        return 0.0;
    }
    return uintBitsToFloat(mod_word(i));
}
// The sky past the grid's edge: how its outer ring was, on average.
Raw far_raw() {
    return Raw(vec4(tailf(0u), tailf(5u), tailf(4u), 0.0), vec4(tailf(1u), tailf(2u), tailf(12u), tailf(13u) * 0.5),
        vec4(0.0, tailf(3u), tailf(6u), tailf(7u)));
}
Raw raw(int i, int j) {
    if (i < 0 || j < 0 || i >= G || j >= G) {
        return far_raw();
    }
    uint k = uint(j * G + i) * 4u;
    if (k + 3u >= mod_data_length()) {
        return far_raw();
    }
    uint w1 = mod_word(k + 1u);
    vec4 c = unpack4(mod_word(k + 2u)) / 255.0;
    uint w3 = mod_word(k + 3u);
    float freeze = float(w3 & 0xffffu) - 64.0;
    float warm = float((w3 >> 16u) & 0xffu) / 255.0;
    return Raw(unpack4(mod_word(k)) / 255.0, vec4(float(w1 & 0xffffu), float(w1 >> 16u), freeze, warm),
        vec4(c.x, c.y, c.z * 16000.0, c.w));
}
// The weather over a point of the world, now: the grid was drawn a moment ago, and the air has moved on since.
Cell grid(vec2 xz) {
    vec2 g = (xz - P(0u).zw - P(0u).xy) / CELL - 0.5;
    vec2 fl = floor(g);
    vec2 f = g - fl;
    ivec2 i = ivec2(fl);
    Raw r00 = raw(i.x, i.y);
    Raw r10 = raw(i.x + 1, i.y);
    Raw r01 = raw(i.x, i.y + 1);
    Raw r11 = raw(i.x + 1, i.y + 1);
    vec4 a = mix(mix(r00.a, r10.a, f.x), mix(r01.a, r11.a, f.x), f.y);
    vec4 b = mix(mix(r00.b, r10.b, f.x), mix(r01.b, r11.b, f.x), f.y);
    vec4 c = mix(mix(r00.c, r10.c, f.x), mix(r01.c, r11.c, f.x), f.y);
    // towards the edge, the sky blends into how it carries on to the horizon
    float e = max(abs(g.x - 63.5), abs(g.y - 63.5)) / 64.0;
    float fade = smoothstep(0.9, 1.0, e);
    if (fade > 0.0) {
        Raw r = far_raw();
        a = mix(a, r.a, fade);
        b = mix(b, r.b, fade);
        c = mix(c, r.c, fade);
    }
    return Cell(a.x, a.y, a.z, a.w, b.x, b.y, c.x, c.y, c.z, c.w, b.z, b.w);
}

// ---- the atmosphere ----
// (the part both stages use; Air, mie_phase and atmosphere are in skies_half.fsh)

vec2 ray_sphere(vec3 o, vec3 d, float r) {
    float l = length(o);
    float b = dot(o, d);
    float c = (l - r) * (l + r);
    float h = b * b - c;
    if (h < 0.0) {
        return vec2(-1.0, -1.0);
    }
    float s = sqrt(h);
    return vec2(-b - s, -b + s);
}
// Schuler's approximate Chapman function: the air along a ray from height `h` (in halving heights over a planet of
// radius `x`) at the cosine `mu` from straight up, as a multiple of the air in one halving height there.
float chapman(float x, float h, float mu) {
    float c = sqrt(x + h);
    if (mu >= 0.0) {
        return c / (c * mu + 1.0) * exp2(-h);
    }
    float x0 = sqrt(max(1.0 - mu * mu, 0.0)) * (x + h);
    float c0 = sqrt(x0);
    return max(2.0 * c0 * exp2(min(x - x0, 60.0)) - c / (1.0 - c * mu) * exp2(-h), 0.0);
}
// What reaches `o` (centred on the planet) of the light from `l`: through the air, and not behind the planet.
vec3 light_trans(vec3 o, vec3 l, float haze) {
    float r = length(o);
    float h = max(r - R_PLANET, 0.0);
    float mu = dot(o, l) / r;
    float shade = 1.0;
    if (mu < 0.0) {
        // the light grazes the planet at this height: its shadow, softened
        float graze = r * sqrt(max(1.0 - mu * mu, 0.0)) - R_PLANET;
        shade = smoothstep(-2500.0, 1500.0, graze);
        if (shade <= 0.0) {
            return vec3(0.0);
        }
    }
    float cr = chapman(R_PLANET / H50_R, h / H50_R, mu);
    float cm = chapman(R_PLANET / H50_M, h / H50_M, mu);
    // the ozone layer, as a column thirty kilometres up seen along the same slant as the air's
    float slant = cr / max(chapman(R_PLANET / H50_R, h / H50_R, 1.0), 1.0e-6);
    vec3 od = BETA_R * H50_R * cr + vec3(BETA_M * 1.11 * haze * H50_M * cm) + BETA_O * 15000.0 * slant;
    return exp(-od) * shade;
}

// (from WGSL's "---- light ----": the join uses these too)
// Lightning: a few strokes in quick succession, then an afterglow.
float strokes(float age) {
    float r = fract(P(2u).w * 0.371);
    float f = step(age, 0.07);
    f += step(0.13, age) * step(age, 0.2) * 0.8;
    f += step(0.3 + r * 0.2, age) * step(age, 0.36 + r * 0.2) * 0.6;
    return f;
}
float flicker(float age) {
    if (age > 1.2 || age < 0.0) {
        return 0.0;
    }
    return strokes(age) + exp(-age * 5.0) * 0.4;
}

// (from WGSL, before `struct Half`) The way the eye looks through `uv` (WGSL uv: 0,0 top left), in world axes.
vec3 ray_dir(vec2 uv) {
    return sky_ray(uv);
}
