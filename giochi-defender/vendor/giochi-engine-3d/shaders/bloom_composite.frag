#version 100
// Adds the blurred highlights back over the scene, upscaling in the same pass.
//
// Sampling the scene with `GL_LINEAR` is the upscale when `render_scale` is below 1.0;
// there is no separate blit in the bloom path, so enabling bloom does not add a pass to
// a scaled frame. `min` is not a tonemap: it keeps a strong glow from wrapping the
// 8-bit attachment, which on the device shows as black flecks rather than white.
precision mediump float;

uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform float u_strength;

varying vec2 v_uv;

void main() {
    vec4 scene = texture2D(u_scene, v_uv);
    vec3 bloom = texture2D(u_bloom, v_uv).rgb;
    gl_FragColor = vec4(min(scene.rgb + bloom * u_strength, vec3(1.0)), scene.a);
}
