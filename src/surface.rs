#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    pub fn clip(self, clip: Self) -> Self {
        let x = self.x.max(clip.x);
        let y = self.y.max(clip.y);
        Self::new(
            x,
            y,
            (self.right().min(clip.right()) - x).max(0.),
            (self.bottom().min(clip.bottom()) - y).max(0.),
        )
    }
    pub fn ledge(self) -> Edge {
        Edge {
            x: self.x,
            end: self.right(),
            y: self.y,
        }
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub x: f32,
    pub end: f32,
    pub y: f32,
}
impl Edge {
    pub fn at(self, x: f32, s: f32) -> f32 {
        let pad = (32. * s).min((self.end - self.x) * 0.46);
        x.clamp(self.x + pad, self.end - pad)
    }
    pub fn supports(self, x: f32, pad: f32) -> bool {
        let margin = pad.min((self.end - self.x) * 0.46);
        x >= self.x + margin - 0.01 && x <= self.end - margin + 0.01
    }
    pub fn nearby(self, b: Edge) -> bool {
        (self.y - b.y).abs() <= 5. && self.x < b.end && self.end > b.x
    }
    pub fn fits(self, area: Rect, s: f32) -> bool {
        self.y > area.y + 90. * s
            && self.y < area.bottom() - 17.
            && self.end - self.x > 50. * s.min(1.4)
    }
    pub fn reachable(self, from: Edge, s: f32) -> bool {
        let rise = (from.y - self.y) / s;
        let x = self.at(from.x, s);
        rise <= 302.
            && (self.at(from.at(x, s), s) - from.at(x, s)).abs() <= s * (365. - rise.max(0.) * 0.46)
    }
}
// One-way surfaces catch the feet on descent. Test the crossing point
// inside the tick instead of the end position, even on a delayed frame.
pub fn crossing(
    edges: impl Iterator<Item = Edge>,
    a: [f32; 2],
    b: [f32; 2],
    margin: f32,
) -> Option<(Edge, f32)> {
    let dy = b[1] - a[1];
    if dy < 0. {
        return None;
    }
    edges
        .filter(|e| e.y >= a[1] && e.y <= b[1])
        .filter_map(|e| {
            let t = if dy > 0. { (e.y - a[1]) / dy } else { 1. };
            let x = a[0] + (b[0] - a[0]) * t;
            e.supports(x, margin).then_some((e, x))
        })
        .min_by(|(a, _), (b, _)| a.y.total_cmp(&b.y))
}
pub fn distinct(mut edges: Vec<Edge>) -> Vec<Edge> {
    edges.sort_by(|a, b| {
        b.y.total_cmp(&a.y)
            .then((b.end - b.x).total_cmp(&(a.end - a.x)))
    });
    let mut out: Vec<Edge> = vec![];
    for edge in edges {
        if !out.iter().any(|e| e.nearby(edge)) {
            out.push(edge);
        }
        if out.len() == 64 {
            break;
        }
    }
    out
}
pub fn window_edges(windows: &[Rect], area: Rect, s: f32) -> Vec<Edge> {
    let mut out = vec![];
    for (i, w) in windows.iter().enumerate() {
        let mut line = w.clip(area).ledge();
        line.x += 10.;
        line.end -= 10.;
        if !line.fits(area, s) || line.y != w.y {
            continue;
        }
        let mut parts = vec![line];
        for b in &windows[..i] {
            if b.bottom() <= line.y - 90. * s || b.y > line.y + 1. {
                continue;
            }
            let mut kept = vec![];
            for e in parts {
                let left = Edge {
                    end: e.end.min(b.x),
                    ..e
                };
                let right = Edge {
                    x: e.x.max(b.right()),
                    ..e
                };
                if left.fits(area, s) {
                    kept.push(left)
                }
                if right.fits(area, s) {
                    kept.push(right)
                }
            }
            parts = kept
        }
        out.extend(parts)
    }
    out
}
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Focus {
    pub pid: i32,
    pub window: Rect,
    pub area: Rect,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_way_and_swept() {
        let e = Edge {
            x: 100.,
            end: 200.,
            y: 100.,
        };
        let low = Edge { y: 140., ..e };
        let hit = |a, b| crossing([low, e].into_iter(), a, b, 12.);
        assert_eq!(hit([40., 40.], [260., 160.]), Some((e, 150.)));
        assert!(hit([150., 130.], [150., 80.]).is_none());
        assert!(hit([105., 80.], [105., 170.]).is_none());
    }
    #[test]
    fn occluded() {
        let a = Rect::new(0., 0., 1710., 1107.);
        let w = Rect::new(400., 880., 850., 160.);
        assert!(window_edges(&[a, w], a, 1.).is_empty());
        assert_eq!(window_edges(&[w], a, 1.).len(), 1);
    }
    #[test]
    fn editor() {
        let a = Rect::new(0., 34., 1710., 1073.);
        let ground = Edge {
            x: 0.,
            end: 1710.,
            y: 1107.,
        };
        let editor = Edge {
            x: 600.,
            end: 1484.,
            y: 970.,
        };
        for s in [1., 1.6, 2.25] {
            assert!(editor.fits(a, s) && editor.reachable(ground, s));
        }
        assert!(!Edge { y: 324., ..editor }.reachable(ground, 1.));
    }
}
