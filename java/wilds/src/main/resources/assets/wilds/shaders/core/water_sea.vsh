#version 330
#extension GL_ARB_separate_shader_objects : require

// The still water moving (data/mesh.wgsl's vertex stage): a grid of half-block cells over the map's still water
// (water.rs), each corner raised and moved by the waves (sea.glsl's `surface_at`), the movement flattening out over
// a wide band toward the map's edge, where water_look's flat water takes over, shaded the same.

#include <wilds:common.glsl>
#include <wilds:water.glsl>
#include <wilds:sea.glsl>

// where it is from the camera, and where it would be on still water
layout(location = 0) out vec3 at;
layout(location = 1) out vec3 flat_at;
// columns from the map's corner (where on the water it is, however the waves move it)
layout(location = 2) out vec2 u_out;
// 1 where there is water (or swash) to draw
layout(location = 3) out float shown_out;
// the picture's sky over the model's (`sky_gain`)
layout(location = 4) flat out vec3 gain;
// the clip position (the pixel's place on the picture, worked out from it in the fragment stage)
layout(location = 5) out vec4 clip;

void main() {
    at = vec3(0.0);
    flat_at = vec3(0.0);
    shown_out = 0.0;
    gain = vec3(1.0);
    uint index = uint(gl_VertexIndex);
    uint side = uint(water.map.w) * 2u;
    uint cell = index / 6u;
    vec2 corners[6] = vec2[6](vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
                              vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
    vec2 corner = corners[index % 6u];
    // (half a block apart, a quarter in from the columns' edges: each corner in one column)
    vec2 low = vec2(float(cell % side), float(cell / side)) * 0.5 + 0.25;
    vec2 u = low + corner * 0.5;
    vec4 a = load_a(ivec2(floor(u)));
    float kind = load_b(ivec2(floor(u))).w;
    u_out = u;
    // (a cell is drawn whole or not at all: sea.glsl's `cell_drawn`)
    if (!cell_drawn(low)) {
        gl_Position = vec4(0.0, 0.0, -2.0, 1.0);
        clip = gl_Position;
        return;
    }
    float level = a.x - water.map.z;
    bool still = abs(kind - STILL) < 0.5;
    bool soft = abs(kind - SOFT) < 0.5;
    shown_out = (still || soft) ? 1.0 : 0.0;
    // (the land's own top under the swash)
    float base_y = soft ? level + a.z : level;
    vec3 flat_here = vec3(u.x + water.map.x, base_y, u.y + water.map.y);
    vec3 here_at_ = flat_here;
    if (still || soft) {
        Here here = here_at(u);
        Surface s = surface_at(u, here, 0.0);
        // (held flat right round a camera close over the water, so the surface stays where the game has it; and
        // flattening out toward the map's edge)
        float near_ = smoothstep(0.6, 5.0, length(flat_here.xz)) + smoothstep(2.0, 4.0, -level);
        // (and held flat where the cells stop, by a fall's foot or a step in the water: water_look draws the water
        // past them flat, so the edge must meet it there, not draw back from it and leave the game's water between)
        bool edge = false;
        vec2 round_[4] = vec2[4](vec2(0.0, 0.0), vec2(0.5, 0.0), vec2(0.0, 0.5), vec2(0.5, 0.5));
        for (int c = 0; c < 4; c++) {
            edge = edge || !cell_drawn(u - round_[c]);
        }
        float calm = edge ? 0.0 : min(near_, 1.0) * moving_at(u);
        here_at_ += vec3(s.push.x, s.h, s.push.y) * calm;
    }
    at = here_at_;
    flat_at = flat_here;
    gain = sky_gain_of_picture();
    gl_Position = g.view_proj * vec4(here_at_, 1.0);
    clip = gl_Position;
}
