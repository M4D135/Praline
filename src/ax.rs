// Accessibilité en lecture seule. Aucun titre, contenu, identifiant d'élément ou événement clavier.
use crate::surface::*;
use core_foundation::{
    base::{CFGetTypeID, CFRelease, CFTypeRef, TCFType},
    string::CFString,
};
use std::ffi::c_void;
use std::{
    ptr,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
type Obj = CFTypeRef;
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: Obj) -> bool;
    static kAXTrustedCheckOptionPrompt: Obj;
    fn AXUIElementCreateApplication(pid: i32) -> Obj;
    fn AXUIElementCopyAttributeValue(el: Obj, attr: Obj, out: *mut Obj) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(
        el: Obj,
        attrs: Obj,
        option: u32,
        out: *mut Obj,
    ) -> i32;
    fn AXUIElementCopyElementAtPosition(app: Obj, x: f32, y: f32, out: *mut Obj) -> i32;
    fn AXUIElementSetMessagingTimeout(el: Obj, timeout: f32) -> i32;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementGetPid(el: Obj, pid: *mut i32) -> i32;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetValue(value: Obj, kind: u32, out: *mut c_void) -> bool;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: Obj;
    fn CFDictionaryCreate(
        alloc: Obj,
        keys: *const Obj,
        values: *const Obj,
        n: isize,
        k: Obj,
        v: Obj,
    ) -> Obj;
    fn CFArrayCreate(alloc: Obj, values: *const Obj, n: isize, callbacks: Obj) -> Obj;
    fn CFArrayGetValueAtIndex(values: Obj, index: isize) -> Obj;
    fn CFArrayGetCount(values: Obj) -> isize;
    fn CFEqual(a: Obj, b: Obj) -> bool;
    fn CFStringGetTypeID() -> usize;
    fn CFRetain(a: Obj) -> Obj;
}
const NULL: Obj = ptr::null();
struct Owned(Obj);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                CFRelease(self.0)
            }
        }
    }
}
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}
pub fn prompt() {
    unsafe {
        let args = Owned(CFDictionaryCreate(
            NULL,
            &kAXTrustedCheckOptionPrompt,
            &kCFBooleanTrue,
            1,
            NULL,
            NULL,
        ));
        AXIsProcessTrustedWithOptions(args.0);
    }
}
fn eligible(role: &str, r: Rect, clip: Rect, area: Rect) -> Option<Edge> {
    let v = r.clip(clip).clip(area);
    if !r.y.is_finite() || r.y < v.y - 0.5 || v.w < 70. || v.h < 16. {
        return None;
    }
    match role {
        "AXTextArea" | "AXTextField" | "AXSearchField" | "AXComboBox" | "AXButton" | "AXImage"
        | "AXTable" | "AXOutline" | "AXTabGroup" | "AXScrollArea" | "AXToolbar" | "AXList"
        | "AXSplitGroup" | "AXRow" | "AXCell" | "AXPopUpButton" => {}
        "AXGroup" if v.w > 124. && v.h >= 36. && v.h < area.h * 0.5 && v.w < area.w * 0.97 => {}
        _ => return None,
    }
    Some(Edge {
        x: (v.x + 4.).ceil(),
        end: (v.right() - 4.).floor(),
        y: v.y.round(),
    })
}
unsafe fn read(f: Focus, support: Option<Edge>) -> Vec<Edge> {
    let app = Owned(AXUIElementCreateApplication(f.pid));
    if app.0.is_null() {
        return vec![];
    }
    AXUIElementSetMessagingTimeout(app.0, 0.065);
    let names = ["AXRole", "AXPosition", "AXSize", "AXParent"].map(CFString::new);
    let keys = names.each_ref().map(|n| n.as_CFTypeRef());
    let attrs = Owned(CFArrayCreate(NULL, keys.as_ptr(), 4, NULL));
    let mut edges = vec![];
    let mut seen: Vec<Owned> = Vec::new();
    let end = Instant::now() + Duration::from_millis(330);
    let mut inspect = |mut node: Owned| {
        let mut clip = f.window;
        let mut branch = vec![];
        for _ in 0..28 {
            if node.0.is_null()
                || CFGetTypeID(node.0) != AXUIElementGetTypeID()
                || Instant::now() > end
            {
                break;
            }
            if branch.is_empty() && seen.iter().any(|s| CFEqual(s.0, node.0)) {
                break;
            }
            let mut pid = 0;
            if AXUIElementGetPid(node.0, &mut pid) != 0 || pid != f.pid {
                break;
            }
            AXUIElementSetMessagingTimeout(node.0, 0.045);
            let mut vals = Owned(NULL);
            if AXUIElementCopyMultipleAttributeValues(node.0, attrs.0, 0, &mut vals.0) != 0
                || vals.0.is_null()
                || CFArrayGetCount(vals.0) != 4
            {
                break;
            }
            let [role, p, s, parent] = [0, 1, 2, 3].map(|i| CFArrayGetValueAtIndex(vals.0, i));
            if CFGetTypeID(role) != CFStringGetTypeID() {
                break;
            }
            let role = CFString::wrap_under_get_rule(role.cast()).to_string();
            if role == "AXWindow" || role == "AXApplication" {
                break;
            }
            if branch.is_empty() {
                seen.push(Owned(CFRetain(node.0)))
            }
            let mut xy = [0f64; 2];
            let mut wh = xy;
            if CFGetTypeID(p) == AXValueGetTypeID()
                && CFGetTypeID(s) == AXValueGetTypeID()
                && AXValueGetValue(p, 1, xy.as_mut_ptr().cast())
                && AXValueGetValue(s, 2, wh.as_mut_ptr().cast())
            {
                let r = Rect::new(xy[0] as f32, xy[1] as f32, wh[0] as f32, wh[1] as f32);
                if r.w > 0. && r.h > 0. {
                    if role == "AXScrollArea" || role == "AXWebArea" {
                        clip = clip.clip(r)
                    }
                    branch.push((role, r));
                }
            }
            if CFGetTypeID(parent) != AXUIElementGetTypeID() {
                break;
            }
            node = Owned(CFRetain(parent));
        }
        for (role, r) in branch {
            if let Some(e) = eligible(&role, r, clip, f.area) {
                edges.push(e)
            }
        }
    };
    // A long AX tree can exhaust the time budget before the regular grid
    // reaches the cat. Recheck the occupied or targeted ledge first.
    if let Some(e) = support {
        let x = (e.x + e.end) * 0.5;
        let y = e.y + 7.;
        if f.window.contains(x, y) {
            let mut hit = Owned(NULL);
            if AXUIElementCopyElementAtPosition(app.0, x, y, &mut hit.0) == 0 {
                inspect(hit);
            }
        }
    }
    let attr = CFString::new("AXFocusedUIElement");
    let mut focus = Owned(NULL);
    if AXUIElementCopyAttributeValue(app.0, attr.as_CFTypeRef(), &mut focus.0) == 0 {
        inspect(focus)
    }
    let w = f.window.clip(f.area);
    // Lower rows first. A full-screen editor can be the only first step.
    for y in [
        0.92, 0.84, 0.72, 0.61, 0.49, 0.32, 0.18, 0.96, 0.78, 0.42, 0.26,
    ] {
        for x in [0.58, 0.16, 0.81, 0.36, 0.69, 0.055] {
            if Instant::now() > end {
                return distinct(edges);
            }
            let mut hit = Owned(NULL);
            if AXUIElementCopyElementAtPosition(app.0, w.x + w.w * x, w.y + w.h * y, &mut hit.0)
                == 0
            {
                inspect(hit)
            }
        }
    }
    distinct(edges)
}
pub struct Observer {
    tx: SyncSender<(u64, Focus, Option<Edge>)>,
    rx: Receiver<(u64, Vec<Edge>)>,
    epoch: u64,
    current: Option<Focus>,
    previous: Vec<Edge>,
    pub edges: Vec<Edge>,
}
impl Observer {
    pub fn new() -> Self {
        let (tx, req) = mpsc::sync_channel::<(u64, Focus, Option<Edge>)>(1);
        let (ans, rx) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok((id, f, support)) = req.recv() {
                let result = if trusted() {
                    unsafe { read(f, support) }
                } else {
                    vec![]
                };
                if ans.send((id, result)).is_err() {
                    break;
                }
            }
        });
        Self {
            tx,
            rx,
            epoch: 0,
            current: None,
            previous: vec![],
            edges: vec![],
        }
    }
    pub fn refresh(&mut self, focus: Option<Focus>, priority: Edge) {
        if self.current != focus {
            self.epoch += 1;
            self.current = focus;
            self.edges.clear();
            self.previous.clear();
        }
        while let Ok((id, edges)) = self.rx.try_recv() {
            if id != self.epoch {
                continue;
            }
            // Confirm new perches in two samples. Tolerate a single incomplete
            // scan on the same window, including a partial AX traversal.
            let mut stable: Vec<_> = edges
                .iter()
                .copied()
                .filter(|e| {
                    self.previous
                        .iter()
                        .chain(&self.edges)
                        .any(|p| e.nearby(*p))
                })
                .collect();
            for e in &self.edges {
                if self.previous.iter().any(|p| p.nearby(*e)) && !edges.iter().any(|p| p.nearby(*e))
                {
                    stable.push(*e);
                }
            }
            self.previous = edges;
            self.edges = stable;
        }
        if let Some(f) = focus {
            let check = self.edges.iter().find(|e| e.nearby(priority)).copied();
            let _ = self.tx.try_send((self.epoch, f, check));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_top() {
        let a = Rect::new(0., 34., 1710., 1073.);
        let input = Rect::new(600., 970., 885., 119.);
        assert_eq!(eligible("AXTextArea", input, a, a).unwrap().y, 970.);
        assert!(eligible("AXImage", input, Rect::new(0., 980., 1600., 200.), a).is_none());
        assert!(eligible("AXStaticText", input, a, a).is_none())
    }
}
