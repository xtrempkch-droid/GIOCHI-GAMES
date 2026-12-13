//! Wavefront OBJ loading via `tobj`.
//!
//! `tobj` hands back three flat `Vec<f32>` (positions, normals, uvs) and an index list;
//! this module interleaves them into [`Vertex`]s. Two adjustments matter:
//!
//! * **Missing normals.** An OBJ without `vn` records parses fine and produces an empty
//!   normals buffer. Leaving them at zero gives a black model with no error, so a face
//!   normal is computed from the triangle instead.
//! * **Missing UVs.** Likewise, `vt` is optional; the vertex gets `(0, 0)` and the
//!   textured shader samples a single texel, which is visible but not a crash.

use std::path::{Path, PathBuf};

use super::{prepare_normals, Vertex};
use crate::error::{Error3D, Result3D};

/// One drawable piece of an OBJ: a model/material group.
///
/// `tobj` splits a file at every `o`/`g` and again at `usemtl`, so a hand-authored model
/// with two materials normally arrives as two entries. Keeping them separate is what
/// lets a caller draw each with its own colour or texture instead of flattening the
/// model into one material.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjPrimitive {
    /// The object name, or `"unnamed_object"` when the file has none.
    pub name: String,
    /// Vertices for this group, with normals repaired.
    pub vertices: Vec<Vertex>,
    /// Triangle indices, relative to `vertices`.
    pub indices: Vec<u32>,
    /// The material the group named, when the MTL file was found.
    pub material: Option<ObjMaterial>,
}

/// The subset of an MTL material this renderer can use.
///
/// Textures are returned as paths, not uploaded: the caller decides whether to spend a
/// texture unit, and an object with a missing image still draws with its diffuse colour.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjMaterial {
    /// The `newmtl` name.
    pub name: String,
    /// `Kd` diffuse colour, linear. White when the MTL omitted it.
    pub diffuse: [f32; 3],
    /// `map_Kd`, resolved against the OBJ's directory.
    pub diffuse_texture: Option<PathBuf>,
}

/// Loads every mesh in `path` and concatenates them into one vertex/index pair.
///
/// OBJ files with several `o`/`g` objects are merged: the phase 11 pipeline draws one
/// mesh per call, and a model that silently drew only its first object would be a
/// confusing half-model. Use [`load_obj_primitives`] when the material groups must stay
/// separate.
///
/// # Errors
///
/// [`Error3D::Asset`] when the file cannot be read or parsed. The message keeps the
/// path and the parser's own text.
pub fn load_obj(path: &Path) -> Result3D<(Vec<Vertex>, Vec<u32>)> {
    if !path.exists() {
        return Err(Error3D::Asset(format!(
            "OBJ file does not exist: {}",
            path.display()
        )));
    }

    let options = tobj::LoadOptions {
        // Single-index OBJ files are common; `tobj` otherwise refuses them.
        single_index: false,
        triangulate: true,
        ignore_points: true,
        ignore_lines: true,
    };

    let (models, _materials) = tobj::load_obj(path, &options).map_err(|err| {
        Error3D::Asset(format!("failed to parse OBJ '{}': {err}", path.display()))
    })?;

    if models.is_empty() {
        return Err(Error3D::Asset(format!(
            "OBJ file '{}' contains no mesh",
            path.display()
        )));
    }

    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for model in &models {
        let mesh = &model.mesh;
        append_mesh(path, mesh, &mut vertices, &mut indices)?;
    }

    if vertices.is_empty() || indices.is_empty() {
        return Err(Error3D::Asset(format!(
            "OBJ file '{}' produced no geometry",
            path.display()
        )));
    }

    // One pass over the merged buffer instead of per object: it normalises the `vn` the
    // file carried and derives the ones it did not. Doing it after the merge keeps the
    // index rebasing above simple, and a vertex only ever belongs to triangles of its own
    // object, so the result is the same.
    prepare_normals(&mut vertices, &indices);

    Ok((vertices, indices))
}

/// Loads `path` split into material/object groups.
///
/// A file without `usemtl` produces one primitive per `o`/`g` (or one for the whole
/// file). A file whose `.mtl` is missing still loads: `material` is `None` and the
/// geometry is unchanged, which is the same tolerance [`load_obj`] has always had.
///
/// # Errors
///
/// [`Error3D::Asset`] for a missing/empty file or a non-finite position. The message
/// names the path, and the position case names the vertex index.
pub fn load_obj_primitives(path: &Path) -> Result3D<Vec<ObjPrimitive>> {
    if !path.exists() {
        return Err(Error3D::Asset(format!(
            "OBJ file does not exist: {}",
            path.display()
        )));
    }

    let options = tobj::LoadOptions {
        single_index: false,
        triangulate: true,
        ignore_points: true,
        ignore_lines: true,
    };

    let (models, materials) = tobj::load_obj(path, &options).map_err(|err| {
        Error3D::Asset(format!("failed to parse OBJ '{}': {err}", path.display()))
    })?;
    if models.is_empty() {
        return Err(Error3D::Asset(format!(
            "OBJ file '{}' contains no mesh",
            path.display()
        )));
    }

    // A missing/broken MTL is not fatal: the geometry is still usable, and the caller
    // can draw it with a colour. `tobj` reports that as an `Err` in the second slot.
    let materials = materials.unwrap_or_default();
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let mut primitives = Vec::with_capacity(models.len());

    for model in &models {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        append_mesh(path, &model.mesh, &mut vertices, &mut indices)?;
        if vertices.is_empty() || indices.is_empty() {
            continue;
        }
        prepare_normals(&mut vertices, &indices);

        let material = model
            .mesh
            .material_id
            .and_then(|index| materials.get(index))
            .map(|material| ObjMaterial {
                name: material.name.clone(),
                diffuse: material.diffuse.unwrap_or([1.0, 1.0, 1.0]),
                diffuse_texture: material
                    .diffuse_texture
                    .as_deref()
                    .map(|texture| resolve_texture(base, texture)),
            });

        primitives.push(ObjPrimitive {
            name: if model.name.is_empty() {
                format!("mesh {}", primitives.len())
            } else {
                model.name.clone()
            },
            vertices,
            indices,
            material,
        });
    }

    if primitives.is_empty() {
        return Err(Error3D::Asset(format!(
            "OBJ file '{}' produced no geometry",
            path.display()
        )));
    }
    Ok(primitives)
}

/// Resolves a `map_Kd` path against the OBJ's directory.
///
/// OBJ texture paths are conventionally relative to the model, but some exporters write
/// a Windows-style path or an absolute one. An absolute path is kept; a relative one is
/// joined to `base` so a model folder can be moved as a unit.
fn resolve_texture(base: &Path, texture: &str) -> PathBuf {
    let path = Path::new(texture);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

fn append_mesh(
    path: &Path,
    mesh: &tobj::Mesh,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
) -> Result3D<()> {
    let base = vertices.len() as u32;
    let count = mesh.positions.len() / 3;

    // `prepare_normals` runs after the merge and derives whatever is missing or unusable,
    // so a `vn` that is absent, `NaN` or zero becomes a face normal there. A non-finite
    // *position* cannot be recovered from, however: it cannot be projected, bounded or
    // used to derive a normal, so the file is refused with enough detail to find it.
    let has_normals = mesh.normals.len() >= count * 3;
    let has_uvs = mesh.texcoords.len() >= count * 2;

    for i in 0..count {
        let position = [
            mesh.positions[i * 3],
            mesh.positions[i * 3 + 1],
            mesh.positions[i * 3 + 2],
        ];

        if !position.iter().all(|value| value.is_finite()) {
            return Err(Error3D::Asset(format!(
                "OBJ file '{}' has a non-finite vertex position at index {i}",
                path.display()
            )));
        }

        let normal = if has_normals {
            [
                mesh.normals[i * 3],
                mesh.normals[i * 3 + 1],
                mesh.normals[i * 3 + 2],
            ]
        } else {
            // Replaced by a derived face normal in `prepare_normals`.
            [0.0, 0.0, 0.0]
        };

        let uv = if has_uvs {
            [mesh.texcoords[i * 2], mesh.texcoords[i * 2 + 1]]
        } else {
            [0.0, 0.0]
        };

        vertices.push(Vertex::new(position, normal, uv));
    }

    indices.extend(mesh.indices.iter().map(|index| base + index));

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_an_asset_error_naming_the_path() {
        let error =
            load_obj(Path::new("/nonexistent/definitely/not/here.obj")).expect_err("must fail");
        let text = error.to_string();

        assert!(text.contains("not/here.obj"), "{text}");
    }

    #[test]
    fn a_non_obj_file_is_rejected_without_panicking() {
        // `tobj` parses some garbage without complaint, so this exercises the
        // "no geometry" path rather than the parser's.
        let path = std::env::temp_dir().join("giochi-not-an-obj.txt");
        std::fs::write(&path, b"this is not a wavefront obj file\n").expect("write");

        let result = load_obj(&path);
        let _ = std::fs::remove_file(&path);

        assert!(matches!(result, Err(Error3D::Asset(_))), "got {result:?}");
    }

    #[test]
    fn a_minimal_obj_produces_one_triangle_with_derived_normals() {
        // Four floats per line, no `vn` and no `vt`: the loader must fill in both.
        let path = std::env::temp_dir().join("giochi-minimal.obj");
        let source = "\
o triangle
v 0.0 0.0 0.0
v 1.0 0.0 0.0
v 0.0 1.0 0.0
f 1 2 3
";
        std::fs::write(&path, source).expect("write");
        let result = load_obj(&path);
        let _ = std::fs::remove_file(&path);

        let (vertices, indices) = result.expect("a valid OBJ");
        assert_eq!(vertices.len(), 3);
        assert_eq!(indices, vec![0, 1, 2]);

        // The triangle lies in the XY plane, so every derived normal is +Z.
        for vertex in &vertices {
            let [x, y, z] = vertex.normal;
            let length = (x * x + y * y + z * z).sqrt();
            assert!((length - 1.0).abs() < 1e-5, "normal not unit: {vertex:?}");
            assert!(z.abs() > 0.99, "expected +Z normal, got {vertex:?}");
        }
    }

    #[test]
    fn a_nan_normal_is_treated_as_missing_and_derived() {
        // A malformed `vn` used to pass straight through: `Vertex::normalized` leaves a
        // non-finite normal untouched, so it reached the shader and shaded the model
        // black with no error at all.
        let path = std::env::temp_dir().join("giochi-nan-normal.obj");
        let source = "\
v 0.0 0.0 0.0
v 1.0 0.0 0.0
v 0.0 1.0 0.0
vn NaN NaN NaN
f 1//1 2//1 3//1
";
        std::fs::write(&path, source).expect("write");
        let result = load_obj(&path);
        let _ = std::fs::remove_file(&path);

        let (vertices, _) = result.expect("the file is still loadable");
        for vertex in &vertices {
            assert!(
                vertex.normal.iter().all(|value| value.is_finite()),
                "a NaN normal must be replaced, got {vertex:?}"
            );
            assert!(vertex.normal[2].abs() > 0.99, "derived +Z normal expected");
        }
    }

    #[test]
    fn a_non_finite_position_is_refused_with_the_file_name() {
        // It cannot be projected or bounded, and it poisons every derived normal, so
        // the file is refused instead of producing an empty frame.
        let path = std::env::temp_dir().join("giochi-nan-position.obj");
        let source = "\
v 0.0 0.0 0.0
v inf 0.0 0.0
v 0.0 1.0 0.0
f 1 2 3
";
        std::fs::write(&path, source).expect("write");
        let result = load_obj(&path);
        let _ = std::fs::remove_file(&path);

        match result {
            Err(Error3D::Asset(message)) => {
                assert!(message.contains("non-finite"), "{message}");
                assert!(message.contains("nan-position"), "{message}");
            }
            other => panic!("expected an asset error, got {other:?}"),
        }
    }

    #[test]
    fn an_obj_with_two_objects_is_merged() {
        let path = std::env::temp_dir().join("giochi-two-objects.obj");
        let source = "\
o first
v 0.0 0.0 0.0
v 1.0 0.0 0.0
v 0.0 1.0 0.0
f 1 2 3
o second
v 0.0 0.0 1.0
v 1.0 0.0 1.0
v 0.0 1.0 1.0
f 4 5 6
";
        std::fs::write(&path, source).expect("write");
        let result = load_obj(&path);
        let _ = std::fs::remove_file(&path);

        let (vertices, indices) = result.expect("a valid OBJ");
        assert_eq!(vertices.len(), 6, "two triangles");
        assert_eq!(indices.len(), 6);
        // The second object's indices must be rebased, or it would re-draw the first.
        assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn material_groups_stay_separate_and_keep_their_diffuse_lookup() {
        let dir = std::env::temp_dir().join("giochi-obj-materials");
        std::fs::create_dir_all(dir.join("textures")).expect("temp dir");
        let obj = dir.join("two-materials.obj");
        let mtl = dir.join("materials.mtl");
        std::fs::write(
            &mtl,
            "\
newmtl vermelho
Kd 1.0 0.0 0.0
map_Kd textures/vermelho.png
newmtl azul
Kd 0.0 0.0 0.8
",
        )
        .expect("write mtl");
        std::fs::write(
            &obj,
            "\
mtllib materials.mtl
o pecas
usemtl vermelho
v 0.0 0.0 0.0
v 1.0 0.0 0.0
v 0.0 1.0 0.0
f 1 2 3
usemtl azul
v 0.0 0.0 1.0
v 1.0 0.0 1.0
v 0.0 1.0 1.0
f 4 5 6
",
        )
        .expect("write obj");

        let primitives = load_obj_primitives(&obj).expect("two material groups");
        assert_eq!(primitives.len(), 2, "usemtl must split the model");
        assert_eq!(
            primitives[0].material.as_ref().expect("red").name,
            "vermelho"
        );
        assert_eq!(
            primitives[0].material.as_ref().expect("red").diffuse,
            [1.0, 0.0, 0.0]
        );
        assert_eq!(
            primitives[0]
                .material
                .as_ref()
                .expect("red")
                .diffuse_texture
                .as_ref()
                .map(|path| path.ends_with("textures/vermelho.png")),
            Some(true)
        );
        assert_eq!(primitives[1].material.as_ref().expect("blue").name, "azul");
        assert_eq!(
            primitives[1].indices,
            vec![0, 1, 2],
            "each group is rebased"
        );

        let (vertices, indices) = load_obj(&obj).expect("merged");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(vertices.len(), 6);
        assert_eq!(indices.len(), 6);
    }

    #[test]
    fn a_missing_mtl_leaves_the_geometry_loadable() {
        let path = std::env::temp_dir().join("giochi-missing-mtl.obj");
        std::fs::write(
            &path,
            "\
mtllib does-not-exist.mtl
usemtl material-that-cannot-resolve
v 0.0 0.0 0.0
v 1.0 0.0 0.0
v 0.0 1.0 0.0
f 1 2 3
",
        )
        .expect("write");
        let primitives = load_obj_primitives(&path);
        let _ = std::fs::remove_file(&path);

        let primitives = primitives.expect("geometry without its MTL");
        assert_eq!(primitives.len(), 1);
        assert!(primitives[0].material.is_none());
    }
}
