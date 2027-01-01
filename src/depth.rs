// Screen rectangles are in front-to-back order. A passage is only started
// when the mover can emerge on the same support, or take hold of a sill.
use crate::{life::Move, surface::Rect};
use image::RgbaImage;
#[derive(Clone, Copy, Debug)]
pub struct Climb {
    pub behind: bool,
    pub window: Rect,
}
#[derive(Default)]
pub struct Depth {
    pub windows: Vec<Rect>,
    pub climb: Option<Climb>,
    plane: usize,
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Depth {
    pub fn refresh(&mut self, windows: &[Rect]) {
        if self
            .windows
            .iter()
            .take(self.plane)
            .ne(windows.iter().take(self.plane))
        {
            // Never replace a vanished occluder with the next app in the list.
            self.plane = 0;
        }
        self.windows.clear();
        self.windows.extend_from_slice(windows);
    }
    pub fn plan(&mut self, step: Move, next: Option<Move>, x: f32, y: f32, s: f32, interest: f32) {
        self.plane = 0;
        match step.clip {
            "launch" => {
                self.climb = None;
                let Some(jump) = next.filter(|m| m.clip == "jump" && y - m.edge.y > 94. * s) else {
                    return;
                };
                let Some((i, &window)) = self.windows.iter().enumerate().find(|(_, r)| {
                    (r.y - jump.edge.y).abs() < 2.
                        && r.x + 24. * s < jump.x
                        && jump.x < r.right() - 24. * s
                }) else {
                    return;
                };
                // There must be a visible route *under* the window to
                // enter its rear plane. Otherwise jump away from the viewer.
                let side = (x - window.x).min(window.right() - x);
                let behind = (window.bottom() <= y - 76. * s || side < -48. * s)
                    && window.bottom() > window.y + 64.
                    && self.windows[..i]
                        .iter()
                        .all(|w| !w.contains(x, y - 38. * s));
                if behind {
                    self.plane = i + 1;
                }
                self.climb = Some(Climb { behind, window });
            }
            "jump" | "land" => {
                if let Some(c) = self.climb.filter(|c| c.behind) {
                    self.plane = self
                        .windows
                        .iter()
                        .position(|r| *r == c.window)
                        .map_or(0, |i| i + 1);
                }
            }
            _ => {
                self.climb = None;
                if !matches!(step.clip, "walk" | "stalk" | "run" | "sprint") {
                    return;
                }
                let (left, right) = (x.min(step.x), x.max(step.x));
                for (i, w) in self.windows.iter().enumerate() {
                    if w.y >= y - 6. * s || w.bottom() <= y - 67. * s {
                        continue;
                    }
                    // Keep the entry and exit clear and limit the time out
                    // of sight. A full-screen window is never a hiding place.
                    if w.contains(x, y - 38. * s) || w.contains(step.x, y - 38. * s) {
                        break;
                    }
                    if left + 23. * s < w.x
                        && right - 23. * s > w.right()
                        && w.w < (right - left) * 0.78
                    {
                        self.plane = i + 1;
                        if interest < 0. {
                            break;
                        }
                    }
                }
            }
        }
    }
    pub fn angle(&self, clip: &str, t: f32) -> f32 {
        let Some(c) = self.climb else { return 0. };
        let amount = match clip {
            "launch" => ease(t / 0.93),
            "jump" => 1.,
            "land" => ease((1. - t) / 0.82),
            _ => 0.,
        };
        amount * if c.behind { 1.19 } else { -1.76 }
    }
    pub fn cover(&self, img: &mut RgbaImage, frame: Rect) {
        for w in self.windows.iter().take(self.plane) {
            let hit = w.clip(frame);
            if hit.h <= 0. || hit.w <= 0. {
                continue;
            }
            let (width, height) = img.dimensions();
            let x = |x: f32| {
                ((x - frame.x) * width as f32 / frame.w)
                    .round()
                    .clamp(0., width as f32) as usize
            };
            let y = |y: f32| {
                ((y - frame.y) * height as f32 / frame.h)
                    .round()
                    .clamp(0., height as f32) as usize
            };
            let (a, b) = (4 * x(hit.x), 4 * x(hit.right()));
            for row in y(hit.y)..y(hit.bottom()) {
                let start = row * width as usize * 4;
                img.as_mut()[start + a..start + b].fill(0);
            }
        }
    }
}
#[test]
fn occlusion_only_on_intersecting_planes() {
    use crate::surface::Edge;
    let mut scene = Depth {
        windows: vec![
            Rect::new(120., 10., 140., 300.),
            Rect::new(180., 40., 200., 300.),
        ],
        ..Default::default()
    };
    let walk = Move {
        clip: "walk",
        time: 4.,
        x: 500.,
        edge: Edge::default(),
    };
    for (interest, n) in [(-0.2, 1), (0.5, 2)] {
        scene.plan(walk, None, 0., 256., 1., interest);
        assert_eq!(scene.plane, n);
        let mut img = RgbaImage::from_pixel(1000, 200, image::Rgba([120; 4]));
        scene.cover(&mut img, Rect::new(0., 180., 500., 100.));
        assert_eq!(img.get_pixel(280, 120)[3], 0);
        assert_eq!(img.get_pixel(650, 120)[3], if n == 2 { 0 } else { 120 });
        assert_eq!(img.get_pixel(940, 120)[3], 120);
    }
    scene.windows.insert(0, Rect::new(0., 0., 600., 500.));
    scene.plan(walk, None, 0., 256., 1., 1.);
    assert_eq!(scene.plane, 0);
}
