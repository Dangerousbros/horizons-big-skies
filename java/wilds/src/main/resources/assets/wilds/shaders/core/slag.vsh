#version 330
#extension GL_ARB_separate_shader_objects : require

// The slag over the world's picture (data/slag.wgsl's vertex stage): one triangle over the whole screen, at the far
// plane (reverse Z: depth 0), so the passes' own depth (the moving sea's, where it was drawn) keeps it off what is
// nearer.

layout(location = 0) out vec2 texCoord;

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
}
