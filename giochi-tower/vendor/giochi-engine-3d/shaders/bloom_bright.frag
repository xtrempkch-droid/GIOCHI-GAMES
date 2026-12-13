#version 100
// Bright-pass for bloom: keeps only what is bright enough to glow.
//
// The luma weights are Rec. 601, the same ones the tests use. A hard cutoff bands, so
// the weight ramps from 0 at `u_threshold` to 1 at white; the source colour is kept so a
// warm highlight stays warm.
precision mediump float;

uniform sampler2D u_source;
uniform float u_threshold;

varying vec2 v_uv;

void main() {
    vec3 colour = texture2D(u_source, v_uv).rgb;
    float luma = dot(colour, vec3(0.299, 0.587, 0.114));
    float weight = clamp(
        (luma - u_threshold) / max(1.0 - u_threshold, 0.0001),
        0.0,
        1.0
    );
    gl_FragColor = vec4(colour * weight, 1.0);
}
