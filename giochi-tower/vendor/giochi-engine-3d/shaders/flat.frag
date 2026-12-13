#version 100
// Flat colour fragment shader.
//
// `mediump` is the safe default for fragment work on GLES 2.0 embedded drivers;
// `highp` is optional there and may be rejected.
precision mediump float;

uniform vec4 u_color;
// Fog (docs/3D.md §5.1). `u_fog_density == 0` selects the linear curve; otherwise the
// fragment uses the exponential-squared curve. Both are one length + one exp at most.
uniform vec3 u_fog_color;
uniform float u_fog_start;
uniform float u_fog_end;
uniform float u_fog_density;
uniform float u_fog_enabled;
uniform vec3 u_camera_position;

varying vec3 v_normal;
varying vec3 v_world_position;

float fog_factor() {
    if (u_fog_enabled < 0.5) {
        return 0.0;
    }
    float distance = length(v_world_position - u_camera_position);
    if (u_fog_density > 0.0) {
        float scaled = u_fog_density * distance;
        return clamp(1.0 - exp(-scaled * scaled), 0.0, 1.0);
    }
    float range = max(u_fog_end - u_fog_start, 0.0001);
    return clamp((distance - u_fog_start) / range, 0.0, 1.0);
}

void main() {
    // A single directional term keeps the cube readable without a full lighting model
    // (that is phase 13). Without it an unlit cube is a flat silhouette and the
    // rotation is invisible.
    vec3 normal = normalize(v_normal);
    float lambert = max(dot(normal, normalize(vec3(0.4, 0.9, 0.3))), 0.0);
    vec3 lit = u_color.rgb * (0.35 + 0.65 * lambert);
    gl_FragColor = vec4(mix(lit, u_fog_color, fog_factor()), u_color.a);
}
