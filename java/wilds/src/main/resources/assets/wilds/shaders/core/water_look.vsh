#version 330
#extension GL_ARB_separate_shader_objects : require

// The water's look over the world's picture (data/look.wgsl's vertex stage): one triangle over the whole screen, and
// the picture's sky over the model's, once for all its pixels.

#include <wilds:common.glsl>
#include <wilds:water.glsl>

layout(location = 0) out vec2 texCoord;
// the picture's sky over the model's (`sky_gain`)
layout(location = 1) flat out vec3 gain;

void main() {
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    vec2 position = corner * 2.0 - 1.0;
#ifdef RENDERPEARL_DEPTH_IS_ZERO_TO_ONE
    float z = 0.0;
#else
    float z = -1.0;
#endif
    gl_Position = vec4(position, z, 1.0);
    texCoord = position * 0.5 + 0.5;
    gain = sky_gain_of_picture();
}
