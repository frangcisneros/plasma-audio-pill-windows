use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[link(name = "user32")]
extern "system" {
    fn SetFocus(hwnd: HWND) -> HWND;
}

pub fn focus_window(hwnd: HWND) -> HWND { unsafe { SetFocus(hwnd) } }
pub fn foreground_window() -> HWND { unsafe { GetForegroundWindow() } }
pub fn set_foreground(hwnd: HWND) { unsafe { let _ = SetForegroundWindow(hwnd); } }

pub const WM_APP: u32 = 0x8000;
pub const WM_APP_TRAY: u32 = WM_APP + 1;
pub const WM_APP_MEDIA: u32 = WM_APP + 2;
pub const WM_APP_KEY: u32 = WM_APP + 3;
pub const WM_APP_SESSION: u32 = WM_APP + 4;
pub const WM_APP_REFRESH: u32 = WM_APP + 5;

pub const TIMER_ANIM: usize = 1;
pub const TIMER_HIDE: usize = 2;
pub const TIMER_SEEK: usize = 3;
pub const TIMER_NEXTUP: usize = 4;
pub const TIMER_VOLUME_HIDE: usize = 5;
pub const TIMER_SAVE: usize = 6;
pub const TIMER_TASKBAR: usize = 7;
pub const TIMER_SCROLL: usize = 8;

pub fn invalidate(h: HWND) { unsafe { let _ = InvalidateRect(Some(h), None, false); } }

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

pub fn init_process() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn make_class(name: &str, wndproc: WNDPROC) -> Result<()> {
    let wname = wide(name);
    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None)?.into() };
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: wndproc,
        cbClsExtra: 0, cbWndExtra: 0,
        hInstance: hinst,
        hIcon: unsafe { load_app_icon().unwrap_or_default() },
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        hbrBackground: HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PCWSTR(wname.as_ptr()),
    };
    unsafe {
        if RegisterClassW(&wc) == 0 {
            let err = GetLastError();
            if err != ERROR_CLASS_ALREADY_EXISTS { return Err(Error::from_win32()); }
        }
    }
    Ok(())
}

pub fn create_window(ex: u32, class: &str, title: &str, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Option<HWND>, id: usize) -> Result<HWND> {
    let wc = wide(class); let wt = wide(title);
    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None)?.into() };
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(ex), PCWSTR(wc.as_ptr()), PCWSTR(wt.as_ptr()),
            WINDOW_STYLE(style), x, y, w, h,
            parent, if parent.is_some() { Some(HMENU(id as *mut core::ffi::c_void)) } else { None }, Some(hinst), Some(id as *const core::ffi::c_void),
        )
    }
}

pub fn apply_acrylic(hwnd: HWND, dark: bool, opacity: u8) {
    #[repr(C)] struct AccentPolicy { state: i32, flags: i32, color: u32, anim: i32 }
    #[repr(C)] struct Data { attribute: i32, data: *mut core::ffi::c_void, size: usize }
    unsafe {
        let module = GetModuleHandleW(w!("user32.dll")).ok();
        let Some(module) = module else { return };
        let Some(proc) = GetProcAddress(module, s!("SetWindowCompositionAttribute")) else { return };
        let f: unsafe extern "system" fn(HWND, *mut Data) -> i32 = std::mem::transmute(proc);
        let base = if dark { 0x202020u32 } else { 0xF3F3F3u32 };
        // AccentPolicy::GradientColor is 0xAABBGGRR
        let b = (base >> 16) & 0xFF; let g = (base >> 8) & 0xFF; let r = base & 0xFF;
        let color = ((opacity as u32) << 24) | (b << 16) | (g << 8) | r;
        let mut policy = AccentPolicy { state: if opacity == 0 { 0 } else { 4 }, flags: 2, color: if opacity == 0 { 0 } else { color }, anim: 0 };
        let mut data = Data { attribute: 19, data: &mut policy as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
        let _ = f(hwnd, &mut data);
    }
}

pub fn begin_high_res_timer() {
    #[link(name = "winmm")]
    extern "system" { fn timeBeginPeriod(period: u32) -> u32; }
    unsafe { let _ = timeBeginPeriod(1); }
}

pub fn end_high_res_timer() {
    #[link(name = "winmm")]
    extern "system" { fn timeEndPeriod(period: u32) -> u32; }
    unsafe { let _ = timeEndPeriod(1); }
}

pub fn dwm_attr_int(hwnd: HWND, attr: u32, value: i32) {
    unsafe {
        let v = value;
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(attr as i32), &v as *const _ as *const core::ffi::c_void, 4);
    }
}

pub fn round_corners(hwnd: HWND, enabled: bool) {
    // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2, DWMWCP_DONOTROUND = 1
    dwm_attr_int(hwnd, 33, if enabled { 2 } else { 1 });
}

pub fn set_border_color_none(hwnd: HWND) {
    // DWMWA_BORDER_COLOR = 34, DWMWA_COLOR_NONE = 0xFFFFFFFE
    dwm_attr_int(hwnd, 34, 0xFFFFFFFEu32 as i32);
}

pub fn extend_frame_glass(hwnd: HWND) {
    #[repr(C)]
    struct Margins { left: i32, right: i32, top: i32, bottom: i32 }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmExtendFrameIntoClientArea(hwnd: HWND, margins: *const Margins) -> i32;
    }
    let m = Margins { left: -1, right: -1, top: -1, bottom: -1 };
    unsafe { let _ = DwmExtendFrameIntoClientArea(hwnd, &m); }
}

pub fn dark_frame(hwnd: HWND, dark: bool) {
    // DWMWA_USE_IMMERSIVE_DARK_MODE = 20
    dwm_attr_int(hwnd, 20, if dark { 1 } else { 0 });
}

pub fn is_light_theme() -> bool {
    unsafe {
        let mut val: u32 = 0; let mut size: u32 = 4;
        let r = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut val as *mut _ as *mut _), Some(&mut size));
        r.is_ok() && val != 0
    }
}

pub fn accent_color() -> (u8, u8, u8) {
    unsafe {
        let mut val: u32 = 0; let mut size: u32 = 4;
        let r = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"), RRF_RT_REG_DWORD, None, Some(&mut val as *mut _ as *mut _), Some(&mut size));
        if r.is_ok() && val != 0 {
            // stored as 0xAABBGGRR
            return (((val >> 0) & 0xFF) as u8, ((val >> 8) & 0xFF) as u8, ((val >> 16) & 0xFF) as u8);
        }
        let mut col: u32 = 0; let mut opaque = BOOL(0);
        if DwmGetColorizationColor(&mut col, &mut opaque).is_ok() && col != 0 {
            return (((col >> 16) & 0xFF) as u8, ((col >> 8) & 0xFF) as u8, (col & 0xFF) as u8);
        }
    }
    (0, 120, 212)
}

pub fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn cb(hmon: HMONITOR, _hdc: HDC, _rc: *mut RECT, lparam: LPARAM) -> BOOL {
        let v = &mut *(lparam.0 as *mut Vec<RECT>);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() { v.push(mi.rcWork); }
        BOOL(1)
    }
    let mut out: Vec<RECT> = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut out as *mut _ as isize)); }
    if out.is_empty() {
        let mut r = RECT::default();
        unsafe { let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut core::ffi::c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
        out.push(r);
    }
    out
}

pub fn work_area(index: i32) -> RECT {
    let m = monitors();
    let i = if index >= 0 && (index as usize) < m.len() { index as usize } else { 0 };
    m[i]
}

pub fn monitor_at_point(pt: POINT) -> RECT {
    unsafe {
        let hm = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(hm, &mut mi).as_bool() { mi.rcWork } else { work_area(0) }
    }
}

pub fn cursor_pos() -> POINT { unsafe { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); p } }

pub fn cursor_in(hwnd: HWND) -> bool {
    unsafe {
        let p = cursor_pos();
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() { return false; }
        p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
    }
}

pub fn client_point(hwnd: HWND, sx: i32, sy: i32) -> (f32, f32) {
    let mut p = POINT { x: sx, y: sy };
    unsafe { let _ = ScreenToClient(hwnd, &mut p); }
    (p.x as f32, p.y as f32)
}

pub fn fullscreen_active() -> bool {
    fullscreen_active_on(None)
}

pub fn fullscreen_active_on(target: Option<HWND>) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() { return false; }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() { return false; }
        let hm = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if let Some(t) = target {
            if MonitorFromWindow(t, MONITOR_DEFAULTTONEAREST) != hm {
                return false;
            }
        }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(hm, &mut mi).as_bool() { return false; }
        let m = mi.rcMonitor;
        let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        if !covers { return false; }
        let mut cls = [0u16; 128];
        let n = GetClassNameW(fg, &mut cls);
        let c = String::from_utf16_lossy(&cls[..n as usize]);
        !(c == "Progman" || c == "WorkerW" || c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" || c == "Windows.UI.Core.CoreWindow")
    }
}

pub fn load_app_icon() -> Option<HICON> {
    static ICON_BYTES: &[u8] = include_bytes!("../assets/FluentFlyout2.ico");
    let dir = std::env::var("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join("FluentFlyout");
    let path = dir.join("icon.ico");
    if !path.exists() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, ICON_BYTES);
    }
    let w = wide(&path.to_string_lossy());
    unsafe {
        let h = LoadImageW(None, PCWSTR(w.as_ptr()), IMAGE_ICON, 0, 0, LR_LOADFROMFILE | LR_DEFAULTCOLOR);
        match h { Ok(handle) if !handle.0.is_null() => Some(HICON(handle.0)), _ => None }
    }
}

pub fn set_startup(enabled: bool, name: &str) {
    unsafe {
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let Ok(exe) = std::env::current_exe() else { return };
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key, Some(0), KEY_SET_VALUE, &mut hkey) != ERROR_SUCCESS { return; }
        let name_w = wide(name);
        if enabled {
            let exe_s = wide(&format!("\"{}\"", exe.display()));
            let bytes = std::slice::from_raw_parts(exe_s.as_ptr() as *const u8, exe_s.len() * 2);
            let _ = RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), Some(0), REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }
}

pub fn open_url(url: &str) {
    let u = wide(url);
    unsafe { let _ = ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}

pub struct TrayIcon { pub hwnd: HWND, pub data: NOTIFYICONDATAW, pub added: bool, pub hicon: HICON }

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let hicon = unsafe { load_app_icon() }.unwrap_or_default();
        let mut data = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_APP_TRAY, hIcon: hicon, ..Default::default() };
        let tip: Vec<u16> = "FluentFlyout".encode_utf16().collect();
        for (i, c) in tip.iter().enumerate() { data.szTip[i] = *c; }
        Self { hwnd, data, added: false, hicon }
    }
    pub fn add(&mut self) {
        if self.added { return; }
        unsafe { if Shell_NotifyIconW(NIM_ADD, &self.data).as_bool() { self.added = true; } }
    }
    pub fn hide(&mut self) {
        if !self.added { return; }
        unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &self.data); }
        self.added = false;
    }
    pub fn show(&mut self) { self.add(); }
    pub fn recreate(&mut self) {
        self.added = false;
        unsafe { let _ = Shell_NotifyIconW(NIM_ADD, &self.data); self.added = true; }
    }
}
