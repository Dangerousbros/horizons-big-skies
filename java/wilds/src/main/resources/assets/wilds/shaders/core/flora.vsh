#version 330
#extension GL_ARB_separate_shader_objects : require

// The undergrowth (data/flora.wgsl's vertex stage): each plant two crossed planes of a vanilla texture, as its block
// is drawn, bending in the wind and away from the player's feet.
//
// A plant has no light of its own to go by (the game's lightmap and a shader pack's shadows are not the mod's to
// read), so it takes its light from the ground it stands on: the picture's colour there, divided by what that ground
// looks like in plain light, is the light falling on it, whatever made it (the sun, a torch, a pack's shadows and
// grading, the fog). A grass tuft on grass comes out exactly the colour of its ground. That light is read once a
// frame for each plant, steadily (flora_light.fsh, light.wgsl), and comes in here as `light`: nothing a plant does as
// it sways changes its colour, and nor does anything swaying over its ground.
//
// How it draws on 26.4: render.rs's instance buffers are textures here. No vertex buffer: twelve corners a plant (two
// quads of two triangles), each plant five texels of PlantsSampler, 64 plants a row (FloraPass writes them:
// render.rs's `Plant`, and the sprite's place in the block atlas, which stands in for the texture array's layer), and
// its light one texel of LightSampler at the same plant's place, 64 a row.

#include <wilds:common.glsl>

uniform sampler2D PlantsSampler;
uniform sampler2D LightSampler;

// across the plant's texture, 0 to 1, y down from its top
layout(location = 0) out vec2 uv;
// the sprite's corners in the block atlas (u0, v0, u1, v1)
layout(location = 1) flat out vec4 rect;
layout(location = 2) flat out vec3 color;
// the texture's mip level, from the plant's size on the picture as it stands (not as it bends: a bend that changed
// the level would change its colour)
layout(location = 3) flat out float lod;
// the clip position (the pixel's place on the picture), and how far the corner is from the camera
layout(location = 4) out vec4 clip;
layout(location = 5) out float away;

void main() {
    int index = gl_VertexIndex;
    int plant = index / 12;
    int local = index % 12;
    ivec2 base = ivec2((plant % 64) * 5, plant / 64);
    // xyz: the middle of its foot from the anchor; w: its height in blocks
    vec4 plant_at = texelFetch(PlantsSampler, base, 0);
    // rgb: its tint; a: how far it bends in the wind
    vec4 plant_tint = texelFetch(PlantsSampler, base + ivec2(1, 0), 0);
    // rgb: its ground in plain light; w: its texture's height in texels
    vec4 plant_ground = texelFetch(PlantsSampler, base + ivec2(2, 0), 0);
    // x: its species; y: its turn about the vertical, radians; z: a number of its own, 0 to 1
    vec4 plant_more = texelFetch(PlantsSampler, base + ivec2(3, 0), 0);
    rect = texelFetch(PlantsSampler, base + ivec2(4, 0), 0);
    // rgb: the light on its ground (flora_light.fsh); w: above 0 once read
    vec4 plant_light = texelFetch(LightSampler, ivec2(plant % 64, plant / 64), 0);

    // two quads of two triangles
    int corners[6] = int[6](0, 1, 2, 0, 2, 3);
    int corner = corners[local % 6];
    float u = (corner == 1 || corner == 2) ? 1.0 : 0.0;
    float v = corner >= 2 ? 1.0 : 0.0;
    vec3 foot = g.anchor.xyz + plant_at.xyz;
    float far_ = length(foot);
    // it rises out of the ground as the player nears, rather than appearing
    float grown = smoothstep(g.player.w, g.player.w * 0.78, far_);
    float height = plant_at.w * grown;
    float turn = plant_more.y + float(local / 6) * 1.5707963;
    vec3 across = vec3(cos(turn), 0.0, sin(turn));
    vec3 p = foot + across * (u - 0.5) * plant_at.w * (0.55 + 0.45 * grown) + vec3(0.0, v * height, 0.0);

    vec3 world = foot - g.anchor.xyz;
    float seconds = g.anchor.w;
    float top = v * v * plant_tint.a;
    // (a gust's sheen: grass bent hard shows its paler side)
    float sheen = 1.0;
    if (g.extra.y > 0.5) {
        // the wind in plants (wind.rs): leaning downwind as hard as it blows, the gusts crossing the field as they
        // travel (each plant leaning further as one reaches it, and settling after), swaying about its lean, and a
        // flutter that quickens with the wind; in still air, only a faint sway of each plant's own
        vec2 dir = g.wind.xy;
        float strength = g.wind.z;
        vec2 place = g.extra.zw + plant_at.xz;
        float gust = gust_field(place, dir, g.up.w, seconds);
        float n = plant_more.z;
        float mean = 0.42 * pow(strength, 1.1) * (0.8 + 0.4 * g.wind.w);
        float lean = mean * (0.65 + 0.7 * gust) + 0.07 * strength * gust;
        float rate = 1.1 + 1.6 * strength;
        float sway = (0.02 + 0.07 * strength) * (0.6 + 0.6 * gust) * sin(seconds * rate * 6.2832 * (0.85 + 0.3 * n) + n * 40.0 - dot(place, dir) * 0.35);
        float quick = 4.5 + 9.0 * strength;
        float flutter = (0.006 + 0.05 * strength * (0.4 + 0.8 * gust)) * sin(seconds * quick * (0.8 + 0.4 * n) + n * 97.0);
        vec2 sideways = vec2(-dir.y, dir.x) * (0.4 * flutter + 0.25 * sway * strength * sin(seconds * 0.9 + n * 13.0));
        float still = 1.0 - smoothstep(0.0, 0.3, strength);
        vec2 idle = vec2(sin(seconds * 0.73 + n * 21.0), cos(seconds * 0.57 + n * 34.0)) * 0.03 * still;
        vec2 bend = dir * (lean + sway + flutter) + sideways + idle;
        // (a plant is two rows of corners, its foot and its top, so it can only lean, not curve: never further than
        // a storm's grass goes, and lower as it leans, so it keeps its length rather than stretching)
        float reach = length(bend);
        bend *= min(reach, 0.62) / max(reach, 0.0001);
        float over = min(reach, 0.62);
        float curve = pow(v, 1.6) * plant_tint.a;
        p += vec3(bend.x, -0.5 * over * over * v, bend.y) * curve * plant_at.w;
        sheen = 1.0 + 0.07 * gust * smoothstep(0.3, 0.75, strength) * v;
    } else {
        // the wind: a steady lean, gusts that travel across the field as waves, and a quick flutter
        vec3 wind = vec3(g.wind.x, 0.0, g.wind.y);
        float along_ = dot(world.xz, g.wind.xy);
        float wave = sin(along_ * 0.42 - seconds * (1.2 + 2.6 * g.wind.z) + plant_more.z * 2.0)
            + 0.5 * sin(along_ * 0.17 - seconds * 0.9 + world.x * 0.13);
        float flutter = sin(seconds * 5.3 + plant_more.z * 40.0) * 0.25;
        float lean = (0.05 + 0.3 * g.wind.z * g.wind.w) + (0.035 + 0.11 * g.wind.z) * (wave + flutter);
        p += wind * lean * top * plant_at.w;
    }
    // brushed aside by the player
    vec3 apart = foot - g.player.xyz;
    float gap = length(apart.xz);
    if (gap < 1.3 && abs(apart.y) < 1.6) {
        vec2 aside = normalize(apart.xz + vec2(0.0001, 0.0));
        p += vec3(aside.x, -0.25, aside.y) * (1.0 - gap / 1.3) * 0.4 * top;
    }

    vec3 lit = plant_light.w > 0.0 ? plant_light.rgb : vec3(1.0);
    vec4 base_at = project(foot);
    vec4 crown = project(foot + vec3(0.0, plant_at.w, 0.0));
    float tall = length((crown.xy - base_at.xy) * g.screen.xy);
    float texels = max(plant_ground.w, 1.0);
    lod = (base_at.w > 0.0 && crown.w > 0.0) ? max(log2(texels / max(tall, 0.5)), 0.0) : 0.0;

    gl_Position = g.view_proj * vec4(p, 1.0);
    clip = gl_Position;
    away = length(p);
    // (one in two mirrored, so a field isn't one tuft over and over)
    uv = vec2(plant_more.z > 0.5 ? 1.0 - u : u, 1.0 - v);
    color = plant_tint.rgb * lit * sheen;
    // (not grown, out past the reach, or its light not yet read: not drawn. RC4, James: "shrubs seem to glow at
    // night": out past the reach a plant's height was nothing but the wind still leaned its top, so it lay flat on the
    // ground, and with no light read for it, lit as by day)
    if (grown <= 0.0005 || plant_light.w <= 0.0) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        clip = gl_Position;
    }
}
