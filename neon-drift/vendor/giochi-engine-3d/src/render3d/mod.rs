//! 3D rendering.
//!
//! Separate from `giochi_engine::render` on purpose: that one is a `sdl2::render`
//! wrapper and this one drives GLES directly. They cannot share a canvas, so they do
//! not share a module (ADR-037).

mod bloom;
mod fog;
mod instanced;
mod light;
pub mod material;
mod renderer;
mod texture;
pub mod upscale;

pub use bloom::Bloom;
pub use fog::Fog;
pub use instanced::{InstancedRenderer, DEFAULT_INSTANCE_CAPACITY};
pub use light::DirectionalLight;
pub use material::Material;
pub use renderer::{
    MeshHandle, RenderContext3D, ShaderHandle, TextureHandle, FORCE_NO_CULLING_ENV,
    RENDER_SCALE_ENV,
};
pub use texture::Texture3D;
pub use upscale::{sanitise_scale, scaled_size, Upscaler, MAX_SCALE, MIN_SCALE};
