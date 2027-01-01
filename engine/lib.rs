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
        groom_normals(&mut v, &i);
        let shape = morph::bake(&v, &shape[16..], body == "Roux");
        let tex = image::open(root.join(format!("{body}.jpg")))
            .map_err(|e| e.to_string())?
            .into_rgba8();
        Ok(Self { v, i, shape, tex })
    }
}
// Smooth the lighting frame of the fine fur triangles once in bind space.
// Only adjacent faces exchange normals, so neither the silhouette nor the
// two sides of a folded ear get blurred together in screen space.
fn groom_normals(vertices: &mut [u8], indices: &[u8]) {
    let mut normals: Vec<[f32; 3]> = vertices
        .chunks_exact(52)
        .map(|p| {
            std::array::from_fn(|k| {
                let i = 12 + k * 4;
                f32::from_le_bytes(p[i..i + 4].try_into().unwrap())
            })
        })
        .collect();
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
