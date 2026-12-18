#version 330
#extension GL_ARB_separate_shader_objects : require

// The undergrowth (data/flora.wgsl's fragment stage): the plant's texture, from the game's block atlas (the player's
// resource packs included), in its tint and the light on its ground; nothing of it drawn behind the world.

#include <wilds:common.glsl>

uniform sampler2D AtlasSampler;

layout(location = 0) in vec2 uv;
layout(location = 1) flat in vec4 rect;
layout(location = 2) flat in vec3 color;
layout(location = 3) flat in float lod;
layout(location = 4) in vec4 clip;
layout(location = 5) in float away;

layout(location = 0) out vec4 fragColor;

void main() {
    // (within its sprite: never the atlas's next one over)
    vec2 within = clamp(uv, vec2(0.0), vec2(1.0));
    vec4 texel = textureLod(AtlasSampler, mix(rect.xy, rect.zw, within), lod);
    if (texel.a < 0.5) {
        discard;
    }
    // behind the world, with a little room for a plant standing on its ground (render.rs compared reversed depths,
    // `z < depth * 0.994`: the same as being farther than what the world shows there by more than 0.6 %)
    vec2 here = vec2(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
    if (away * 0.994 > length(seen_at(here))) {
        discard;
    }
    fragColor = vec4(texel.rgb * color, 1.0);
}
