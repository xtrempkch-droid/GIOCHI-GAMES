//! Bloom (the "blur" effect from issue #13).
//!
//! Bloom is the glow around bright surfaces: the frame's highlights are extracted,
//! blurred and added back. It is the cheap way to make a lit scene look richer on a
//! Mali-G31, because the work happens at **half resolution** and the blur is two
//! separable 5-tap passes instead of a large kernel.
//!
//! # Pipeline
//!
//! ```text
//! scene (full or scaled) ──bright pass──> bloom A (half res)
//!        bloom A ──horizontal blur──> bloom B
//!        bloom B ──vertical blur────> bloom A
//!        scene + bloom A ──composite──> window
//! ```
//!
//! The composite pass also does the upscale when [`RenderContext3D`] is rendering at a
//! scale below `1.0`, so a scaled frame with bloom costs the same number of passes as a
//! full-resolution one.
//!
//! [`RenderContext3D`]: crate::RenderContext3D

/// Bloom settings.
///
/// Disabled by default: `RenderContext3D::set_bloom(None)` is the normal state and the
/// renderer then uses its pre-bloom path unchanged.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bloom {
    /// How much of the blurred highlight is added back. `0.0` is invisible, `1.0` is a
    /// strong glow; values are clamped to `0.0..=4.0`.
    pub strength: f32,
    /// Luma below this is not bloomed. `0.0` blooms everything, `1.0` nothing.
    pub threshold: f32,
    /// Blur radius in half-resolution texels. `1.0` is a tight glow, `4.0` a wide halo.
    pub radius: f32,
    /// Reserved for ABI-compatible growth. Must be zero.
    pub _reserved: [u32; 2],
}

impl Bloom {
    /// A glow that starts at mid-grey and adds half of the blurred highlight.
    pub const fn new() -> Self {
        Self {
            strength: 0.6,
            threshold: 0.55,
            radius: 1.5,
            _reserved: [0; 2],
        }
    }

    /// The same bloom with a different additive strength.
    pub const fn with_strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }

    /// The same bloom with a different luma threshold.
    pub const fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }

    /// The same bloom with a different blur radius, in half-resolution texels.
    pub const fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// A copy with finite values in the range the shaders can use.
    ///
    /// A `NaN` strength would make every bloomed pixel `NaN` (most drivers paint that
    /// black), and a threshold outside `0..=1` either blooms the sky or nothing at all.
    /// The renderer calls this on `set_bloom`.
    pub fn sanitised(self) -> Self {
        Self {
            strength: finite_or(self.strength, 0.6, "strength").clamp(0.0, 4.0),
            threshold: finite_or(self.threshold, 0.55, "threshold").clamp(0.0, 1.0),
            radius: finite_or(self.radius, 1.5, "radius").clamp(0.5, 4.0),
            _reserved: [0; 2],
        }
    }
}

impl Default for Bloom {
    fn default() -> Self {
        Self::new()
    }
}

fn finite_or(value: f32, fallback: f32, field: &str) -> f32 {
    if value.is_finite() {
        value
    } else {
        log::warn!("the bloom {field} is {value}; using {fallback}");
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, size_of};

    #[test]
    fn layout_is_c_compatible() {
        assert_eq!(size_of::<Bloom>(), 4 + 4 + 4 + 8);
        assert_eq!(align_of::<Bloom>(), 4);
    }

    #[test]
    fn the_defaults_are_a_visible_but_not_blinding_glow() {
        let bloom = Bloom::new();

        assert!((0.0..=4.0).contains(&bloom.strength));
        assert!((0.0..=1.0).contains(&bloom.threshold));
        assert!((0.5..=4.0).contains(&bloom.radius));
        assert_eq!(bloom._reserved, [0; 2]);
    }

    #[test]
    fn sanitising_clamps_every_field() {
        let bloom = Bloom::new()
            .with_strength(99.0)
            .with_threshold(-1.0)
            .with_radius(0.0)
            .sanitised();

        assert_eq!(bloom.strength, 4.0);
        assert_eq!(bloom.threshold, 0.0);
        assert_eq!(bloom.radius, 0.5);
    }

    #[test]
    fn non_finite_settings_become_usable() {
        let mut bloom = Bloom::new();
        bloom.strength = f32::NAN;
        bloom.threshold = f32::INFINITY;
        bloom.radius = f32::NEG_INFINITY;

        let bloom = bloom.sanitised();
        assert!(bloom.strength.is_finite());
        assert!(bloom.threshold.is_finite());
        assert!(bloom.radius.is_finite());
    }

    #[test]
    fn sanitising_is_idempotent() {
        let once = Bloom::new().with_strength(1.2).sanitised();
        assert_eq!(once.sanitised(), once);
    }
}

// ---- the GL pass ---------------------------------------------------------

use glow::HasContext;

use crate::error::{Error3D, Result3D};
use crate::shader::Program;

/// Four vertices of a clip-space quad: position and UV.
///
/// A triangle strip; the same one the upscale pass uses. Duplicated rather than shared
/// because this module owns its own VBO and the buffer's layout is part of the pass.
const QUAD: [[f32; 4]; 4] = [
    [-1.0, -1.0, 0.0, 0.0],
    [1.0, -1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0, 1.0],
];

const QUAD_STRIDE: i32 = 4 * core::mem::size_of::<f32>() as i32;

/// Attribute locations for one of the three programs.
#[derive(Clone, Copy)]
struct QuadLocations {
    position: u32,
    uv: u32,
}

/// The bloom render targets and the three fullscreen programs.
///
/// `None` on the renderer means bloom is off and the plain upscale path runs unchanged.
pub(crate) struct BloomPass {
    bright: Program,
    blur: Program,
    composite: Program,
    bright_quad: QuadLocations,
    blur_quad: QuadLocations,
    composite_quad: QuadLocations,
    vbo: glow::Buffer,
    /// FBO/texture pairs: `[0]` receives the bright pass and the vertical blur, `[1]`
    /// receives the horizontal blur.
    framebuffers: [glow::Framebuffer; 2],
    textures: [glow::Texture; 2],
    width: u32,
    height: u32,
    settings: Bloom,
}

impl BloomPass {
    /// Creates the half-resolution targets and compiles the three programs.
    pub(crate) fn new(
        gl: &glow::Context,
        render_width: u32,
        render_height: u32,
        settings: Bloom,
    ) -> Result3D<Self> {
        let width = (render_width / 2).max(1);
        let height = (render_height / 2).max(1);

        let bright = Program::from_source(
            gl,
            include_str!("../../shaders/upscale.vert"),
            include_str!("../../shaders/bloom_bright.frag"),
        )?;
        let blur = match Program::from_source(
            gl,
            include_str!("../../shaders/upscale.vert"),
            include_str!("../../shaders/blur.frag"),
        ) {
            Ok(program) => program,
            Err(error) => {
                bright.destroy(gl);
                return Err(error);
            }
        };
        let composite = match Program::from_source(
            gl,
            include_str!("../../shaders/upscale.vert"),
            include_str!("../../shaders/bloom_composite.frag"),
        ) {
            Ok(program) => program,
            Err(error) => {
                bright.destroy(gl);
                blur.destroy(gl);
                return Err(error);
            }
        };

        let locations = (|| -> Result3D<(QuadLocations, QuadLocations, QuadLocations)> {
            Ok((
                quad_locations(gl, &bright, "bright")?,
                quad_locations(gl, &blur, "blur")?,
                quad_locations(gl, &composite, "composite")?,
            ))
        })();

        let (bright_quad, blur_quad, composite_quad) = match locations {
            Ok(locations) => locations,
            Err(error) => {
                bright.destroy(gl);
                blur.destroy(gl);
                composite.destroy(gl);
                return Err(error);
            }
        };

        // SAFETY: every call below is core GLES 2.0, and every object created here is
        // deleted on the error paths before returning.
        unsafe {
            let vbo = match gl.create_buffer() {
                Ok(buffer) => buffer,
                Err(error) => {
                    bright.destroy(gl);
                    blur.destroy(gl);
                    composite.destroy(gl);
                    return Err(Error3D::GlObject(format!(
                        "glGenBuffers (bloom quad): {error}"
                    )));
                }
            };
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let flat: Vec<f32> = QUAD.iter().flatten().copied().collect();
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(&flat),
                glow::STATIC_DRAW,
            );
            gl.bind_buffer(glow::ARRAY_BUFFER, None);

            let first = create_target(gl, width, height);
            let second = first
                .as_ref()
                .ok()
                .map(|_| create_target(gl, width, height));

            match (first, second) {
                (Ok((framebuffer_a, texture_a)), Some(Ok((framebuffer_b, texture_b)))) => {
                    Ok(Self {
                        bright,
                        blur,
                        composite,
                        bright_quad,
                        blur_quad,
                        composite_quad,
                        vbo,
                        framebuffers: [framebuffer_a, framebuffer_b],
                        textures: [texture_a, texture_b],
                        width,
                        height,
                        settings,
                    })
                }
                (Ok((framebuffer_a, texture_a)), Some(Err(error))) => {
                    gl.delete_framebuffer(framebuffer_a);
                    gl.delete_texture(texture_a);
                    gl.delete_buffer(vbo);
                    bright.destroy(gl);
                    blur.destroy(gl);
                    composite.destroy(gl);
                    Err(error)
                }
                (Err(error), _) => {
                    gl.delete_buffer(vbo);
                    bright.destroy(gl);
                    blur.destroy(gl);
                    composite.destroy(gl);
                    Err(error)
                }
                // `second` is `None` only when `first` failed, handled above.
                (Ok(_), None) => unreachable!("second target is only created on success"),
            }
        }
    }

    /// The settings this pass was built with.
    pub(crate) fn settings(&self) -> Bloom {
        self.settings
    }

    /// Runs bright pass + two blurs + composite, leaving framebuffer 0 bound.
    ///
    /// # Safety
    ///
    /// The context must be current; `scene` must be the colour attachment that holds the
    /// finished frame, and the default framebuffer must be the presentation target.
    pub(crate) unsafe fn blit(
        &self,
        gl: &glow::Context,
        scene: glow::Texture,
        target_width: u32,
        target_height: u32,
    ) {
        // The caller already disabled depth/cull/blend; keep the passes independent of
        // that by disabling them here too (the state block does not own them for a pass
        // that runs after the scene).
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.disable(glow::BLEND);
        gl.disable(glow::SCISSOR_TEST);

        // 1. Bright pass: scene -> A.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffers[0]));
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        self.bright.bind(gl);
        self.bright.set_texture(gl, "u_source", scene, 0);
        self.bright
            .set_f32(gl, "u_threshold", self.settings.threshold);
        self.draw_quad(gl, &self.bright, self.bright_quad);

        // 2. Horizontal blur: A -> B.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffers[1]));
        self.blur.bind(gl);
        self.blur.set_texture(gl, "u_source", self.textures[0], 0);
        self.blur.set_vec2(
            gl,
            "u_texel_step",
            [self.settings.radius / self.width as f32, 0.0],
        );
        self.draw_quad(gl, &self.blur, self.blur_quad);

        // 3. Vertical blur: B -> A.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffers[0]));
        self.blur.set_texture(gl, "u_source", self.textures[1], 0);
        self.blur.set_vec2(
            gl,
            "u_texel_step",
            [0.0, self.settings.radius / self.height as f32],
        );
        self.draw_quad(gl, &self.blur, self.blur_quad);

        // 4. Composite: scene + blurred highlights -> window, upscaling in the same pass.
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.viewport(0, 0, target_width as i32, target_height as i32);
        self.composite.bind(gl);
        self.composite.set_texture(gl, "u_scene", scene, 0);
        self.composite
            .set_texture(gl, "u_bloom", self.textures[0], 1);
        self.composite
            .set_f32(gl, "u_strength", self.settings.strength);
        self.draw_quad(gl, &self.composite, self.composite_quad);
    }

    /// Draws the shared quad with `program`'s attribute locations.
    ///
    /// # Safety
    ///
    /// `program` must be bound and the context current.
    unsafe fn draw_quad(&self, gl: &glow::Context, _program: &Program, locations: QuadLocations) {
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        gl.enable_vertex_attrib_array(locations.position);
        gl.vertex_attrib_pointer_f32(locations.position, 2, glow::FLOAT, false, QUAD_STRIDE, 0);
        gl.enable_vertex_attrib_array(locations.uv);
        gl.vertex_attrib_pointer_f32(
            locations.uv,
            2,
            glow::FLOAT,
            false,
            QUAD_STRIDE,
            2 * core::mem::size_of::<f32>() as i32,
        );
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.disable_vertex_attrib_array(locations.position);
        gl.disable_vertex_attrib_array(locations.uv);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
    }

    /// Deletes every GL object this pass owns.
    ///
    /// # Safety
    ///
    /// The context must be current and the pass must not be used again.
    pub(crate) unsafe fn destroy(self, gl: &glow::Context) {
        for framebuffer in self.framebuffers {
            gl.delete_framebuffer(framebuffer);
        }
        for texture in self.textures {
            gl.delete_texture(texture);
        }
        gl.delete_buffer(self.vbo);
        self.bright.destroy(gl);
        self.blur.destroy(gl);
        self.composite.destroy(gl);
    }
}

fn quad_locations(gl: &glow::Context, program: &Program, name: &str) -> Result3D<QuadLocations> {
    // SAFETY: `program` is linked and the context is current.
    unsafe {
        let position = gl.get_attrib_location(program.gl_name(), "a_position");
        let uv = gl.get_attrib_location(program.gl_name(), "a_uv");
        match (position, uv) {
            (Some(position), Some(uv)) => Ok(QuadLocations { position, uv }),
            _ => Err(Error3D::Shader {
                stage: "link",
                log: format!("the bloom {name} shader lost a_position/a_uv to the optimiser"),
            }),
        }
    }
}

/// Creates a colour-only render target for the bloom passes.
///
/// # Safety
///
/// The context must be current.
unsafe fn create_target(
    gl: &glow::Context,
    width: u32,
    height: u32,
) -> Result3D<(glow::Framebuffer, glow::Texture)> {
    let texture = gl
        .create_texture()
        .map_err(|error| Error3D::GlObject(format!("glGenTextures (bloom): {error}")))?;
    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MIN_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MAG_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA as i32,
        width as i32,
        height as i32,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        glow::PixelUnpackData::Slice(None),
    );

    let framebuffer = match gl.create_framebuffer() {
        Ok(framebuffer) => framebuffer,
        Err(error) => {
            gl.delete_texture(texture);
            return Err(Error3D::GlObject(format!(
                "glGenFramebuffers (bloom): {error}"
            )));
        }
    };
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
    gl.framebuffer_texture_2d(
        glow::FRAMEBUFFER,
        glow::COLOR_ATTACHMENT0,
        glow::TEXTURE_2D,
        Some(texture),
        0,
    );
    let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    gl.bind_texture(glow::TEXTURE_2D, None);

    if status != glow::FRAMEBUFFER_COMPLETE {
        gl.delete_framebuffer(framebuffer);
        gl.delete_texture(texture);
        return Err(Error3D::GlObject(format!(
            "the {width}x{height} bloom target is incomplete (status 0x{status:04x})"
        )));
    }

    Ok((framebuffer, texture))
}
