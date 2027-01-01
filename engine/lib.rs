// Bibliothèque dynamique chargée une fois. Le client possède les fichiers et les pixels.
#![allow(unexpected_cfgs)]
extern crate ferro_rendu;
#[cfg(target_os = "macos")]
#[macro_use]
extern crate objc;
use std::{
    ffi::{c_char, CStr},
    fs,
    path::Path,
};
#[cfg(target_os = "macos")]
#[path = "metal.rs"]
mod gpu;
#[cfg(windows)]
#[path = "d3d.rs"]
mod gpu;
mod morph;

// Dual quaternion palette. The animation file and client ABI still use
// matrices. Compute once per pose and share between skin, guard hair and fur.
const PALETTE_LEN: usize = 57 * 8;
fn palette(frame: &[f32]) -> [f32; PALETTE_LEN] {
    use glam::{Mat4, Quat};
    let mut keys = [0.; PALETTE_LEN];
    for (src, out) in frame[..912].chunks_exact(16).zip(keys.chunks_exact_mut(8)) {
        let bone = Mat4::from_cols_slice(src);
        let q = Quat::from_mat4(&bone).normalize();
        let displacement = Quat::from_xyzw(src[12], src[13], src[14], 0.);
        out[..4].copy_from_slice(&q.to_array());
        out[4..].copy_from_slice(&((displacement * q) * 0.5).to_array());
    }
    keys
}

const SIZE: usize = 768;
pub struct Mesh {
    v: Vec<u8>,
    i: Vec<u8>,
    shape: Vec<u8>,
    tex: image::RgbaImage,
}
impl Mesh {
    fn load(root: &Path, body: &str, id: &str) -> Result<Self, String> {
        let get = |name: String| fs::read(root.join(name)).map_err(|e| e.to_string());
        let mut v = get(format!("{body}.verts"))?;
        let i = get(format!("{body}.indices"))?;
        let shape = get(format!("Studio/{id}.form"))?;
        let n = v.len() / 52;
        if n < 200
            || v.len() % 52 != 0
            || i.len() % 12 != 0
            || shape.len() != 16 + 6 * n
            || i.chunks_exact(4)
                .any(|p| u32::from_le_bytes(p.try_into().unwrap()) as usize >= n)
            || v.chunks_exact(52)
                .any(|p| p[32..36].iter().any(|&j| j >= 55))
        {
            return Err("Maillage incompatible".into());
        }
        let shape = morph::bake(&v, &shape[16..], body == "Roux");
        groom_normals(&mut v, &i, &shape);
        let tex = image::open(root.join(format!("{body}.jpg")))
            .map_err(|e| e.to_string())?
            .into_rgba8();
        Ok(Self { v, i, shape, tex })
    }
}
// Smooth the lighting frame of the fine fur triangles once in bind space.
// Only adjacent faces exchange normals, so neither the silhouette nor the
// two sides of a folded ear get blurred together in screen space.
fn groom_normals(vertices: &mut [u8], indices: &[u8], shape: &[u8]) {
    use glam::Vec3;
    // Rotate the original lighting normals by the change of surface
    // orientation in the breed's sculpt. Keep detail from the source scan.
    let points: Vec<_> = vertices
        .chunks_exact(52)
        .zip(shape.chunks_exact(18))
        .map(|(v, s)| {
            let p = Vec3::from_array(std::array::from_fn(|k| {
                f32::from_le_bytes(v[4 * k..4 * k + 4].try_into().unwrap())
            }));
            let d = Vec3::from_array(std::array::from_fn(|k| {
                i16::from_le_bytes([s[2 * k], s[2 * k + 1]]) as f32 / 32767.
            }));
            (p, p + d)
        })
        .collect();
    let mut surface = vec![(Vec3::ZERO, Vec3::ZERO); points.len()];
    for tri in indices.chunks_exact(12) {
        let [a, b, c] = std::array::from_fn(|k| {
            u32::from_le_bytes(tri[4 * k..4 * k + 4].try_into().unwrap()) as usize
        });
        let (p, q) = points[a];
        let before = (points[b].0 - p).cross(points[c].0 - p);
        let after = (points[b].1 - q).cross(points[c].1 - q);
        for j in [a, b, c] {
            surface[j].0 += before;
            surface[j].1 += after;
        }
    }
    let mut normals: Vec<[f32; 3]> = vertices
        .chunks_exact(52)
        .map(|p| {
            std::array::from_fn(|k| {
                let i = 12 + k * 4;
                f32::from_le_bytes(p[i..i + 4].try_into().unwrap())
            })
        })
        .collect();
    for (n, (a, b)) in normals.iter_mut().zip(surface) {
        let a = a.normalize_or_zero();
        let b = b.normalize_or_zero();
        if a.dot(b) > 0.42 {
            let rotate = glam::Quat::from_rotation_arc(a, b);
            let old = Vec3::from_array(*n);
            *n = old.lerp(rotate * old, 0.8).normalize_or_zero().to_array();
        }
    }
    drop(points);
    let mut sums = vec![[0.; 3]; normals.len()];
    for _ in 0..3 {
        sums.fill([0.; 3]);
        for tri in indices.chunks_exact(12) {
            let [a, b, c] = std::array::from_fn(|k| {
                u32::from_le_bytes(tri[4 * k..4 * k + 4].try_into().unwrap()) as usize
            });
            for k in 0..3 {
                let sum = normals[a][k] + normals[b][k] + normals[c][k];
                sums[a][k] += sum;
                sums[b][k] += sum;
                sums[c][k] += sum;
            }
        }
        for (n, s) in normals.iter_mut().zip(&sums) {
            let length = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
            if length > 0.0001 {
                for k in 0..3 {
                    n[k] = s[k] / length;
                }
            }
        }
    }
    for (p, n) in vertices.chunks_exact_mut(52).zip(normals) {
        for (dst, v) in p[12..24].chunks_exact_mut(4).zip(n) {
            dst.copy_from_slice(&v.to_le_bytes());
        }
    }
}
// One stable sample per group. The same roots survive across every pose,
// independent of frame time, so moving fur does not flicker.
fn fibre_step(m: &[f32]) -> u32 {
    if m[927] == 1. {
        4
    } else if m[927] == 2. {
        3
    } else {
        2
    }
}
fn passes(m: &[f32]) -> [u32; 5] {
    [
        1,
        (m[931] != 10.) as u32,
        864,
        if m[943] > 0.02 { 27 } else { 0 },
        if m[936] > 0.06 { 48 } else { 0 },
    ]
}
/// # Safety
/// Three valid UTF-8 C strings. The returned pointer must be freed by release_v1.
#[no_mangle]
pub unsafe extern "C" fn praline_open_v1(
    root: *const c_char,
    body: *const c_char,
    id: *const c_char,
) -> *mut gpu::Scene {
    let s = |p| CStr::from_ptr(p).to_string_lossy();
    match std::panic::catch_unwind(|| {
        Mesh::load(Path::new(s(root).as_ref()), &s(body), &s(id)).and_then(gpu::Scene::new)
    }) {
        Ok(Ok(scene)) => Box::into_raw(Box::new(scene)),
        Ok(Err(e)) => {
            eprintln!("FERRO {e}");
            std::ptr::null_mut()
        }
        _ => std::ptr::null_mut(),
    }
}
/// # Safety
/// The scene is live, params has 944 floats and pixels has 768² RGBA8 pixels.
#[no_mangle]
pub unsafe extern "C" fn praline_draw_v1(
    scene: *mut gpu::Scene,
    params: *const f32,
    pixels: *mut u8,
) -> bool {
    let s = &mut *scene;
    let m = std::slice::from_raw_parts(params, 944);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.draw(m, std::slice::from_raw_parts_mut(pixels, SIZE * SIZE * 4))
    }))
    .unwrap_or(false)
}
/// # Safety
/// Once per successful open, after the last draw.
#[no_mangle]
pub unsafe extern "C" fn praline_release_v1(scene: *mut gpu::Scene) {
    drop(Box::from_raw(scene))
}
mod bowl;
mod contact;
/// # Safety
/// Caller provides a 288 x 192 x 4 buffer.
#[no_mangle]
pub unsafe extern "C" fn praline_bowl_v1(
    water: bool,
    fill: f32,
    time: f32,
    front: bool,
    pixels: *mut u8,
) {
    let img = bowl::bowl(water, fill.clamp(0., 1.), time, front);
    std::ptr::copy_nonoverlapping(img.as_ptr(), pixels, img.len());
}

#[test]
fn skin_palette_preserves_radius_about_a_shared_pivot() {
    use glam::{Mat4, Quat, Vec3, Vec4};
    let mut m = [0.; 912];
    let pivot = Vec3::new(-0.06, 0.2, 0.31);
    for j in 0..57 {
        let q = Quat::from_rotation_x(if j == 0 { 0. } else { 2.1 });
        let bone = Mat4::from_rotation_translation(q, pivot - q * pivot);
        m[j * 16..][..16].copy_from_slice(&bone.to_cols_array());
    }
    let dq = palette(&m);
    let at = |i| Vec4::from_slice(&dq[i..]);
    for t in [0., 0.25, 0.5, 0.75, 1.] {
        let q = at(0).lerp(at(8), t);
        let d = at(4).lerp(at(12), t) / q.length();
        let q = q.normalize();
        let translation =
            2. * (q.w * d.truncate() - d.w * q.truncate() + q.truncate().cross(d.truncate()));
        let rot = Quat::from_array(q.to_array());
        for v in [Vec3::ZERO, Vec3::Y * 0.04, Vec3::Z * 0.12] {
            let moved = rot * (pivot + v) + translation;
            if t == 0. || t == 0.5 || t == 1. {
                assert!(moved.distance(pivot + Quat::from_rotation_x(2.1 * t) * v) < 1e-6);
            }
            assert!((moved.distance(pivot) - v.length()).abs() < 1e-6);
        }
    }
}
