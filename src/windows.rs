use crate::surface::*;
use image::RgbaImage;
use std::{
    mem::{size_of, zeroed},
    path::Path,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::w;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::Audio::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
static TOGGLE: AtomicBool = AtomicBool::new(false);
const TRAY: u32 = WM_APP + 7;
unsafe extern "system" fn events(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == TRAY && matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
        TOGGLE.store(true, Ordering::Relaxed);
        return 0;
    }
    DefWindowProcW(h, msg, w, l)
}
unsafe extern "system" fn collect(w: HWND, data: LPARAM) -> BOOL {
    if IsWindowVisible(w) != 0
        && IsIconic(w) == 0
        && GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
    {
        let mut rect = zeroed::<RECT>();
        if GetWindowRect(w, &mut rect) != 0
            && rect.right - rect.left > 110
            && rect.bottom - rect.top > 55
        {
            let out = &mut *(data as *mut Vec<Rect>);
            out.push(Rect::new(
                rect.left as f32,
                rect.top as f32,
                (rect.right - rect.left) as f32,
                (rect.bottom - rect.top) as f32,
            ));
        }
    }
    1
}
fn workarea() -> Rect {
    unsafe {
        let mut r = zeroed::<RECT>();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        Rect::new(
            r.left as f32,
            r.top as f32,
            (r.right - r.left) as f32,
            (r.bottom - r.top) as f32,
        )
    }
}
pub struct Host {
    pub area: Rect,
    pub windows: Vec<Rect>,
    pub count: i32,
    panels: [HWND; 3 + crate::ui::TABS.len()],
    icon: NOTIFYICONDATAW,
}
impl Host {
    pub fn new() -> Self {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let h = GetModuleHandleW(null());
            let name = w!("PralineFerro");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(events),
                hInstance: h,
                lpszClassName: name,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..zeroed()
            };
            RegisterClassW(&wc);
            let panels = std::array::from_fn(|_| {
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                    name,
                    w!("Praline"),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    h,
                    null(),
                )
            });
            assert!(panels.iter().all(|p| !p.is_null()));
            let mut icon = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: panels[0],
                uID: 1,
                uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
                uCallbackMessage: TRAY,
                hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
                ..zeroed()
            };
            icon.szTip[..8].copy_from_slice(std::slice::from_raw_parts(w!("Praline"), 8));
            Shell_NotifyIconW(NIM_ADD, &icon);
            Self {
                area: workarea(),
                windows: vec![],
                count: -2,
                panels,
                icon,
            }
        }
    }
    pub fn pump(&self) -> (f32, f32, u32, bool) {
        unsafe {
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let mut pt = zeroed();
            GetCursorPos(&mut pt);
            let mask = ((GetAsyncKeyState(VK_LBUTTON as i32) < 0) as u32)
                | (((GetAsyncKeyState(VK_RBUTTON as i32) < 0) as u32) << 1);
            (
                pt.x as f32,
                pt.y as f32,
                mask,
                TOGGLE.swap(false, Ordering::Relaxed),
            )
        }
    }
    pub fn scan(&mut self, s: f32, enabled: bool, _inside: bool, _icons: bool) -> Vec<Edge> {
        self.area = workarea();
        let mut windows = Vec::new();
        if enabled {
            unsafe {
                EnumWindows(Some(collect), (&mut windows as *mut Vec<Rect>) as isize);
            }
        }
        self.windows = windows;
        distinct(window_edges(&self.windows, self.area, s))
    }
    pub fn paint(&mut self, i: usize, r: Rect, img: &RgbaImage, interactive: bool) {
        unsafe {
            let w = self.panels[i];
            let width = (r.w.round() as u32).max(1);
            let height = (r.h.round() as u32).max(1);
            let style = WS_EX_LAYERED
                | WS_EX_TOOLWINDOW
                | WS_EX_TOPMOST
                | WS_EX_NOACTIVATE
                | if interactive { 0 } else { WS_EX_TRANSPARENT };
            if GetWindowLongW(w, GWL_EXSTYLE) as u32 != style {
                SetWindowLongW(w, GWL_EXSTYLE, style as i32);
            }
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..zeroed()
                },
                ..zeroed()
            };
            let mut bytes = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bytes, null_mut(), 0);
            if !bmp.is_null() && !bytes.is_null() {
                let old = SelectObject(dc, bmp);
                let image = image::imageops::resize(
                    img,
                    width,
                    height,
                    image::imageops::FilterType::Triangle,
                );
                let out = std::slice::from_raw_parts_mut(bytes as *mut u8, image.len());
                for (p, c) in out.chunks_exact_mut(4).zip(image.pixels()) {
                    p.copy_from_slice(&[c[2], c[1], c[0], c[3]])
                }
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    w,
                    screen,
                    &POINT {
                        x: r.x.round() as i32,
                        y: r.y.round() as i32,
                    },
                    &SIZE {
                        cx: width as i32,
                        cy: height as i32,
                    },
                    dc,
                    &POINT { x: 0, y: 0 },
                    0,
                    &blend,
                    ULW_ALPHA,
                );
                SelectObject(dc, old);
                DeleteObject(bmp);
                if IsWindowVisible(w) == 0 {
                    ShowWindow(w, SW_SHOWNOACTIVATE);
                }
            }
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
    pub fn front(&self, i: usize) {
        unsafe {
            SetWindowPos(
                self.panels[i],
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    pub fn move_panel(&mut self, i: usize, r: Rect) {
        unsafe {
            SetWindowPos(
                self.panels[i],
                null_mut(),
                r.x.round() as i32,
                r.y.round() as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    pub fn hide(&self, i: usize) {
        unsafe {
            ShowWindow(self.panels[i], SW_HIDE);
        }
    }
    pub fn silence(&mut self) {
        unsafe {
            PlaySoundW(std::ptr::null(), null_mut(), 0);
        }
    }
    pub fn sound(&mut self, p: &Path) {
        unsafe {
            let s: Vec<u16> = p.to_string_lossy().encode_utf16().chain([0]).collect();
            PlaySoundW(
                s.as_ptr(),
                null_mut(),
                SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.icon);
            for w in self.panels {
                DestroyWindow(w);
            }
        }
    }
}
pub fn prompt() {}
pub fn pool<T>(f: impl FnOnce() -> T) -> T {
    f()
}
pub fn english() -> bool {
    // Primary language ID, independent of the regional sublanguage.
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x03ff != 0x0c }
}
pub fn alert(e: &str) {
    unsafe {
        let s: Vec<u16> = crate::lang::tr(e).encode_utf16().chain([0]).collect();
        MessageBoxW(null_mut(), s.as_ptr(), w!("Praline"), MB_ICONERROR);
    }
}
