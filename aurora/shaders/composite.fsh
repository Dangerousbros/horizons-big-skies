#version 120
uniform sampler2D colortex0;
uniform float viewWidth;
uniform float viewHeight;
varying vec2 texcoord;
float luminance(vec3 c) { return dot(c, vec3(0.2126,0.7152,0.0722)); }
void main() {
    vec4 source = texture2D(colortex0,texcoord);
    vec2 px = 2.0 / vec2(viewWidth,viewHeight);
    vec3 glow = vec3(0.0);
    for (int y=-1; y<=1; y++) {
        for (int x=-1; x<=1; x++) {
            vec3 c = texture2D(colortex0,clamp(texcoord+vec2(float(x),float(y))*px,vec2(0.0),vec2(1.0))).rgb;
            glow += c * smoothstep(0.7,1.0,luminance(c)) / 9.0;
        }
    }
    vec3 color = source.rgb + glow*0.12*(vec3(1.0)-clamp(source.rgb,vec3(0.0),vec3(1.0)));
    color = mix(vec3(luminance(color)),color,1.04);
    /* DRAWBUFFERS:0 */
    gl_FragData[0] = vec4(clamp(color,vec3(0.0),vec3(1.0)),source.a);
}
