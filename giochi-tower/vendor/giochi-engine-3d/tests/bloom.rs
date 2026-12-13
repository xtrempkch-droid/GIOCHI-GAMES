//! Bloom changes the presented frame, not just the scene target.
//!
//! The scene renders into a texture when post-processing is on; reading before the
//! composite would test the input, not the output. These tests call `end_frame` and read
//! the presented back buffer on the offscreen driver, where that read is defined.
//!
//! ```text
//! SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test bloom
//! ```

mod common;

use std::sync::MutexGuard;

use giochi_engine::platform::sdl::Platform;
use giochi_engine::platform::window::{Window, WindowConfig};
use giochi_engine_3d::context::{self, GlesVersion};
use giochi_engine_3d::math3d::{Camera3D, Color3D, Transform3D, Vec3};
use giochi_engine_3d::shader::BuiltinShader;
use giochi_engine_3d::{Bloom, RenderContext3D};

const SIZE: u32 = 96;

fn headless() -> Option<(MutexGuard<'static, ()>, Platform, Window, RenderContext3D)> {
    let guard = common::platform_guard();
    common::set_headless_driver();

    let platform = Platform::new().ok()?;
    context::configure_attributes(&platform, GlesVersion::Gles2).ok()?;
    let window = Window::new_opengl(&platform, WindowConfig::new(SIZE, SIZE), "bloom").ok()?;
    let render = RenderContext3D::new(context::create(&window).ok()?);
    Some((guard, platform, window, render))
}

/// Draws a small bright cube and returns the presented pixels.
///
/// The cube is deliberately small: a full-screen surface leaves no background for the
/// glow to bleed into, and the assertion would pass even with bloom disabled.
fn capture(render: &mut RenderContext3D, window: &Window, cube: u64, shader: u64) -> Vec<u8> {
    let camera = Camera3D::from_parts(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO, Vec3::UP)
        .with_clip_planes(0.1, 100.0);
    let model = Transform3D::from_scale(0.7);

    render.begin_frame(window);
    render
        .draw_mesh_colored(
            cube,
            shader,
            &model,
            &camera,
            Color3D::new(1.0, 1.0, 1.0, 1.0),
        )
        .expect("draw");
    render.end_frame(window);
    render.read_pixels(SIZE, SIZE).expect("presented pixels")
}

fn lit(pixels: &[u8]) -> usize {
    pixels
        .chunks_exact(4)
        .filter(|px| px[0] > 8 || px[1] > 8 || px[2] > 8)
        .count()
}

#[test]
fn bloom_spreads_bright_pixels_into_the_background() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let cube = render.create_cube_mesh(1.0).expect("cube");
    let shader = render
        .create_builtin_shader(BuiltinShader::Flat)
        .expect("flat shader");
    render.set_clear_color(Color3D::BLACK);

    let without = capture(&mut render, &window, cube, shader);
    let without_lit = lit(&without);

    render.set_bloom(Some(
        Bloom::new()
            .with_strength(3.0)
            .with_threshold(0.1)
            .with_radius(3.0),
    ));
    assert!(render.bloom().is_some());
    let with = capture(&mut render, &window, cube, shader);
    let with_lit = lit(&with);

    assert_eq!(render.take_gl_error(), 0);
    assert!(
        with_lit > without_lit,
        "bloom did not spread the highlight: {with_lit} lit pixels against {without_lit}"
    );

    // Turning it off must return to the plain path, not leave the target bound.
    render.set_bloom(None);
    let again = capture(&mut render, &window, cube, shader);
    assert!(
        lit(&again) <= with_lit,
        "bloom stayed on after set_bloom(None)"
    );
    assert_eq!(render.drawable_size(), (SIZE, SIZE));
}

#[test]
fn bloom_composes_with_a_reduced_render_scale() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let cube = render.create_cube_mesh(1.0).expect("cube");
    let shader = render
        .create_builtin_shader(BuiltinShader::Flat)
        .expect("flat shader");
    render.set_clear_color(Color3D::BLACK);
    render.set_render_scale(Some(0.5));
    render.set_bloom(Some(Bloom::new().with_strength(2.0).with_threshold(0.2)));

    let pixels = capture(&mut render, &window, cube, shader);

    assert_eq!(render.render_size(), (SIZE / 2, SIZE / 2));
    assert!(lit(&pixels) > 100, "the scaled bloom frame is empty");
    assert_eq!(render.take_gl_error(), 0);
}
