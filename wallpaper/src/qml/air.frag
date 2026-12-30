#version 440
// "Air burst": a shockwave that starts at the exact spot that was clicked and pushes the picture
// outwards from it, strongest on the expanding ring and fading away with time and distance.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 origin;      // click position, 0..1
    float t;          // 0..1 progress of the burst
    float aspect;     // width / height
    float strength;   // peak push, as a fraction of the height
};
layout(binding = 1) uniform sampler2D source;
void main() {
    vec2 uv = qt_TexCoord0;
    vec2 d = uv - origin;
    d.x *= aspect;                                   // measure distances in the same units on both axes
    float r = length(d);
    float front = t * 1.7;                           // radius of the expanding ring
    float ring = exp(-pow((r - front) / 0.22, 2.0));
    float fade = (1.0 - t) * (1.0 - t);
    vec2 dir = d / max(r, 0.0001);
    vec2 off = dir * ring * fade * strength * exp(-r * 0.8);
    off.x /= aspect;
    vec4 c = texture(source, uv - off);
    c.rgb += vec3(0.30) * exp(-pow((r - front) / 0.06, 2.0)) * fade;   // the air front, visible even over a soft picture
    fragColor = c * qt_Opacity;
}
