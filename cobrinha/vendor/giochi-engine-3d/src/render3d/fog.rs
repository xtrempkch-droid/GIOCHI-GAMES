//! Distance fog for the built-in shaders.
//!
//! Fog is the cheapest way to hide the far plane: instead of a hard edge where the
//! geometry stops, the colour approaches the horizon over a configurable range. On a
//! Mali-G31 the cost is a `length`, a `clamp` and a `mix` per fragment — no texture, no
//! extra pass — which is why it belongs in the standard shaders rather than in a
//! post-process.
//!
//! Two curves are available and they share the same uniforms:
//!
//! * **linear** — [`Fog::linear`], a ramp from `start` to `end`;
//! * **exponential squared** — [`Fog::exponential`], the `FogExp2` curve every glTF
//!   viewer recognises, driven by `density`.
//!
//! The color is linear RGB, like every other colour in the 3D crate.

use crate::math3d::Color3D;

/// Fog state shared by every draw in a frame.
///
/// Disabled by default: a scene that never asks for fog must render exactly as it did
/// before this type existed (the shader multiplies the factor by zero).
///
/// # C ABI
///
/// ```c
/// typedef struct GiochiFog {
///     GiochiColor3D color;
///     float        start;
///     float        end;
///     float        density;   /* 0 = linear; > 0 = Exp2 */
///     uint32_t     enabled;   /* 0 or 1 */
///     uint32_t     _reserved[2];
/// } GiochiFog;
/// ```
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    /// The colour the geometry fades into. Usually the clear colour, or the sky.
    pub color: Color3D,
    /// Linear mode: distance at which fog starts. Ignored by exponential mode.
    pub start: f32,
    /// Linear mode: distance at which fog is fully opaque. Ignored by exponential mode.
    pub end: f32,
    /// Exponential mode: density. `0` selects linear mode.
    pub density: f32,
    /// `0` or `1`; kept as an integer so the C layout is unambiguous.
    pub enabled: u32,
    /// Reserved for ABI-compatible growth. Must be zero.
    pub _reserved: [u32; 2],
}

impl Fog {
    /// A linear fog that starts at `start` and reaches the colour at `end`.
    ///
    /// `start` and `end` are distances from the eye in world units. A degenerate pair
    /// (`end <= start`) is repaired by [`Fog::sanitised`] instead of producing a
    /// division by zero in the shader.
    pub const fn linear(color: Color3D, start: f32, end: f32) -> Self {
        Self {
            color,
            start,
            end,
            density: 0.0,
            enabled: 1,
            _reserved: [0; 2],
        }
    }

    /// Exponential-squared fog: opacity rises as `1 - exp(-(density·d)²)`.
    ///
    /// `density` is per world unit; `0.02` is a light haze, `0.2` swallows the scene a
    /// few units away.
    pub const fn exponential(color: Color3D, density: f32) -> Self {
        Self {
            color,
            start: 0.0,
            end: 0.0,
            density,
            enabled: 1,
            _reserved: [0; 2],
        }
    }

    /// The same fog, disabled. The shaders still receive a colour, but the factor is 0.
    pub const fn disabled(mut self) -> Self {
        self.enabled = 0;
        self
    }

    /// Whether the shader will apply the curve.
    pub const fn is_enabled(&self) -> bool {
        self.enabled != 0
    }

    /// Whether this fog uses the exponential curve.
    pub const fn is_exponential(&self) -> bool {
        self.density > 0.0
    }

    /// A copy with finite values in the range the shader can use.
    ///
    /// Called by [`RenderContext3D::set_fog`](crate::RenderContext3D::set_fog), so an
    /// uninitialised field arriving from C becomes a usable fog rather than a `NaN` that
    /// paints every fragment. A linear range with `end <= start` is widened to one world
    /// unit, which keeps the curve visible instead of dividing by zero.
    pub fn sanitised(self) -> Self {
        let start = finite_or(self.start, 0.0, "start").max(0.0);
        let end = finite_or(self.end, start + 1.0, "end");
        let mut end = if end > start {
            end
        } else {
            log::warn!("the fog end ({end}) is not after its start ({start}); using start + 1");
            start + 1.0
        };
        if !end.is_finite() {
            end = start + 1.0;
        }

        Self {
            color: self.color.clamped(),
            start,
            end,
            density: finite_or(self.density, 0.0, "density").max(0.0),
            enabled: u32::from(self.enabled != 0),
            _reserved: [0; 2],
        }
    }
}

impl Default for Fog {
    /// Fog is off, with a neutral horizon colour and a range that is harmless if a caller
    /// enables it without choosing one.
    fn default() -> Self {
        Self {
            color: Color3D::new(0.5, 0.6, 0.7, 1.0),
            start: 10.0,
            end: 100.0,
            density: 0.0,
            enabled: 0,
            _reserved: [0; 2],
        }
    }
}

fn finite_or(value: f32, fallback: f32, field: &str) -> f32 {
    if value.is_finite() {
        value
    } else {
        log::warn!("the fog {field} is {value}; using {fallback}");
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, size_of};

    #[test]
    fn layout_is_c_compatible() {
        // Color3D(32) + start/end/density(12) + enabled(4) + reserved(8).
        assert_eq!(size_of::<Fog>(), 32 + 12 + 4 + 8);
        assert_eq!(size_of::<Fog>(), 56);
        assert_eq!(align_of::<Fog>(), 4);
        assert_eq!(size_of::<Fog>() % 4, 0);
    }

    #[test]
    fn fog_is_off_by_default() {
        let fog = Fog::default();

        assert!(!fog.is_enabled());
        assert_eq!(fog.enabled, 0);
        assert_eq!(fog._reserved, [0; 2]);
    }

    #[test]
    fn linear_and_exponential_select_the_expected_curve() {
        let linear = Fog::linear(Color3D::WHITE, 10.0, 50.0);
        assert!(linear.is_enabled());
        assert!(!linear.is_exponential());

        let exponential = Fog::exponential(Color3D::WHITE, 0.05);
        assert!(exponential.is_enabled());
        assert!(exponential.is_exponential());
    }

    #[test]
    fn a_degenerate_linear_range_is_repaired_not_divided_by_zero() {
        let fog = Fog::linear(Color3D::WHITE, 50.0, 10.0).sanitised();

        assert!(fog.end > fog.start, "{fog:?}");
        assert!(fog.start.is_finite() && fog.end.is_finite());
    }

    #[test]
    fn non_finite_fields_become_usable_numbers() {
        let mut fog = Fog::linear(Color3D::WHITE, f32::NAN, f32::NAN);
        fog.density = f32::INFINITY;
        fog.color = Color3D::new(f32::NAN, 2.0, -1.0, f32::NAN);

        let fog = fog.sanitised();
        assert!(fog.start.is_finite());
        assert!(fog.end.is_finite() && fog.end > fog.start);
        assert!(fog.density.is_finite() && fog.density >= 0.0);
        assert!(fog.color.to_array().iter().all(|c| c.is_finite()));
        assert!(fog.is_enabled());
    }

    #[test]
    fn sanitising_is_idempotent() {
        let once = Fog::linear(Color3D::WHITE, 5.0, 25.0).sanitised();
        assert_eq!(once.sanitised(), once);
    }

    #[test]
    fn disabled_survives_sanitising() {
        let fog = Fog::linear(Color3D::WHITE, 1.0, 2.0).disabled().sanitised();

        assert!(!fog.is_enabled());
        assert_eq!(fog.enabled, 0);
    }
}
