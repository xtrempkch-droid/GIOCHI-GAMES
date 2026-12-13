//! Pixel-level test for fog.
//!
//! The shader maths is easy to get wrong in a way that compiles: a factor that is always
//! zero looks like "fog is off", and a factor that is always one paints a flat screen.
//! This test reads the framebuffer, so both failures are visible.
//!
//! Needs a real GLES driver; `SDL_VIDEODRIVER=offscreen` supplies one without a display
//! and the test skips cleanly when no driver exists.

mod common;

use std::sync::MutexGuard;

use giochi_engine::platform::sdl::Platform;
use giochi_engine::platform::window::{Window, WindowConfig};
use giochi_engine_3d::context::{self, GlesVersion};
use giochi_engine_3d::math3d::{Camera3D, Color3D, Transform3D, Vec3};
use giochi_engine_3d::shader::BuiltinShader;
use giochi_engine_3d::{Fog, RenderContext3D};

const SIZE: u32 = 64;
const BACKGROUND: Color3D = Color3D::new(0.0, 0.0, 0.0, 1.0);
const GEOMETRY: Color3D = Color3D::new(1.0, 0.0, 0.0, 1.0);
const FOG: Color3D = Color3D::new(0.0, 0.0, 1.0, 1.0);

fn headless() -> Option<(MutexGuard<'static, ()>, Platform, Window, RenderContext3D)> {
    let guard = common::platform_guard();
    common::set_headless_driver();

    let platform = Platform::new().ok()?;
    context::configure_attributes(&platform, GlesVersion::Gles2).ok()?;
    let window = Window::new_opengl(&platform, WindowConfig::new(SIZE, SIZE), "fog").ok()?;
    let render = RenderContext3D::new(context::create(&window).ok()?);
    Some((guard, platform, window, render))
}

/// The centre pixel, as RGB.
fn centre_pixel(render: &RenderContext3D) -> [u8; 3] {
    let pixels = render.read_pixels(SIZE, SIZE).expect("read back");
    let at = ((SIZE / 2) * SIZE + SIZE / 2) as usize * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
fn fog_paints_the_geometry_with_the_horizon_colour() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let mesh = render.create_cube_mesh(2.0).expect("cube");
    let shader = render
        .create_builtin_shader(BuiltinShader::Flat)
        .expect("flat shader");
    let camera = Camera3D::new().with_aspect(1.0);
    let model = Transform3D::from_translation(Vec3::new(0.0, 0.0, -5.0));

    render.set_clear_color(BACKGROUND);
    // A range that is over before the cube: the factor must be 1 at the fragment.
    render.set_fog(Fog::linear(FOG, 0.0, 1.0));
    render.begin_frame(&window);
    render
        .draw_mesh_colored(mesh, shader, &model, &camera, GEOMETRY)
        .expect("draw with fog");
    let fogged = centre_pixel(&render);
    assert!(
        fogged[2] > 150 && fogged[0] < 80,
        "the fully fogged cube should be blue, got {fogged:?}"
    );

    // The same frame with fog disabled must show the geometry colour again. If the
    // uniforms were never uploaded, this second draw would still be blue.
    render.set_fog(Fog::default());
    render.begin_frame(&window);
    render
        .draw_mesh_colored(mesh, shader, &model, &camera, GEOMETRY)
        .expect("draw without fog");
    let clear = centre_pixel(&render);
    assert!(
        clear[0] > 100 && clear[2] < 80,
        "the cube without fog should be red, got {clear:?}"
    );

    assert_eq!(render.take_gl_error(), 0);
}

#[test]
fn exponential_fog_also_reaches_the_shader() {
    let Some((_guard, _platform, window, mut render)) = headless() else {
        eprintln!("skipped: no OpenGL ES driver available");
        return;
    };

    let mesh = render.create_cube_mesh(2.0).expect("cube");
    let shader = render
        .create_builtin_shader(BuiltinShader::Flat)
        .expect("flat shader");
    let camera = Camera3D::new().with_aspect(1.0);
    let model = Transform3D::from_translation(Vec3::new(0.0, 0.0, -5.0));

    render.set_clear_color(BACKGROUND);
    // Density high enough that five units are essentially opaque.
    render.set_fog(Fog::exponential(FOG, 2.0));
    render.begin_frame(&window);
    render
        .draw_mesh_colored(mesh, shader, &model, &camera, GEOMETRY)
        .expect("draw");

    let pixel = centre_pixel(&render);
    assert!(
        pixel[2] > 150 && pixel[0] < 80,
        "exponential fog should reach the shader, got {pixel:?}"
    );
    assert_eq!(render.take_gl_error(), 0);
}
