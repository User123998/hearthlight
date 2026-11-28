#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::c_void;

pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HMENU = *mut c_void;
pub type HANDLE = *mut c_void;
pub type HRAWINPUT = *mut c_void;
pub type LRESULT = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type BOOL = i32;
pub type ATOM = u16;
pub type DWORD = u32;
pub type UINT = u32;
pub type LONG = i32;
pub type USHORT = u16;
pub type ULONG = u32;

pub const VK_BACK: usize = 0x08;
pub const VK_TAB: usize = 0x09;
pub const VK_RETURN: usize = 0x0D;
pub const VK_SHIFT: usize = 0x10;
pub const VK_CONTROL: usize = 0x11;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_SPACE: usize = 0x20;
pub const VK_END: usize = 0x23;
pub const VK_HOME: usize = 0x24;
pub const VK_LEFT: usize = 0x25;
pub const VK_RIGHT: usize = 0x27;
pub const VK_DELETE: usize = 0x2E;
pub const VK_F1: usize = 0x70;
pub const VK_F3: usize = 0x72;
pub const VK_F5: usize = 0x74;
pub const VK_LSHIFT: usize = 0xA0;
pub const VK_RSHIFT: usize = 0xA1;

pub struct DynamicLib {
    module: HMODULE,
}

impl DynamicLib {
    #[cfg(windows)]
    pub fn open(name_cstr: &[u8]) -> Result<Self, String> {
        let module = unsafe { LoadLibraryA(name_cstr.as_ptr()) };
        if module.is_null() {
            let err = unsafe { GetLastError() };
            let label = String::from_utf8_lossy(name_cstr);
            return Err(format!("LoadLibraryA({label}) failed with Win32 error {err}"));
        }
        Ok(Self { module })
    }

    #[cfg(not(windows))]
    pub fn open(_name_cstr: &[u8]) -> Result<Self, String> {
        Err("DynamicLib only supported on Windows".to_string())
    }

    #[cfg(windows)]
    pub unsafe fn get_proc(&self, name_cstr: &[u8]) -> *const c_void {
        GetProcAddress(self.module, name_cstr.as_ptr())
    }

    #[cfg(not(windows))]
    pub unsafe fn get_proc(&self, _name_cstr: &[u8]) -> *const c_void {
        std::ptr::null()
    }
}

impl Drop for DynamicLib {
    fn drop(&mut self) {
        #[cfg(windows)]
        if !self.module.is_null() {
            unsafe {
                FreeLibrary(self.module);
            }
            self.module = std::ptr::null_mut();
        }
    }
}

pub struct HighResClock {
    freq_inv: f64,
    start: i64,
}

impl HighResClock {
    #[cfg(windows)]
    pub fn new() -> Self {
        let mut freq = 0i64;
        let mut start = 0i64;
        unsafe {
            QueryPerformanceFrequency(&mut freq);
            QueryPerformanceCounter(&mut start);
        }
        Self {
            freq_inv: if freq > 0 { 1.0 / (freq as f64) } else { 1e-6 },
            start,
        }
    }

    #[cfg(not(windows))]
    pub fn new() -> Self {
        Self { freq_inv: 1e-9, start: 0 }
    }

    #[cfg(windows)]
    pub fn now_seconds(&self) -> f64 {
        let mut now = 0i64;
        unsafe {
            QueryPerformanceCounter(&mut now);
        }
        (now - self.start) as f64 * self.freq_inv
    }

    #[cfg(not(windows))]
    pub fn now_seconds(&self) -> f64 {
        0.0
    }
}

pub struct InputState {
    pub keys_down: [bool; 256],
    pub keys_pressed: [bool; 256],
    pub typed_chars: Vec<char>,
    pub ctrl_down: bool,
    pub shift_down: bool,
    pub copy_pressed: bool,
    pub cut_pressed: bool,
    pub paste_pressed: bool,
    pub select_all_pressed: bool,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub left_down: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub right_down: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub wheel_delta: f32,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            keys_down: [false; 256],
            keys_pressed: [false; 256],
            typed_chars: Vec::new(),
            ctrl_down: false,
            shift_down: false,
            copy_pressed: false,
            cut_pressed: false,
            paste_pressed: false,
            select_all_pressed: false,
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            left_down: false,
            left_pressed: false,
            left_released: false,
            right_down: false,
            right_pressed: false,
            right_released: false,
            wheel_delta: 0.0,
        }
    }
}

impl InputState {
    pub fn begin_frame(&mut self) {
        self.keys_pressed.fill(false);
        self.typed_chars.clear();
        self.copy_pressed = false;
        self.cut_pressed = false;
        self.paste_pressed = false;
        self.select_all_pressed = false;
        self.mouse_dx = 0.0;
        self.mouse_dy = 0.0;
        self.left_pressed = false;
        self.left_released = false;
        self.right_pressed = false;
        self.right_released = false;
        self.wheel_delta = 0.0;
    }

    #[inline]
    pub fn is_key_down(&self, vk: usize) -> bool {
        vk < 256 && self.keys_down[vk]
    }

    #[inline]
    pub fn is_key_pressed(&self, vk: usize) -> bool {
        vk < 256 && self.keys_pressed[vk]
    }
}

#[cfg(windows)]
mod platform {
    use super::*;

    const CS_OWNDC: UINT = 0x0020;
    const WS_OVERLAPPED: DWORD = 0x0000_0000;
    const WS_CAPTION: DWORD = 0x00C0_0000;
    const WS_SYSMENU: DWORD = 0x0008_0000;
    const WS_THICKFRAME: DWORD = 0x0004_0000;
    const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
    const WS_MAXIMIZEBOX: DWORD = 0x0001_0000;
    const WS_VISIBLE: DWORD = 0x1000_0000;
    const WS_OVERLAPPEDWINDOW: DWORD =
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;

    const CW_USEDEFAULT: i32 = -2147483648i32;
    const GWLP_USERDATA: i32 = -21;
    const IDC_ARROW: *const u16 = 32512usize as *const u16;

    const WM_CREATE: UINT = 0x0001;
    const WM_NCCREATE: UINT = 0x0081;
    const WM_DESTROY: UINT = 0x0002;
    const WM_SIZE: UINT = 0x0005;
    const WM_ACTIVATE: UINT = 0x0006;
    const WM_SETFOCUS: UINT = 0x0007;
    const WM_KILLFOCUS: UINT = 0x0008;
    const WM_CLOSE: UINT = 0x0010;
    const WM_INPUT: UINT = 0x00FF;
    const WM_KEYDOWN: UINT = 0x0100;
    const WM_KEYUP: UINT = 0x0101;
    const WM_SYSKEYDOWN: UINT = 0x0104;
    const WM_SYSKEYUP: UINT = 0x0105;
    const WM_LBUTTONDOWN: UINT = 0x0201;
    const WM_LBUTTONUP: UINT = 0x0202;
    const WM_RBUTTONDOWN: UINT = 0x0204;
    const WM_RBUTTONUP: UINT = 0x0205;
    const WM_MOUSEWHEEL: UINT = 0x020A;
    const WM_DPICHANGED: UINT = 0x02E0;
    const SIZE_MINIMIZED: WPARAM = 1;
    const PM_REMOVE: UINT = 0x0001;

    const RID_INPUT: UINT = 0x1000_0003;
    const RIM_TYPEMOUSE: DWORD = 0;
    const MOUSE_MOVE_ABSOLUTE: USHORT = 0x0001;
    const HID_USAGE_PAGE_GENERIC: USHORT = 0x01;
    const HID_USAGE_GENERIC_MOUSE: USHORT = 0x02;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;

    const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

    #[repr(C)]
    struct WNDCLASSEXW {
        cbSize: UINT,
        style: UINT,
        lpfnWndProc: unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT,
        cbClsExtra: i32,
        cbWndExtra: i32,
        hInstance: HINSTANCE,
        hIcon: HICON,
        hCursor: HCURSOR,
        hbrBackground: HBRUSH,
        lpszMenuName: *const u16,
        lpszClassName: *const u16,
        hIconSm: HICON,
    }

    #[repr(C)]
    struct CREATESTRUCTW {
        lpCreateParams: *mut c_void,
        hInstance: HINSTANCE,
        hMenu: HMENU,
        hwndParent: HWND,
        cy: i32,
        cx: i32,
        y: i32,
        x: i32,
        style: LONG,
        lpszName: *const u16,
        lpszClass: *const u16,
        dwExStyle: DWORD,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    pub struct POINT {
        pub x: LONG,
        pub y: LONG,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    pub struct RECT {
        pub left: LONG,
        pub top: LONG,
        pub right: LONG,
        pub bottom: LONG,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: UINT,
        wParam: WPARAM,
        lParam: LPARAM,
        time: DWORD,
        pt: POINT,
    }

    #[repr(C)]
    struct RAWINPUTDEVICE {
        usUsagePage: USHORT,
        usUsage: USHORT,
        dwFlags: DWORD,
        hwndTarget: HWND,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct RAWINPUTHEADER {
        dwType: DWORD,
        dwSize: DWORD,
        hDevice: HANDLE,
        wParam: WPARAM,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct RAWMOUSE {
        usFlags: USHORT,
        _pad: u16,
        ulButtons: ULONG,
        ulRawButtons: ULONG,
        lLastX: LONG,
        lLastY: LONG,
        ulExtraInformation: ULONG,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct RAWINPUT_MOUSE {
        header: RAWINPUTHEADER,
        mouse: RAWMOUSE,
    }

    const CF_UNICODETEXT: UINT = 13;
    const GMEM_MOVEABLE: UINT = 0x0002;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn LoadLibraryA(lpLibFileName: *const u8) -> HMODULE;
        pub fn FreeLibrary(hLibModule: HMODULE) -> BOOL;
        pub fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const c_void;
        pub fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
        pub fn GetModuleHandleA(lpModuleName: *const u8) -> HMODULE;
        pub fn GetLastError() -> DWORD;
        pub fn QueryPerformanceCounter(lpPerformanceCount: *mut i64) -> BOOL;
        pub fn QueryPerformanceFrequency(lpFrequency: *mut i64) -> BOOL;
        fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HANDLE;
        fn GlobalLock(hMem: HANDLE) -> *mut c_void;
        fn GlobalUnlock(hMem: HANDLE) -> BOOL;
        fn GlobalFree(hMem: HANDLE) -> HANDLE;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
        fn UnregisterClassW(lpClassName: *const u16, hInstance: HINSTANCE) -> BOOL;
        fn CreateWindowExW(
            dwExStyle: DWORD,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: DWORD,
            X: i32,
            Y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: HWND,
            hMenu: HMENU,
            hInstance: HINSTANCE,
            lpParam: *mut c_void,
        ) -> HWND;
        fn DestroyWindow(hWnd: HWND) -> BOOL;
        fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
        fn PeekMessageW(
            lpMsg: *mut MSG,
            hWnd: HWND,
            wMsgFilterMin: UINT,
            wMsgFilterMax: UINT,
            wRemoveMsg: UINT,
        ) -> BOOL;
        fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
        fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
        fn PostQuitMessage(nExitCode: i32);
        fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
        fn AdjustWindowRectEx(lpRect: *mut RECT, dwStyle: DWORD, bMenu: BOOL, dwExStyle: DWORD) -> BOOL;
        fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
        fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
        fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> BOOL;
        fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
        fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
        fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
        fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
        fn ClipCursor(lpRect: *const RECT) -> BOOL;
        fn ShowCursor(bShow: BOOL) -> i32;
        fn SetCursorPos(X: i32, Y: i32) -> BOOL;
        fn GetKeyState(nVirtKey: i32) -> i16;
        fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
        fn CloseClipboard() -> BOOL;
        fn EmptyClipboard() -> BOOL;
        fn GetClipboardData(uFormat: UINT) -> HANDLE;
        fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
        fn GetSystemMetrics(nIndex: i32) -> i32;
        fn RegisterRawInputDevices(
            pRawInputDevices: *const RAWINPUTDEVICE,
            uiNumDevices: UINT,
            cbSize: UINT,
        ) -> BOOL;
        fn GetRawInputData(
            hRawInput: HRAWINPUT,
            uiCommand: UINT,
            pData: *mut c_void,
            pcbSize: *mut UINT,
            cbSizeHeader: UINT,
        ) -> UINT;
        fn SetProcessDPIAware() -> BOOL;
        fn SystemParametersInfoW(
            uiAction: UINT,
            uiParam: UINT,
            pvParam: *mut c_void,
            fWinIni: UINT,
        ) -> BOOL;
    }

    pub struct WindowState {
        pub input: InputState,
        pub width: u32,
        pub height: u32,
        pub resized: bool,
        pub minimized: bool,
        pub focused: bool,
        pub should_close: bool,
        pub cursor_captured: bool,
        pub last_abs_x: Option<i32>,
        pub last_abs_y: Option<i32>,
    }

    pub struct Window {
        pub hwnd: HWND,
        pub hinstance: HINSTANCE,
        class_name: Vec<u16>,
        pub state: Box<WindowState>,
    }

    impl Window {
        pub fn new(title: &str, client_w: u32, client_h: u32) -> Result<Self, String> {
            enable_dpi_awareness();

            let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
            let class_name = to_utf16_null("LightingEngineVoxelWindow");
            let title_w = to_utf16_null(title);

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
                style: CS_OWNDC,
                lpfnWndProc: wnd_proc,
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };

            if unsafe { RegisterClassExW(&wc) } == 0 {
                return Err(format!("RegisterClassExW failed: {}", unsafe { GetLastError() }));
            }

            let mut rect = RECT {
                left: 0,
                top: 0,
                right: client_w as LONG,
                bottom: client_h as LONG,
            };
            unsafe {
                AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0);
            }

            let mut win_w = rect.right - rect.left;
            let mut win_h = rect.bottom - rect.top;
            let mut pos_x = CW_USEDEFAULT;
            let mut pos_y = CW_USEDEFAULT;

            // Clamp outer frame cleanly inside desktop workarea so bottom HUD/hotbar never slips behind taskbar
            let mut work = RECT::default();
            if unsafe { SystemParametersInfoW(0x0030, 0, &mut work as *mut RECT as *mut c_void, 0) } != 0 {
                let work_w = (work.right - work.left).max(640);
                let work_h = (work.bottom - work.top).max(480);
                win_w = win_w.min((work_w - 24).max(640));
                win_h = win_h.min((work_h - 24).max(480));
                pos_x = work.left + (work_w - win_w) / 2;
                pos_y = work.top + (work_h - win_h) / 2;
            }

            let mut state = Box::new(WindowState {
                input: InputState::default(),
                width: client_w,
                height: client_h,
                resized: false,
                minimized: false,
                focused: true,
                should_close: false,
                cursor_captured: false,
                last_abs_x: None,
                last_abs_y: None,
            });

            let state_ptr: *mut WindowState = &mut *state;
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title_w.as_ptr(),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    pos_x,
                    pos_y,
                    win_w,
                    win_h,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinstance,
                    state_ptr as *mut c_void,
                )
            };

            if hwnd.is_null() {
                unsafe { UnregisterClassW(class_name.as_ptr(), hinstance) };
                return Err(format!("CreateWindowExW failed: {}", unsafe { GetLastError() }));
            }

            let rid = RAWINPUTDEVICE {
                usUsagePage: HID_USAGE_PAGE_GENERIC,
                usUsage: HID_USAGE_GENERIC_MOUSE,
                dwFlags: 0,
                hwndTarget: hwnd,
            };
            unsafe {
                RegisterRawInputDevices(
                    &rid,
                    1,
                    std::mem::size_of::<RAWINPUTDEVICE>() as UINT,
                );
            }

            let mut actual_rect = RECT::default();
            unsafe {
                GetClientRect(hwnd, &mut actual_rect);
            }
            state.width = (actual_rect.right - actual_rect.left).max(0) as u32;
            state.height = (actual_rect.bottom - actual_rect.top).max(0) as u32;

            Ok(Self {
                hwnd,
                hinstance,
                class_name,
                state,
            })
        }

        pub fn poll_events(&mut self) {
            self.state.input.begin_frame();
            self.state.resized = false;

            let mut msg = unsafe { std::mem::zeroed::<MSG>() };
            unsafe {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == 0x0012 {
                        // WM_QUIT
                        self.state.should_close = true;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            if self.state.cursor_captured && self.state.focused && !self.state.minimized {
                self.recenter_cursor_clip(self.state.resized);
            }
        }

        pub fn set_cursor_capture(&mut self, capture: bool) {
            if capture == self.state.cursor_captured {
                return;
            }
            self.state.cursor_captured = capture;
            self.state.last_abs_x = None;
            self.state.last_abs_y = None;
            unsafe {
                if capture {
                    ShowCursor(0);
                    self.recenter_cursor_clip(true);
                } else {
                    ClipCursor(std::ptr::null());
                    ShowCursor(1);
                }
            }
        }

        fn recenter_cursor_clip(&self, force: bool) {
            let mut rc = RECT::default();
            unsafe {
                if GetClientRect(self.hwnd, &mut rc) != 0 {
                    let mut tl = POINT { x: rc.left, y: rc.top };
                    let mut br = POINT { x: rc.right, y: rc.bottom };
                    ClientToScreen(self.hwnd, &mut tl);
                    ClientToScreen(self.hwnd, &mut br);
                    let cx = (tl.x + br.x) / 2;
                    let cy = (tl.y + br.y) / 2;
                    let mut pt = POINT::default();
                    let drifted = GetCursorPos(&mut pt) == 0
                        || (pt.x - cx).abs() > 48
                        || (pt.y - cy).abs() > 48;
                    if force || drifted {
                        let clip = RECT {
                            left: tl.x,
                            top: tl.y,
                            right: br.x,
                            bottom: br.y,
                        };
                        ClipCursor(&clip);
                        SetCursorPos(cx, cy);
                    }
                }
            }
        }

        pub fn set_title(&self, title: &str) {
            let wide = to_utf16_null(title);
            unsafe {
                SetWindowTextW(self.hwnd, wide.as_ptr());
            }
        }

        pub fn client_cursor_pos(&self) -> (f32, f32) {
            let mut pt = POINT::default();
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(self.hwnd, &mut pt);
            }
            (pt.x as f32, pt.y as f32)
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            self.set_cursor_capture(false);
            unsafe {
                if !self.hwnd.is_null() {
                    SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                    DestroyWindow(self.hwnd);
                    self.hwnd = std::ptr::null_mut();
                }
                UnregisterClassW(self.class_name.as_ptr(), self.hinstance);
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &mut *ptr;

        match msg {
            WM_CREATE => 0,
            WM_CLOSE => {
                state.should_close = true;
                0
            }
            WM_DESTROY => {
                state.should_close = true;
                PostQuitMessage(0);
                0
            }
            WM_SIZE => {
                let w = (lparam & 0xFFFF) as u32;
                let h = ((lparam >> 16) & 0xFFFF) as u32;
                if wparam == SIZE_MINIMIZED || w == 0 || h == 0 {
                    state.minimized = true;
                    state.width = 0;
                    state.height = 0;
                } else {
                    state.minimized = false;
                    if w != state.width || h != state.height {
                        state.width = w;
                        state.height = h;
                        state.resized = true;
                    }
                }
                0
            }
            WM_DPICHANGED => {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(0) as u32;
                let h = (rc.bottom - rc.top).max(0) as u32;
                if w > 0 && h > 0 {
                    state.width = w;
                    state.height = h;
                    state.resized = true;
                }
                0
            }
            WM_ACTIVATE => {
                let active = (wparam & 0xFFFF) != 0;
                state.focused = active;
                if !active {
                    state.input.keys_down.fill(false);
                    state.input.left_down = false;
                    state.input.right_down = false;
                    if state.cursor_captured {
                        state.cursor_captured = false;
                        ClipCursor(std::ptr::null());
                        ShowCursor(1);
                    }
                }
                0
            }
            WM_SETFOCUS => {
                state.focused = true;
                0
            }
            WM_KILLFOCUS => {
                state.focused = false;
                state.input.keys_down.fill(false);
                state.input.left_down = false;
                state.input.right_down = false;
                if state.cursor_captured {
                    state.cursor_captured = false;
                    ClipCursor(std::ptr::null());
                    ShowCursor(1);
                }
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let vk = wparam & 0xFF;
                let was_down = (lparam & (1 << 30)) != 0;
                let ctrl = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
                let shift = (GetKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
                state.input.ctrl_down = ctrl;
                state.input.shift_down = shift;
                state.input.keys_down[vk] = true;
                if ctrl {
                    match vk {
                        0x41 if !was_down => state.input.select_all_pressed = true,
                        0x43 if !was_down => state.input.copy_pressed = true,
                        0x56 => state.input.paste_pressed = true,
                        0x58 if !was_down => state.input.cut_pressed = true,
                        _ if !was_down => state.input.keys_pressed[vk] = true,
                        _ => {}
                    }
                } else if !was_down
                    || matches!(
                        vk,
                        VK_BACK | VK_LEFT | VK_RIGHT | VK_DELETE | VK_HOME | VK_END
                    )
                {
                    state.input.keys_pressed[vk] = true;
                }
                if msg == WM_SYSKEYDOWN && wparam == 0x73 {
                    // Allow Alt+F4
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }
                0
            }
            WM_KEYUP | WM_SYSKEYUP => {
                let vk = wparam & 0xFF;
                state.input.keys_down[vk] = false;
                state.input.ctrl_down = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
                state.input.shift_down = (GetKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
                0
            }
            0x0102 => {
                // WM_CHAR
                let code = (wparam & 0xFFFF) as u32;
                if code >= 0x20 && code != 0x7F {
                    if let Some(ch) = char::from_u32(code) {
                        state.input.typed_chars.push(ch);
                    }
                }
                0
            }
            WM_LBUTTONDOWN => {
                if !state.input.left_down {
                    state.input.left_pressed = true;
                }
                state.input.left_down = true;
                0
            }
            WM_LBUTTONUP => {
                state.input.left_down = false;
                state.input.left_released = true;
                0
            }
            WM_RBUTTONDOWN => {
                if !state.input.right_down {
                    state.input.right_pressed = true;
                }
                state.input.right_down = true;
                0
            }
            WM_RBUTTONUP => {
                state.input.right_down = false;
                state.input.right_released = true;
                0
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) as u16) as i16;
                state.input.wheel_delta += delta as f32 / 120.0;
                0
            }
            WM_INPUT => {
                let mut raw = RAWINPUT_MOUSE::default();
                let mut size = std::mem::size_of::<RAWINPUT_MOUSE>() as UINT;
                let copied = GetRawInputData(
                    lparam as HRAWINPUT,
                    RID_INPUT,
                    &mut raw as *mut RAWINPUT_MOUSE as *mut c_void,
                    &mut size,
                    std::mem::size_of::<RAWINPUTHEADER>() as UINT,
                );
                if copied != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE {
                    if (raw.mouse.usFlags & MOUSE_MOVE_ABSOLUTE) == 0 {
                        state.input.mouse_dx += raw.mouse.lLastX as f32;
                        state.input.mouse_dy += raw.mouse.lLastY as f32;
                    } else {
                        let sx = GetSystemMetrics(SM_CXSCREEN).max(1) as f32;
                        let sy = GetSystemMetrics(SM_CYSCREEN).max(1) as f32;
                        let px = (raw.mouse.lLastX as f32 / 65535.0 * sx) as i32;
                        let py = (raw.mouse.lLastY as f32 / 65535.0 * sy) as i32;
                        if let (Some(lx), Some(ly)) = (state.last_abs_x, state.last_abs_y) {
                            state.input.mouse_dx += (px - lx) as f32;
                            state.input.mouse_dy += (py - ly) as f32;
                        }
                        state.last_abs_x = Some(px);
                        state.last_abs_y = Some(py);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn enable_dpi_awareness() {
        unsafe {
            let user32 = GetModuleHandleA(b"user32.dll\0".as_ptr());
            if !user32.is_null() {
                let sym = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
                if !sym.is_null() {
                    let func: unsafe extern "system" fn(isize) -> BOOL = std::mem::transmute(sym);
                    if func(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != 0 {
                        return;
                    }
                }
            }
            SetProcessDPIAware();
        }
    }

    fn to_utf16_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn clipboard_get_text() -> Option<String> {
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            let out = if !handle.is_null() {
                let ptr = GlobalLock(handle) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while len < 16384 && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let s = String::from_utf16_lossy(slice);
                    GlobalUnlock(handle);
                    Some(s)
                } else {
                    None
                }
            } else {
                None
            };
            CloseClipboard();
            out
        }
    }

    pub fn clipboard_set_text(text: &str) -> bool {
        let utf16 = to_utf16_null(text);
        let bytes = utf16.len() * std::mem::size_of::<u16>();
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return false;
            }
            EmptyClipboard();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if hmem.is_null() {
                CloseClipboard();
                return false;
            }
            let dst = GlobalLock(hmem) as *mut u16;
            if dst.is_null() {
                GlobalFree(hmem);
                CloseClipboard();
                return false;
            }
            std::ptr::copy_nonoverlapping(utf16.as_ptr(), dst, utf16.len());
            GlobalUnlock(hmem);
            let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
            if !ok {
                GlobalFree(hmem);
            }
            CloseClipboard();
            ok
        }
    }
}

#[cfg(windows)]
pub use platform::*;

#[cfg(not(windows))]
static TEST_CLIPBOARD: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(not(windows))]
pub fn clipboard_get_text() -> Option<String> {
    TEST_CLIPBOARD.lock().ok().and_then(|g| g.clone())
}

#[cfg(not(windows))]
pub fn clipboard_set_text(text: &str) -> bool {
    if let Ok(mut g) = TEST_CLIPBOARD.lock() {
        *g = Some(text.to_string());
        true
    } else {
        false
    }
}

#[cfg(not(windows))]
pub struct WindowState {
    pub input: InputState,
    pub width: u32,
    pub height: u32,
    pub resized: bool,
    pub minimized: bool,
    pub focused: bool,
    pub should_close: bool,
    pub cursor_captured: bool,
}

#[cfg(not(windows))]
pub struct Window {
    pub hwnd: HWND,
    pub hinstance: HINSTANCE,
    pub state: WindowState,
}
