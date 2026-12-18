#version 330
#extension GL_ARB_separate_shader_objects : require

// The light on the undergrowth's ground (flora_light.fsh): one triangle over the whole of the light texture, a texel a
// plant.

void main() {
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
#ifdef RENDERPEARL_DEPTH_IS_ZERO_TO_ONE
    float z = 0.0;
#else
    float z = -1.0;
#endif
    gl_Position = vec4(corner * 2.0 - 1.0, z, 1.0);
}
