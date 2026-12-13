//! Frustum planes and bounding spheres for CPU-side culling.
//!
//! The renderer used to submit every live mesh to `glDrawElements`; a scene that is
//! mostly behind the camera still paid the vertex work and the driver call. This module
//! is the cheap, conservative test that removes those draws before they reach the GPU.
//!
//! The planes come from the **view-projection** matrix (Gribb–Hartmann): each plane is a
//! row combination, normalised so a sphere test is one dot product and one compare. The
//! test is conservative by construction — a sphere that touches a plane is kept — so a
//! visible object can never disappear; it can only cost a draw that the GPU would have
//! clipped anyway.
//!
//! # Why a sphere and not the AABB
//!
//! A sphere is rotation-invariant, so the model matrix only needs its maximum axis scale.
//! An AABB transformed by a rotation becomes an OBB, and testing the OBB correctly needs
//! either the inverse matrix per mesh or a re-derived AABB that is too large to cull
//! anything useful. The sphere is the honest trade for a handful of objects per frame.

use super::{Mat4, Vec3};

/// A plane in the form `dot(normal, point) + distance >= 0` for the inside.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// The inward-facing plane normal.
    pub normal: Vec3,
    /// The signed distance from the origin along the normal.
    pub distance: f32,
    /// Reserved for ABI-compatible growth. Must be zero.
    pub _reserved: [u32; 3],
}

impl Plane {
    /// A plane from a normal and a distance, normalised on use.
    pub fn new(normal: Vec3, distance: f32) -> Option<Self> {
        let length = normal.length();
        if !length.is_finite() || length <= 1e-12 {
            return None;
        }

        Some(Self {
            normal: Vec3::new(normal.x / length, normal.y / length, normal.z / length),
            distance: distance / length,
            _reserved: [0; 3],
        })
    }

    /// Whether this plane can be used in a test.
    pub fn is_valid(&self) -> bool {
        let length_squared = self.normal.x * self.normal.x
            + self.normal.y * self.normal.y
            + self.normal.z * self.normal.z;
        length_squared.is_finite()
            && length_squared > 0.9
            && self.distance.is_finite()
            && self._reserved == [0; 3]
    }

    /// Signed distance from the plane to a point; positive is inside.
    pub fn signed_distance(&self, point: Vec3) -> f32 {
        self.normal.x * point.x + self.normal.y * point.y + self.normal.z * point.z + self.distance
    }
}

/// A conservative bounding sphere in the space its caller uses.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingSphere {
    /// Sphere centre.
    pub center: Vec3,
    /// Sphere radius, always non-negative when produced here.
    pub radius: f32,
    /// Reserved for ABI-compatible growth. Must be zero.
    pub _reserved: [u32; 3],
}

impl BoundingSphere {
    /// A sphere from a centre and a radius.
    pub const fn new(center: Vec3, radius: f32) -> Self {
        Self {
            center,
            radius,
            _reserved: [0; 3],
        }
    }

    /// Whether every field can be used in a culling test.
    pub fn is_valid(&self) -> bool {
        self.center.is_finite() && self.radius.is_finite() && self.radius >= 0.0
    }

    /// The sphere that contains `positions`.
    ///
    /// The centre is the AABB centre and the radius is half the AABB diagonal: a
    /// conservative upper bound that needs one pass and is exact for a cube. It can be
    /// larger than the mesh, which costs a draw the GPU would clip, never hides one.
    /// Returns `None` for an empty or non-finite set, which the caller treats as "no
    /// bounds, always draw".
    pub fn from_positions(positions: impl IntoIterator<Item = [f32; 3]>) -> Option<Self> {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut any = false;

        for position in positions {
            for axis in 0..3 {
                let value = position[axis];
                if !value.is_finite() {
                    return None;
                }
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
            any = true;
        }

        if !any {
            return None;
        }

        let center = Vec3::new(
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        );
        let radius = ((max[0] - center.x).powi(2)
            + (max[1] - center.y).powi(2)
            + (max[2] - center.z).powi(2))
        .sqrt();
        Some(Self::new(center, radius))
    }

    /// The sphere transformed by a model matrix.
    ///
    /// A rotation leaves the radius alone; a scale multiplies it by the largest axis
    /// scale. Translation moves the centre. A non-invertible or non-finite matrix yields
    /// an invalid sphere, and the renderer then draws instead of culling on nonsense.
    pub fn transformed(&self, matrix: &Mat4) -> Self {
        let center = matrix.transform_point(self.center);

        // The upper 3x3 columns are the transformed basis vectors; the longest one is
        // the worst-case stretch of any direction.
        let columns = [
            (matrix.data[0], matrix.data[1], matrix.data[2]),
            (matrix.data[4], matrix.data[5], matrix.data[6]),
            (matrix.data[8], matrix.data[9], matrix.data[10]),
        ];
        let scale = columns
            .iter()
            .map(|(x, y, z)| (x * x + y * y + z * z).sqrt())
            .fold(0.0f32, f32::max);

        Self::new(center, self.radius * scale)
    }
}

/// The six planes of a view-projection frustum.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frustum {
    /// Left, right, bottom, top, near, far — in that order.
    pub planes: [Plane; 6],
}

impl Frustum {
    /// Extracts the six planes from a view-projection matrix.
    ///
    /// Returns `None` when the matrix is not finite or a plane degenerates, which the
    /// renderer treats as "do not cull". A matrix built from a camera that failed to
    /// initialise must not make the whole scene disappear.
    pub fn from_view_projection(matrix: &Mat4) -> Option<Self> {
        if !matrix.is_finite() {
            return None;
        }

        // Column-major storage: row `r` is data[r], data[4+r], data[8+r], data[12+r].
        let row = |r: usize| {
            [
                matrix.data[r],
                matrix.data[4 + r],
                matrix.data[8 + r],
                matrix.data[12 + r],
            ]
        };
        let row3 = row(3);

        let combine = |other: [f32; 4], sign: f32| {
            Plane::new(
                Vec3::new(
                    row3[0] + sign * other[0],
                    row3[1] + sign * other[1],
                    row3[2] + sign * other[2],
                ),
                row3[3] + sign * other[3],
            )
        };

        Some(Self {
            planes: [
                combine(row(0), 1.0)?,  // left
                combine(row(0), -1.0)?, // right
                combine(row(1), 1.0)?,  // bottom
                combine(row(1), -1.0)?, // top
                combine(row(2), 1.0)?,  // near
                combine(row(2), -1.0)?, // far
            ],
        })
    }

    /// Whether every plane is usable.
    pub fn is_valid(&self) -> bool {
        self.planes.iter().all(Plane::is_valid)
    }

    /// Whether a sphere is at least partially inside the frustum.
    ///
    /// Conservative: a sphere that touches a plane is kept. An invalid sphere is also
    /// kept, so a bad bound can never hide geometry.
    pub fn intersects_sphere(&self, sphere: &BoundingSphere) -> bool {
        if !sphere.is_valid() {
            return true;
        }
        self.planes
            .iter()
            .all(|plane| plane.signed_distance(sphere.center) >= -sphere.radius)
    }

    /// Whether an axis-aligned box is at least partially inside the frustum.
    pub fn intersects_aabb(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|plane| {
            // The positive vertex: the corner furthest along the plane normal. If even
            // it is behind the plane, every corner is.
            let x = if plane.normal.x >= 0.0 { max.x } else { min.x };
            let y = if plane.normal.y >= 0.0 { max.y } else { min.y };
            let z = if plane.normal.z >= 0.0 { max.z } else { min.z };
            plane.signed_distance(Vec3::new(x, y, z)) >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math3d::Camera3D;
    use core::mem::{align_of, size_of};
    use std::f32::consts::FRAC_PI_2;

    fn camera_looking_down_minus_z() -> Camera3D {
        Camera3D::new()
            .with_aspect(1.0)
            .with_fov_y(FRAC_PI_2)
            .with_clip_planes(0.1, 100.0)
    }

    fn frustum() -> Frustum {
        let view_proj = camera_looking_down_minus_z()
            .view_projection()
            .expect("valid camera");
        Frustum::from_view_projection(&view_proj).expect("valid frustum")
    }

    #[test]
    fn layout_is_c_shaped() {
        assert_eq!(size_of::<Plane>(), 44);
        assert_eq!(align_of::<Plane>(), 4);
        assert_eq!(size_of::<BoundingSphere>(), 44);
        assert_eq!(size_of::<Frustum>(), 44 * 6);
    }

    #[test]
    fn a_sphere_in_front_of_the_camera_is_visible() {
        let frustum = frustum();
        assert!(frustum.intersects_sphere(&BoundingSphere::new(Vec3::new(0.0, 0.0, -10.0), 1.0)));
    }

    #[test]
    fn a_sphere_behind_the_camera_is_culled() {
        let frustum = frustum();
        assert!(!frustum.intersects_sphere(&BoundingSphere::new(Vec3::new(0.0, 0.0, 10.0), 1.0)));
    }

    #[test]
    fn a_sphere_straddling_the_near_plane_is_kept() {
        // Conservative: the centre is behind the near plane but the sphere reaches in
        // front of it. Culling this would make an object pop out at the screen edge.
        let frustum = frustum();
        assert!(frustum.intersects_sphere(&BoundingSphere::new(Vec3::new(0.0, 0.0, 0.0), 1.0)));
    }

    #[test]
    fn a_sphere_far_beside_the_camera_is_culled() {
        let frustum = frustum();
        assert!(
            !frustum.intersects_sphere(&BoundingSphere::new(Vec3::new(1000.0, 0.0, -10.0), 1.0))
        );
    }

    #[test]
    fn an_aabb_in_view_is_visible_and_one_behind_is_not() {
        let frustum = frustum();
        let inside = (Vec3::new(-1.0, -1.0, -11.0), Vec3::new(1.0, 1.0, -9.0));
        let behind = (Vec3::new(-1.0, -1.0, 9.0), Vec3::new(1.0, 1.0, 11.0));

        assert!(frustum.intersects_aabb(inside.0, inside.1));
        assert!(!frustum.intersects_aabb(behind.0, behind.1));
    }

    #[test]
    fn a_degenerate_matrix_does_not_produce_a_frustum() {
        assert!(Frustum::from_view_projection(&Mat4::IDENTITY).is_some());
        assert!(Frustum::from_view_projection(&Mat4::from_cols_array(&[f32::NAN; 16])).is_none());

        let zero = Mat4::from_cols_array(&[0.0; 16]);
        assert!(Frustum::from_view_projection(&zero).is_none());
    }

    #[test]
    fn a_bounding_sphere_is_computed_from_the_vertices() {
        let sphere = BoundingSphere::from_positions([
            [-1.0, -1.0, -1.0],
            [1.0, -1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
        ])
        .expect("non-empty");

        assert_eq!(sphere.center, Vec3::ZERO);
        assert!((sphere.radius - 3.0f32.sqrt()).abs() < 1e-5, "{sphere:?}");
        assert!(sphere.is_valid());
    }

    #[test]
    fn an_empty_or_non_finite_set_has_no_sphere() {
        assert!(BoundingSphere::from_positions([]).is_none());
        assert!(BoundingSphere::from_positions([[0.0, f32::NAN, 0.0]]).is_none());
    }

    #[test]
    fn transforming_a_sphere_moves_it_and_scales_the_radius() {
        let sphere = BoundingSphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0);
        let matrix = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0))
            * Mat4::from_scale(Vec3::new(2.0, 2.0, 2.0));
        let moved = sphere.transformed(&matrix);

        assert_eq!(moved.center, Vec3::new(1.0, 2.0, -7.0));
        assert!((moved.radius - 2.0).abs() < 1e-5);
    }

    #[test]
    fn an_invalid_sphere_is_kept_rather_than_culled() {
        let frustum = frustum();
        let broken = BoundingSphere::new(Vec3::new(f32::NAN, 0.0, -10.0), 1.0);

        assert!(frustum.intersects_sphere(&broken));
    }
}
