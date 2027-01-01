// Orthographic ceramic bowl. Project the back and front halves separately so
// the muzzle can pass behind the lip without disappearing behind the water.
use image::{Rgba, RgbaImage};
use std::f32::consts::TAU;
fn color(rgb: [f32; 3], l: f32, spec: f32) -> Rgba<u8> {
    let [r, g, b] = rgb.map(|c| (c * l + spec) as u8);
    Rgba([r, g, b, 255])
}
pub fn bowl(water: bool, fill: f32, time: f32, front: bool) -> RgbaImage {
    let mut img = RgbaImage::new(288, 192);
    let rim = [251., 235., 206.];
    let glaze = if water {
        [53., 151., 164.]
    } else {
        [225., 115., 72.]
    };
    let light = |x: f32| 0.79 - 0.18 * x + 0.12 * (1. - x * x).max(0.).sqrt();
    for (i, j, p) in img.enumerate_pixels_mut() {
        let x = (i as f32 - 144.) / 132.;
        let y = (j as f32 - 72.) / 132.;
        let rad = (x * x + (y / 0.293).powi(2)).sqrt();
        let z = (1. - x * x).max(0.).sqrt();
        if front {
            if x.abs() > 1. {
                continue;
            }
            let lo = 0.293 * z;
            let foot = 0.54 + 0.24 * (1. - (x / 0.80).powi(2)).max(0.).sqrt();
            let dist = (y - lo) / (foot - lo);
            let curve = 1. - 0.2 * dist * dist;
            if y >= lo && y < foot && x.abs() < curve {
                let spec = 66. * (-((x + 0.62) / 0.11).powi(2)).exp()
                    + 15. * (34. * x).cos().max(0.).powi(14);
                let mut base = if dist > 0.86 {
                    [74., 65., 62.]
                } else if !(0.09..=0.81).contains(&dist) {
                    rim
                } else {
                    glaze
                };
                let u = x - 0.23;
                let v = y - lo - 0.205;
                if (u / 0.074).powi(2) + (v / 0.05).powi(2) < 1.
                    || [
                        (-0.09, 0.041),
                        (-0.036, 0.091),
                        (0.035, 0.091),
                        (0.09, 0.04),
                    ]
                    .into_iter()
                    .any(|(a, b)| ((u - a) / 0.024).powi(2) + ((v + b) / 0.032).powi(2) < 1.)
                {
                    base = rim;
                }
                *p = color(
                    base,
                    light(x) * (1. - 0.33 * dist.powi(3)),
                    spec * (1. - dist),
                );
            }
            if y >= 0. && rad <= 1. && rad > 0.886 {
                *p = color(
                    rim,
                    0.93 - 0.12 * x,
                    37. * (-((rad - 0.962) * 90.).powi(2)).exp(),
                )
            }
        } else {
            let shadow = (x / 1.09).powi(2) + ((y - 0.57) / 0.27).powi(2);
            if shadow < 1. {
                *p = Rgba([40, 25, 20, ((1. - shadow) * 92.) as u8])
            }
            if rad > 1. {
                continue;
            }
            if rad > 0.886 {
                *p = color(
                    rim,
                    0.97 - 0.1 * x,
                    26. * (-((rad - 0.947) * 75.).powi(2)).exp(),
                );
                continue;
            }
            *p = color(rim, 0.84 + 0.18 * x - 0.21 * rad, 0.);
            let depth = 0.042 + 0.195 * (1. - fill);
            let d = x.hypot((y - depth) / 0.293);
            if water && d < 0.88 - depth * 0.4 && fill > 0.015 {
                let wave =
                    0.009 * (15. * x + time * 3.).sin() + 0.013 * (12. * x - time * 4.).sin();
                let glint = 65.
                    * (-((y - depth + 0.13 + wave) * 66.).powi(2)).exp()
                    * (-((x + 0.14) * 1.8).powi(2)).exp();
                *p = color(
                    [113., 202., 214.],
                    1. - 0.25 * d + wave * 1.6,
                    glint + 28. * (1. - d) + if d > 0.84 - depth * 0.4 { 33. } else { 0. },
                );
            }
        }
    }
    if !front && !water {
        for i in 0..(fill * 107.) as i32 {
            let a = i as f32 * 2.39996;
            let r = 0.738 * (1. - i as f32 / 113.).sqrt();
            let cx = 144. + 132. * a.cos() * r;
            let cy = 88. + 37. * a.sin() * r - 0.25 * i as f32;
            let size = 9. + 2.6 * (a * 5.7).sin();
            for j in -13..14 {
                for k in -13..14 {
                    let x = k as f32 / size;
                    let y = j as f32 / (size * 0.79);
                    let d = x.hypot(y) * (1. + 0.122 * (3. * y.atan2(x) + a).cos());
                    let u = (cx as i32 + k) as u32;
                    let v = (cy as i32 + j) as u32;
                    if d > 1.
                        || u >= 288
                        || v >= 192
                        || ((u as f32 - 144.) / 118.).hypot((v as f32 - 72.) / 36.) > 1.
                    {
                        continue;
                    }
                    let h = (1. - d.powi(4)).sqrt();
                    let grain = (TAU * (x * 213.1 + y * 24.7 + i as f32)).sin();
                    img.put_pixel(
                        u,
                        v,
                        color(
                            if i % 4 == 0 {
                                [208., 127., 58.]
                            } else {
                                [171., 91., 39.]
                            },
                            0.39 + 0.59 * h - 0.26 * y - 0.14 * x + grain * 0.09,
                            5.,
                        ),
                    );
                }
            }
        }
    }
    img
}
