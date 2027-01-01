// Sweep the paw in the toy's moving frame. Two round colliders avoid
// registering contact in the transparent corners of the rendered objects.
use ferro::capsules::{Capsule, Corps, Scene};
use ferro::geometrie::{Boite, Statique};

#[no_mangle]
pub extern "C" fn praline_sweep_v1(x: f32, y: f32, dx: f32, dy: f32, radius: f32) -> f32 {
    let r = f64::from(radius);
    if !r.is_finite() || r <= 0. {
        return -1.;
    }
    let toy = Corps {
        forme: Statique {
            bornes: Boite {
                min: [-r; 3],
                max: [r; 3],
            },
            centre: [0.; 3],
            demi: [r; 3],
            rotation: [1., 0., 0., 0., 1., 0., 0., 0., 1.],
            orientee: false,
            friction: 0.6,
            restitution: 0.48,
            masque: 1,
        },
        rond: true,
        hr: [r; 3],
        groupe: 1,
        flags: 1,
        handle: 1,
        vitesse: [0.; 3],
    };
    let scene = Scene {
        statiques: &[],
        corps: &[toy],
    };
    let paw = Capsule {
        rayon: 7.,
        hauteur: 14.,
        marge: 0.,
        ..Default::default()
    };
    scene
        .balayer(
            [x.into(), f64::from(y) - paw.rayon, 0.],
            [dx.into(), dy.into(), 0.],
            paw,
        )
        .ok()
        .flatten()
        .map_or(-1., |c| c.fraction as f32)
}
#[no_mangle]
pub extern "C" fn praline_follow_v1(dt: f32) -> f32 {
    ferro::dynamics::exp_tau(1. / 17., dt.into()) as f32
}
#[test]
fn continuous_toy_contact() {
    // The paw crosses the whole ball between frames. The first contact
    // occurs at x = -22 when a 7 pt pad meets a ball of radius 15 pt.
    assert!((praline_sweep_v1(-30., 0., 60., 0., 15.) - 8. / 60.).abs() < 1e-4);
    assert_eq!(praline_sweep_v1(-30., 23., 60., 0., 15.), -1.);
    assert_eq!(praline_sweep_v1(0., 0., 0., 0., 7.), 0.);
}
