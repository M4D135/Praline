// The motion library lives in two reference spaces. Each Blender armature
// supplies the local offsets and segment lengths for its own skin.
use super::{gait, mat, put, Mat4, Vec3};
use std::path::Path;

#[derive(serde::Deserialize)]
struct Rest {
    id: String,
    body: String,
    parents: Vec<i8>,
    pivots: Vec<[f32; 3]>,
    reference: Vec<[f32; 3]>,
}

const PARENT: [i8; 55] = [
    -1, 0, 1, 2, 3, 4, 5, 1, 7, 8, 9, 10, 1, 12, 13, 14, 15, 16, 17, 18, 19, 20, 15, 22, 23, 24,
    25, 26, 15, 28, 29, 30, 31, 29, 33, 34, 29, 36, 29, 38, 29, 40, 29, 42, 29, 44, 45, 46, 13, 48,
    1, 50, 51, 52, 53,
];

fn read(path: &Path, id: &str, body: &str) -> Result<Rest, String> {
    let bytes = std::fs::read(path.join(format!("{id}.rig"))).map_err(|e| format!("{id} · {e}"))?;
    let rest: Rest = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let invalid = || format!("Armature invalide · {id}");
    if rest.id != id
        || rest.body != body
        || rest.parents != PARENT
        || rest.pivots.len() != 55
        || rest.reference.len() != 55
    {
        return Err(invalid());
    }
    for points in [&rest.pivots, &rest.reference] {
        let p: [Vec3; 55] = std::array::from_fn(|i| Vec3::from_array(points[i]));
        for (i, v) in p.iter().enumerate() {
            if !v.is_finite()
                || v.length() > 1.5
                || (i > 0 && !(0.0009..0.42).contains(&v.distance(p[PARENT[i] as usize])))
            {
                return Err(invalid());
            }
        }
    }
    Ok(rest)
}

pub struct Rig {
    rest: [Vec3; 55],
    delta: [Vec3; 55],
    short: bool,
}

impl Rig {
    pub fn load(root: &Path, id: &str, body: &str) -> Result<Option<Self>, String> {
        let dir = root.join("Skeletons");
        // Earlier installations may only contain the two reference clips.
        if !dir.exists() {
            return Ok(None);
        }
        let data = read(&dir, id, body)?;
        let rest = std::array::from_fn(|i| Vec3::from_array(data.pivots[i]));
        let delta = std::array::from_fn(|i| rest[i] - Vec3::from_array(data.reference[i]));
        Ok(Some(Self {
            rest,
            delta,
            short: body == "Roux",
        }))
    }
    pub fn marker(&self, index: usize) -> Vec3 {
        self.delta[index]
    }
    pub fn fit(&self, m: &mut [f32], pads: &mut [(usize, Vec3); 4]) {
        let mut correction = [Vec3::ZERO; 55];
        // Propagate the change of pivot in the parent's moving frame.
        // T' = T + C_parent + (R_parent - R_child) (p' - p).
        for i in 1..55 {
            let parent = PARENT[i] as usize;
            let index = |j| match j {
                28 => 56,
                29 => 55,
                _ => j,
            };
            let k = index(i);
            let d = self.delta[i];
            let local = mat(m, k);
            correction[i] = correction[parent] + mat(m, index(parent)).transform_vector3(d)
                - local.transform_vector3(d);
            put(m, k, Mat4::from_translation(correction[i]) * local);
        }
        for (i, (digit, pad)) in pads.iter_mut().enumerate() {
            let toe = [6, 11, 21, 27][i];
            let offset = self.delta[toe] * Vec3::new(1., 0., 1.);
            let hand = mat(m, *digit);
            let planted = hand.transform_point3(*pad) - correction[*digit];
            *pad += offset;
            let adjust = planted - hand.transform_point3(*pad);
            let first = if i < 2 || self.short {
                toe - 1
            } else {
                toe - 2
            };
            for j in first..=toe {
                put(m, j, Mat4::from_translation(adjust) * mat(m, j));
            }
            if i < 2 {
                // Leave the hock free to roll while carrying the ankle
                // with the toes at ground contact.
                let ankle = toe - 2;
                let v = self.rest[toe - 1];
                let d = mat(m, toe - 1).transform_point3(v) - mat(m, ankle).transform_point3(v);
                let d = d.clamp_length_max(0.026);
                put(m, ankle, Mat4::from_translation(d) * mat(m, ankle));
                continue;
            }
            let j = toe - 4;
            let [a, b, c] = [self.rest[j], self.rest[j + 1], self.rest[first]];
            let root = mat(m, j).transform_point3(a);
            let wrist = mat(m, first).transform_point3(c);
            // Preserve the original bend plane in a roll, scratch or grip.
            // Re-solve only when retargeting changed the span.
            let elbow = mat(m, j + 1).transform_point3(b);
            let old = mat(m, j + 1).transform_point3(c);
            if old.distance(wrist) < 0.00001 {
                continue;
            }
            let axis = (wrist - root).normalize_or(-Vec3::Y);
            let side = (elbow - root)
                .reject_from_normalized(axis)
                .normalize_or_zero();
            let (upper, lower) = (a.distance(b), b.distance(c));
            let (top, hinge) = gait::joint(root, wrist, upper, lower, 1.);
            let projection = top + axis * axis.dot(hinge - top);
            let mid = if side.length_squared() > 0.5 {
                projection + side * projection.distance(hinge)
            } else {
                hinge
            };
            let link = gait::locomotion::link;
            put(m, j, link(a, b, top, mid));
            put(m, j + 1, link(b, c, mid, wrist));
            if self.short {
                put(m, j + 2, mat(m, j + 1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires local Blender exports"]
    fn all_blender_armatures_are_distinct_and_plant_their_paws() {
        let dir = Path::new(".build/data");
        let mut seen = std::collections::HashSet::new();
        for cat in crate::art::catalog(dir).unwrap() {
            let rig = Rig::load(dir, &cat.id, &cat.body).unwrap().unwrap();
            assert!(
                seen.insert(rig.rest.map(|v| v.to_array().map(f32::to_bits))),
                "{}",
                cat.id
            );
            use gait::Intent::*;
            let mut form = gait::locomotion::Form::for_cat(&cat.id);
            for intent in [Roam, Inspect, Approach, Greet, Hurry, Withdraw, Drowsy] {
                form.intent = intent;
                let span = intent.stride(181., "walk").1;
                for k in 0..48 {
                    let mut m = [0.; 944];
                    for j in 0..57 {
                        put(&mut m, j, Mat4::IDENTITY);
                    }
                    if rig.short {
                        m[914] = -1.
                    }
                    m[912] = 0.29;
                    let t = k as f32 / 48.;
                    gait::posture(&mut m, "walk", t);
                    gait::place_profile(
                        &mut m,
                        rig.short,
                        "walk",
                        t,
                        span,
                        Default::default(),
                        form,
                    );
                    let mut pads = gait::pads(rig.short);
                    let target = pads.map(|(i, p)| mat(&m, i).transform_point3(p));
                    rig.fit(&mut m, &mut pads);
                    assert!(m.iter().all(|n| n.is_finite()));
                    for ((i, p), goal) in pads.into_iter().zip(target) {
                        assert!(mat(&m, i).transform_point3(p).distance(goal) < 0.00001);
                    }
                    for j in [17, 23] {
                        let hand = j + if rig.short { 3 } else { 2 };
                        for (a, b) in [(j, j + 1), (j + 1, hand)] {
                            let p = rig.rest[b];
                            assert!(
                                mat(&m, a)
                                    .transform_point3(p)
                                    .distance(mat(&m, b).transform_point3(p))
                                    < 0.0001,
                                "{} {}",
                                cat.id,
                                j
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(seen.len(), 90);
    }
}
