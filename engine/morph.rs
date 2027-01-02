// Build three blend shapes in the bind pose, once per loaded cat. Coordinates
// are x across the chest, y above the pads, z towards the nose. The identity
// of each vertex, the UVs and the independent breed offsets stay intact.
fn ramp(lo: f32, hi: f32, x: f32) -> f32 {
    let v = ((x - lo) / (hi - lo)).clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn band(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    ramp(a, b, x) * (1. - ramp(c, d, x))
}
fn sculpt(p: [f32; 3], short: bool) -> [[f32; 3]; 3] {
    let [x, y, z] = p;
    let side = (x / 0.029).clamp(-1., 1.);
    let head = ramp(0.375, 0.489, y) * ramp(0.206, 0.351, z);
    let front = ramp(0.197, 0.294, z);
    let limb = front * (1. - ramp(if short { 0.211 } else { 0.158 }, 0.292, y));
    let toes = 1. - ramp(0.028, 0.066, y);
    let shaft = limb * (1. - toes);
    let elbow = band(y, 0.075, 0.213, 0.234, 0.339);
    let axis = if short { 0.366 } else { 0.324 } - 0.014 * elbow;
    let center = side * (0.061 + 0.006 * elbow);
    let mut q = p;
    // A soft transition from the scapula into the sternum. Preserve the
    // negative space between the legs without splitting the medial seam.
    let bib = front * band(y, 0.156, 0.293, 0.351, 0.46) * (1. - head);
    let neck = front * band(y, 0.251, 0.348, 0.399, 0.488);
    // A continuous curve from the point of the shoulder to the jaw.
    // Avoid stacking narrow corrections at the base of the neck: that
    // produces a second chin when the cat turns towards the camera.
    let keel = band(y, 0.165, 0.322, 0.344, 0.487) * ramp(0.224, 0.502, z);
    let sternum = (if short { 0.091 } else { 0.064 }) * keel;
    // Keep the throat full above the sternum as the opposite elbow
    // passes behind the foreleg. Taper below the shoulder, not at the jaw.
    let brisket = band(y, 0.163, 0.30, 0.335, 0.423) * ramp(0.263, 0.467, z);
    let under_jaw = band(y, 0.316, 0.417, 0.417, 0.50) * ramp(0.337, 0.448, z);
    let depth = if short { 1. } else { 0.67 };
    q[2] += depth * (0.016 * under_jaw - 0.036 * brisket);
    q[1] += depth * 0.020 * brisket;
    q[2] -= sternum * (1. - 0.18 * ramp(0.028, 0.102, x.abs()));
    let throat = band(y, 0.306, 0.4, 0.421, 0.508) * ramp(0.271, 0.482, z);
    q[1] += (if short { 0.008 } else { 0.005 }) * throat;
    q[0] *= 1. - 0.093 * bib + 0.068 * neck;
    q[1] += 0.004 * bib * (1. - ramp(0.298, 0.393, y));
    q[1] -= 0.012 * band(z, 0.088, 0.255, 0.297, 0.458) * ramp(0.299, 0.437, y) * (1. - head);
    q[0] += 0.012 * limb * side - (x - center) * (0.108 * shaft + 0.024 * limb);
    q[2] -= (z - axis) * shaft * (0.095 + 0.034 * elbow);
    q[2] -= 0.015 * limb * elbow;
    // The muscles above the elbow blend into the barrel. Flatten the
    // old step at the brisket and round the leading edge of each shoulder.
    let scapula = band(z, 0.15, 0.256, 0.317, 0.405) * band(y, 0.215, 0.32, 0.446, 0.515);
    q[0] += x * scapula * 0.033;
    q[1] += 0.008 * scapula * ramp(0.337, 0.445, y);
    q[1] -= 0.016 * band(z, 0.12, 0.18, 0.255, 0.336) * band(y, 0.09, 0.176, 0.247, 0.31);
    q[2] += 0.004 * front * band(y, 0.09, 0.167, 0.208, 0.302);
    // Fill the cheek line while keeping the eye corners and nose registered.
    let cheek = band(y, 0.404, 0.483, 0.516, 0.579) * head;
    q[0] += x * cheek * (if short { 0.124 } else { 0.054 });
    q[1] -= cheek * 0.006;
    q[1] -= ramp(0.564, 0.699, y) * head * (if short { 0.015 } else { 0.003 });
    q[0] += x * head * band(y, 0.519, 0.565, 0.604, 0.65) * 0.041;
    // Pads broaden at the toes. Keep the sole fixed instead of inflating
    // the whole carpus with it.
    // Round the digital pads and give the central pair of toes a
    // slight lead. Work on the distal cap only, never on the heel.
    let paw_center = if z > 0.19 {
        center
    } else {
        side * if short { 0.077 } else { 0.086 }
    };
    let digit = x - paw_center;
    let toe_z = if z > 0.19 {
        if short {
            0.384
        } else {
            0.353
        }
    } else if x < 0. {
        -0.024
    } else if short {
        -0.072
    } else {
        -0.094
    };
    let cap = toes * ramp(toe_z - 0.014, toe_z + 0.036, z);
    let groove = (digit.abs() - 0.012).abs();
    let cleft = 1. - ramp(0.0007, 0.0045, groove);
    q[0] += digit * toes * 0.133;
    q[1] += (0.008 * toes - 0.004 * cleft * cap) * ramp(0.003, 0.021, y);
    q[2] += cap * (0.009 - 0.009 * ramp(0.009, 0.032, digit.abs()) - 0.004 * cleft);
    let tuck = band(z, -0.076, 0.045, 0.086, 0.225);
    let trunk = band(y, 0.09, 0.205, 0.375, 0.479) * band(z, -0.23, -0.12, 0.22, 0.367);
    q[1] += 0.014 * tuck * (1. - ramp(0.17, 0.323, y));
    q[0] *= 1. - 0.085 * tuck;

    let cheeks = head * band(y, 0.382, 0.472, 0.543, 0.617);
    let temple = head * (1. - ramp(0.537, 0.65, y));
    let skull = if short { 0.002 } else { 0.018 };
    let muzzle = ramp(0.44, 0.54, z + if short { 0. } else { 0.065 });
    let chin = cheeks * (1. - ramp(0.438, 0.54, y)) * (1. - muzzle);
    let loin = band(z, -0.14, 0.023, 0.116, 0.285);
    let under = loin * band(y, 0.062, 0.145, 0.204, 0.363);
    let back = band(z, -0.204, -0.105, 0.18, 0.35) * ramp(0.309, 0.456, y);
    let hip = band(z, -0.22, -0.123, -0.038, 0.096) * band(y, 0.093, 0.236, 0.346, 0.461);
    let hind = (1. - ramp(-0.035, 0.084, z)) * (1. - ramp(0.146, 0.266, y));
    let hock = (if short { -0.084 } else { -0.102 }) + 0.047 * toes;
    let rear_x = side * (if short { 0.065 } else { 0.083 });
    let separation = 0.009 * limb * side + 0.01 * hind * side;
    let wheel = (q[0] - side * 0.074) * limb + (q[0] - rear_x) * hind;
    let legs = (q[2] - axis - 0.022 * toes) * limb + (q[2] - hock) * hind;
    let face = (q[0] - skull) * (0.105 * temple + 0.134 * cheeks) * (1. - 0.72 * muzzle);
    let jaw = 0.018 * chin + 0.009 * cheeks * (1. - muzzle);
    let ruff = bib * 0.14 + neck * 0.11;
    let ribs = band(z, 0.042, 0.12, 0.212, 0.294)
        * band(y, 0.193, 0.249, 0.331, 0.418)
        * ramp(0.038, 0.082, x.abs());
    let ridge =
        ribs * (143. * (z - 0.34 * y + 0.65 * (y - 0.315).powi(2)) + 2. * (z * 12.).sin()).cos();
    let spine = back * (1. - ramp(0.006, 0.054, x.abs()));
    let thin = [
        -q[0] * (trunk * (0.19 + 0.21 * loin) + ruff * 0.57 + 0.054 * hip)
            - 0.58 * face
            - 0.23 * wheel
            + side * 0.007 * ridge,
        0.045 * under + jaw / 3. - 0.021 * back
            + 0.018 * spine
            + 0.012 * trunk * (1. - ramp(0.21, 0.336, y)),
        -0.21 * legs - 0.01 * bib - 0.009 * hip,
    ];
    let heavy = [
        q[0] * (trunk * (0.30 + 0.30 * loin) + ruff + 0.158 * hip)
            + face
            + 0.34 * wheel
            + separation,
        -0.089 * under - 0.019 * trunk * (1. - ramp(0.206, 0.319, y)) - jaw
            + 0.029 * back
            + 0.007 * temple
            - 0.011 * bib,
        0.22 * legs + 0.026 * bib - 0.02 * hip - 0.012 * cheeks * (1. - muzzle),
    ];
    [std::array::from_fn(|k| q[k] - p[k]), thin, heavy]
}

pub fn bake(vertices: &[u8], source: &[u8], short: bool) -> Vec<u8> {
    let mut data = Vec::with_capacity(vertices.len() / 52 * 18);
    for (v, offset) in vertices.chunks_exact(52).zip(source.chunks_exact(6)) {
        let p: [f32; 3] =
            std::array::from_fn(|k| f32::from_le_bytes(v[k * 4..k * 4 + 4].try_into().unwrap()));
        let custom: [f32; 3] = std::array::from_fn(|k| {
            i16::from_le_bytes([offset[k * 2], offset[k * 2 + 1]]) as f32 / 32767.
        });
        let [mut rest, thin, heavy] = sculpt(std::array::from_fn(|k| p[k] + custom[k]), short);
        for j in 0..3 {
            rest[j] += custom[j];
        }
        for delta in [rest, thin, heavy].into_iter().flatten() {
            data.extend_from_slice(&((delta * 32767.).round() as i16).to_le_bytes());
        }
    }
    data
}

// Both the Blender surfaces and the legacy fallback enter here, once on
// load. Work on the already sculpted breed, before recomputing normals.
// Preserve the two mass deltas and keep the muzzle and joint pivots fixed.
pub fn neckline(vertices: &[u8], shapes: &mut [u8], short: bool) {
    for (vertex, shape) in vertices.chunks_exact(52).zip(shapes.chunks_exact_mut(18)) {
        let p: [f32; 3] = std::array::from_fn(|k| {
            f32::from_le_bytes(vertex[4 * k..4 * k + 4].try_into().unwrap())
        });
        if p[1] < 0.175 || p[1] > 0.56 || p[2] < 0.1 {
            continue;
        }
        let delta: [f32; 3] = std::array::from_fn(|k| {
            i16::from_le_bytes([shape[k * 2], shape[k * 2 + 1]]) as f32 / 32767.
        });
        let [x, y, z] = std::array::from_fn(|k| p[k] + delta[k]);
        let front = ramp(0.224, 0.382, z);
        let jaw = band(y, 0.31, 0.418, 0.431, 0.49) * front;
        let breast = band(y, 0.18, 0.275, 0.302, 0.465) * front;
        let median = 1. - ramp(0.01, 0.14, x.abs());
        let depth = if short { 1. } else { 0.64 };
        let change = [
            -x * jaw * 0.110 * depth - x * 0.045 * breast,
            0.021 * jaw * depth - 0.002 * breast,
            -0.037 * jaw * depth
                + (if short { 0.005 } else { 0.003 }) * breast * (0.52 + 0.48 * median),
        ];
        for k in 0..3 {
            let d = ((delta[k] + change[k]) * 32767.).round() as i16;
            shape[k * 2..k * 2 + 2].copy_from_slice(&d.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn adjust(p: [f32; 3], short: bool) -> [f32; 3] {
        let mut v = [0; 52];
        for (f, b) in p.iter().zip(v.chunks_exact_mut(4)) {
            b.copy_from_slice(&f.to_le_bytes());
        }
        let mut shape = [81u8; 18];
        shape[..6].fill(0);
        neckline(&v, &mut shape, short);
        assert_eq!(&shape[6..], &[81; 12]);
        std::array::from_fn(|i| {
            p[i] + i16::from_le_bytes([shape[2 * i], shape[2 * i + 1]]) as f32 / 32767.
        })
    }

    #[test]
    fn jaw_keeps_its_landmarks_and_the_bib_does_not_fold() {
        for short in [false, true] {
            for p in [[0., 0.51, 0.55], [0.064, 0.02, 0.4], [0.03, 0.31, 0.08]] {
                assert_eq!(adjust(p, short), p);
            }
            let throat = adjust([0., 0.41, 0.445], short);
            assert!(throat[1] > 0.42 && throat[2] < 0.43);
            // Signed volume of small rest-space cells through the whole patch.
            for x in [0., 0.04, 0.09] {
                for iy in 18..52 {
                    for iz in 22..52 {
                        let p = [x, iy as f32 / 100., iz as f32 / 100.];
                        let a = glam::Vec3::from_array(adjust(p, short));
                        let basis = |k: usize| {
                            let mut q = p;
                            q[k] += 0.003;
                            (glam::Vec3::from_array(adjust(q, short)) - a) / 0.003
                        };
                        let volume = basis(0).dot(basis(1).cross(basis(2)));
                        assert!(volume > 0.18 && volume < 2., "fold at {p:?}: {volume}");
                    }
                }
            }
        }
    }
}
