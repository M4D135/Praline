// Core Animation can present an IOSurface without rasterizing an NSImage
// and converting its profile for every frame. Always give the compositor a
// new surface. Never overwrite a buffer while WindowServer is reading it.
use super::{class, msg_send, sel, sel_impl, Id, NIL, NO, YES};
use core_foundation::base::CFRelease;
use image::RgbaImage;
use std::ptr;

#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}
#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    static kIOSurfaceWidth: Id;
    static kIOSurfaceHeight: Id;
    static kIOSurfaceBytesPerElement: Id;
    static kIOSurfacePixelFormat: Id;
    fn IOSurfaceCreate(properties: Id) -> Id;
    fn IOSurfaceIsInUse(surface: Id) -> bool;
    fn IOSurfaceGetBaseAddress(surface: Id) -> *mut u8;
    fn IOSurfaceGetBytesPerRow(surface: Id) -> usize;
    fn IOSurfaceLock(surface: Id, flags: u32, seed: *mut u32) -> i32;
    fn IOSurfaceUnlock(surface: Id, flags: u32, seed: *mut u32) -> i32;
}
struct Page(Id);
impl Drop for Page {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0.cast()) }
    }
}
#[derive(Default)]
pub(super) struct Frames {
    pages: Vec<Page>,
    size: (u32, u32),
    current: Option<usize>,
}
impl Frames {
    pub(super) unsafe fn attach(view: Id) -> Id {
        let layer: Id = msg_send![class!(CALayer), layer];
        let _: () = msg_send![layer,setOpaque:NO];
        let _: () = msg_send![view,setLayer:layer];
        let _: () = msg_send![view,setWantsLayer:YES];
        layer
    }
    pub(super) unsafe fn present(&mut self, layer: Id, img: &RgbaImage) -> bool {
        let (w, h) = img.dimensions();
        if self.size != (w, h) {
            self.pages.clear();
            self.current = None;
            self.size = (w, h);
        }
        let next = self
            .pages
            .iter()
            .enumerate()
            .position(|(i, p)| Some(i) != self.current && !IOSurfaceIsInUse(p.0));
        let index = if let Some(i) = next {
            i
        } else {
            if self.pages.len() >= 4 {
                return true;
            }
            let dict: Id = msg_send![class!(NSMutableDictionary), dictionary];
            for (key, value) in [
                (kIOSurfaceWidth, w),
                (kIOSurfaceHeight, h),
                (kIOSurfaceBytesPerElement, 4),
                (kIOSurfacePixelFormat, u32::from_be_bytes(*b"BGRA")),
            ] {
                let n: Id = msg_send![class!(NSNumber),numberWithUnsignedInt:value];
                let _: () = msg_send![dict,setObject:n forKey:key];
            }
            let page = IOSurfaceCreate(dict);
            if page == NIL {
                return false;
            }
            self.pages.push(Page(page));
            self.pages.len() - 1
        };
        let page = self.pages[index].0;
        if IOSurfaceLock(page, 0, ptr::null_mut()) != 0 {
            return false;
        }
        let stride = IOSurfaceGetBytesPerRow(page);
        let dst = IOSurfaceGetBaseAddress(page);
        if dst.is_null() || stride < w as usize * 4 {
            IOSurfaceUnlock(page, 0, ptr::null_mut());
            return false;
        }
        for (y, row) in img.as_raw().chunks_exact(w as usize * 4).enumerate() {
            let line = std::slice::from_raw_parts_mut(dst.add(y * stride), row.len());
            for (pixel, out) in row.chunks_exact(4).zip(line.chunks_exact_mut(4)) {
                out.copy_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
        }
        if IOSurfaceUnlock(page, 0, ptr::null_mut()) != 0 {
            return false;
        }
        let _: () = msg_send![class!(CATransaction), begin];
        let _: () = msg_send![class!(CATransaction),setDisableActions:YES];
        let _: () = msg_send![layer,setContents:page];
        let _: () = msg_send![class!(CATransaction), commit];
        self.current = Some(index);
        true
    }
}
