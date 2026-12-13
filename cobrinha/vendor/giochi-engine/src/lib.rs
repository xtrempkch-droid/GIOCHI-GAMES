//! # giochi-engine
//!
//! GIOCHI-ENGINE is a **2D-only** game engine core written in Rust on top of
//! SDL2. Its public surface is designed to be *C-shaped*: every value type is
//! `#[repr(C)]` with reserved space, every resource is an opaque `u64` handle,
//! and no `Rc`/`Arc`/`String`/`Vec` ever appears in a public struct field.
//!
//! The projected C form of every public type lives in
//! `docs/C_ABI_CONTRACT.md` (repository root). That document is authoritative:
//! types that cannot be expressed in C must be redesigned, not the contract.
//!
//! # Status
//!
//! **Complete.** All eight phases of the project are implemented: the platform layer
//! and the fixed-timestep loop, the 2D renderer with opaque texture handles, input,
//! the asset loader and the mixer, the scene stack and the [`core::engine::Engine`]
//! facade. The C ABI lives in `giochi-engine-capi` and the Lua binding in
//! `giochi-engine-lua`; neither changes anything here.
//!
//! There are no `todo!()` stubs left in this crate, and `tests/c_shape.rs` enforces the
//! C-shaped rules over the whole source tree.
//!
//! Phase 15 adds the opt-in [`perf`] module: a frame profiler, a 60-frame time window
//! and a debug overlay (toggled with `F1`). It is compiled behind the `profiling`
//! feature; without it every entry point is a no-op and the renderer does not count
//! draw calls. See ADR-042 and `docs/PERF_LOG.md` at the repository root.
//!
//! # Layering rules
//!
//! * [`core`] never imports `sdl2` directly — it goes through [`platform`].
//! * [`render`] does not know about [`scene`].
//! * [`math`] depends on nothing else inside the crate.
//! * `handle_registry` is crate-private.
//!
//! # Threading
//!
//! The engine is single-threaded. Public wrapper types are neither `Send` nor
//! `Sync` on purpose; handles are plain values and may be stored anywhere.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]

pub mod animation;
pub mod assets;
pub mod audio;
pub mod core;
#[cfg(feature = "devtools")]
pub mod devtools;
pub mod error;
#[cfg(feature = "hot_reload")]
pub mod hot_reload;
pub mod i18n;
pub mod input;
pub mod math;
pub mod nav;
pub mod particles;
pub mod perf;
#[cfg(feature = "physics-2d")]
pub mod physics;
pub mod platform;
pub mod render;
pub mod save;
pub mod scene;
#[cfg(feature = "devtools")]
pub mod ui;

pub(crate) mod handle_registry;

/// Semantic version of the engine, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Major component of [`VERSION`].
pub const VERSION_MAJOR: u32 = 0;
/// Minor component of [`VERSION`].
pub const VERSION_MINOR: u32 = 5;
/// Patch component of [`VERSION`].
pub const VERSION_PATCH: u32 = 4;

/// Version of **part I** of the C ABI (the 2D surface), described by
/// `docs/C_ABI_CONTRACT.md` §1–§7.
///
/// This is not the version of the whole C ABI: `GIOCHI_ABI_VERSION` in
/// `giochi-engine-capi` is the number a C consumer checks, and it is 3 (parts I–III).
/// Part I is frozen, so this constant stays 1.
pub const ABI_VERSION: u32 = 1;

/// Returns the engine version packed as `major << 16 | minor << 8 | patch`.
///
/// This is the value exposed by `giochi_engine_version()` in the C ABI.
pub const fn version_packed() -> u32 {
    (VERSION_MAJOR << 16) | (VERSION_MINOR << 8) | VERSION_PATCH
}

pub use crate::animation::{
    AnimationError, AnimationFrame, AnimationStateMachine, Easing, PlaybackMode, SpriteAnimation,
    Tween,
};
pub use crate::assets::{asset_size, read_asset, ResourceManager, MAX_ASSET_SIZE};
pub use crate::audio::{AudioSystem, Bus, MusicHandle, MusicState, SoundHandle};
pub use crate::core::engine::{
    Engine, EngineConfig, PresentationMode, RunStats, DEFAULT_CLEAR_COLOR,
};
pub use crate::core::game_loop::{GameLoop, FIXED_TIMESTEP, MAX_FRAME_TIME, MIN_FIXED_TIMESTEP};
pub use crate::core::time::{FrameClock, Time};
#[cfg(feature = "devtools")]
pub use crate::devtools::{CommandRegistry, Console, DebugDraw, DevFlags, DevTools};
pub use crate::error::{codes, GiochiError, GiochiResult};
pub use crate::i18n::{Catalogue, Language, Translator};
pub use crate::input::{Input, KeyboardState, MouseState};
pub use crate::math::{Color, Rect, Vec2};
pub use crate::nav::{GridPoint, NavGrid, PathOptions};
pub use crate::particles::{
    AreaEmitter, CircleEmitter, Curve, CurveError, CurveValue, Interpolation, Keyframe,
    LineEmitter, ParticleConfig, ParticleEmitter, ParticleError, ParticleRng, ParticleSystem,
    PointEmitter,
};
pub use crate::perf::{DebugOverlay, FrameCounters, FrameStats, FrameTimeSummary, Profiler};
pub use crate::platform::rotation::{fbcon_rotate_value, panel_rotation, PanelRotation};
pub use crate::platform::sdl::{quit_signal, sdl_version, Platform, QuitSignal, VideoDriverChoice};
pub use crate::platform::window::{Window, WindowConfig};
pub use crate::render::{
    AtlasRegion, Camera, RenderContext, Sprite, SpriteBatch, SpriteBatchConfig, TextureAtlas,
    TextureHandle, TextureRegistry, TextureSize,
};
pub use crate::save::{Loaded, SaveError, SaveRequest, SaveSlots, SlotInfo};
pub use crate::scene::{EmptyScene, Scene, SceneHandle, SceneManager, SceneTransition};
#[cfg(feature = "devtools")]
pub use crate::ui::{
    Button, Checkbox, ComboBox, Image, ProgressBar, Slider, TextInput, Theme, ThemeKind, Ui,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_constants_match_package_version() {
        let expected = format!("{VERSION_MAJOR}.{VERSION_MINOR}.{VERSION_PATCH}");
        assert_eq!(VERSION, expected);
    }

    #[test]
    fn version_is_packed_as_major_minor_patch() {
        // Derived from the constants rather than pinned to a literal: a bump is a
        // release chore, and this test used to fail on every one of them, which made
        // `cargo test` red for a change that was correct.
        assert_eq!(
            version_packed(),
            (VERSION_MAJOR << 16) | (VERSION_MINOR << 8) | VERSION_PATCH
        );
        assert_eq!(
            version_packed(),
            format!("{VERSION_MAJOR}.{VERSION_MINOR}.{VERSION_PATCH}")
                .split('.')
                .enumerate()
                .fold(0u32, |packed, (shift, part)| {
                    packed | (part.parse::<u32>().expect("numeric") << (16 - 8 * shift))
                })
        );
    }
}
