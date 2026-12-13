#version 100
// Separable 5-tap Gaussian for bloom.
//
// `u_texel_step` is the direction times the radius divided by the target size, computed
// on the CPU once per pass. Five taps instead of nine because the pass runs at half
// resolution on a Mali-G31; the weights are the normalised 3-sigma Gaussian pair used by
// the classic "dual filter" bloom, which is visually indistinguishable here.
precision mediump float;

uniform sampler2D u_source;
uniform vec2 u_texel_step;

varying vec2 v_uv;

void main() {
    vec3 colour = texture2D(u_source, v_uv).rgb * 0.2270270270;
    colour += texture2D(u_source, v_uv + u_texel_step * 1.3846153846).rgb * 0.3162162162;
    colour += texture2D(u_source, v_uv - u_texel_step * 1.3846153846).rgb * 0.3162162162;
    colour += texture2D(u_source, v_uv + u_texel_step * 3.2307692308).rgb * 0.0702702703;
    colour += texture2D(u_source, v_uv - u_texel_step * 3.2307692308).rgb * 0.0702702703;
    gl_FragColor = vec4(colour, 1.0);
}
