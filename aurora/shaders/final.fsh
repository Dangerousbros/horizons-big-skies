#version 120
uniform sampler2D colortex0;
uniform float viewWidth;
uniform float viewHeight;
varying vec2 texcoord;
float luminance(vec3 c) { return dot(c,vec3(0.2126,0.7152,0.0722)); }
void main() {
    vec2 px = 1.0/vec2(viewWidth,viewHeight);
    vec4 center = texture2D(colortex0,texcoord);
    vec3 n = texture2D(colortex0,texcoord-vec2(0.0,px.y)).rgb;
    vec3 s = texture2D(colortex0,texcoord+vec2(0.0,px.y)).rgb;
    vec3 e = texture2D(colortex0,texcoord+vec2(px.x,0.0)).rgb;
    vec3 w = texture2D(colortex0,texcoord-vec2(px.x,0.0)).rgb;
    float lo = min(luminance(center.rgb),min(min(luminance(n),luminance(s)),min(luminance(e),luminance(w))));
    float hi = max(luminance(center.rgb),max(max(luminance(n),luminance(s)),max(luminance(e),luminance(w))));
    vec3 color = center.rgb;
    if (hi-lo >= max(0.04,hi*0.15)) {
        vec2 direction = normalize(vec2(luminance(n)-luminance(s),luminance(w)-luminance(e))+vec2(0.00001));
        vec3 a = texture2D(colortex0,texcoord+direction*px*0.5).rgb;
        vec3 b = texture2D(colortex0,texcoord-direction*px*0.5).rgb;
        color = mix(color,(a+b)*0.5,0.6);
    }
    gl_FragColor = vec4(color,center.a);
}
