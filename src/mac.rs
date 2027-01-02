use crate::{ax, surface::*};
use core_foundation::{
    base::{CFRelease, CFTypeRef, TCFType},
    string::CFString,
};
use image::RgbaImage;
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Object, Sel, BOOL, NO, YES},
    sel, sel_impl,
};
use std::{
    path::Path,
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Instant,
};
type Id = *mut Object;
const NIL: Id = ptr::null_mut();
#[link(name = "AppKit", kind = "framework")]
extern "C" {
    static NSDeviceRGBColorSpace: Id;
    static NSDefaultRunLoopMode: Id;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, w: u32) -> Id;
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Point {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Box2 {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
impl Box2 {
    fn rect(self) -> Rect {
        Rect::new(self.x as f32, self.y as f32, self.w as f32, self.h as f32)
    }
}
pub fn english() -> bool {
    unsafe {
        let languages: Id = msg_send![class!(NSLocale), preferredLanguages];
        let first: Id = msg_send![languages, firstObject];
        let tag: *const std::ffi::c_char = msg_send![first, UTF8String];
        tag.is_null() || !crate::lang::french(&std::ffi::CStr::from_ptr(tag).to_string_lossy())
    }
}
fn ns(s: &str) -> CFString {
    CFString::new(s)
}
fn obj(s: &CFString) -> Id {
    s.as_CFTypeRef() as Id
}
unsafe fn key(dict: Id, name: &str) -> Id {
    msg_send![dict,objectForKey:obj(&ns(name))]
}
unsafe fn num(dict: Id, name: &str) -> f32 {
    let v: f64 = msg_send![key(dict, name), doubleValue];
    v as f32
}
unsafe fn screen() -> (Rect, f64) {
    let screens: Id = msg_send![class!(NSScreen), screens];
    let first: Id = msg_send![screens, firstObject];
    let frame: Box2 = msg_send![first, frame];
    let top = frame.y + frame.h;
    let vis: Box2 = msg_send![first, visibleFrame];
    let mut r = vis.rect();
    r.y = (top - vis.y - vis.h) as f32;
    (r, top)
}
unsafe fn windows() -> (i32, Vec<(i32, Rect)>) {
    let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
    let front: Id = msg_send![workspace, frontmostApplication];
    let pid: i32 = msg_send![front, processIdentifier];
    let list = CGWindowListCopyWindowInfo(17, 0);
    let mut out = vec![];
    if list.is_null() {
        return (pid, out);
    }
    let n: usize = msg_send![list, count];
    for i in 0..n {
        let d: Id = msg_send![list,objectAtIndex:i];
        if num(d, "kCGWindowLayer") != 0. {
            continue;
        }
        let owner = num(d, "kCGWindowOwnerPID") as i32;
        if owner == std::process::id() as i32 {
            continue;
        }
        let b = key(d, "kCGWindowBounds");
        let r = Rect::new(num(b, "X"), num(b, "Y"), num(b, "Width"), num(b, "Height"));
        if r.w > 60. && r.h > 48. {
            out.push((owner, r))
        }
    }
    CFRelease(list as CFTypeRef);
    (pid, out)
}
unsafe fn defaults() -> Id {
    msg_send![class!(NSUserDefaults), standardUserDefaults]
}
pub fn setting(k: &str, v: i64) {
    unsafe {
        let _: () = msg_send![defaults(),setInteger:v forKey:obj(&ns(k))];
    }
}
// A locked session has no desktop to explore. Avoid 60 offscreen
// renders per second and do not teach the cat that the ledges vanished.
pub fn session_hidden() -> bool {
    unsafe {
        let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let front: Id = msg_send![workspace, frontmostApplication];
        if front.is_null() {
            return false;
        }
        let bundle: Id = msg_send![front, bundleIdentifier];
        let locked: BOOL = msg_send![bundle,isEqualToString:obj(&ns("com.apple.loginwindow"))];
        let saver: BOOL =
            msg_send![bundle,isEqualToString:obj(&ns("com.apple.ScreenSaver.Engine"))];
        locked == YES || saver == YES
    }
}
pub fn desktop_enabled() -> bool {
    unsafe {
        let value: Id = msg_send![defaults(),objectForKey:obj(&ns("Bureau"))];
        value.is_null() || pref("Bureau") != 0
    }
}
pub fn pref(k: &str) -> i64 {
    unsafe { msg_send![defaults(),integerForKey:obj(&ns(k))] }
}
pub fn legacy(id: &str) -> Option<serde_json::Value> {
    unsafe {
        let data: Id = msg_send![defaults(),dataForKey:obj(&ns(&format!("Chat.v1.{id}")))];
        let len: usize = msg_send![data, length];
        if len == 0 {
            return None;
        }
        let bytes: *const u8 = msg_send![data, bytes];
        serde_json::from_slice(std::slice::from_raw_parts(bytes, len)).ok()
    }
}
pub fn coat() -> Option<String> {
    unsafe {
        let o: Id = msg_send![defaults(),stringForKey:obj(&ns("Pelage"))];
        if o.is_null() {
            None
        } else {
            Some(CFString::wrap_under_get_rule(o.cast()).to_string())
        }
    }
}
static TOGGLE: AtomicBool = AtomicBool::new(false);
extern "C" fn toggle(_: &Object, _: Sel, _: Id) {
    TOGGLE.store(true, Ordering::Relaxed)
}
unsafe fn status() {
    let bar: Id = msg_send![class!(NSStatusBar), systemStatusBar];
    let item: Id = msg_send![bar,statusItemWithLength:-1.0f64];
    let _: Id = msg_send![item, retain];
    let button: Id = msg_send![item, button];
    let icon: Id = msg_send![class!(NSImage),imageWithSystemSymbolName:obj(&ns("pawprint.fill")) accessibilityDescription:obj(&ns("Praline"))];
    let _: () = msg_send![button,setImage:icon];
    let mut cls = ClassDecl::new("PralineMenu", class!(NSObject)).unwrap();
    cls.add_method(sel!(praline:), toggle as extern "C" fn(&Object, Sel, Id));
    let target: Id = msg_send![cls.register(), new];
    let _: () = msg_send![button,setTarget:target];
    let _: () = msg_send![button,setAction:sel!(praline:)];
}
#[path = "surface_mac.rs"]
mod surface_mac;
// AppKit NSWindowCollectionBehavior: stationary, ignoresCycle, fullScreenAuxiliary.
// Only the two pet windows opt out of canJoinAllSpaces.
const PANEL_BEHAVIOR: usize = (1 << 4) | (1 << 6) | (1 << 8);
const ALL_SPACES: usize = 1;
const MOVE_TO_ACTIVE: usize = 1 << 1;
struct Panel {
    surface: surface_mac::Frames,
    layer: Id,
    interactive: bool,
    window: Id,
    view: Id,
    bitmap: Id,
    last: Rect,
    size: (u32, u32),
}
impl Panel {
    unsafe fn new(level: i64) -> Self {
        let a: Id = msg_send![class!(NSPanel), alloc];
        let rect = Box2 {
            x: 0.,
            y: 0.,
            w: 100.,
            h: 100.,
        };
        let w: Id =
            msg_send![a,initWithContentRect:rect styleMask:128usize backing:2usize defer:NO];
        let clear: Id = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![w,setBackgroundColor:clear];
        let _: () = msg_send![w,setOpaque:NO];
        let _: () = msg_send![w,setReleasedWhenClosed:NO];
        let _: () = msg_send![w,setHasShadow:NO];
        let _: () = msg_send![w,setHidesOnDeactivate:NO];
        let _: () = msg_send![w,setIgnoresMouseEvents:YES];
        let _: () = msg_send![w,setLevel:level];
        let _: () = msg_send![w,setCollectionBehavior:(PANEL_BEHAVIOR | ALL_SPACES)];
        let a: Id = msg_send![class!(NSImageView), alloc];
        let view: Id = msg_send![a,initWithFrame:rect];
        let _: () = msg_send![view,setImageScaling:1usize];
        if level == 8 {
            let cls = objc::runtime::Class::get("NSGlassEffectView");
            if let Some(cls) = cls {
                let a: Id = msg_send![cls, alloc];
                let glass: Id = msg_send![a,initWithFrame:rect];
                let _: () = msg_send![glass,setCornerRadius:17.0f64];
                let tint: Id = msg_send![class!(NSColor),colorWithSRGBRed:0.84f64 green:0.89f64 blue:0.98f64 alpha:0.26f64];
                let _: () = msg_send![glass,setTintColor:tint];
                let _: () = msg_send![glass,setContentView:view];
                let _: () = msg_send![w,setContentView:glass];
            } else {
                let a: Id = msg_send![class!(NSVisualEffectView), alloc];
                let blur: Id = msg_send![a,initWithFrame:rect];
                let _: () = msg_send![blur,setMaterial:13i64];
                let _: () = msg_send![blur,setState:1i64];
                let _: () = msg_send![view,setAutoresizingMask:18usize];
                let _: () = msg_send![blur,addSubview:view];
                let _: () = msg_send![w,setContentView:blur];
            }
            let light: Id =
                msg_send![class!(NSAppearance),appearanceNamed:obj(&ns("NSAppearanceNameAqua"))];
            let _: () = msg_send![w,setAppearance:light];
            let _: () = msg_send![w,setHasShadow:YES];
        } else {
            let _: () = msg_send![w,setContentView:view];
        }
        let layer = if level == 3 {
            surface_mac::Frames::attach(view)
        } else {
            NIL
        };
        Self {
            layer,
            interactive: false,
            surface: surface_mac::Frames::default(),
            window: w,
            view,
            bitmap: NIL,
            last: Rect::default(),
            size: (0, 0),
        }
    }
    unsafe fn paint(&mut self, top: f64, r: Rect, img: &RgbaImage, interactive: bool) {
        if !self.layer.is_null() && self.surface.present(self.layer, img) {
            self.position(top, r, interactive);
            return;
        }
        if !self.layer.is_null() {
            let _: () = msg_send![self.view,setWantsLayer:NO];
            let _: () = msg_send![self.view,setLayer:NIL];
            self.layer = NIL;
        }
        let (w, h) = img.dimensions();
        if self.size != (w, h) {
            if !self.bitmap.is_null() {
                let _: () = msg_send![self.bitmap, release];
            }
            let obj: Id = msg_send![class!(NSBitmapImageRep), alloc];
            self.bitmap = msg_send![obj,initWithBitmapDataPlanes:ptr::null_mut::<*mut u8>() pixelsWide:w as i64 pixelsHigh:h as i64 bitsPerSample:8i64 samplesPerPixel:4i64 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bitmapFormat:0usize bytesPerRow:(w as i64*4) bitsPerPixel:32i64];
            self.size = (w, h);
        }
        let dst: *mut u8 = msg_send![self.bitmap, bitmapData];
        ptr::copy_nonoverlapping(img.as_ptr(), dst, img.len());
        let a: Id = msg_send![class!(NSImage), alloc];
        // AppKit lays out NSGlassEffectView using the content's intrinsic
        // size in points. The bitmap is rendered at 2x or 3x.
        let points = Point {
            x: r.w.round() as f64,
            y: r.h.round() as f64,
        };
        let _: () = msg_send![self.bitmap,setSize:points];
        let im: Id = msg_send![a,initWithSize:points];
        let _: () = msg_send![im,addRepresentation:self.bitmap];
        let _: () = msg_send![im,setSize:points];
        let _: () = msg_send![self.view,setImage:im];
        let _: () = msg_send![im, release];
        self.position(top, r, interactive);
    }
    unsafe fn position(&mut self, top: f64, r: Rect, interactive: bool) {
        if self.interactive != interactive {
            let _: () = msg_send![self.window,setIgnoresMouseEvents:if interactive{NO}else{YES}];
            self.interactive = interactive;
        }
        if self.last != r {
            let frame = Box2 {
                x: r.x.round() as f64,
                y: top - r.bottom().round() as f64,
                w: r.w.round() as f64,
                h: r.h.round() as f64,
            };
            let _: () = msg_send![self.window,setFrame:frame display:YES];
            self.last = r;
        }
        let visible: BOOL = msg_send![self.window, isVisible];
        if visible == NO {
            let _: () = msg_send![self.window, orderFrontRegardless];
        }
    }
}
pub struct Host {
    app: Id,
    panels: Vec<Panel>,
    top: f64,
    pub area: Rect,
    pub windows: Vec<Rect>,
    observer: ax::Observer,
    pub count: i32,
    icons: Vec<Edge>,
    rx: mpsc::Receiver<Vec<Edge>>,
    finder: mpsc::Sender<()>,
    last_scan: Instant,
    voice: Id,
}
impl Host {
    pub fn new() -> Self {
        unsafe {
            let app: Id = msg_send![class!(NSApplication), sharedApplication];
            let _: BOOL = msg_send![app,setActivationPolicy:1i64];
            let _: () = msg_send![app, finishLaunching];
            let (area, top) = screen();
            status();
            let (finder, requests) = mpsc::channel();
            let (reply, rx) = mpsc::channel();
            std::thread::spawn(move || {
                while requests.recv().is_ok() {
                    let output=std::process::Command::new("/usr/bin/osascript").args(["-e","tell application \"Finder\" to get desktop position of every item of desktop"]).output();
                    let mut icons = vec![];
                    if let Ok(o) = output {
                        let nums = String::from_utf8_lossy(&o.stdout)
                            .split(',')
                            .filter_map(|s| s.trim().parse::<f32>().ok())
                            .collect::<Vec<_>>();
                        for p in nums.chunks_exact(2) {
                            icons.push(Edge {
                                x: p[0] - 37.,
                                end: p[0] + 37.,
                                y: p[1] - 32.,
                            })
                        }
                    }
                    if reply.send(icons).is_err() {
                        break;
                    }
                }
            });
            Self {
                app,
                area,
                top,
                windows: vec![],
                panels: [3, 4, 8].map(|level| Panel::new(level)).into(),
                observer: ax::Observer::new(),
                count: -2,
                icons: vec![],
                rx,
                finder,
                last_scan: Instant::now() - std::time::Duration::from_secs(30),
                voice: NIL,
            }
        }
    }
    pub fn set_space(&self, single: bool) {
        unsafe {
            for panel in &self.panels[..2] {
                let w = panel.window;
                let visible: BOOL = msg_send![w, isVisible];
                if single && visible == YES {
                    let _: () = msg_send![w,orderOut:NIL];
                    let _: () =
                        msg_send![w,setCollectionBehavior:(PANEL_BEHAVIOR | MOVE_TO_ACTIVE)];
                    let _: () = msg_send![w, orderFrontRegardless];
                }
                let flags = if single {
                    PANEL_BEHAVIOR
                } else {
                    PANEL_BEHAVIOR | ALL_SPACES
                };
                let _: () = msg_send![w,setCollectionBehavior:flags];
            }
        }
    }

    pub fn elsewhere(&self) -> bool {
        // Keep the cat ordered in its Space. An accessory may be hidden
        // for the whole session, so only the cat is a reliable anchor.
        let cat = &self.panels[0];
        if cat.last == Rect::default() {
            return false;
        }
        let active: BOOL = unsafe { msg_send![cat.window, isOnActiveSpace] };
        active == NO
    }

    pub fn pump(&self) -> (f32, f32, u32, bool) {
        unsafe {
            let mut taps = 0usize;
            let mut location = None;
            for _ in 0..128 {
                let e: Id = msg_send![self.app,nextEventMatchingMask:usize::MAX untilDate:NIL inMode:NSDefaultRunLoopMode dequeue:YES];
                if e.is_null() {
                    break;
                }
                let kind: usize = msg_send![e, type];
                match kind {
                    1 | 6 => taps |= 1,
                    3 | 7 => taps |= 2,
                    _ => {}
                }
                if matches!(kind, 1 | 3 | 6 | 7) {
                    let window: Id = msg_send![e, window];
                    if !window.is_null() && self.panels.iter().any(|panel| panel.window == window) {
                        let point: Point = msg_send![e, locationInWindow];
                        let point: Point = msg_send![window,convertPointToScreen:point];
                        location = Some(point);
                    }
                }
                let _: () = msg_send![self.app,sendEvent:e];
            }
            let p: Point = msg_send![class!(NSEvent), mouseLocation];
            let p = location.unwrap_or(p);
            let buttons: usize = msg_send![class!(NSEvent), pressedMouseButtons];
            let flags: usize = msg_send![class!(NSEvent), modifierFlags];
            let buttons = buttons | taps;
            let buttons = if flags & (1 << 19) != 0 && buttons & 1 != 0 {
                2
            } else {
                buttons
            };
            (
                p.x as f32,
                (self.top - p.y) as f32,
                buttons as u32,
                TOGGLE.swap(false, Ordering::Relaxed),
            )
        }
    }
    pub fn on_ax(&self, e: Edge) -> bool {
        self.observer.edges.iter().any(|a| a.nearby(e))
    }
    pub fn scan(
        &mut self,
        s: f32,
        windows_on: bool,
        inside: bool,
        icons: bool,
        priority: Edge,
    ) -> Vec<Edge> {
        unsafe {
            let (area, top) = screen();
            self.top = top;
            self.area = area;
            let (pid, all) = windows();
            let win = all
                .iter()
                .find(|(owner, r)| *owner == pid && r.clip(area).w > 80.)
                .map(|(_, r)| *r);
            let front = win.map(|window| Focus { pid, window, area });
            let w: Vec<_> = all.iter().map(|(_, r)| *r).collect();
            self.windows.clear();
            if windows_on {
                self.windows.extend_from_slice(&w);
            }
            let mut result = if windows_on {
                window_edges(&w, area, s)
            } else {
                vec![]
            };
            let active = inside && windows_on;
            let trusted = active && ax::trusted();
            self.observer.refresh(front.filter(|_| trusted), priority);
            let candidates: Vec<_> = self
                .observer
                .edges
                .iter()
                .filter(|e| e.fits(area, s))
                .copied()
                .collect();
            let count = if !active {
                -2
            } else if !trusted {
                -1
            } else {
                candidates.len() as i32
            };
            if self.count != count || pref("AppuisAX") != count as i64 {
                setting("AppuisAX", count as i64);
                self.count = count
            }
            result.extend(candidates);
            if icons {
                if self.last_scan.elapsed().as_secs() > 12 {
                    let _ = self.finder.send(());
                    self.last_scan = Instant::now()
                }
                if let Ok(v) = self.rx.try_recv() {
                    self.icons = v
                }
                result.extend(
                    self.icons
                        .iter()
                        .filter(|e| {
                            e.fits(area, s)
                                && e.x >= area.x
                                && e.end <= area.right()
                                && !w.iter().any(|r| r.contains((e.x + e.end) / 2., e.y + 2.))
                        })
                        .copied(),
                );
            }
            distinct(result)
        }
    }
    pub fn paint(&mut self, i: usize, r: Rect, img: &RgbaImage, interactive: bool) {
        unsafe {
            while self.panels.len() <= i {
                self.panels.push(Panel::new(8));
            }
            self.panels[i].paint(self.top, r, img, interactive);
        }
    }
    pub fn front(&self, i: usize) {
        unsafe {
            let _: () = msg_send![self.panels[i].window, orderFrontRegardless];
        }
    }
    pub fn move_panel(&mut self, i: usize, r: Rect) {
        unsafe {
            self.panels[i].position(self.top, r, true);
        }
    }
    pub fn hide(&self, i: usize) {
        // Detached panels are allocated lazily on the first paint.
        let Some(panel) = self.panels.get(i) else {
            return;
        };
        unsafe {
            let visible: BOOL = msg_send![panel.window, isVisible];
            if visible == YES {
                let _: () = msg_send![panel.window,orderOut:NIL];
            }
        }
    }
    pub fn silence(&mut self) {
        unsafe {
            if !self.voice.is_null() {
                let _: BOOL = msg_send![self.voice, stop];
                let _: () = msg_send![self.voice, release];
                self.voice = NIL;
            }
        }
    }
    pub fn sound(&mut self, path: &Path) {
        self.silence();
        unsafe {
            let a: Id = msg_send![class!(NSSound), alloc];
            self.voice = msg_send![a,initWithContentsOfFile:obj(&ns(&path.to_string_lossy())) byReference:YES];
            let _: BOOL = msg_send![self.voice, play];
        }
    }
}
pub fn prompt() {
    ax::prompt()
}
pub fn pool<T>(f: impl FnOnce() -> T) -> T {
    objc::rc::autoreleasepool(f)
}
pub fn size() -> f32 {
    unsafe {
        let s: f64 = msg_send![defaults(),doubleForKey:obj(&ns("Taille"))];
        s as f32
    }
}
pub fn alert(e: &str) {
    unsafe {
        let a: Id = msg_send![class!(NSAlert), new];
        let _: () = msg_send![a,setMessageText:obj(&ns("Praline"))];
        let _: () = msg_send![a,setInformativeText:obj(&ns(crate::lang::tr(e)))];
        let _: i64 = msg_send![a, runModal];
    }
}
