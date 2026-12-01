//! Hand-declared Win32 functions and structures with small safe wrappers.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

/// Window handle (`HWND`).
pub type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Hcursor = *mut c_void;
type Hdc = *mut c_void;

/// Window procedure signature (`WNDPROC`).
pub type WndProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_PAINT: u32 = 0x000f;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_USER: u32 = 0x0400;

pub const WM_MOUSEWHEEL: u32 = 0x020A;

pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const VK_F9: usize = 0x78;
pub const VK_F1: usize = 0x70;
pub const VK_F11: usize = 0x7A;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_MOVE: u32 = 0x0003;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const VK_PRIOR: usize = 0x21;
pub const VK_NEXT: usize = 0x22;
pub const VK_END: usize = 0x23;
pub const VK_HOME: usize = 0x24;
pub const VK_LEFT: usize = 0x25;
pub const VK_UP: usize = 0x26;
pub const VK_RIGHT: usize = 0x27;
pub const VK_DOWN: usize = 0x28;
pub const VK_DELETE: usize = 0x2E;
pub const VK_INSERT: usize = 0x2D;
pub const VK_TAB: usize = 0x09;
/// One notch of the wheel in `WM_MOUSEWHEEL`'s high word.
pub const WHEEL_DELTA: i32 = 120;

pub const MK_LBUTTON: usize = 0x0001;
pub const MK_RBUTTON: usize = 0x0002;
pub const MK_MBUTTON: usize = 0x0010;

pub const SIZE_MINIMIZED: usize = 1;

const CS_VREDRAW: u32 = 0x0001;
const CS_HREDRAW: u32 = 0x0002;
const WS_OVERLAPPEDWINDOW: u32 = 0x00cf_0000;
const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
const SW_SHOWDEFAULT: i32 = 10;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const IDC_ARROW: usize = 32512;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00cc_0020;
const BLACKNESS: u32 = 0x0000_0042;
const COLORONCOLOR: i32 = 3;

/// Mirrors `WNDCLASSW`.
#[repr(C)]
struct WndClass {
    style: u32,
    wnd_proc: Option<WndProc>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Hinstance,
    icon: *mut c_void,
    cursor: Hcursor,
    background: *mut c_void,
    menu_name: *const u16,
    class_name: *const u16,
}

/// Mirrors `POINT`.
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

/// Mirrors `MSG`.
#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    private: u32,
}

/// Mirrors `RECT`.
#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Mirrors `PAINTSTRUCT`.
#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    erase: i32,
    paint: Rect,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

/// Mirrors `BITMAPINFOHEADER`.
#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

/// Mirrors `BITMAPINFO` with its single `RGBQUAD`.
#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hinstance;
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: *mut c_void,
        instance: Hinstance,
        param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, filter_min: u32, filter_max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
    fn BeginPaint(hwnd: Hwnd, paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, paint: *const PaintStruct) -> i32;
    fn InvalidateRect(hwnd: Hwnd, rect: *const Rect, erase: i32) -> i32;
    fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn AdjustWindowRectEx(rect: *mut Rect, style: u32, menu: i32, ex_style: u32) -> i32;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn SetWindowTextW(hwnd: Hwnd, text: *const u16) -> i32;
    fn LoadCursorW(instance: Hinstance, name: *const u16) -> Hcursor;
    fn SetTimer(hwnd: Hwnd, id: usize, elapse: u32, func: *const c_void) -> usize;
    fn KillTimer(hwnd: Hwnd, id: usize) -> i32;
    fn SetCapture(hwnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn ClipCursor(rect: *const Rect) -> i32;
    fn ShowCursor(show: i32) -> i32;
    fn ClientToScreen(hwnd: Hwnd, point: *mut Point) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn StretchDIBits(
        hdc: Hdc,
        x_dest: i32,
        y_dest: i32,
        dest_width: i32,
        dest_height: i32,
        x_src: i32,
        y_src: i32,
        src_width: i32,
        src_height: i32,
        bits: *const c_void,
        info: *const BitmapInfo,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn SetStretchBltMode(hdc: Hdc, mode: i32) -> i32;
    fn PatBlt(hdc: Hdc, x: i32, y: i32, width: i32, height: i32, rop: u32) -> i32;
}

/// Converts a string to NUL-terminated UTF-16.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn window_size_for_client(width: i32, height: i32) -> (i32, i32) {
    let mut r = Rect {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    unsafe {
        AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, 0, 0);
    }
    (r.right - r.left, r.bottom - r.top)
}

/// Registers the window class and creates an overlapped window whose client area has the given size.
pub fn create_window(
    class: &str,
    title: &str,
    proc: WndProc,
    width: i32,
    height: i32,
) -> Option<Hwnd> {
    let class = wide(class);
    let title = wide(title);
    unsafe {
        let instance = GetModuleHandleW(null());
        let wc = WndClass {
            style: CS_HREDRAW | CS_VREDRAW,
            wnd_proc: Some(proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: null_mut(),
            cursor: LoadCursorW(null_mut(), std::ptr::without_provenance(IDC_ARROW)),
            background: null_mut(),
            menu_name: null(),
            class_name: class.as_ptr(),
        };
        if RegisterClassW(&wc) == 0 {
            return None;
        }
        let (w, h) = window_size_for_client(width, height);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if hwnd.is_null() { None } else { Some(hwnd) }
    }
}

/// Shows the window as the process was started and paints it once.
pub fn show_window(hwnd: Hwnd) {
    unsafe {
        ShowWindow(hwnd, SW_SHOWDEFAULT);
        UpdateWindow(hwnd);
    }
}

/// Runs the message loop of the calling thread until WM_QUIT and returns its exit code.
pub fn message_loop() -> i32 {
    let mut msg = Msg {
        hwnd: null_mut(),
        message: 0,
        wparam: 0,
        lparam: 0,
        time: 0,
        pt: Point { x: 0, y: 0 },
        private: 0,
    };
    unsafe {
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    msg.wparam as i32
}

/// Forwards a message to the default window procedure.
///
/// # Safety
/// The arguments must be the ones Windows passed to the window procedure, since some messages carry pointers.
pub unsafe fn def_window_proc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Ends the message loop of the calling thread.
pub fn post_quit(code: i32) {
    unsafe { PostQuitMessage(code) }
}

/// A window handle that other threads may use to post messages.
#[derive(Debug, Clone, Copy)]
pub struct WindowHandle(usize);

impl WindowHandle {
    /// Wraps a window handle for posting from another thread.
    pub fn new(hwnd: Hwnd) -> WindowHandle {
        WindowHandle(hwnd as usize)
    }

    /// Posts a message to the window's queue and returns whether it was queued.
    pub fn post(self, msg: u32, wparam: usize, lparam: isize) -> bool {
        unsafe { PostMessageW(self.0 as Hwnd, msg, wparam, lparam) != 0 }
    }
}

/// Size of the window's client area.
pub fn client_size(hwnd: Hwnd) -> (i32, i32) {
    let mut r = Rect::default();
    unsafe {
        GetClientRect(hwnd, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

/// Marks the whole client area for repainting without erasing it.
pub fn invalidate(hwnd: Hwnd) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}

/// Resizes the window so that its client area has the given size, keeping its position.
pub fn resize_client(hwnd: Hwnd, width: i32, height: i32) {
    let (w, h) = window_size_for_client(width, height);
    unsafe {
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            w,
            h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Sets the window title.
pub fn set_title(hwnd: Hwnd, title: &str) {
    let title = wide(title);
    unsafe {
        SetWindowTextW(hwnd, title.as_ptr());
    }
}

/// Starts or restarts the window timer `id` with the given period.
pub fn set_timer(hwnd: Hwnd, id: usize, millis: u32) {
    unsafe {
        SetTimer(hwnd, id, millis, null());
    }
}

/// Stops the window timer `id`.
pub fn kill_timer(hwnd: Hwnd, id: usize) {
    unsafe {
        KillTimer(hwnd, id);
    }
}

/// Routes mouse input to the window while a button is held.
pub fn set_capture(hwnd: Hwnd) {
    unsafe {
        SetCapture(hwnd);
    }
}

/// Ends the mouse capture.
/// True while the virtual key is held, as of the message being handled.
pub fn key_down(vk: i32) -> bool {
    unsafe { GetKeyState(vk) < 0 }
}

pub fn release_capture() {
    unsafe {
        ReleaseCapture();
    }
}

/// The screen position of a point in the window's client area.
fn client_to_screen(hwnd: Hwnd, x: i32, y: i32) -> (i32, i32) {
    let mut p = Point { x, y };
    unsafe {
        ClientToScreen(hwnd, &mut p);
    }
    (p.x, p.y)
}

/// Keeps the cursor inside the window's client area.
pub fn clip_cursor_to_client(hwnd: Hwnd) {
    let (cw, ch) = client_size(hwnd);
    let (left, top) = client_to_screen(hwnd, 0, 0);
    let rect = Rect { left, top, right: left + cw, bottom: top + ch };
    unsafe {
        ClipCursor(&rect);
    }
}

/// Lets the cursor move over the whole screen again.
pub fn unclip_cursor() {
    unsafe {
        ClipCursor(std::ptr::null());
    }
}

/// Puts the cursor at a point of the window's client area.
pub fn set_cursor_client(hwnd: Hwnd, x: i32, y: i32) {
    let (sx, sy) = client_to_screen(hwnd, x, y);
    unsafe {
        SetCursorPos(sx, sy);
    }
}

/// Shows or hides the cursor over this thread's windows.
pub fn show_cursor(show: bool) {
    unsafe {
        ShowCursor(show as i32);
    }
}

/// Switches console echo of standard input off and restores it on drop; does nothing when input is not a console.
pub struct NoEcho {
    handle: *mut c_void,
    mode: Option<u32>,
}

impl NoEcho {
    pub fn new() -> NoEcho {
        const STD_INPUT_HANDLE: u32 = -10i32 as u32;
        const ENABLE_ECHO_INPUT: u32 = 0x0004;
        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let mut mode = 0u32;
        let ok = !handle.is_null()
            && unsafe { GetConsoleMode(handle, &mut mode) } != 0
            && unsafe { SetConsoleMode(handle, mode & !ENABLE_ECHO_INPUT) } != 0;
        NoEcho {
            handle,
            mode: ok.then_some(mode),
        }
    }
}

impl Drop for NoEcho {
    fn drop(&mut self) {
        if let Some(mode) = self.mode {
            unsafe { SetConsoleMode(self.handle, mode) };
        }
    }
}

/// Signed client coordinates packed into a mouse message's lParam.
pub fn lparam_point(lparam: isize) -> (i32, i32) {
    let x = (lparam & 0xffff) as u16 as i16 as i32;
    let y = ((lparam >> 16) & 0xffff) as u16 as i16 as i32;
    (x, y)
}

/// A BeginPaint/EndPaint pair; EndPaint runs on drop.
pub struct Paint {
    hwnd: Hwnd,
    ps: PaintStruct,
}

impl Paint {
    /// Starts painting the window's invalid region.
    pub fn begin(hwnd: Hwnd) -> Paint {
        let mut ps = PaintStruct {
            hdc: null_mut(),
            erase: 0,
            paint: Rect::default(),
            restore: 0,
            inc_update: 0,
            reserved: [0; 32],
        };
        unsafe {
            BeginPaint(hwnd, &mut ps);
        }
        Paint { hwnd, ps }
    }

    /// Stretches top-down `0x00RRGGBB` pixels of the given size over a destination of `dest_w` by `dest_h`.
    pub fn stretch(&self, dest_w: i32, dest_h: i32, width: usize, height: usize, pixels: &[u32]) {
        assert!(pixels.len() >= width * height);
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: width as i32,
                height: -(height as i32),
                planes: 1,
                bit_count: 32,
                compression: BI_RGB,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        unsafe {
            SetStretchBltMode(self.ps.hdc, COLORONCOLOR);
            StretchDIBits(
                self.ps.hdc,
                0,
                0,
                dest_w,
                dest_h,
                0,
                0,
                width as i32,
                height as i32,
                pixels.as_ptr() as *const c_void,
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }

    /// Fills a rectangle at the origin with black.
    pub fn fill_black(&self, width: i32, height: i32) {
        unsafe {
            PatBlt(self.ps.hdc, 0, 0, width, height, BLACKNESS);
        }
    }
}

impl Drop for Paint {
    fn drop(&mut self) {
        unsafe {
            EndPaint(self.hwnd, &self.ps);
        }
    }
}
