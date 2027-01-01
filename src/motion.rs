// macOS only. Compare two small luminance maps in memory. ScreenCaptureKit
// excludes the whole Praline application, even when a panel opens mid-sample.
use crate::{life::Life, surface::Rect};
use block::ConcreteBlock;
use objc::{class, msg_send, runtime::Object, sel, sel_impl};
use std::sync::mpsc::{self, Receiver, TryRecvError};
const W: usize = 192;
const H: usize = 112;
type Id = *mut Object;
#[repr(C)]
#[derive(Clone, Copy)]
struct Region(f64, f64, f64, f64);
#[link(name = "ScreenCaptureKit", kind = "framework")]
extern "C" {}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGMainDisplayID() -> u32;
    fn CGColorSpaceCreateDeviceGray() -> Id;
    fn CGColorSpaceRelease(space: Id);
    fn CGBitmapContextCreate(
        p: *mut u8,
        w: usize,
        h: usize,
        bits: usize,
        row: usize,
        space: Id,
        info: u32,
    ) -> Id;
    fn CGContextDrawImage(ctx: Id, area: Region, img: Id);
    fn CGContextRelease(ctx: Id);
}
pub fn request() {
    unsafe {
        if !CGPreflightScreenCaptureAccess() {
            CGRequestScreenCaptureAccess();
        }
    }
}
struct Filter(Id);
// SCContentFilter is immutable after creation. Its +1 ownership moves through
// the channel to the main loop, where all screenshot requests originate.
unsafe impl Send for Filter {}
impl Drop for Filter {
    fn drop(&mut self) {
        unsafe {
            let _: () = msg_send![self.0, release];
        }
    }
}
unsafe fn excluding_self(content: Id) -> Option<Filter> {
    if content.is_null() {
        return None;
    }
    let apps: Id = msg_send![content, applications];
    let displays: Id = msg_send![content, displays];
    let find = |a: Id, f: fn(Id) -> bool| {
        let n: usize = msg_send![a, count];
        (0..n)
            .map(|i| {
                let v: Id = msg_send![a,objectAtIndex:i];
                v
            })
            .find(|o| f(*o))
    };
    let display = find(displays, |d| {
        let id: u32 = msg_send![d, displayID];
        id == CGMainDisplayID()
    })?;
    let app = find(apps, |a| {
        let pid: i32 = msg_send![a, processID];
        pid as u32 == std::process::id()
    })?;
    let excluded: Id = msg_send![class!(NSArray),arrayWithObject:app];
    let empty: Id = msg_send![class!(NSArray), array];
    let filter: Id = msg_send![class!(SCContentFilter), alloc];
    let filter: Id = msg_send![filter,initWithDisplay:display excludingApplications:excluded exceptingWindows:empty];
    (!filter.is_null()).then_some(Filter(filter))
}
unsafe fn luminance(image: Id) -> Option<Vec<u8>> {
    if image.is_null() {
        return None;
    }
    let mut gray = vec![0; W * H];
    let space = CGColorSpaceCreateDeviceGray();
    let ctx = CGBitmapContextCreate(gray.as_mut_ptr(), W, H, 8, W, space, 0);
    CGColorSpaceRelease(space);
    if ctx.is_null() {
        return None;
    }
    CGContextDrawImage(ctx, Region(0., 0., W as f64, H as f64), image);
    CGContextRelease(ctx);
    Some(gray)
}
#[derive(Default)]
struct Detector {
    prev: Vec<u8>,
    last: Option<(f32, [f32; 2])>,
}
impl Detector {
    fn compare(&mut self, gray: Vec<u8>, time: f32) -> Option<[f32; 2]> {
        let old = std::mem::replace(&mut self.prev, gray);
        if old.is_empty() {
            return None;
        }
        let (mut n, mut sx, mut sy) = (0, 0, 0);
        let (mut left, mut top, mut right, mut bottom) = (W, H, 0, 0);
        for (i, (&a, b)) in self.prev.iter().zip(old).enumerate() {
            if a.abs_diff(b) < 28 {
                continue;
            }
            let (x, y) = (i % W, i / W);
            n += 1;
            sx += x;
            sy += y;
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
        // Reject scrolling, window moves and scattered changes in a video.
        if n < 3 {
            return None;
        }
        if n > 640 || right - left > 62 || bottom - top > 36 {
            self.last = None;
            return None;
        }
        let p = [sx as f32 / n as f32, sy as f32 / n as f32];
        let (t, q) = self.last.replace((time, p))?;
        (time - t <= 1.2 && (p[0] - q[0]).hypot(p[1] - q[1]) < 31.).then_some(p)
    }
}
enum Sample {
    Ready(Option<Filter>),
    Gray(Option<Vec<u8>>),
}
#[derive(Default)]
pub struct Motion {
    filter: Option<Filter>,
    request: Option<Receiver<Sample>>,
    next: f32,
    access_check: f32,
    rect: Rect,
    cells: Detector,
}
impl Motion {
    pub fn poll(&mut self, l: &mut Life, time: f32) {
        if !l.cfg.motion || l.pause || l.held || l.cfg.toy != 0 {
            *self = Self::default();
            return;
        }
        if time < self.next {
            return;
        }
        // Avoid spending a capture on an event the animal cannot act on.
        if l.over_cat
            || l.food.is_some()
            || !matches!(l.active.clip, "idle" | "look" | "walk" | "sniff" | "run")
        {
            self.next = time + 0.16;
            self.cells = Detector::default();
            self.request = None;
            return;
        }
        self.next = time + 0.16;
        if time >= self.access_check && !unsafe { CGPreflightScreenCaptureAccess() } {
            *self = Self {
                next: time + 2.,
                ..Self::default()
            };
            l.motion_ready = false;
            return;
        }
        if time >= self.access_check {
            self.access_check = time + 4.;
        }
        if let Some(rx) = self.request.take() {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.request = Some(rx);
                    return;
                }
                Ok(Sample::Ready(Some(f))) => self.filter = Some(f),
                Ok(Sample::Gray(Some(gray))) => {
                    l.motion_ready = true;
                    if let Some([x, y]) = self.cells.compare(gray, time) {
                        l.notice([self.rect.x + x * 2. + 1., self.rect.y + y * 2. + 1.]);
                    }
                }
                _ => {
                    *self = Self {
                        next: time + 4.,
                        ..Self::default()
                    };
                    l.motion_ready = false;
                    return;
                }
            }
        }
        let (tx, rx) = mpsc::channel();
        self.request = Some(rx);
        unsafe {
            let Some(filter) = &self.filter else {
                let b = ConcreteBlock::new(move |content: Id, _err: Id| {
                    let _ = tx.send(Sample::Ready(excluding_self(content)));
                })
                .copy();
                let _: () = msg_send![class!(SCShareableContent),getShareableContentExcludingDesktopWindows:false onScreenWindowsOnly:true completionHandler:&*b];
                return;
            };
            let (w, h) = (W as f32 * 2., H as f32 * 2.);
            if l.area.w < w || l.area.h < h {
                self.request = None;
                return;
            }
            let region = Rect::new(
                (l.x - w * 0.5).clamp(l.area.x, l.area.right() - w).round(),
                (l.y - h + 12.).clamp(l.area.y, l.area.bottom() - h).round(),
                w,
                h,
            );
            if self.rect.w == 0.
                || (region.x - self.rect.x).abs() > 34.
                || (region.y - self.rect.y).abs() > 16.
                || !l.area.contains(self.rect.x, self.rect.y)
                || self.rect.right() > l.area.right()
                || self.rect.bottom() > l.area.bottom()
            {
                self.rect = region;
                self.cells = Detector::default();
            }
            let cfg: Id = msg_send![class!(SCStreamConfiguration), new];
            let _: () = msg_send![cfg,setSourceRect:Region(self.rect.x as f64,self.rect.y as f64,w as f64,h as f64)];
            let _: () = msg_send![cfg,setWidth:W];
            let _: () = msg_send![cfg,setHeight:H];
            let _: () = msg_send![cfg,setShowsCursor:false];
            let b = ConcreteBlock::new(move |img: Id, _err: Id| {
                let _ = tx.send(Sample::Gray(luminance(img)));
            })
            .copy();
            let _: () = msg_send![class!(SCScreenshotManager),captureImageWithFilter:filter.0 configuration:cfg completionHandler:&*b];
            let _: () = msg_send![cfg, release];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_typing_and_scroll() {
        let mut d = Detector::default();
        let gray = vec![220; W * H];
        let mut blink = gray.clone();
        for row in 38..46 {
            blink[row * W + 93] = 34;
        }
        assert!(d.compare(gray.clone(), 0.).is_none());
        assert!(d.compare(blink.clone(), 0.3).is_none());
        assert_eq!(d.compare(gray.clone(), 0.8), Some([93., 41.5]));
        assert!(d.compare(gray, 0.9).is_none());
        for row in 38..46 {
            blink[row * W + 99] = 52;
        }
        assert!(d.compare(blink, 1.).is_some());
        assert!(d.compare(vec![12; W * H], 1.2).is_none());
    }
}
