//! `RenderContext3D`: owns the GL context and the fixed-function state.
//!
//! Phase 9 only clears the screen. Mesh and shader drawing arrive in phase 11; the
//! type exists now so the frame skeleton (state → clear → swap) is fixed before
//! anything is added to it.

use giochi_engine::perf::FrameCounters;
use giochi_engine::platform::window::Window;

use glow::HasContext;

use crate::context::{GlContext, GlState, InstancingSupport};
use crate::error::{Error3D, Result3D};
use crate::math3d::{BoundingSphere, Camera3D, Color3D, Frustum, Mat4, Transform3D, Vec3};
use crate::mesh::{Mesh, Vertex};
use crate::registry::HandleRegistry;
use crate::render3d::{
    Bloom, DirectionalLight, Fog, InstancedRenderer, Material, Texture3D, Upscaler,
};
use crate::shader::{BuiltinShader, Program};

/// Opaque handle to a mesh. `0` is invalid.
///
/// # C ABI
///
/// `typedef uint64_t GiochiMeshHandle;` (`docs/C_ABI_CONTRACT.md` §9.5).
pub type MeshHandle = u64;
/// Opaque handle to a shader program. `0` is invalid.
///
/// # C ABI
///
/// `typedef uint64_t GiochiShaderHandle;`.
pub type ShaderHandle = u64;
/// Opaque handle to a GL texture. `0` is invalid.
///
/// # C ABI
///
/// `typedef uint64_t GiochiGlTextureHandle;` (`docs/C_ABI_CONTRACT.md` §9.5).
pub type TextureHandle = u64;

/// Forces CPU frustum culling off when set to `1`.
///
/// The A/B switch the device measurement needs: on an R35S the frame is vsync-capped, so
/// the only observable difference is the number of draws submitted — and counting that
/// from a game binary requires the two arms to be the same binary. Same pattern as
/// [`FORCE_NO_VAO_ENV`](crate::mesh::FORCE_NO_VAO_ENV).
pub const FORCE_NO_CULLING_ENV: &str = "GIOCHI_FORCE_NO_CULLING";

/// Initial render scale, for a build that has no keyboard to press `F3`.
///
/// Parsed once in [`RenderContext3D::new`]; a value outside
/// [`MIN_SCALE`](crate::render3d::upscale::MIN_SCALE)..=[
/// `MAX_SCALE`](crate::render3d::upscale::MAX_SCALE) falls back to full resolution with a
/// warning, and `set_render_scale` still wins afterwards. Documented in `docs/3D.md`.
pub const RENDER_SCALE_ENV: &str = "GIOCHI_RENDER_SCALE";

/// The scale requested by [`RENDER_SCALE_ENV`], if it is usable.
fn render_scale_from_env() -> Option<f32> {
    let value = std::env::var(RENDER_SCALE_ENV).ok()?;
    let parsed = parse_render_scale(&value);
    if parsed.is_none() {
        log::warn!("{RENDER_SCALE_ENV}={value} is not a scale in 0.25..1.0; ignoring it");
    }
    parsed
}

/// Parses the variable's value. `1.0` and above mean "no scaling", which is `None`.
fn parse_render_scale(value: &str) -> Option<f32> {
    match value.trim().parse::<f32>() {
        Ok(scale) if scale.is_finite() && scale > 0.0 && scale < 1.0 => Some(scale),
        _ => None,
    }
}

fn culling_allowed() -> bool {
    !matches!(std::env::var(FORCE_NO_CULLING_ENV).as_deref(), Ok("1"))
}

/// The 3D renderer.
///
/// Deliberately **not** `#[repr(C)]`: it holds a `glow::Context`, which cannot cross a
/// C boundary. C consumers get an opaque pointer in phase 14 and reach it through
/// `giochi_renderer3d_*` functions, the same shape as `GiochiRenderContext` in 2D.
pub struct RenderContext3D {
    gl: GlContext,
    state: GlState,
    /// Viewport size in physical pixels, updated by `begin_frame`.
    drawable_size: (u32, u32),
    /// The one light every draw in the frame is shaded with.
    light: DirectionalLight,
    /// The distance fog every built-in shader applies. Disabled by default.
    fog: Fog,
    /// Whether draws outside the camera frustum are discarded on the CPU.
    ///
    /// On by default: it only ever removes work. A caller that wants the old
    /// submit-everything behaviour (an A/B measurement, or a debug view of what the
    /// driver clips) turns it off with [`RenderContext3D::set_frustum_culling`].
    frustum_culling: bool,
    /// Meshes discarded by the frustum since [`RenderContext3D::begin_frame`].
    frame_culled_draws: u32,
    /// Instances discarded by the frustum since the last frame.
    frame_culled_instances: u32,
    meshes: HandleRegistry<Mesh>,
    /// The OBJ file each mesh came from, when it came from one.
    ///
    /// Kept so a reload can rebuild the mesh without the caller tracking paths; a mesh
    /// built from vertices in memory has no entry and cannot be reloaded.
    mesh_sources: std::cell::RefCell<std::collections::HashMap<MeshHandle, std::path::PathBuf>>,
    shaders: HandleRegistry<Program>,
    /// Textures a mesh can sample. Separate from the 2D engine's `TextureRegistry`:
    /// those belong to a `sdl2::render` canvas, and this context draws with raw GLES
    /// (ADR-037), so one handle cannot serve both.
    textures: HandleRegistry<Texture3D>,
    /// Set when the frame renders below the window size; `None` is full resolution.
    ///
    /// Stored as the requested scale rather than as a `bool` so a resize can rebuild the
    /// target at the same ratio instead of silently dropping back to 1.0.
    render_scale: Option<f32>,
    /// Rebuilt on demand by `begin_frame`; `None` when neither scale nor bloom needs it.
    upscaler: Option<Upscaler>,
    /// Bloom settings, or `None` when the effect is off.
    ///
    /// Stored on the renderer rather than only on the upscaler because the target is
    /// rebuilt on resize: a resize must not silently turn the effect off.
    bloom: Option<Bloom>,
    /// The per-instance buffer, created with the context.
    ///
    /// `None` only when the driver refused the buffer, which is the same class of
    /// failure as a refused mesh. `draw_instanced` falls back to one draw per instance
    /// so the scene still renders, and logs the reason once.
    instanced: Option<InstancedRenderer>,
    /// Draw calls the last `draw_instanced` issued.
    ///
    /// Kept here rather than read from `InstancedRenderer`: the per-instance fallback
    /// never calls into that type, so asking it would report 0 while the frame issued N
    /// draws — the one number a caller uses to tell the two paths apart.
    last_instanced_draw_calls: u32,
    #[cfg(feature = "profiling")]
    counters: FrameCounters,
}

impl std::fmt::Debug for RenderContext3D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderContext3D")
            .field("version", &self.gl.version())
            .field("adapter", &self.gl.adapter())
            .field("state", &self.state)
            .field("drawable_size", &self.drawable_size)
            .field("light", &self.light)
            .field("meshes", &self.meshes.len())
            .field("shaders", &self.shaders.len())
            .field("textures", &self.textures.len())
            .finish_non_exhaustive()
    }
}

impl RenderContext3D {
    /// Wraps an existing GL context.
    pub fn new(gl: GlContext) -> Self {
        let state = GlState::default();
        // Apply once at construction so the first frame does not inherit whatever the
        // driver's default state happens to be.
        state.apply(gl.glow());

        // Built before the struct takes ownership of `gl`; the buffer belongs to this
        // context either way, and a refusal is handled here rather than in every caller.
        let instanced = match InstancedRenderer::new(gl.glow(), gl.instancing()) {
            Ok(instanced) => Some(instanced),
            Err(err) => {
                log::warn!("instanced drawing is unavailable: {err}");
                None
            }
        };

        Self {
            gl,
            state,
            drawable_size: (1, 1),
            light: DirectionalLight::sun(),
            fog: Fog::default(),
            frustum_culling: culling_allowed(),
            frame_culled_draws: 0,
            frame_culled_instances: 0,
            meshes: HandleRegistry::new(),
            mesh_sources: std::cell::RefCell::new(std::collections::HashMap::new()),
            shaders: HandleRegistry::new(),
            textures: HandleRegistry::new(),
            render_scale: render_scale_from_env(),
            upscaler: None,
            bloom: None,
            // `RenderContext3D::new` is infallible by contract, so a refused buffer
            // degrades to "draw one at a time" (below) rather than turning every caller
            // into a `Result`. The fallback draws the correct picture, only slower.
            instanced,
            last_instanced_draw_calls: 0,
            #[cfg(feature = "profiling")]
            counters: FrameCounters::new(),
        }
    }

    /// The glow function table, for the mesh and shader modules.
    pub fn glow(&self) -> &glow::Context {
        self.gl.glow()
    }

    /// The live GL state.
    pub fn state(&self) -> GlState {
        self.state
    }

    /// Replaces the GL state. Takes effect on the next [`RenderContext3D::begin_frame`].
    pub fn set_state(&mut self, state: GlState) {
        self.state = state;
    }

    /// Sets the colour the next frame is cleared with.
    pub fn set_clear_color(&mut self, color: Color3D) {
        self.state.clear_color = color.clamped();
    }

    /// Replaces the light every draw in the frame is shaded with.
    ///
    /// Sanitised here rather than at draw time so the cost is paid once per change: the
    /// per-draw path uploads already-valid numbers. Setting a light only affects
    /// shaders that read it ([`BuiltinShader::reads_lighting`]); on the others the
    /// uniforms are not present and the upload is skipped.
    pub fn set_light(&mut self, light: DirectionalLight) {
        self.light = light.sanitised();
    }

    /// The current light, as the shader sees it (already sanitised).
    pub fn light(&self) -> DirectionalLight {
        self.light
    }

    /// Replaces the distance fog applied by every built-in shader.
    ///
    /// Sanitised here, like [`Self::set_light`]: a caller cannot produce a `NaN` colour or
    /// a linear range that divides by zero. Fog is off until this is called; a scene that
    /// never sets it renders exactly as it did before fog existed.
    ///
    /// The uniforms are `u_fog_color`, `u_fog_start`, `u_fog_end`, `u_fog_density` and
    /// `u_fog_enabled`. A custom shader may declare any subset; an unknown uniform is
    /// skipped.
    pub fn set_fog(&mut self, fog: Fog) {
        self.fog = fog.sanitised();
    }

    /// The current fog, as the shader sees it (already sanitised).
    pub fn fog(&self) -> Fog {
        self.fog
    }

    /// Enables or disables the bloom (glow/blur) post-process.
    ///
    /// `None` is the default and keeps the pre-bloom path. `Some(Bloom::new())` turns on
    /// a half-resolution bright-pass + two-pass blur; the composite pass also performs
    /// the upscale, so bloom and [`Self::set_render_scale`] compose without an extra
    /// fullscreen pass.
    ///
    /// The target is rebuilt on the next [`Self::begin_frame`]; a driver that refuses
    /// the framebuffer degrades to no post-processing rather than a black screen.
    pub fn set_bloom(&mut self, bloom: Option<Bloom>) {
        let bloom = bloom.map(Bloom::sanitised);
        if bloom == self.bloom {
            return;
        }
        self.bloom = bloom;
        // The settings are baked into the pass's uniforms, so a change means a rebuilt
        // target; `resize` does that on the next frame with the real drawable size.
        self.destroy_upscaler();
    }

    /// The bloom settings in force, or `None` when the effect is off.
    pub fn bloom(&self) -> Option<Bloom> {
        self.bloom
    }

    /// Enables or disables CPU frustum culling.
    ///
    /// On by default. Turning it off submits every live mesh, which is useful for an
    /// A/B measurement and for seeing what the driver would have clipped.
    pub fn set_frustum_culling(&mut self, enabled: bool) {
        self.frustum_culling = enabled;
    }

    /// Whether CPU frustum culling is enabled.
    pub fn frustum_culling(&self) -> bool {
        self.frustum_culling
    }

    /// Meshes discarded by the frustum since the start of the current frame.
    ///
    /// A discarded mesh is a draw call the GPU never saw; this is the number the profiler
    /// and the hardware gate report. It resets in [`RenderContext3D::begin_frame`].
    pub fn frame_culled_draws(&self) -> u32 {
        self.frame_culled_draws
    }

    /// Instances discarded by the frustum since the start of the current frame.
    pub fn frame_culled_instances(&self) -> u32 {
        self.frame_culled_instances
    }

    /// The frustum for `camera`, or `None` when culling must not run.
    ///
    /// A camera that cannot produce a view-projection is an error, exactly as it is in
    /// [`Self::bind_and_upload`]: silently drawing with a stale matrix is how a frame ends
    /// up subtly wrong on a console.
    fn culling_frustum(&self, camera: &Camera3D) -> Result3D<Option<Frustum>> {
        if !self.frustum_culling {
            return Ok(None);
        }
        let resolved = camera.with_drawable_size(self.drawable_size.0, self.drawable_size.1);
        let view_proj = resolved
            .view_projection()
            .map_err(|reason| Error3D::InvalidArgument(reason.to_owned()))?;
        Ok(Frustum::from_view_projection(&view_proj))
    }

    /// Whether `mesh` transformed by `model` is entirely outside `frustum`.
    fn is_culled(&self, mesh: &Mesh, model: &Mat4, frustum: Option<&Frustum>) -> bool {
        let Some(frustum) = frustum else {
            return false;
        };
        let bounds: BoundingSphere = mesh.bounds().transformed(model);
        !frustum.intersects_sphere(&bounds)
    }

    /// Applies the state, sets the viewport and clears colour and depth.
    ///
    /// Every frame starts here. Depth is cleared every frame because a 3D scene that
    /// reuses the previous frame's depth buffer renders back-to-front garbage.
    ///
    /// The viewport is taken from the **window's real drawable size**, not from the
    /// configured size. On KMSDRM those differ: the backend is fullscreen-only and
    /// ignores the requested size (ADR-035), so a viewport built from the configuration
    /// would draw into the corner of a panel and clip the rest. This is why the window
    /// is a parameter rather than state captured at construction — it can be resized.
    pub fn begin_frame(&mut self, window: &Window) {
        let (width, height) = window.drawable_size();
        self.resize(width, height);

        self.state.apply(self.gl.glow());
        self.state.clear(self.gl.glow());

        #[cfg(feature = "profiling")]
        self.counters.reset();
        self.frame_culled_draws = 0;
        self.frame_culled_instances = 0;
    }

    /// Snapshot of the draw counters recorded since [`RenderContext3D::begin_frame`].
    ///
    /// Without the `profiling` feature every field is zero.
    pub fn frame_counters(&self) -> FrameCounters {
        #[cfg(feature = "profiling")]
        {
            self.counters
        }
        #[cfg(not(feature = "profiling"))]
        {
            FrameCounters::new()
        }
    }

    /// Switches polygon rasterisation between filled and wireframe.
    ///
    /// Wireframe is the fastest way to tell "the face was culled" from "the face was
    /// never drawn", so it belongs in the renderer rather than in an example.
    pub fn set_wireframe(&self, on: bool) {
        // SAFETY: `polygon_mode` is core GLES 2.0 (GL_LINE is the only alternative it
        // allows). A driver that rejects it raises GL_INVALID_ENUM, which
        // `take_gl_error` surfaces.
        unsafe {
            self.gl.glow().polygon_mode(
                glow::FRONT_AND_BACK,
                if on { glow::LINE } else { glow::FILL },
            );
        }
    }

    /// Sets the GL viewport to `width`x`height` and records it for the camera.
    ///
    /// Split out of [`RenderContext3D::begin_frame`] so a test can drive it without a
    /// window, and so callers that manage their own loop can call it exactly once.
    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);

        let Some(scale) = self.render_scale else {
            if self.bloom.is_some() {
                // Bloom needs a colour texture to read, even at full resolution. Fall
                // through with a scale of 1.0 instead of the early return below.
                return self.resize_post_process(width, height, crate::render3d::MAX_SCALE);
            }
            self.destroy_upscaler();
            // SAFETY: `viewport` and `bind_framebuffer` are core GLES 2.0, context current.
            unsafe {
                let gl = self.gl.glow();
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.viewport(0, 0, width as i32, height as i32);
            }
            self.drawable_size = (width, height);
            return;
        };

        self.resize_post_process(width, height, scale);
    }

    /// Builds the post-process target for `scale` and binds it, or falls back to the
    /// window framebuffer when the driver refuses it.
    fn resize_post_process(&mut self, width: u32, height: u32, scale: f32) {
        let stale = self.upscaler.as_ref().is_none_or(|upscaler| {
            upscaler.target_size() != (width, height) || upscaler.bloom() != self.bloom
        });
        if stale {
            self.destroy_upscaler();
            match Upscaler::new_with_bloom(self.gl.glow(), width, height, scale, self.bloom) {
                Ok(upscaler) => {
                    log::info!(
                        "rendering at {:?} and presenting at {width}x{height} (scale {scale}, bloom: {})",
                        upscaler.render_size(),
                        if self.bloom.is_some() { "on" } else { "off" }
                    );
                    self.upscaler = Some(upscaler);
                }
                Err(error) => {
                    // Falling back to full resolution is the right degradation: a
                    // refused framebuffer must not turn into a black screen.
                    log::warn!(
                        "could not create the {scale} render target ({error}); \
                         rendering at full resolution without post-processing"
                    );
                    self.render_scale = None;
                    self.bloom = None;
                    // SAFETY: as above.
                    unsafe {
                        let gl = self.gl.glow();
                        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                        gl.viewport(0, 0, width as i32, height as i32);
                    }
                    self.drawable_size = (width, height);
                    return;
                }
            }
        }

        self.drawable_size = self
            .upscaler
            .as_ref()
            .map_or((width, height), Upscaler::render_size);

        // SAFETY: the upscaler's buffers belong to this context, which is current.
        unsafe {
            let gl = self.gl.glow();
            if let Some(upscaler) = self.upscaler.as_ref() {
                upscaler.bind(gl);
            }
        }
    }

    /// Renders the next frames at `scale` of the window resolution.
    ///
    /// `None` (the default) renders at full resolution. A scale below `1.0` renders into
    /// a smaller framebuffer and stretches the result over the window with bilinear
    /// filtering; see [`Upscaler`]. [`MIN_SCALE`](crate::render3d::upscale::MIN_SCALE)
    /// and [`MAX_SCALE`](crate::render3d::upscale::MAX_SCALE) bound the value, and a
    /// `scale` of `1.0` is treated as `None`.
    ///
    /// Takes effect on the next [`RenderContext3D::begin_frame`].
    pub fn set_render_scale(&mut self, scale: Option<f32>) {
        let scale = scale.map(crate::render3d::upscale::sanitise_scale);
        let scale = scale.filter(|value| *value < crate::render3d::upscale::MAX_SCALE);
        if scale == self.render_scale {
            return;
        }
        self.render_scale = scale;
        // The target is rebuilt by the next `begin_frame` → `resize`, which is also the
        // only place that learns the real window size (KMSDRM ignores the requested one).
        self.destroy_upscaler();
    }

    /// The requested render scale, or `None` for full resolution.
    pub fn render_scale(&self) -> Option<f32> {
        self.render_scale
    }

    /// The size the scene is actually rendering at, which is smaller than
    /// [`RenderContext3D::drawable_size`] only if something is wrong.
    pub fn render_size(&self) -> (u32, u32) {
        self.upscaler
            .as_ref()
            .map_or(self.drawable_size, Upscaler::render_size)
    }

    fn destroy_upscaler(&mut self) {
        if let Some(upscaler) = self.upscaler.take() {
            // SAFETY: the upscaler's objects belong to this context, which is current,
            // and it is not used again.
            unsafe { upscaler.destroy(self.gl.glow()) };
        }
    }

    /// The viewport size last set, in physical pixels.
    ///
    /// Feed this to [`Camera3D::with_drawable_size`](crate::math3d::Camera3D::with_drawable_size)
    /// once per frame: it is the real surface, which on a console is the panel and not
    /// what the configuration asked for.
    pub fn drawable_size(&self) -> (u32, u32) {
        self.drawable_size
    }

    /// Aspect ratio of the last viewport, or `1.0` before the first frame.
    pub fn aspect(&self) -> f32 {
        let (width, height) = self.drawable_size;
        width as f32 / height as f32
    }

    /// Presents the back buffer, upscaling it first when a scale is set.
    pub fn end_frame(&self, window: &Window) {
        if let Some(upscaler) = self.upscaler.as_ref() {
            // SAFETY: the low-resolution frame is complete and the context is current.
            unsafe { upscaler.blit(self.gl.glow()) };
        }
        crate::context::swap(window);
    }

    /// Convenience for the phase 9 demo: clear with `color` and present.
    pub fn clear(&mut self, window: &Window, color: Color3D) {
        self.set_clear_color(color);
        self.begin_frame(window);
        self.end_frame(window);
    }

    /// GLES version the driver gave us.
    pub fn gles_version(&self) -> crate::context::GlesVersion {
        self.gl.version()
    }

    /// The driver's renderer string.
    pub fn adapter(&self) -> &str {
        self.gl.adapter()
    }

    /// Whether GLES 3.0-only features are available.
    pub fn supports_gles3(&self) -> bool {
        self.gl.supports_gles3()
    }

    /// Pops one GL error and clears it, returning `0` when there was none.
    ///
    /// `glGetError` keeps a queue; draining it matters because a stale error from
    /// start-up would otherwise be attributed to whichever frame happened to read it.
    /// The smoke example asserts this after every frame, which is how a broken state
    /// setup shows up as a failure instead of as a black screen.
    pub fn take_gl_error(&self) -> u32 {
        // SAFETY: `get_error` is core GLES 2.0 and the context is current.
        let code = unsafe { self.gl.glow().get_error() };

        if code != glow::NO_ERROR {
            log::error!("GL error 0x{code:04x}");
        }

        code
    }

    /// Reads back `width`x`height` RGBA8 pixels from the current read buffer.
    ///
    /// Exists so a test can assert on the *pixels* rather than on the absence of an
    /// error: "the clear call was issued" and "the surface is that colour" are
    /// different claims. Returns bottom-up rows, as GL does.
    ///
    /// # Errors
    ///
    /// [`Error3D::InvalidArgument`] for a zero or absurdly large region — a 16 K
    /// read-back is 1 GiB of allocation and is never what a caller meant.
    pub fn read_pixels(&self, width: u32, height: u32) -> crate::error::Result3D<Vec<u8>> {
        const MAX_DIMENSION: u32 = 8192;

        if width == 0 || height == 0 {
            return Err(crate::error::Error3D::InvalidArgument(
                "read_pixels needs a non-zero region".to_owned(),
            ));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(crate::error::Error3D::InvalidArgument(format!(
                "read_pixels region {width}x{height} exceeds {MAX_DIMENSION}"
            )));
        }

        let mut buffer = vec![0u8; width as usize * height as usize * 4];

        // With a scale set the scene lived in an off-screen target, and `glReadPixels`
        // reads whatever is bound. The caller asking for "the frame" means the presented
        // picture, so the upscale pass runs here if it has not already: a capture of the
        // low-resolution buffer would be a smaller image than the caller asked for and
        // would look like a bug in the caller.
        if let Some(upscaler) = self.upscaler.as_ref() {
            // SAFETY: the low-resolution frame is complete and the context is current.
            unsafe { upscaler.blit(self.gl.glow()) };
        }

        // SAFETY: `buffer` is exactly `width * height * 4` bytes, which is what
        // `glReadPixels` writes for RGBA/UNSIGNED_BYTE. The context is current.
        unsafe {
            self.gl.glow().read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                // glow 0.18 envolveu o destino em `Option`: `Slice(Some(..))` é
                // "leia para este buffer", e `Slice(None)` agora significa "use o
                // PBO ligado a PACK_BUFFER" — que é outra operação. Sem o `Some`,
                // o 0.18 não compila; com o `None` antigo, leria para o PBO.
                glow::PixelPackData::Slice(Some(buffer.as_mut_slice())),
            );
        }

        Ok(buffer)
    }

    // ---- meshes ----------------------------------------------------------

    /// Uploads a mesh and returns its handle.
    ///
    /// Normals are made usable before upload: a non-unit one is renormalised and a zero
    /// or non-finite one is derived from the triangles. That is not cosmetic —
    /// `normalize(vec3(0.0))` is undefined in GLSL ES 1.00, so a zero normal renders as
    /// ambient-only grey on one driver and `NaN`/black on another, with no GL error.
    ///
    /// # Errors
    ///
    /// [`Error3D::InvalidArgument`] for an empty mesh or an out-of-range index;
    /// [`Error3D::GlObject`] when the driver refuses a buffer.
    pub fn create_mesh(&mut self, vertices: &[Vertex], indices: &[u32]) -> Result3D<MeshHandle> {
        // Only copy when there is something to fix, so the primitives and the OBJ loader
        // (both already normalised) keep uploading the caller's buffer directly.
        let repaired;
        let vertices = if crate::mesh::needs_normal_repair(vertices) {
            let mut copy = vertices.to_vec();
            crate::mesh::prepare_normals(&mut copy, indices);
            repaired = copy;
            repaired.as_slice()
        } else {
            vertices
        };

        let mesh = Mesh::from_vertices_indices(self.gl.glow(), vertices, indices)?;
        Ok(self.meshes.insert(mesh))
    }

    /// Uploads one of the procedural primitives.
    ///
    /// The example uses this rather than a committed `.obj`; see
    /// [`crate::mesh::cube`] for why.
    pub fn create_cube_mesh(&mut self, size: f32) -> Result3D<MeshHandle> {
        let (vertices, indices) = crate::mesh::cube(size);
        self.create_mesh(&vertices, &indices)
    }

    /// Uploads a procedural ball (UV sphere).
    ///
    /// `radius` is the sphere's radius, which the call site also needs for the offset
    /// above the surface, so naming it here keeps the two in step.
    pub fn create_sphere_mesh(
        &mut self,
        radius: f32,
        rings: u32,
        segments: u32,
    ) -> Result3D<MeshHandle> {
        let (vertices, indices) = crate::mesh::sphere(radius, rings, segments);
        self.create_mesh(&vertices, &indices)
    }

    /// Uploads the procedural floor plane.
    pub fn create_plane_mesh(&mut self, size: f32, subdivisions: u32) -> Result3D<MeshHandle> {
        let (vertices, indices) = crate::mesh::plane(size, subdivisions);
        self.create_mesh(&vertices, &indices)
    }

    /// Loads an OBJ file and uploads it.
    ///
    /// The path is remembered, which is what makes [`Self::reload_mesh`] possible.
    pub fn load_obj_mesh(&mut self, path: &std::path::Path) -> Result3D<MeshHandle> {
        let (vertices, indices) = crate::mesh::load_obj(path)?;
        let handle = self.create_mesh(&vertices, &indices)?;
        self.mesh_sources
            .borrow_mut()
            .insert(handle, path.to_path_buf());
        Ok(handle)
    }

    /// Loads a `.gltf`/`.glb` and uploads one mesh per primitive.
    ///
    /// Each entry is the uploaded mesh and the material the primitive named, so a caller can
    /// draw a model's pieces with their own colours. The full model (with its node transforms
    /// already baked into the vertices) is returned alongside, which is what a caller wants
    /// for bounds, a summary line or a collision shape.
    ///
    /// glTF meshes are **not** registered for [`Self::reload_mesh`]: hot reload rebuilds a
    /// mesh from one file, and a glTF file holds several primitives that would each need to
    /// find their own index again. OBJ keeps that path until it is worth the bookkeeping.
    ///
    /// # Errors
    ///
    /// [`Error3D::Asset`] when the file cannot be parsed, or [`Error3D::GlObject`] when a
    /// primitive cannot be uploaded.
    pub fn load_gltf_meshes(
        &mut self,
        path: &std::path::Path,
    ) -> Result3D<crate::mesh::GltfLoaded> {
        let model = crate::mesh::load_gltf(path)?;
        let mut primitives = Vec::with_capacity(model.primitives.len());
        for primitive in &model.primitives {
            let handle = self.create_mesh(&primitive.vertices, &primitive.indices)?;
            primitives.push((handle, primitive.material.clone()));
        }
        Ok(crate::mesh::GltfLoaded { model, primitives })
    }

    /// Loads an OBJ and uploads one mesh per object/material group.
    ///
    /// A file with several `usemtl` blocks is split by `tobj` into several models; this
    /// keeps those pieces separate so a caller can draw each with its own diffuse colour
    /// or `map_Kd` texture. [`Self::load_obj_mesh`] remains the one-mesh API and is
    /// unchanged.
    ///
    /// The handles are **not** registered for [`Self::reload_mesh`]: a reload of one piece
    /// would need the file's group index, and replacing it with the merged mesh would be
    /// worse than no reload.
    ///
    /// # Errors
    ///
    /// [`Error3D::Asset`] when the file cannot be parsed, or [`Error3D::GlObject`] when a
    /// primitive cannot be uploaded.
    pub fn load_obj_meshes(&mut self, path: &std::path::Path) -> Result3D<crate::mesh::ObjLoaded> {
        let primitives = crate::mesh::load_obj_primitives(path)?;
        let mut uploaded = Vec::with_capacity(primitives.len());
        for primitive in &primitives {
            let handle = self.create_mesh(&primitive.vertices, &primitive.indices)?;
            uploaded.push((handle, primitive.material.clone()));
        }
        Ok(crate::mesh::ObjLoaded {
            primitives: uploaded,
        })
    }

    /// The OBJ file `handle` was loaded from, or `None` for a generated mesh.
    pub fn mesh_source(&self, handle: MeshHandle) -> Option<std::path::PathBuf> {
        self.mesh_sources.borrow().get(&handle).cloned()
    }

    /// Rebuilds `handle` from the OBJ file it was loaded from, keeping the handle.
    ///
    /// The new geometry is parsed and uploaded **before** the old mesh is released, so a
    /// half-written file leaves the previous mesh on screen.
    ///
    /// # Errors
    ///
    /// [`Error3D::Asset`] when the file cannot be read or parsed,
    /// [`Error3D::InvalidArgument`] for a generated
    /// mesh, and [`Error3D::GlObject`] for an unknown handle.
    pub fn reload_mesh(&mut self, handle: MeshHandle) -> Result3D<()> {
        let Some(path) = self.mesh_source(handle) else {
            return Err(Error3D::Asset(
                "mesh was not loaded from a file, so it cannot be reloaded".to_owned(),
            ));
        };

        let (vertices, indices) = crate::mesh::load_obj(&path)?;
        let replacement = Mesh::from_vertices_indices(self.gl.glow(), &vertices, &indices)?;

        let Some(previous) = self.meshes.replace(handle, replacement) else {
            return Err(Error3D::GlObject(format!(
                "mesh handle {handle} is not live"
            )));
        };

        match std::rc::Rc::try_unwrap(previous) {
            Ok(previous) => previous.destroy(self.gl.glow()),
            Err(_) => log::warn!(
                "mesh {handle} is still referenced elsewhere; the previous GL objects leaked"
            ),
        }
        Ok(())
    }

    /// Releases a mesh. Returns `false` for `0` or an already-destroyed handle.
    pub fn destroy_mesh(&mut self, handle: MeshHandle) -> bool {
        // `take`, not `get`: `get` clones the `Rc`, and `Rc::try_unwrap` never succeeds on
        // a count of two — so every mesh used to keep its VAO, VBO and EBO alive in the
        // driver while the registry reported it gone. See `HandleRegistry::take`.
        let Some(mesh) = self.meshes.take(handle) else {
            return false;
        };

        // The unwrap can still fail when a caller holds a clone. That is now a real
        // fault worth reporting: the entry is gone either way, so the objects leak unless
        // the caller drops its clone first.
        match std::rc::Rc::try_unwrap(mesh) {
            Ok(mesh) => mesh.destroy(self.gl.glow()),
            Err(_) => {
                log::warn!("mesh {handle} is still referenced elsewhere; GL objects leaked");
            }
        }
        self.mesh_sources.borrow_mut().remove(&handle);

        true
    }

    /// Number of live meshes.
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    /// Index count of `handle`, or `0` for an unknown handle.
    pub fn mesh_index_count(&self, handle: MeshHandle) -> u32 {
        self.meshes
            .get(handle)
            .map(|mesh| mesh.index_count())
            .unwrap_or(0)
    }

    /// Vertex count of `handle`, or `0` for an unknown handle.
    pub fn mesh_vertex_count(&self, handle: MeshHandle) -> u32 {
        self.meshes
            .get(handle)
            .map(|mesh| mesh.vertex_count())
            .unwrap_or(0)
    }

    /// Whether `handle` uses a vertex array object.
    ///
    /// Exposed because the two attribute paths are genuinely different code and a test
    /// has to be able to assert which one ran.
    pub fn mesh_uses_vao(&self, handle: MeshHandle) -> bool {
        self.meshes
            .get(handle)
            .map(|mesh| mesh.uses_vao())
            .unwrap_or(false)
    }

    // ---- shaders ---------------------------------------------------------

    /// Compiles one of the built-in shaders.
    pub fn create_builtin_shader(&mut self, which: BuiltinShader) -> Result3D<ShaderHandle> {
        let program = Program::from_source(
            self.gl.glow(),
            which.vertex_source(),
            which.fragment_source(),
        )?;
        Ok(self.shaders.insert(program))
    }

    /// Recompiles a shader in place from new sources on disk, keeping the handle.
    ///
    /// This is the reload primitive. It compiles the **new** program first and only
    /// then swaps it into the registry, so a shader with a syntax error leaves the
    /// previous program alive and the frame continues — which is the difference between
    /// a hot reload and a crash.
    ///
    /// Uniform values recorded by the old program (when capture is on) are replayed into
    /// the new one; see [`crate::shader::Program::set_capture`].
    ///
    /// # Errors
    ///
    /// [`Error3D::Asset`] when a file cannot be read, [`Error3D::Shader`] with the
    /// driver's complete log when compilation or linking fails, and [`Error3D::GlObject`]
    /// for an unknown handle. On every error path the previous program is untouched.
    pub fn reload_shader_sources(
        &mut self,
        handle: ShaderHandle,
        vertex_path: &std::path::Path,
        fragment_path: &std::path::Path,
    ) -> Result3D<()> {
        let Some(previous) = self.shaders.get(handle) else {
            return Err(Error3D::GlObject(format!(
                "shader handle {handle} is not live"
            )));
        };

        let vertex = std::fs::read_to_string(vertex_path).map_err(|err| {
            Error3D::Asset(format!(
                "failed to read vertex shader '{}': {err}",
                vertex_path.display()
            ))
        })?;
        let fragment = std::fs::read_to_string(fragment_path).map_err(|err| {
            Error3D::Asset(format!(
                "failed to read fragment shader '{}': {err}",
                fragment_path.display()
            ))
        })?;

        // Compile before touching the registry: `?` here leaves the old program in use.
        let program = Program::from_source(self.gl.glow(), &vertex, &fragment)?;
        program.inherit_retained(&previous);
        program.bind(self.gl.glow());
        let applied = program.apply_retained(self.gl.glow());
        if applied > 0 {
            log::debug!("shader {handle}: {applied} uniform(s) re-applied after the reload");
        }

        // Release our clone before swapping, otherwise the registry's reference is the
        // second one and `try_unwrap` below can never succeed.
        drop(previous);

        let Some(previous) = self.shaders.replace(handle, program) else {
            return Err(Error3D::GlObject(format!(
                "shader handle {handle} disappeared during the reload"
            )));
        };

        // The old GL program has to be deleted explicitly; dropping the Rust value would
        // leak the driver object. A clone held by a draw call that outlived the frame is
        // the only case where that is impossible, and it is worth a warning.
        match std::rc::Rc::try_unwrap(previous) {
            Ok(previous) => previous.destroy(self.gl.glow()),
            Err(_) => log::warn!(
                "shader {handle} is still referenced elsewhere; the previous GL program leaked"
            ),
        }
        Ok(())
    }

    /// Compiles a vertex/fragment pair read from disk.
    ///
    /// R10: a user shader is a file, never a string embedded in the caller's binary.
    pub fn load_shader(
        &mut self,
        vertex_path: &std::path::Path,
        fragment_path: &std::path::Path,
    ) -> Result3D<ShaderHandle> {
        let vertex = std::fs::read_to_string(vertex_path).map_err(|err| {
            Error3D::Asset(format!(
                "failed to read vertex shader '{}': {err}",
                vertex_path.display()
            ))
        })?;
        let fragment = std::fs::read_to_string(fragment_path).map_err(|err| {
            Error3D::Asset(format!(
                "failed to read fragment shader '{}': {err}",
                fragment_path.display()
            ))
        })?;

        let program = Program::from_source(self.gl.glow(), &vertex, &fragment)?;
        // A shader that came from a file is a shader somebody edits, so it is also the
        // one hot reload replays uniforms into. Capture is off for the built-ins, which
        // never reload and sit on the per-draw path (ADR-048).
        program.set_capture(true);
        Ok(self.shaders.insert(program))
    }

    /// Releases a shader program. Returns `false` for `0` or an unknown handle.
    pub fn destroy_shader(&mut self, handle: ShaderHandle) -> bool {
        // `take`, not `get`: see `destroy_mesh` and `HandleRegistry::take`. Using `get`
        // here meant the GL program was never deleted.
        let Some(program) = self.shaders.take(handle) else {
            return false;
        };

        match std::rc::Rc::try_unwrap(program) {
            Ok(program) => program.destroy(self.gl.glow()),
            Err(_) => {
                log::warn!("shader {handle} is still referenced elsewhere; GL objects leaked");
            }
        }

        true
    }

    /// Number of live shader programs.
    pub fn shader_count(&self) -> usize {
        self.shaders.len()
    }

    /// Turns uniform recording on or off for one shader.
    ///
    /// Shaders loaded with [`Self::load_shader`] record by default, because they are the
    /// ones a reload has to replay constants into. Turning it off saves a hash write per
    /// uniform per draw on a program that will never be reloaded. Returns `false` for an
    /// unknown handle.
    pub fn set_shader_capture(&mut self, handle: ShaderHandle, on: bool) -> bool {
        match self.shaders.get(handle) {
            Some(program) => {
                program.set_capture(on);
                true
            }
            None => false,
        }
    }

    /// Whether `handle` records its uniforms, or `None` for an unknown handle.
    pub fn shader_captures_uniforms(&self, handle: ShaderHandle) -> Option<bool> {
        self.shaders
            .get(handle)
            .map(|program| program.capture_enabled())
    }

    /// How many uniform values `handle` has recorded, or `None` for an unknown handle.
    pub fn shader_retained_uniforms(&self, handle: ShaderHandle) -> Option<usize> {
        self.shaders
            .get(handle)
            .map(|program| program.retained_count())
    }

    // ---- textures --------------------------------------------------------

    /// Decodes an image file and uploads it as a GL texture.
    ///
    /// Use it with [`BuiltinShader::Textured`] and
    /// [`RenderContext3D::draw_mesh_textured`]. The mesh must carry UVs — every
    /// primitive and every OBJ loaded by this crate does, so the only case that does
    /// not is a hand-built [`Vertex::flat`] mesh.
    ///
    /// # Errors
    ///
    /// [`Error3D::Asset`] when the file cannot be read or decoded, and
    /// [`Error3D::GlObject`] when the driver refuses the upload.
    pub fn create_texture(&mut self, path: &std::path::Path) -> Result3D<TextureHandle> {
        let texture = Texture3D::from_file(self.gl.glow(), path)?;
        Ok(self.textures.insert(texture))
    }

    /// Uploads raw RGBA8 pixels, for procedurally generated textures.
    ///
    /// `pixels` must be exactly `width * height * 4` bytes.
    pub fn create_texture_from_rgba(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result3D<TextureHandle> {
        let texture = Texture3D::from_rgba8(self.gl.glow(), width, height, pixels)?;
        Ok(self.textures.insert(texture))
    }

    /// [`RenderContext3D::create_texture_from_rgba`] **sem** mipmap.
    ///
    /// Acréscimo **deste recorte**, não da engine de origem (continua ausente na
    /// `v0.5.4`): existe para atlas de sprites, onde o filtro trilinear de um
    /// nível reduzido puxa o texel da célula vizinha. Ver
    /// [`Texture3D::from_rgba8_no_mipmap`].
    pub fn create_texture_from_rgba_no_mipmap(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result3D<TextureHandle> {
        let texture = Texture3D::from_rgba8_no_mipmap(self.gl.glow(), width, height, pixels)?;
        Ok(self.textures.insert(texture))
    }

    /// Releases a texture. Returns `false` for `0` or an unknown handle.
    pub fn destroy_texture(&mut self, handle: TextureHandle) -> bool {
        // `take` so `Rc::try_unwrap` can succeed; `get` clones and leaks the GL name
        // (the same trap `destroy_mesh` documents).
        let Some(texture) = self.textures.take(handle) else {
            return false;
        };

        match std::rc::Rc::try_unwrap(texture) {
            Ok(texture) => texture.destroy(self.gl.glow()),
            Err(_) => {
                log::warn!("texture {handle} is still referenced elsewhere; GL object leaked");
            }
        }

        true
    }

    /// Pixel size of a texture, or `None` for an unknown handle.
    pub fn texture_size(&self, handle: TextureHandle) -> Option<(u32, u32)> {
        self.textures
            .get(handle)
            .map(|texture| (texture.width(), texture.height()))
    }

    /// Number of live textures.
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// Releases every mesh and shader, then reports whether anything is left.
    ///
    /// Exists for an orderly shutdown and for the leak check the demo prints: after
    /// destroying its resources a game should see `true` here. Anything still held
    /// elsewhere (an `Rc` clone) leaks, and that is worth surfacing rather than hiding.
    pub fn release_all(&mut self) -> bool {
        // A registry that empties is not the same claim as "the GL objects are gone": if a
        // caller still holds a clone, `destroy_*` logs the leak and the entry disappears
        // anyway. Counting the references first is what lets this answer the second
        // question, which is the one every caller of this function actually asks.
        let mut leaked = 0;
        for handle in self.meshes.handles() {
            if self.meshes.strong_count(handle) > Some(1) {
                leaked += 1;
            }
            self.destroy_mesh(handle);
        }
        for handle in self.shaders.handles() {
            if self.shaders.strong_count(handle) > Some(1) {
                leaked += 1;
            }
            self.destroy_shader(handle);
        }
        for handle in self.textures.handles() {
            if self.textures.strong_count(handle) > Some(1) {
                leaked += 1;
            }
            self.destroy_texture(handle);
        }

        // Not a handle either: the render target is rebuilt on demand, so dropping it
        // here releases the framebuffer, its attachments and the upscale program.
        self.destroy_upscaler();

        // The instance buffer is not a handle, so nothing can hold a clone of it: after
        // this the renderer has no GL objects at all. It is safe because `meshes` is
        // empty, and `draw_instanced` returns `Ok(0)` for an unknown mesh before it can
        // reach the buffer.
        if let Some(instanced) = self.instanced.take() {
            // SAFETY: the context is current (this is the same requirement every other
            // `destroy_*` here has) and the buffer is not used again.
            unsafe { instanced.destroy(self.gl.glow()) };
        }

        if leaked > 0 {
            log::warn!("{leaked} resource(s) were still referenced elsewhere and leaked");
        }

        self.meshes.is_empty() && self.shaders.is_empty() && self.textures.is_empty() && leaked == 0
    }

    // ---- drawing ---------------------------------------------------------

    /// Uploads the matrices and the light for one draw, binding `program` first.
    ///
    /// Shared by both draw entry points: a uniform that one of them forgets is a scene
    /// that is lit differently depending on which function drew it, which is close to
    /// impossible to spot on a console.
    fn bind_and_upload(
        &self,
        program: &Program,
        model: &Transform3D,
        camera: &Camera3D,
    ) -> Result3D<()> {
        self.bind_and_upload_matrix(program, &model.matrix(), camera)
    }

    /// [`RenderContext3D::bind_and_upload`] for a precomputed model matrix.
    ///
    /// `draw_instanced`'s fallback already holds matrices, and converting one back into
    /// a `Transform3D` (extracting a rotation from a matrix) would cost more than the
    /// uniform it sets — and could disagree with the instanced path's picture, which is
    /// the one thing an A/B cannot tolerate.
    fn bind_and_upload_matrix(
        &self,
        program: &Program,
        model_matrix: &Mat4,
        camera: &Camera3D,
    ) -> Result3D<()> {
        // The camera may legitimately be unresolved (aspect 0.0), and silently drawing
        // with a stale projection is how a frame ends up subtly wrong on a console.
        let resolved = camera.with_drawable_size(self.drawable_size.0, self.drawable_size.1);
        let view_proj = resolved
            .view_projection()
            .map_err(|reason| Error3D::InvalidArgument(reason.to_owned()))?;

        let gl = self.gl.glow();
        program.bind(gl);
        program.set_mat4(gl, "u_view_proj", &view_proj);

        program.set_mat4(gl, "u_model", model_matrix);
        // Phong reads normals through this; the flat and textured shaders do not have
        // the uniform, and `set_mat4` skips an unknown name.
        program.set_mat4(gl, "u_normal_matrix", &model_matrix.normal_matrix());

        self.upload_light_and_camera(program, &resolved);
        Ok(())
    }

    /// Binds `program` and uploads everything that does not depend on the model matrix.
    ///
    /// Used directly by [`RenderContext3D::draw_instanced`], where there is no single
    /// model matrix: the shader takes it from the per-instance attributes.
    fn bind_and_upload_shared(&self, program: &Program, camera: &Camera3D) -> Result3D<()> {
        let resolved = camera.with_drawable_size(self.drawable_size.0, self.drawable_size.1);
        let view_proj = resolved
            .view_projection()
            .map_err(|reason| Error3D::InvalidArgument(reason.to_owned()))?;

        let gl = self.gl.glow();
        program.bind(gl);
        program.set_mat4(gl, "u_view_proj", &view_proj);
        self.upload_light_and_camera(program, &resolved);
        Ok(())
    }

    fn upload_light_and_camera(&self, program: &Program, resolved: &Camera3D) {
        let gl = self.gl.glow();
        // Lighting. `u_light_color` is a `vec3`, so it goes through `set_vec3` and not
        // `set_color`: `glUniform4fv` on a `vec3` uniform is GL_INVALID_OPERATION, and
        // the scene would render black with the error only surfacing in `take_gl_error`.
        let light = self.light;
        program.set_vec3(gl, "u_light_direction", light.direction);
        program.set_vec3(
            gl,
            "u_light_color",
            crate::math3d::Vec3::new(light.color.r, light.color.g, light.color.b),
        );
        program.set_f32(gl, "u_ambient_strength", light.ambient);
        program.set_f32(gl, "u_specular_strength", light.specular);
        program.set_f32(gl, "u_shininess", light.shininess);
        program.set_vec3(gl, "u_camera_position", resolved.position);

        // Fog is uploaded for every built-in, including when disabled: the shader's
        // first branch multiplies by zero, which is cheaper than a shader variant. The
        // colour is a `vec3`, so it goes through `set_vec3` for the same reason the light
        // colour does.
        let fog = self.fog;
        program.set_vec3(
            gl,
            "u_fog_color",
            Vec3::new(fog.color.r, fog.color.g, fog.color.b),
        );
        program.set_f32(gl, "u_fog_start", fog.start);
        program.set_f32(gl, "u_fog_end", fog.end);
        program.set_f32(gl, "u_fog_density", fog.density);
        program.set_f32(
            gl,
            "u_fog_enabled",
            if fog.is_enabled() { 1.0 } else { 0.0 },
        );
    }

    /// Draws `mesh` with `shader` at `model`, seen through `camera`.
    ///
    /// Uniforms are set every call rather than cached per (mesh, shader) pair: with a
    /// handful of draws per frame the bookkeeping would cost more than the two
    /// `glUniformMatrix4fv` calls it saves, and stale-model bugs are expensive.
    ///
    /// The colour is the clear colour, which makes a quick "does it draw" testable
    /// without choosing a colour first. Use [`RenderContext3D::draw_mesh_colored`] for
    /// anything real.
    ///
    /// Returns `false` when either handle is unknown, so a caller can tell "drew
    /// nothing" from "drew a degenerate frame".
    pub fn draw_mesh(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        model: &Transform3D,
        camera: &Camera3D,
    ) -> Result3D<bool> {
        let Some(mesh) = self.meshes.get(mesh) else {
            return Ok(false);
        };
        let Some(program) = self.shaders.get(shader) else {
            return Ok(false);
        };

        let frustum = self.culling_frustum(camera)?;
        if self.is_culled(&mesh, &model.matrix(), frustum.as_ref()) {
            self.frame_culled_draws = self.frame_culled_draws.saturating_add(1);
            return Ok(true);
        }

        self.bind_and_upload(&program, model, camera)?;

        // The flat shader reads `u_color`; a textured one reads `u_tint`. Setting both
        // is free (a missing uniform is cached as `None` and skipped).
        let gl = self.gl.glow();
        let colour = self.state.clear_color;
        program.set_color(gl, "u_color", colour);
        program.set_color(gl, "u_tint", Color3D::WHITE);

        mesh.draw(gl, &program);

        #[cfg(feature = "profiling")]
        self.counters.record_mesh(
            u64::from(mesh.vertex_count()),
            u64::from(mesh.vertex_count()) * std::mem::size_of::<Vertex>() as u64,
        );

        Ok(true)
    }

    /// Draws `mesh` with an explicit colour, overriding the clear colour.
    pub fn draw_mesh_colored(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        model: &Transform3D,
        camera: &Camera3D,
        colour: Color3D,
    ) -> Result3D<bool> {
        let Some(mesh) = self.meshes.get(mesh) else {
            return Ok(false);
        };
        let Some(program) = self.shaders.get(shader) else {
            return Ok(false);
        };

        let frustum = self.culling_frustum(camera)?;
        if self.is_culled(&mesh, &model.matrix(), frustum.as_ref()) {
            self.frame_culled_draws = self.frame_culled_draws.saturating_add(1);
            return Ok(true);
        }

        self.bind_and_upload(&program, model, camera)?;
        program.set_color(self.gl.glow(), "u_color", colour.clamped());

        mesh.draw(self.gl.glow(), &program);

        #[cfg(feature = "profiling")]
        self.counters.record_mesh(
            u64::from(mesh.vertex_count()),
            u64::from(mesh.vertex_count()) * std::mem::size_of::<Vertex>() as u64,
        );

        Ok(true)
    }

    /// Draws `mesh` with a full surface description (colour, emissive, metalness, roughness).
    ///
    /// This is the call a scene or a glTF import wants: it is
    /// [`Self::draw_mesh_colored`] plus the two uniforms that make a metal look like metal and
    /// an emissive surface look lit. Shaders that do not declare the extra uniforms skip them
    /// (a missing uniform is cached as `None`), so passing a `Flat` shader here is harmless and
    /// draws the plain colour.
    pub fn draw_mesh_material(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        model: &Transform3D,
        camera: &Camera3D,
        material: &Material,
    ) -> Result3D<bool> {
        let Some(mesh) = self.meshes.get(mesh) else {
            return Ok(false);
        };
        let Some(program) = self.shaders.get(shader) else {
            return Ok(false);
        };

        let frustum = self.culling_frustum(camera)?;
        if self.is_culled(&mesh, &model.matrix(), frustum.as_ref()) {
            self.frame_culled_draws = self.frame_culled_draws.saturating_add(1);
            return Ok(true);
        }

        self.bind_and_upload(&program, model, camera)?;

        let gl = self.gl.glow();
        program.set_color(gl, "u_color", material.base_color.clamped());
        program.set_color(gl, "u_tint", Color3D::WHITE);
        // `u_emissive` is a `vec3`: uploading it with `glUniform4f` is legal GLSL but some
        // drivers answer `GL_INVALID_OPERATION`, which shows up as a frame that fails to
        // draw with no clue why (measured on radeonsi with the GLES 3.2 path).
        let emissive = material.emissive.clamped();
        program.set_vec3(
            gl,
            "u_emissive",
            Vec3::new(emissive.r, emissive.g, emissive.b),
        );
        program.set_f32(gl, "u_metallic", material.metallic.clamp(0.0, 1.0));
        // The material's roughness wins over the light's global exponent when it set one;
        // the light stays the fallback so a scene that never mentions materials keeps the
        // look it had.
        if (material.roughness - Material::ROUGHNESS_FROM_SHININESS).abs() > f32::EPSILON {
            program.set_f32(gl, "u_shininess", material.resolved_shininess());
        }

        mesh.draw(gl, &program);

        #[cfg(feature = "profiling")]
        self.counters.record_mesh(
            u64::from(mesh.vertex_count()),
            u64::from(mesh.vertex_count()) * std::mem::size_of::<Vertex>() as u64,
        );

        Ok(true)
    }

    /// Draws `mesh` sampling `texture`, with `tint` multiplied over the sample.
    ///
    /// `shader` must declare `uniform sampler2D u_texture` — [`BuiltinShader::Textured`]
    /// does, and a custom shader may. The texture is bound to unit 0 and the sampler
    /// uniform is pointed at it; binding one without the other is a black mesh with no
    /// GL error, which is why both happen inside this function.
    ///
    /// `tint` is multiplied into the sampled colour, so [`Color3D::WHITE`] shows the
    /// image unchanged and a lower alpha fades it.
    ///
    /// Returns `false` when any of the three handles is unknown.
    pub fn draw_mesh_textured(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        texture: TextureHandle,
        model: &Transform3D,
        camera: &Camera3D,
        tint: Color3D,
    ) -> Result3D<bool> {
        let Some(mesh) = self.meshes.get(mesh) else {
            return Ok(false);
        };
        let Some(program) = self.shaders.get(shader) else {
            return Ok(false);
        };
        let Some(texture) = self.textures.get(texture) else {
            return Ok(false);
        };

        let frustum = self.culling_frustum(camera)?;
        if self.is_culled(&mesh, &model.matrix(), frustum.as_ref()) {
            self.frame_culled_draws = self.frame_culled_draws.saturating_add(1);
            return Ok(true);
        }

        self.bind_and_upload(&program, model, camera)?;

        let gl = self.gl.glow();
        program.set_texture(gl, "u_texture", texture.gl_name(), 0);
        program.set_color(gl, "u_tint", tint.clamped());

        mesh.draw(gl, &program);

        #[cfg(feature = "profiling")]
        self.counters.record_mesh(
            u64::from(mesh.vertex_count()),
            u64::from(mesh.vertex_count()) * std::mem::size_of::<Vertex>() as u64,
        );

        Ok(true)
    }

    /// Draws `instances` copies of `mesh` with one call when the driver can.
    ///
    /// `shader` must be [`BuiltinShader::Instanced`] (or a user program that reads the
    /// model matrix from attributes 3..6). Shading is otherwise identical to
    /// [`RenderContext3D::draw_mesh_colored`], because the fragment shader is the same
    /// source — that is what makes an A/B of the two arms a fair comparison.
    ///
    /// Returns the number of backend draw calls issued: **1** when instancing is
    /// available, **the number of visible instances** on a driver without it, **0** for an
    /// empty or fully culled slice. A caller that wants a specific draw-call count can
    /// assert on this instead of inferring it from the frame rate.
    ///
    /// The fallback is not an error state. It draws the same picture through the
    /// ordinary path, which is what keeps a game running on a driver that lacks the
    /// extension; the cost is exactly what phase 17 removes, so it is reported rather
    /// than hidden.
    pub fn draw_instanced(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        instances: &[Mat4],
        camera: &Camera3D,
        colour: Color3D,
    ) -> Result3D<u32> {
        self.draw_instanced_inner(mesh, shader, instances, camera, Some(colour), None)
    }

    /// [`RenderContext3D::draw_instanced`] amostrando `texture` nos UVs da malha.
    ///
    /// `shader` tem de ser [`BuiltinShader::TexturedInstanced`] — acréscimo **deste
    /// recorte**, não da engine de origem (continua ausente na `v0.5.4`). `tint`
    /// multiplica a amostra, igual ao [`RenderContext3D::draw_mesh_textured`].
    ///
    /// Todas as instâncias compartilham os UVs da malha. É o ponto inteiro: um
    /// quadrilátero cujos UVs cobrem **uma célula** de um atlas pode ser carimbado
    /// mil vezes numa chamada, e a segunda célula é uma segunda malha (barata), não
    /// uma segunda textura.
    pub fn draw_instanced_textured(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        instances: &[Mat4],
        camera: &Camera3D,
        texture: TextureHandle,
        tint: Color3D,
    ) -> Result3D<u32> {
        self.draw_instanced_inner(mesh, shader, instances, camera, None, Some((texture, tint)))
    }

    /// Corpo comum das duas portas de desenho instanciado.
    ///
    /// Exatamente um entre `colour` e `texture` é preenchido pelos invólucros
    /// públicos; a ramificação é pelo **uniforme do shader**, não por uma flag de
    /// modo, para que ninguém escolha um programa texturizado e veja a cor vencer
    /// em silêncio.
    fn draw_instanced_inner(
        &mut self,
        mesh: MeshHandle,
        shader: ShaderHandle,
        instances: &[Mat4],
        camera: &Camera3D,
        colour: Option<Color3D>,
        texture: Option<(TextureHandle, Color3D)>,
    ) -> Result3D<u32> {
        if instances.is_empty() {
            self.last_instanced_draw_calls = 0;
            return Ok(0);
        }
        if self.meshes.get(mesh).is_none() || self.shaders.get(shader).is_none() {
            self.last_instanced_draw_calls = 0;
            return Ok(0);
        }
        if let Some((handle, _)) = texture {
            if self.textures.get(handle).is_none() {
                self.last_instanced_draw_calls = 0;
                return Ok(0);
            }
        }

        // Split the borrow: the program and the mesh come out of different registries,
        // and the instance buffer is a third field. Borrowing `self` wholesale would
        // make `bind_and_upload` (which needs `&self`) and `instanced` (which needs
        // `&mut`) conflict.
        let program = self
            .shaders
            .get(shader)
            .expect("checked immediately above")
            .clone();
        let geometry = self
            .meshes
            .get(mesh)
            .expect("checked immediately above")
            .clone();

        // Cull per instance before the buffer upload: a crowd where half is behind the
        // camera should upload half the matrices, not all of them. `Cow` keeps the
        // zero-copy path when culling is disabled or the frustum is unavailable.
        let frustum = self.culling_frustum(camera)?;
        let visible: std::borrow::Cow<'_, [Mat4]> = match frustum.as_ref() {
            Some(frustum) => std::borrow::Cow::Owned(
                instances
                    .iter()
                    .copied()
                    .filter(|model| !self.is_culled(&geometry, model, Some(frustum)))
                    .collect(),
            ),
            None => std::borrow::Cow::Borrowed(instances),
        };
        let culled = instances.len() - visible.len();
        if culled > 0 {
            self.frame_culled_instances = self
                .frame_culled_instances
                .saturating_add(u32::try_from(culled).unwrap_or(u32::MAX));
        }
        if visible.is_empty() {
            self.last_instanced_draw_calls = 0;
            return Ok(0);
        }

        if !program.is_instanced() {
            // A `Phong`/`Flat` program has no instance attributes, so the single-call
            // path would draw every copy at whatever `u_model` happens to hold. The
            // per-instance fallback below is correct for such a program, so use it and
            // report the slower call rather than draw a wrong picture faster.
            log::warn!(
                "draw_instanced needs an instanced shader (BuiltinShader::Instanced); \
                 drawing one call per instance instead"
            );
        }

        // View-projection and the light are identical for every instance.
        self.bind_and_upload_shared(&program, camera)?;
        let amostra = texture.and_then(|(handle, tint)| {
            self.textures
                .get(handle)
                .map(|gl_texture| (gl_texture.gl_name(), tint))
        });
        match (amostra, colour) {
            (Some((texture_handle, tint)), _) => {
                let gl = self.gl.glow();
                program.set_texture(gl, "u_texture", texture_handle, 0);
                program.set_color(gl, "u_tint", tint.clamped());
            }
            (None, Some(colour)) => {
                program.set_color(self.gl.glow(), "u_color", colour.clamped());
            }
            (None, None) => {}
        }

        let available = program.is_instanced()
            && self
                .instanced
                .as_ref()
                .is_some_and(|instanced| instanced.support().is_available());

        if available {
            let gl = self.gl.glow();
            let backend = self.instanced.as_ref().expect("checked above").backend();
            let mut instanced = self.instanced.take().expect("checked above");
            // SAFETY: the program is bound and the uniforms uploaded; the mesh and the
            // instance buffer belong to this context.
            let calls = unsafe { instanced.draw(gl, &geometry, visible.as_ref()) };
            self.instanced = Some(instanced);
            self.last_instanced_draw_calls = calls;

            #[cfg(feature = "profiling")]
            self.counters.record_draw_calls(calls);
            #[cfg(feature = "profiling")]
            self.counters.record_mesh_instanced(
                u64::from(geometry.vertex_count()),
                u64::from(geometry.vertex_count()) * std::mem::size_of::<Vertex>() as u64,
                u64::from(visible.len() as u32),
            );

            let _ = backend;
            return Ok(calls);
        }

        // Fallback: one ordinary draw per instance, with the same picture.
        //
        // The instanced vertex shader deliberately has no `u_model`; it reads the matrix
        // from attributes 3..6. `Mesh::draw` only knows about 0..2, so setting a uniform
        // here would do nothing and the copies would be transformed by whatever generic
        // attribute values the driver happened to hold — not the documented "same picture,
        // more calls". With the arrays disabled, GLES uses the current generic value for
        // that attribute, so writing the four columns before each draw is enough.
        let gl = self.gl.glow();
        if program.is_instanced() {
            // A previous draw may have left these slots enabled on the default VAO.
            for slot in
                crate::shader::ATTRIB_INSTANCE_MODEL..crate::shader::ATTRIB_INSTANCE_MODEL + 4
            {
                // SAFETY: attribute state on the default VAO, core GLES 2.0.
                unsafe { gl.disable_vertex_attrib_array(slot) };
            }
        }

        for model in visible.iter() {
            self.bind_and_upload_matrix(&program, model, camera)?;
            if let Some(colour) = colour {
                program.set_color(gl, "u_color", colour.clamped());
            }
            if program.is_instanced() {
                for column in 0..4usize {
                    // SAFETY: a generic vertex attribute is core GLES 2.0 (the array is
                    // disabled above). `Mat4::data` is column-major, so each slice is one
                    // column of the matrix the shader reassembles.
                    unsafe {
                        gl.vertex_attrib_4_f32_slice(
                            crate::shader::ATTRIB_INSTANCE_MODEL + column as u32,
                            &model.data[column * 4..column * 4 + 4],
                        );
                    }
                }
            }
            geometry.draw(gl, &program);
        }

        #[cfg(feature = "profiling")]
        self.counters.record_draw_calls(visible.len() as u32);
        #[cfg(feature = "profiling")]
        self.counters.record_mesh_instanced(
            u64::from(geometry.vertex_count()),
            u64::from(geometry.vertex_count()) * std::mem::size_of::<Vertex>() as u64,
            u64::from(visible.len() as u32),
        );

        self.last_instanced_draw_calls = visible.len() as u32;
        Ok(visible.len() as u32)
    }

    /// Recria o buffer de instâncias depois de [`RenderContext3D::release_all`].
    ///
    /// # Por que isto existe neste recorte
    ///
    /// `release_all` leva o `InstancedRenderer` junto com o resto — é o que a
    /// promessa "nenhum objeto GL depois disto" exige. O que ele **não** faz é
    /// voltar a existir. Sem esta chamada, `draw_instanced` cai no caminho de N
    /// desenhos com um programa que não tem `u_model`: todas as cópias saem
    /// empilhadas na origem, e o único sinal é um `warn!` que ninguém lê no meio
    /// de um quadro. Um app que destrói o mundo para reconstruí-lo (troca de
    /// mapa, recarga de fase) tem de chamar isto entre as duas coisas.
    ///
    /// Medido no neon-drift: sem ela, trocar de mapa no título deixava o jogo
    /// sem carros e sem partículas até ser reaberto (AGENTS.md §32).
    ///
    /// Devolve o mesmo veredito de
    /// [`RenderContext3D::supports_instancing`]: `false` quando o driver não
    /// oferece desenho instanciado.
    pub fn rebuild_instancing(&mut self) -> bool {
        if self.instanced.is_none() {
            match InstancedRenderer::new(self.gl.glow(), self.gl.instancing()) {
                Ok(instanced) => self.instanced = Some(instanced),
                Err(err) => log::warn!("instanced drawing is unavailable: {err}"),
            }
        }
        self.supports_instancing()
    }

    /// Whether instanced drawing will use a single call on this driver.
    pub fn supports_instancing(&self) -> bool {
        self.instanced
            .as_ref()
            .is_some_and(|instanced| instanced.support().is_available())
    }

    /// Which instanced-drawing provider was detected, for logs and the overlay.
    pub fn instancing_support(&self) -> InstancingSupport {
        self.instanced
            .as_ref()
            .map_or(InstancingSupport::None, |instanced| instanced.support())
    }

    /// Draw calls issued by the last [`RenderContext3D::draw_instanced`].
    pub fn last_instanced_draw_calls(&self) -> u32 {
        self.last_instanced_draw_calls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_context_starts_with_the_default_state() {
        // The state must be explicit even before any frame runs.
        let state = GlState::default();

        assert!(state.depth_test);
        assert!(state.cull_face);
        assert!(!state.blend);
    }

    #[test]
    fn the_render_scale_variable_accepts_only_a_real_reduction() {
        // 1.0 means "no scaling", so it is `None` and the renderer keeps the direct
        // path; anything unparseable must not blank the frame either.
        assert_eq!(parse_render_scale("0.75"), Some(0.75));
        assert_eq!(parse_render_scale(" 0.5 "), Some(0.5));
        assert_eq!(parse_render_scale("1.0"), None);
        assert_eq!(parse_render_scale("2"), None);
        assert_eq!(parse_render_scale("0"), None);
        assert_eq!(parse_render_scale("-0.5"), None);
        assert_eq!(parse_render_scale("nan"), None);
        assert_eq!(parse_render_scale("half"), None);
        assert_eq!(parse_render_scale(""), None);
    }

    #[test]
    fn setting_a_clear_color_clamps_it() {
        let state = GlState {
            clear_color: Color3D::new(2.0, -1.0, 0.5, 1.0).clamped(),
            ..GlState::default()
        };

        assert_eq!(state.clear_color.to_array(), [1.0, 0.0, 0.5, 1.0]);
    }

    thread_local! {
        /// Whether a GL context has already been created in this test binary.
        static CREATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Returns a headless `RenderContext3D`, or `None` when this machine has no GL driver.
    ///
    /// A unit test rather than an integration test because proving the objects were
    /// deleted needs `is_buffer`/`is_program` and the GL names, which are crate-internal.
    ///
    /// **One renderer per test binary, deliberately.** A second `Platform::new()` in the
    /// same process returns an error, so two tests that each built one would leave the
    /// second silently skipping — and a skipped test is reported as `ok`, which is a
    /// false green. Everything that needs a context lives in the single test below.
    fn headless_renderer() -> Option<RenderContext3D> {
        use giochi_engine::platform::sdl::Platform;

        // A second `Platform::new()` in one process fails, so a *second* test calling this
        // would print "skipped" and be recorded as `ok` — a false green, which is the exact
        // class of bug this file exists to catch. Failing loudly forces every new GL
        // assertion into the single test below.
        CREATED.with(|cell| {
            assert!(
                !cell.replace(true),
                "only one GL context per test binary: add your assertion to \
                 `destroying_a_resource_really_deletes_its_gl_objects` instead of starting \
                 a second context, which would silently skip"
            );
        });
        use giochi_engine::platform::window::{Window, WindowConfig};

        std::env::set_var("SDL_VIDEODRIVER", "offscreen");
        let platform = Platform::new().ok()?;
        crate::context::configure_attributes(&platform, crate::context::GlesVersion::Gles2).ok()?;
        let window = Window::new_opengl(&platform, WindowConfig::new(64, 64), "test").ok()?;
        let gl = crate::context::create(&window).ok()?;

        // The window and the platform must outlive the context, and keeping them in the
        // renderer would mean widening `RenderContext3D` for a test. A test binary that
        // exits in milliseconds leaks nothing anyone can observe.
        std::mem::forget(window);
        std::mem::forget(platform);

        Some(RenderContext3D::new(gl))
    }

    #[test]
    fn destroying_a_resource_really_deletes_its_gl_objects() {
        let Some(mut render) = headless_renderer() else {
            eprintln!("skipped: no OpenGL ES driver available");
            return;
        };

        // Everything is created and *then* destroyed, so that all the assertions below run
        // against the same driver state. Asserting straight after each destroy would stop
        // at the first failure and leave the other paths — `release_all` in particular —
        // unverified.
        let explicit_mesh = render.create_cube_mesh(1.0).expect("cube");
        let explicit_shader = render
            .create_builtin_shader(crate::shader::BuiltinShader::Flat)
            .expect("flat");
        let bulk_mesh = render.create_cube_mesh(2.0).expect("cube");
        let bulk_shader = render
            .create_builtin_shader(crate::shader::BuiltinShader::Phong)
            .expect("phong");

        // The test module lives inside this module, so it reads the registries directly;
        // no test-only accessor on the public type is needed.
        let (_, explicit_vbo, explicit_ebo) =
            render.meshes.get(explicit_mesh).expect("mesh").gl_names();
        let explicit_program = render
            .shaders
            .get(explicit_shader)
            .expect("shader")
            .gl_name();
        let (_, bulk_vbo, _) = render.meshes.get(bulk_mesh).expect("mesh").gl_names();
        let bulk_program = render.shaders.get(bulk_shader).expect("shader").gl_name();

        // SAFETY: the context is current and every name was alive a moment ago.
        unsafe {
            assert!(
                render.glow().is_buffer(explicit_vbo),
                "VBO missing before destroy"
            );
            assert!(
                render.glow().is_program(explicit_program),
                "program missing before destroy"
            );
        }

        // ---- explicit destroy, one resource at a time -------------------------
        assert!(render.destroy_mesh(explicit_mesh));
        assert!(render.destroy_shader(explicit_shader));

        // ---- release_all, which goes through the same two calls ---------------
        // It inherited the same leak, so both paths are asserted together and a future
        // fix cannot repair one and leave the other.
        assert!(render.release_all());
        assert_eq!(render.mesh_count(), 0);
        assert_eq!(render.shader_count(), 0);

        // SAFETY: the context is current. `take` removed the registry's reference and the
        // `Rc` was unwrapped, so the driver deleted the names; GLES answers `false` for a
        // deleted name rather than raising an error.
        unsafe {
            assert!(
                !render.glow().is_buffer(explicit_vbo),
                "the VBO survived destroy_mesh: GL objects are leaking"
            );
            assert!(
                !render.glow().is_buffer(explicit_ebo),
                "the EBO survived destroy_mesh: GL objects are leaking"
            );
            assert!(
                !render.glow().is_program(explicit_program),
                "the program survived destroy_shader: GL objects are leaking"
            );
            assert!(
                !render.glow().is_buffer(bulk_vbo),
                "release_all leaked a VBO"
            );
            assert!(
                !render.glow().is_program(bulk_program),
                "release_all leaked a program"
            );
        }

        // ---- release_all must not claim success while something is referenced --------
        // It used to answer "are the registries empty", a different question: a caller
        // holding a clone made `destroy_*` log a leak while the registry emptied, so the
        // function returned `true` about a cleanup that had not happened.
        let held = render.create_cube_mesh(3.0).expect("cube");
        let clone = render.meshes.get(held).expect("mesh");
        assert_eq!(std::rc::Rc::strong_count(&clone), 2);

        assert!(
            !render.release_all(),
            "release_all must not report success while an object is still referenced"
        );
        assert_eq!(
            render.mesh_count(),
            0,
            "the registry entry is gone even though the object leaked"
        );

        // Dropping the clone is what lets the objects go; the leak was real until here.
        drop(clone);
    }
}
