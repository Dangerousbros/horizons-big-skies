#version 330
#extension GL_ARB_separate_shader_objects : require

// The motes (data/motes.wgsl's fragment stage). How each is lit (`more.y`, Motes.Light):
//   0  by the picture behind it, so it shines in a sunbeam and vanishes in the dark (pollen, dust, a butterfly);
//   1  its own light, added to the picture (a firefly, a glint);
//   2  vapour, by the sun and the sky: bright on its side toward the sun, silvered when it stands against the sun,
//      soft and dim at night (steam, spray);
//   3  foam: white in the light falling on the water (the dark water behind it says too little of that light);
//   4  a falling leaf (Leaves): by the day's light, shaded where the picture behind it is dark.
// The fraction above each (up to 0.4) is how far in a cave it is, for what is lit as the water is (Motes.inCave).

#include <wilds:common.glsl>

// the sheet (Sprites, SpriteSheet), sampled smooth through its sampler and sharp by texel
uniform sampler2D SheetSampler;

layout(location = 0) in vec2 uv;
layout(location = 1) in vec4 color;
layout(location = 2) flat in vec3 more;
layout(location = 3) in float away;
layout(location = 4) in vec3 at;
layout(location = 5) in vec2 corner_in;
layout(location = 6) flat in vec3 caught;
layout(location = 7) in vec4 clip;

layout(location = 0) out vec4 fragColor;

// the sheet's cells (Sprites), and the first soft one past the glow
const float CELLS = 28.0;
const float SOFT_FROM = 7.0;
// the leaves' cells (sharp pixel art, the game's own leaf sprites once read)
const float LEAF_FROM = 12.0;

// The light of the sky and the sun on vapour at `p` (from the camera), its face's corner `corner` (-1 to 1 across
// it, as it faces the camera): it is lit like a soft ball, its side toward the sun the brighter, and seen against
// the sun the light shines through its edges.
vec3 vapour_light(vec3 p, vec2 corner) {
    float day = clamp(g.sun.w, 0.0, 1.0);
    vec3 sun = normalize(g.sun.xyz);
    vec3 toward = -normalize(p);
    float bulge = sqrt(max(1.0 - dot(corner, corner) * 0.6, 0.0));
    vec3 normal = normalize(g.right.xyz * corner.x * 0.8 + g.up.xyz * corner.y * 0.8 + toward * bulge);
    // (low sun: warmer)
    float low = 1.0 - smoothstep(0.0, 0.35, sun.y);
    vec3 sun_color = mix(vec3(1.0, 0.97, 0.9), vec3(1.0, 0.72, 0.48), low);
    vec3 sky = mix(vec3(0.1, 0.12, 0.19), vec3(0.74, 0.8, 0.9), day);
    float lit_side = clamp(dot(normal, sun) * 0.6 + 0.4, 0.0, 1.0);
    float through = pow(max(dot(normalize(p), sun), 0.0), 8.0) * (1.0 - bulge * 0.5);
    float up_face = 0.75 + 0.25 * normal.y;
    float sunlit = day * smoothstep(-0.05, 0.1, sun.y);
    return sky * up_face + sun_color * sunlit * (0.55 * lit_side + 0.9 * through);
}

void main() {
    float cell = more.x;
    float mode = more.y;
    // the soft cells (a glow, mist, foam, steam, a swirl) are sampled smooth, the pixel art sharp
    bool soft = cell == 1.0 || (cell >= SOFT_FROM && cell < LEAF_FROM);
    // (half a texel in from the cell's edges, so a smooth sample never reaches into the next cell)
    vec2 within = clamp(uv, vec2(0.5 / 16.0), vec2(1.0 - 0.5 / 16.0));
    vec2 sheet_uv = vec2((cell + within.x) / CELLS, within.y);
    vec4 texel;
    if (soft) {
        texel = textureLod(SheetSampler, sheet_uv, 0.0);
    } else {
        ivec2 size = textureSize(SheetSampler, 0);
        texel = texelFetch(SheetSampler, clamp(ivec2(floor(sheet_uv * vec2(size))), ivec2(0), size - 1), 0);
    }
    if (cell == 0.0) {
        // (a speck: round and soft-edged, never a square however near)
        texel.a *= 1.0 - smoothstep(0.55, 1.0, length(corner_in));
    }
    // the pixel's place on the picture (x right, y down), from its clip position
    vec2 here = vec2(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
    bool lying = more.z > 0.0;
    // fading where it meets the world, rather than cut by it. What lies on the water is on the water's own surface
    // (the world's depth there): it shows in full on it and fades only where something stands in front; the rest fade
    // as they near what is behind them, the soft ones (mist, steam) softly over a block or so
    float room = length(seen_at(here)) - away;
    float clear = clamp(room / (soft ? 1.2 : 0.12), 0.0, 1.0);
    if (lying) {
        clear = clamp((room + 0.25 + 0.004 * away) / 0.25, 0.0, 1.0);
    }
    float alpha = texel.a * color.a * clear;
    if (alpha < 0.004) {
        discard;
    }
    vec3 behind = textureLod(SceneSampler, tex_uv(here), 0.0).rgb;
    float bright = dot(behind, vec3(0.3, 0.6, 0.1));
    // (how far in a cave what is lit as the water is: its light's fraction, Motes.inCave; there lit by the light that
    // is there, the picture's, not the sky's)
    float cave = clamp((mode - floor(mode + 0.5)) * 2.5, 0.0, 1.0);
    vec3 lit_color = texel.rgb * color.rgb * clamp(0.12 + 1.7 * bright, 0.0, 1.1);
    if (mode > 3.5) {
        // a leaf: the day's light on it (none to speak of at night), dimmed where what is behind it is in shadow
        float day = clamp(g.sun.w, 0.0, 1.0);
        float lit = mix(0.12, 0.95, day) * mix(0.55, 1.0, clamp(bright * 2.2, 0.0, 1.0));
        lit_color = texel.rgb * color.rgb * lit;
    } else if (mode > 2.5) {
        // foam: as white as the light on the water allows; the day's light, and the picture's for a shadow
        float day = clamp(g.sun.w, 0.0, 1.0) * (1.0 - cave);
        float ambient = mix(0.07, 0.62, day) * (1.0 - 0.7 * cave);
        lit_color = texel.rgb * color.rgb * clamp(ambient + 1.5 * bright, 0.0, 1.05);
    } else if (mode > 1.5) {
        // vapour, by the sun and the sky; dimmed a little where the picture is in shadow
        float shade = mix(1.0, clamp(bright * 3.0, 0.45, 1.0), 0.35);
        // (in a cave, the light round it caught in it: a copper bulb's warm glow, a torch's, `caught_light`; never
        // much darker than what is just behind it)
        vec3 in_cave = clamp(vec3(0.02) + 1.6 * max(caught, vec3(0.5 * bright)), vec3(0.0), vec3(1.2));
        vec3 lit = mix(min(vapour_light(at, corner_in) * shade, vec3(1.1)), in_cave, cave);
        lit_color = texel.rgb * color.rgb * lit;
    } else if (mode > 0.5) {
        lit_color = texel.rgb * color.rgb;
    }
    // (premultiplied: what glows is added, what doesn't covers)
    float own = (mode > 0.5 && mode < 1.5) ? 0.0 : 1.0;
    fragColor = vec4(lit_color * alpha, alpha * own);
}
