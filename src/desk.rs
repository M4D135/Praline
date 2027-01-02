// One application, one live cat and one interactive surface per section.
// The main panel retains a shortcut to each detached section.
use crate::{
    art::Profile,
    life::{Life, Settings},
    platform::Host,
    surface::Rect,
    ui::{group, Canvas, Cmd, Ui, H, TABS, W},
};
const COUNT: usize = TABS.len() + 1;
#[derive(Default)]
struct View {
    tab: usize,
    rect: Option<Rect>,
    drawn: Option<Rect>,
    next: f32,
    canvas: Canvas,
}
#[derive(Clone, Copy)]
enum Drag {
    Title(usize, f32, f32),
    Tab(usize, f32, f32),
}
pub struct Desk {
    views: [View; COUNT],
    order: Vec<usize>,
    drag: Option<Drag>,
    raise: bool,
}
fn fit(area: Rect, x: f32, y: f32, zoom: f32) -> Rect {
    let zoom = zoom.clamp(0.48, 1.3).min(area.w / W).min(area.h / H);
    let (w, h) = (W * zoom, H * zoom);
    Rect::new(
        x.clamp(area.x, (area.right() - w).max(area.x)),
        y.clamp(area.y, (area.bottom() - h).max(area.y)),
        w,
        h,
    )
}
fn slot(tab: usize) -> usize {
    TABS.iter().position(|t| t.0 == group(tab)).unwrap() + 1
}
impl Desk {
    pub fn new(cfg: &Settings, area: Rect, tab: usize) -> Self {
        let mut d = Self {
            views: std::array::from_fn(|_| View::default()),
            order: vec![],
            drag: None,
            raise: false,
        };
        for (i, &(root, _)) in TABS.iter().enumerate() {
            if let Some([x, y, s]) = cfg.frames[i].filter(|_| cfg.floating & (1 << i) != 0) {
                d.views[i + 1].rect = Some(fit(area, x, y, s));
                d.views[i + 1].tab = root;
                d.front(i + 1);
            }
        }
        d.views[0].tab = if d.views[slot(tab)].rect.is_none() {
            tab
        } else {
            d.available()
        };
        d
    }
    pub fn main(&self) -> Option<Rect> {
        self.views[0].rect
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    fn available(&self) -> usize {
        TABS.iter()
            .find(|t| self.views[slot(t.0)].rect.is_none())
            .map_or(11, |t| t.0)
    }
    fn front(&mut self, i: usize) {
        self.order.retain(|&j| j != i);
        self.order.push(i);
        self.raise = true;
    }
    fn open(&mut self, cfg: &Settings, area: Rect, x: f32, y: f32) {
        let [x, y] = cfg.panel.unwrap_or([
            x - W / 2.,
            if y < area.y + area.h / 2. {
                area.y + 9.
            } else {
                area.bottom() - H - 9.
            },
        ]);
        self.views[0].rect = Some(fit(area, x, y, 1.));
        self.front(0);
    }
    fn navigate(&mut self, tab: usize, cfg: &Settings, area: Rect) {
        let i = slot(tab);
        if self.views[i].rect.is_some() {
            self.views[i].tab = tab;
            self.front(i);
        } else {
            if self.main().is_none() {
                self.open(cfg, area, area.x + W / 2., area.y);
            }
            self.views[0].tab = tab;
            self.front(0);
        }
    }
    fn place(&mut self, i: usize, r: Rect, cfg: &mut Settings) {
        self.views[i].rect = Some(r);
        if i == 0 {
            cfg.panel = Some([r.x, r.y]);
        } else {
            cfg.frames[i - 1] = Some([r.x, r.y, r.w / W]);
        }
    }
    fn detach(&mut self, tab: usize, area: Rect, cfg: &mut Settings, at: Option<[f32; 2]>) {
        let i = slot(tab);
        if self.views[i].rect.is_none() {
            let main = self.main().unwrap();
            let [x, y, zoom] = cfg.frames[i - 1].unwrap_or_else(|| {
                // Prefer a free neighbouring column, then cascade on a small screen.
                let zoom = 0.86;
                let w = W * zoom;
                let candidates = [
                    main.right() + 10.,
                    main.x - w - 10.,
                    area.x + 5.,
                    area.right() - w - 5.,
                ];
                let x = candidates.into_iter().find(|&x| {
                    x >= area.x
                        && x + w <= area.right()
                        && self.order.iter().all(|&id| {
                            let r = self.views[id].rect.unwrap();
                            r.right() <= x || x + w <= r.x
                        })
                });
                if let Some(x) = x {
                    [x, main.y, zoom]
                } else {
                    let n = self.order.len() as f32;
                    [main.x + 31. * n, main.y + 34. * n, zoom]
                }
            });
            let [x, y] = at.unwrap_or([x, y]);
            self.place(i, fit(area, x, y, zoom), cfg);
            self.views[i].tab = tab;
            cfg.floating |= 1 << (i - 1);
            if group(self.views[0].tab) == group(tab) {
                self.views[0].tab = self.available();
            }
        }
        self.front(i);
    }
    fn mosaic(&mut self, cfg: &mut Settings, area: Rect) {
        // Choose the grid giving the largest uniform scale on this display.
        let scale = |cols: usize| {
            let rows = TABS.len().div_ceil(cols);
            ((area.w / cols as f32 - 10.) / W)
                .min((area.h / rows as f32 - 10.) / H)
                .min(1.)
        };
        let cols = (1..=TABS.len())
            .max_by(|&a, &b| scale(a).total_cmp(&scale(b)))
            .unwrap();
        let zoom = scale(cols);
        let x = area.x + (area.w - (W * zoom + 10.) * cols as f32) * 0.5 + 5.;
        let y = area.y + (area.h - (H * zoom + 10.) * TABS.len().div_ceil(cols) as f32) * 0.5 + 5.;
        for (i, &(tab, _)) in TABS.iter().enumerate() {
            let px = x + (i % cols) as f32 * (W * zoom + 10.);
            let py = y + (i / cols) as f32 * (H * zoom + 10.);
            let page = if group(self.views[0].tab) == tab {
                self.views[0].tab
            } else {
                tab
            };
            self.detach(page, area, cfg, Some([px, py]));
            self.place(i + 1, fit(area, px, py, zoom), cfg);
        }
        self.close(0, cfg);
    }
    pub fn close(&mut self, i: usize, cfg: &mut Settings) {
        self.views[i].rect = None;
        self.order.retain(|&j| j != i);
        if i != 0 {
            cfg.floating &= !(1 << (i - 1));
            self.views[0].tab = self.views[i].tab;
            if self.main().is_some() {
                self.front(0);
            }
        }
        self.drag = None;
    }
    fn over_tabs(&self, x: f32, y: f32) -> bool {
        self.main()
            .is_some_and(|r| r.contains(x, y) && (49.0..=100.0).contains(&((y - r.y) * H / r.h)))
    }
    pub fn invalidate(&mut self) {
        for v in &mut self.views {
            v.next = 0.;
        }
    }
    #[cfg(target_os = "macos")]
    pub fn suspend(&mut self, mut hide: impl FnMut(usize)) {
        self.drag = None;
        // A restored tab can exist before any native window has been
        // painted. Also hide views closed since the previous paint.
        for (i, v) in self.views.iter_mut().enumerate() {
            if v.drawn.take().is_some() {
                hide(2 + i);
            }
        }
    }
    pub fn input(
        &mut self,
        cfg: &mut Settings,
        area: Rect,
        [x, y]: [f32; 2],
        buttons: u32,
        down: u32,
        toggle: bool,
    ) -> (bool, Option<(usize, Rect, Cmd)>) {
        if toggle {
            self.drag = None;
            if self.main().is_some() {
                self.close(0, cfg);
            } else {
                self.open(cfg, area, x, y);
            }
            self.invalidate();
            return (true, None);
        }
        if let Some(drag) = self.drag {
            if buttons & 1 == 0 {
                if let Drag::Title(i, ..) = drag {
                    if i > 0 && self.over_tabs(x, y) {
                        self.close(i, cfg);
                        self.invalidate();
                    }
                }
                self.drag = None;
            } else {
                match drag {
                    Drag::Tab(tab, px, py)
                        if (x - px).hypot(y - py) > 14. && !self.over_tabs(x, y) =>
                    {
                        self.detach(tab, area, cfg, Some([x - 91., y - 25.]));
                        self.drag = Some(Drag::Title(slot(tab), 91., 25.));
                        self.invalidate();
                    }
                    Drag::Title(i, dx, dy) => {
                        let zoom = self.views[i].rect.unwrap().w / W;
                        self.place(i, fit(area, x - dx, y - dy, zoom), cfg);
                    }
                    _ => {}
                }
            }
            return (true, None);
        }
        let Some(&i) = self
            .order
            .iter()
            .rev()
            .find(|&&i| self.views[i].rect.unwrap().contains(x, y))
        else {
            return (false, None);
        };
        if down & 1 == 0 {
            return (true, None);
        }
        self.front(i);
        let v = &self.views[i];
        let r = v.rect.unwrap();
        let px = (x - r.x) * W / r.w;
        let py = (y - r.y) * H / r.h;
        let command = v.canvas.hit(v.tab, px, py);
        let tab = v.tab;
        if command.is_some() {
            self.invalidate();
        }
        match command {
            Some(Cmd::Tab(t)) => {
                let top = i == 0 && self.over_tabs(x, y);
                let detached = self.views[slot(t)].rect.is_some();
                let page = if top && detached {
                    self.views[slot(t)].tab
                } else {
                    t
                };
                self.navigate(page, cfg, area);
                if top && !detached {
                    self.drag = Some(Drag::Tab(page, x, y));
                }
            }
            Some(Cmd::Detach) => self.detach(tab, area, cfg, None),
            Some(Cmd::Mosaic) => self.mosaic(cfg, area),
            Some(Cmd::AttachAll) => {
                let current = self.views[i].tab;
                if self.main().is_none() {
                    self.open(cfg, area, x, y);
                }
                for j in (1..COUNT).rev() {
                    if self.views[j].rect.is_some() {
                        self.close(j, cfg);
                    }
                }
                if current != 11 {
                    self.views[0].tab = current;
                }
            }
            Some(Cmd::Close) => self.close(i, cfg),
            Some(Cmd::Zoom(d)) => self.place(i, fit(area, r.x, r.y, (r.w / W + d).max(0.5)), cfg),
            Some(cmd) => return (true, Some((i, r, cmd))),
            None if py < 53. || (i > 0 && py < 95.) => {
                self.drag = Some(Drag::Title(i, x - r.x, y - r.y))
            }
            None => {}
        }
        (true, None)
    }
    pub fn selected(&mut self, i: usize) {
        self.views[i].tab = 0;
    }
    pub fn paint(&mut self, ui: &mut Ui, host: &mut Host, l: &Life, cats: &[Profile], t: f32) {
        for (i, v) in self.views.iter_mut().enumerate() {
            if v.rect.is_none() && v.drawn.take().is_some() {
                host.hide(i + 2);
                v.canvas = Canvas::default();
            }
        }
        ui.detached = l.cfg.floating;
        for &i in &self.order {
            let v = &mut self.views[i];
            let r = v.rect.unwrap();
            let r = fit(host.area, r.x, r.y, r.w / W);
            v.rect = Some(r);
            if t >= v.next || v.drawn.is_none() {
                ui.floating = i > 0;
                ui.tab = v.tab;
                ui.render(&mut v.canvas, l, cats, host.count);
                host.paint(2 + i, r, &v.canvas.img, true);
                v.next = t + match v.tab {
                    1 => 0.16,
                    7 | 9 => 0.24,
                    3 => 0.65,
                    _ => 0.38,
                };
            } else if v.drawn != Some(r) {
                host.move_panel(2 + i, r);
            }
            v.drawn = Some(r);
        }
        if self.raise {
            if let Some(&i) = self.order.last() {
                host.front(2 + i);
            }
            self.raise = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    fn startup_locked_with_detached_panels() {
        let area = Rect::new(0., 35., 1710., 1050.);
        let mut cfg = Settings::default();
        let mut d = Desk::new(&cfg, area, 9);
        d.open(&cfg, area, 620., 0.);
        d.detach(9, area, &mut cfg, None);
        d.detach(7, area, &mut cfg, None);
        let mut d = Desk::new(&cfg, area, 0);
        assert_eq!(d.order.len(), 2);
        d.suspend(|_| panic!("tab was never painted"));
        let i = slot(9);
        d.views[i].drawn = d.views[i].rect;
        let mut hidden = vec![];
        d.suspend(|j| hidden.push(j));
        d.suspend(|j| hidden.push(j));
        assert_eq!(hidden, [i + 2]);
        assert!(d.views[i].drawn.is_none());
        assert!(d.views[i].rect.is_some());
    }
    #[test]
    fn detach_recall_group_and_restore_without_duplicates() {
        let area = Rect::new(0., 35., 1710., 1050.);
        let mut cfg = Settings::default();
        let mut d = Desk::new(&cfg, area, 9);
        d.open(&cfg, area, 620., 0.);
        d.detach(9, area, &mut cfg, None);
        d.detach(7, area, &mut cfg, None);
        d.navigate(9, &cfg, area);
        d.navigate(9, &cfg, area);
        assert_eq!(d.order, vec![0, slot(7), slot(9)]);
        d.close(0, &mut cfg);
        let mut d = Desk::new(&cfg, area, 0);
        assert_eq!(d.order.len(), 2);
        let i = slot(9);
        let p = d.views[i].rect.unwrap();
        d.input(&mut cfg, area, [p.x + 50., p.y + 20.], 1, 1, false);
        d.input(&mut cfg, area, [130., 90.], 1, 0, false);
        d.input(&mut cfg, area, [130., 90.], 0, 0, false);
        assert_eq!(cfg.frames[i - 1].unwrap()[..2], [80., 70.]);
        d.close(i, &mut cfg);
        assert_eq!(cfg.floating, 2);
        d.open(&cfg, area, 300., 100.);
        d.detach(9, area, &mut cfg, None);
        assert_eq!(d.views[i].rect.unwrap().x, 80.);
        d.close(i, &mut cfg);
        assert_eq!(d.views[0].tab, 9);
    }
    #[test]
    fn six_panels_fit_and_keep_an_open_subpage() {
        for area in [
            Rect::new(0., 32., 1710., 1030.),
            Rect::new(0., 30., 1280., 690.),
            Rect::new(0., 0., 970., 1400.),
        ] {
            let mut cfg = Settings::default();
            let mut d = Desk::new(&cfg, area, 8);
            d.open(&cfg, area, 50., 50.);
            d.mosaic(&mut cfg, area);
            assert_eq!(d.views[slot(1)].tab, 8);
            assert_eq!(cfg.floating, 63);
            assert_eq!(d.order.len(), 6);
            assert!(d.main().is_none());
            for &i in &d.order {
                let r = d.views[i].rect.unwrap();
                assert!(
                    r.x >= area.x
                        && r.right() <= area.right() + 0.01
                        && r.y >= area.y
                        && r.bottom() <= area.bottom() + 0.01
                );
                for &j in &d.order {
                    if j != i {
                        let intersection = r.clip(d.views[j].rect.unwrap());
                        assert!(intersection.w * intersection.h < 0.001);
                    }
                }
            }
        }
    }
}
