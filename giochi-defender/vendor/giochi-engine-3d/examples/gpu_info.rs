//! Prints the GL capability that matters, and fails on a CPU renderer.
//!
//! `GL_VERSION` is identical on a Mali-G31 with panfrost and on Mesa's `softpipe`
//! fallback, so "there is a GLES 3.1 context" does not mean "the GPU is being used".
//! This example reads **`GL_RENDERER`** and returns a non-zero exit code when it names
//! software, which is what `scripts/hardware-check.sh` and the ARM64 gate consume.
//!
//! ```text
//! cargo run -p giochi-engine-3d --example gpu_info
//! SDL_VIDEODRIVER=offscreen cargo run -p giochi-engine-3d --example gpu_info -- --allow-software
//! ```
//!
//! On a device with KMSDRM, no environment is needed: SDL selects the console backend.

use std::process::ExitCode;

use giochi_engine::platform::window::{Window, WindowConfig};
use giochi_engine::platform::Platform;
use giochi_engine_3d::context::{self, renderer_is_software, GlesVersion};
use giochi_engine_3d::RenderContext3D;
use glow::HasContext;

const SOFTWARE_EXTENSION: &str = "GL_OES_geometry_shader";

fn main() -> ExitCode {
    env_logger::init();

    let allow_software = std::env::args().any(|arg| arg == "--allow-software");

    match run(allow_software) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("gpu_info: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(allow_software: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let platform = Platform::new()?;
    context::configure_attributes(&platform, GlesVersion::from_env())?;
    let window = Window::new_opengl(&platform, WindowConfig::new(64, 64), "giochi gpu info")?;
    let render = RenderContext3D::new(context::create(&window)?);

    // SAFETY: the context is current and owned by `render`.
    let (renderer, vendor, version, glsl, extensions) = unsafe {
        let gl = render.glow();
        (
            gl.get_parameter_string(glow::RENDERER),
            gl.get_parameter_string(glow::VENDOR),
            gl.get_parameter_string(glow::VERSION),
            gl.get_parameter_string(glow::SHADING_LANGUAGE_VERSION),
            gl.get_parameter_string(glow::EXTENSIONS),
        )
    };

    println!("GL_RENDERER = {renderer}");
    println!("GL_VENDOR   = {vendor}");
    println!("GL_VERSION  = {version}");
    println!("GLSL        = {glsl}");
    println!("GLES        = {}", render.gles_version().major());
    println!("software    = {}", renderer_is_software(&renderer));
    println!(
        "geometry_shader = {}",
        extensions
            .split_whitespace()
            .any(|name| name == SOFTWARE_EXTENSION)
    );

    // The budget a skinning shader would have to fit in. 32 bones as `mat4` need 128
    // vertex uniform vectors on their own, which is why the number is printed before
    // anyone promises "up to 32 bones" on GLES 2.0.
    // SAFETY: the context is current and owned by `render`.
    let limits = unsafe {
        let gl = render.glow();
        [
            (
                "MAX_VERTEX_UNIFORM_VECTORS",
                glow::MAX_VERTEX_UNIFORM_VECTORS,
            ),
            ("MAX_VARYING_VECTORS", glow::MAX_VARYING_VECTORS),
            ("MAX_VERTEX_ATTRIBS", glow::MAX_VERTEX_ATTRIBS),
            ("MAX_TEXTURE_IMAGE_UNITS", glow::MAX_TEXTURE_IMAGE_UNITS),
            ("MAX_TEXTURE_SIZE", glow::MAX_TEXTURE_SIZE),
        ]
        .map(|(name, key)| (name, gl.get_parameter_i32(key)))
    };
    for (name, value) in limits {
        println!("{name} = {value}");
    }

    // Read `GL_RENDERER`, not `GL_VERSION`: the two agree on a CPU fallback.
    let software = renderer_is_software(&renderer);
    if software && !allow_software {
        eprintln!(
            "gpu_info: the renderer is software ({renderer}); this is not a GPU. \
             Pass --allow-software for a CI headless run."
        );
    }

    Ok(!software || allow_software)
}
