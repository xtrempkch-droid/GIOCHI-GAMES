#version 100
// Textured fragment shader.
precision mediump float;

uniform sampler2D u_texture;
uniform vec4 u_tint;
uniform vec3 u_fog_color;
uniform float u_fog_start;
uniform float u_fog_end;
uniform float u_fog_density;
uniform float u_fog_enabled;
uniform vec3 u_camera_position;

varying vec2 v_uv;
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
    vec4 sample_color = texture2D(u_texture, v_uv);

    // The same single directional term as the flat shader, so a textured cube is not a
    // silhouette either.
    vec3 normal = normalize(v_normal);
    float lambert = max(dot(normal, normalize(vec3(0.4, 0.9, 0.3))), 0.0);
    vec3 lit = sample_color.rgb * u_tint.rgb * (0.35 + 0.65 * lambert);

    gl_FragColor = vec4(mix(lit, u_fog_color, fog_factor()), sample_color.a * u_tint.a);
}
