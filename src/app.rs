use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::audio::{AudioManager, AudioSession, MasterInfo};
use crate::gfx::{Gfx, Surface};
use crate::i18n::I18n;
use crate::media::{self, MediaShared, MediaSnapshot};
use crate::settings::Settings;
use crate::win::{self, TrayIcon, *};

pub const WM_APP_SHOW_SETTINGS: u32 = crate::win::WM_APP + 6;
pub const WM_APP_SPOTLIGHT: u32 = crate::win::WM_APP + 7;
pub const T_ANIM: usize = 1;
pub const T_HIDE: usize = 2;
pub const T_SEEK: usize = 3;
pub const T_NEXTUP: usize = 4;
pub const T_VOLHIDE: usize = 5;
pub const T_SAVE: usize = 6;
pub const T_TASKBAR: usize = 7;
pub const T_SCROLL: usize = 8;
pub const T_LOCKHIDE: usize = 9;
pub const T_VOL_REFRESH: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum WinKind { App = 0, Media = 1, NextUp = 2, Lock = 3, Volume = 4, Taskbar = 5, Settings = 6, Spotlight = 7 }

impl WinKind {
    pub fn from_usize(n: usize) -> Self {
        match n { 1 => WinKind::Media, 2 => WinKind::NextUp, 3 => WinKind::Lock, 4 => WinKind::Volume, 5 => WinKind::Taskbar, 6 => WinKind::Settings, 7 => WinKind::Spotlight, _ => WinKind::App }
    }
    pub fn idx(self) -> usize { self as usize }
}

#[derive(Clone, Copy)]
pub struct AnimState { pub active: bool, pub closing: bool, pub start: i64, pub dur: f32, pub p: f32 }
impl Default for AnimState { fn default() -> Self { Self { active: false, closing: false, start: 0, dur: 0.0, p: 1.0 } } }

static APP_HWND: AtomicIsize = AtomicIsize::new(0);
static SUPPRESS_VOL: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_DIRTY: AtomicBool = AtomicBool::new(false);
thread_local! { static APP: RefCell<Option<App>> = RefCell::new(None); }

pub struct App {
    pub hwnds: [Option<HWND>; 8],
    pub surfs: [Option<Surface>; 8],
    pub gfx: Gfx,
    pub settings: Settings,
    pub i18n: I18n,
    pub dark: bool,
    pub accent: (u8, u8, u8),
    pub media: Arc<MediaShared>,
    pub audio: Option<AudioManager>,
    pub master: MasterInfo,
    pub tray: TrayIcon,
    pub hook: HHOOK,
    pub taskbar_created_msg: u32,
    pub start: Instant,
    pub anim: [AnimState; 8],
    pub anim_base_pos: [(i32, i32); 8],
    pub anim_hires: bool,
    pub shown: [bool; 8],
    pub media_idle: i32,
    pub last_media_key_ms: i64,
    pub next_title_seq: u64,
    pub next_title: String,
    pub self_triggered_click: i64,
    pub lock_text: String,
    pub lock_on: bool,
    pub lock_anim_p: f32,
    pub lock_anim_start: i64,
    pub lock_prev_on: bool,
    pub vol_expanded: bool,
    pub vol_hover_row: Option<usize>,
    pub vol_hover_mon: Option<usize>,
    pub sessions: Vec<AudioSession>,
    pub monitors: Vec<crate::brightness::MonitorBrightness>,
    pub vol_idle: i32,
    pub drag_seek: bool,
    pub drag_ratio: f32,
    pub drag_master: bool,
    pub drag_session: Option<usize>,
    pub drag_brightness: Option<usize>,
    pub last_media_snapshot: MediaSnapshot,
    pub taskbar_hover: bool,
    // settings window state
    pub settings_page: usize,
    pub settings_scroll: f32,
    pub settings_hits: Vec<crate::paint::Hit>,
    pub settings_query: String,
    pub settings_search_focus: bool,
    pub settings_slider: Option<crate::paint::SettingId>,
    pub settings_visible: bool,
    pub dirty: bool,
    pub taskbar_tasklist_ok: bool,
    pub prev_fg: isize,
    pub audio_peak: f32,
    pub taskbar_fast: bool,
    pub taskbar_tick: u32,
    pub visualizer: Option<crate::visualizer::Visualizer>,
    pub vis_bars: [f32; crate::visualizer::MAX_BANDS],
    pub vis_last_ms: i64,
    pub spotlight: crate::spotlight::SpotlightState,
}

impl App {
    pub fn new(hwnd_app: HWND) -> Self {
        let settings = Settings::load();
        if settings.startup { win::set_startup(true, "FluentFlyoutNative"); }
        let i18n = I18n::new(&settings.app_language);
        let dark = resolve_dark(&settings);
        let accent = win::accent_color();
        let gfx = Gfx::new().expect("Direct2D unavailable");
        let media = media::start(hwnd_app);
        let audio = AudioManager::new();
        let master = audio.as_ref().map(|a| a.master()).unwrap_or(MasterInfo { volume: 0.0, muted: false });
        let mut tray = TrayIcon::new(hwnd_app);
        if !settings.n_icon_hide { tray.add(); }
        let hook = install_hook();
        ensure_numlock_on();
        SUPPRESS_VOL.store(settings.volume_control_enabled, Ordering::Relaxed);
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let mut app = Self {
            hwnds: [Some(hwnd_app), None, None, None, None, None, None, None],
            surfs: [None, None, None, None, None, None, None, None],
            gfx, settings, i18n, dark, accent, media, audio, master, tray, hook, taskbar_created_msg,
            start: Instant::now(),
            anim: [AnimState::default(); 8], anim_base_pos: [(0, 0); 8], anim_hires: false, shown: [false; 8],
            media_idle: 0, last_media_key_ms: 0, next_title_seq: 0, next_title: String::new(), self_triggered_click: 0,
            lock_text: String::new(), lock_on: false, lock_anim_p: 1.0, lock_anim_start: 0, lock_prev_on: true,
            vol_expanded: false, vol_hover_row: None, vol_hover_mon: None, sessions: Vec::new(), monitors: Vec::new(), vol_idle: 0,
            drag_seek: false, drag_ratio: 0.0, drag_master: false, drag_session: None, drag_brightness: None,
            last_media_snapshot: MediaSnapshot::default(), taskbar_hover: false,
            settings_page: 0, settings_scroll: 0.0, settings_hits: Vec::new(), settings_query: String::new(),
            settings_search_focus: false, settings_slider: None, settings_visible: false, dirty: false, taskbar_tasklist_ok: false, prev_fg: 0, audio_peak: 0.0, taskbar_fast: false, taskbar_tick: 0,
            visualizer: None, vis_bars: [0.0; crate::visualizer::MAX_BANDS], vis_last_ms: 0,
            spotlight: crate::spotlight::SpotlightState::default(),
        };
        if app.settings.taskbar_widget_enabled { app.update_taskbar(); }
        app
    }

    pub fn now_ms(&self) -> i64 { self.start.elapsed().as_millis() as i64 }

    pub fn primary(&self) -> (u8, u8, u8) {
        if self.settings.use_album_art_as_accent_color {
            let snap = self.last_media_snapshot.clone();
            if snap.available && snap.thumb_key != 0 {
                // dominant is computed per surface at paint; fall back to system accent here
                let _ = snap;
            }
        }
        self.accent
    }

    pub fn set_dirty(&mut self) {
        self.dirty = true;
        unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_SAVE, 800, None); }
    }

    pub fn apply_visual_prefs(&mut self) {
        SUPPRESS_VOL.store(self.settings.volume_control_enabled, Ordering::Relaxed);
        self.dark = resolve_dark(&self.settings);
        self.accent = win::accent_color();
        let kinds = [WinKind::Media, WinKind::NextUp, WinKind::Lock, WinKind::Volume, WinKind::Settings, WinKind::Taskbar];
        for k in kinds {
            if let Some(h) = self.hwnds[k.idx()] {
                let (acrylic, opacity) = match k {
                    WinKind::Media => (self.settings.media_flyout_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
                    WinKind::NextUp => (self.settings.next_up_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
                    WinKind::Lock => (self.settings.lock_keys_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
                    WinKind::Volume => (self.settings.volume_mixer_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
                    WinKind::Settings => (true, 235),
                    WinKind::Taskbar => (true, if self.settings.taskbar_widget_background_blur { 170 } else { 255 }),
                    _ => (false, 0),
                };
                win::dark_frame(h, self.dark);
                if k == WinKind::Taskbar {
                    win::set_border_color_none(h);
                    win::round_corners(h, false);
                    win::extend_frame_glass(h);
                    win::apply_acrylic(h, self.dark, 0);
                } else {
                    win::apply_acrylic(h, self.dark, if acrylic { opacity } else { 0 });
                    win::round_corners(h, true);
                }
                invalidate(h);
            }
        }
    }

    fn ensure_popup(&mut self, kind: WinKind) -> HWND {
        let idx = kind.idx();
        if let Some(h) = self.hwnds[idx] { return h; }
        let (dark, acrylic, opacity) = (self.dark, match kind {
            WinKind::Media => self.settings.media_flyout_acrylic_window_enabled,
            WinKind::NextUp => self.settings.next_up_acrylic_window_enabled,
            WinKind::Lock => self.settings.lock_keys_acrylic_window_enabled,
            WinKind::Volume => self.settings.volume_mixer_acrylic_window_enabled,
            _ => false,
        }, self.settings.acrylic_blur_opacity.min(255) as u8);
        let ex = WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0 | if kind == WinKind::Taskbar { 0 } else { WS_EX_LAYERED.0 };
        let h = win::create_window(ex, "FluentFlyoutNativePopup", "", WS_POPUP.0, -32000, -32000, 320, 140, None, idx).unwrap_or_default();
        if h.0.is_null() { return h; }
        self.hwnds[idx] = Some(h);
        if kind != WinKind::Taskbar {
            unsafe { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); }
        }
        win::dark_frame(h, dark);
        win::round_corners(h, true);
        win::apply_acrylic(h, dark, if acrylic { opacity } else { 0 });
        h
    }

    pub fn invalidate_kind(&self, kind: WinKind) {
        if let Some(h) = self.hwnds[kind.idx()] { invalidate(h); }
    }

    pub fn slide_offset(&self, kind: WinKind) -> f32 {
        let a = self.anim[kind.idx()];
        if !a.active && a.p >= 1.0 { return 0.0; }
        let top = match kind {
            WinKind::Media | WinKind::NextUp => matches!(self.settings.position, 3 | 4 | 5),
            WinKind::Lock | WinKind::Volume => false,
            _ => false,
        };
        let dist = 10.0 * (1.0 - a.p);
        if top { -dist } else { dist }
    }

    pub fn anim_alpha(&self, kind: WinKind) -> f32 {
        let a = self.anim[kind.idx()];
        if a.active { a.p.clamp(0.0, 1.0) } else { 1.0 }
    }

    fn start_open_anim(&mut self, kind: WinKind) {
        let dur = self.anim_duration();
        let now = self.now_ms();
        let a = &mut self.anim[kind.idx()];
        a.closing = false; a.start = now; a.dur = dur; a.p = if dur <= 0.0 { 1.0 } else { 0.0 }; a.active = dur > 0.0;
        if a.active {
            if !self.anim_hires { win::begin_high_res_timer(); self.anim_hires = true; }
            unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_ANIM, 8, None); }
        }
        else { a.p = 1.0; }
    }

    fn start_close_anim(&mut self, kind: WinKind) {
        let a = self.anim[kind.idx()];
        if !self.shown[kind.idx()] || a.closing { return; }
        let dur = self.anim_duration();
        let now = self.now_ms();
        let a = &mut self.anim[kind.idx()];
        a.closing = true; a.start = now; a.dur = dur; a.active = dur > 0.0;
        if !a.active {
            a.p = 0.0;
            let h = self.hwnds[kind.idx()];
            self.hide_kind(kind, h);
        } else {
            a.p = 1.0;
            if !self.anim_hires { win::begin_high_res_timer(); self.anim_hires = true; }
            unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_ANIM, 8, None); }
        }
    }

    fn hide_kind(&mut self, kind: WinKind, hwnd: Option<HWND>) {
        let idx = kind.idx();
        if let Some(h) = hwnd { unsafe { let _ = ShowWindow(h, SW_HIDE); } }
        self.shown[idx] = false;
        self.anim[idx] = AnimState::default();
        // Release the render target while hidden: each Direct2D target keeps a software
        // device and back buffer alive, which otherwise adds several MB at idle.
        self.surfs[idx] = None;
        let app = self.hwnds[0].unwrap();
        unsafe {
            match kind {
                WinKind::Media => { let _ = KillTimer(Some(app), T_HIDE); let _ = KillTimer(Some(app), T_SEEK); }
                WinKind::Volume => {
                    self.vol_hover_row = None;
                    self.vol_hover_mon = None;
                    self.drag_brightness = None;
                    self.monitors.clear();
                    let _ = KillTimer(Some(app), T_VOLHIDE);
                }
                WinKind::NextUp => { let _ = KillTimer(Some(app), T_NEXTUP); }
                WinKind::Lock => { let _ = KillTimer(Some(app), T_LOCKHIDE); }
                _ => {}
            }
        }
        if kind == WinKind::Media || kind == WinKind::Volume {
            self.invalidate_kind(WinKind::Taskbar);
        }
    }

    pub fn anim_duration(&self) -> f32 {
        match self.settings.flyout_animation_speed { 0 => 0.0, 1 => 150.0, 2 => 300.0, 3 => 450.0, 4 => 600.0, _ => 900.0 }
    }

    fn ease_out(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self.settings.flyout_animation_easing_style {
            0 => x,
            1 => (x * std::f32::consts::FRAC_PI_2).sin(),
            2 => 1.0 - (1.0 - x).powi(2),
            _ => 1.0 - (1.0 - x).powi(3),
        }
    }

    pub fn final_position(&self, w: f32, h: f32, pos: i32, monitor: i32, reserve_osd: bool) -> (i32, i32) {
        let wa = win::work_area(monitor);
        let ww = wa.right - wa.left; let wh = wa.bottom - wa.top;
        let left = match pos {
            0 | 3 => wa.left as f32 + 16.0,
            2 | 5 => wa.left as f32 + ww as f32 - w - 16.0,
            _ => wa.left as f32 + ww as f32 / 2.0 - w / 2.0,
        };
        let bottom_margin = if !reserve_osd { 16.0 } else if self.settings.volume_control_enabled && self.settings.volume_control_above_media_flyout { 16.0 } else { 80.0 };
        let top = match pos {
            0 | 2 => wa.top as f32 + wh as f32 - h - 16.0,
            1 => wa.top as f32 + wh as f32 - h - bottom_margin,
            _ => wa.top as f32 + 16.0,
        };
        (left.round() as i32, top.round() as i32)
    }

    pub fn position_lock(&mut self, w: f32, h: f32) -> (i32, i32) {
        let monitor = match self.settings.lock_keys_monitor_preference {
            1 => {
                let fg = unsafe { GetForegroundWindow() };
                if !fg.0.is_null() {
                    let p = unsafe { GetWindowRect(fg, &mut RECT::default()).ok().map(|_| win::cursor_pos()) }.unwrap_or_else(win::cursor_pos);
                    win::monitor_at_point(p)
                } else { win::monitor_at_point(win::cursor_pos()) }
            }
            2 => win::monitor_at_point(win::cursor_pos()),
            _ => return self.lock_specific_position(w, h),
        };
        // convert the selected work rect into position inside the same final_position math
        let idx = win::monitors().iter().position(|r| *r == monitor).unwrap_or(0) as i32;
        let pos = if self.settings.lock_keys_position == 0 { 1 } else { self.settings.lock_keys_position - 1 };
        self.final_position(w, h, pos, idx, false)
    }

    fn lock_specific_position(&self, w: f32, h: f32) -> (i32, i32) {
        let pos = if self.settings.lock_keys_position == 0 { 1 } else { self.settings.lock_keys_position - 1 };
        self.final_position(w, h, pos, self.settings.flyout_selected_monitor, false)
    }

    pub fn session_allowed(&self, s: &MediaSnapshot) -> bool {
        if !s.available { return false; }
        if !self.settings.app_filtering_enabled { return true; }
        let list = if self.settings.app_filtering_mode == 0 { &self.settings.allowed_apps } else { &self.settings.blocked_apps };
        let low_id = s.app_id.to_lowercase(); let low_name = s.app_name.to_lowercase();
        let matched = list.iter().any(|e| {
            let e = e.trim().to_lowercase();
            if e.is_empty() { return false; }
            low_id == e || low_id.contains(&e) || low_name == e || low_name.contains(&e)
        });
        if self.settings.app_filtering_mode == 0 { matched } else { !matched }
    }

    pub fn media_snapshot(&self) -> MediaSnapshot { self.last_media_snapshot.clone() }

    // ---------- show flyouts ----------

    pub fn show_media_flyout(&mut self, toggle: bool, force: bool, with_volume: bool) {
        let snap = media::current(&self.media);
        if !self.session_allowed(&snap) || (!force && !self.settings.media_flyout_enabled) { return; }
        if self.settings.disable_if_fullscreen && win::fullscreen_active() { return; }
        let idx = WinKind::Media.idx();
        if toggle && self.shown[idx] && !self.anim[idx].closing {
            self.start_close_anim(WinKind::Media);
            if with_volume && self.settings.volume_control_enabled { self.start_close_anim(WinKind::Volume); }
            return;
        }
        self.last_media_snapshot = snap;
        let hwnd = self.ensure_popup(WinKind::Media);
        if hwnd.0.is_null() { return; }
        self.apply_visual_prefs_kind(WinKind::Media);
        let l = self.media_layout();
        let (x, y) = self.final_position(l.w, l.h, self.settings.position, self.settings.flyout_selected_monitor, true);
        self.anim_base_pos[idx] = (x, y);
        let starting = !self.shown[idx] && self.anim_duration() > 0.0;
        if starting { unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA); } }
        unsafe { let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, l.w as i32, l.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        self.shown[idx] = true;
        self.invalidate_kind(WinKind::Media);
        unsafe { let _ = UpdateWindow(hwnd); }
        if !self.anim[idx].active { self.start_open_anim(WinKind::Media); } else { self.anim[idx].closing = false; }
        self.media_idle = 0;
        let app = self.hwnds[0].unwrap();
        unsafe {
            if !self.settings.media_flyout_always_display { let _ = SetTimer(Some(app), T_HIDE, 100, None); } else { let _ = KillTimer(Some(app), T_HIDE); }
            let _ = SetTimer(Some(app), T_SEEK, 250, None);
        }
        if self.settings.next_up_enabled { self.hide_next_up(); }
        self.invalidate_kind(WinKind::Media);
        if with_volume && self.settings.volume_control_enabled { self.show_volume_flyout(); }
        if self.settings.taskbar_widget_enabled { self.update_taskbar(); }
    }

    fn apply_visual_prefs_kind(&mut self, kind: WinKind) {
        let Some(h) = self.hwnds[kind.idx()] else { return; };
        let (acrylic, opacity) = match kind {
            WinKind::Media => (self.settings.media_flyout_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
            WinKind::NextUp => (self.settings.next_up_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
            WinKind::Lock => (self.settings.lock_keys_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
            WinKind::Volume => (self.settings.volume_mixer_acrylic_window_enabled, self.settings.acrylic_blur_opacity.min(255) as u8),
            _ => (false, 0),
        };
        win::dark_frame(h, self.dark);
        win::apply_acrylic(h, self.dark, if acrylic { opacity } else { 0 });
    }

    fn try_show_media_debounced(&mut self) -> bool {
        let now = self.now_ms();
        if now - self.last_media_key_ms < 500 { return false; }
        self.last_media_key_ms = now;
        self.show_media_flyout(false, false, false);
        true
    }

    pub fn hide_next_up(&mut self) {
        let idx = WinKind::NextUp.idx();
        if self.shown[idx] { self.start_close_anim(WinKind::NextUp); }
        self.next_title_seq = self.last_media_snapshot.title_seq;
    }

    pub fn show_next_up(&mut self, title: &str, artist: &str) {
        let idx = WinKind::NextUp.idx();
        let hwnd = self.ensure_popup(WinKind::NextUp);
        if hwnd.0.is_null() { return; }
        self.apply_visual_prefs_kind(WinKind::NextUp);
        let (w, h) = self.next_up_size(title, artist);
        let (x, y) = self.final_position(w, h, self.settings.position, self.settings.flyout_selected_monitor, false);
        self.anim_base_pos[idx] = (x, y);
        let starting = !self.shown[idx] && self.anim_duration() > 0.0;
        if starting { unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA); } }
        unsafe { let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w as i32, h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        self.shown[idx] = true;
        self.invalidate_kind(WinKind::NextUp);
        unsafe { let _ = UpdateWindow(hwnd); }
        if !self.anim[idx].active { self.start_open_anim(WinKind::NextUp); } else { self.anim[idx].closing = false; }
        self.shown[idx] = true;
        let dur = self.settings.next_up_duration.max(300) as u32;
        unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_NEXTUP, dur, None); }
        self.invalidate_kind(WinKind::NextUp);
    }

    pub fn show_lock_flyout(&mut self, key_name: &str, is_on: bool, insert: bool) {
        if self.settings.disable_if_fullscreen && win::fullscreen_active() { return; }
        let text = if insert { self.i18n.t("LockWindow_InsertPressed") } else {
            let suffix = if is_on { self.i18n.t("LockWindow_LockOn") } else { self.i18n.t("LockWindow_LockOff") };
            format!("{} {}", key_name, suffix)
        };
        self.lock_text = text;
        let idx = WinKind::Lock.idx();
        let hwnd = self.ensure_popup(WinKind::Lock);
        if hwnd.0.is_null() { return; }
        self.apply_visual_prefs_kind(WinKind::Lock);
        let (w, h) = self.lock_metrics();
        let (x, y) = self.position_lock_tracked(w, h);
        self.lock_text = self.lock_text_for_draw();
        if !self.shown[idx] {
            self.lock_anim_p = 0.0; self.lock_anim_start = self.now_ms();
        } else if self.lock_prev_on != is_on { self.lock_anim_p = 0.0; self.lock_anim_start = self.now_ms(); }
        self.lock_on = is_on; self.lock_prev_on = is_on;
        self.anim_base_pos[idx] = (x, y);
        if !self.shown[idx] && self.anim_duration() > 0.0 {
            unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA); }
        }
        unsafe { let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w as i32, h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        let was_shown = self.shown[idx];
        self.shown[idx] = true;
        self.invalidate_kind(WinKind::Lock);
        unsafe { let _ = UpdateWindow(hwnd); }
        if !was_shown { self.start_open_anim(WinKind::Lock); }
        else {
            self.anim[idx].closing = false;
            if self.settings.lock_keys_animated {
                self.lock_anim_start = self.now_ms();
                unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_ANIM, 10, None); }
            }
        }
        self.shown[idx] = true;
        let dur = self.settings.lock_keys_duration.max(300) as u32;
        unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_LOCKHIDE, dur, None); }
        self.invalidate_kind(WinKind::Lock);
    }

    fn lock_text_for_draw(&self) -> String {
        let _ = &self.lock_text;
        self.lock_text.clone()
    }

    fn position_lock_tracked(&mut self, w: f32, h: f32) -> (i32, i32) {
        self.position_lock(w, h)
    }

    pub fn show_volume_flyout(&mut self) {
        if !self.settings.volume_control_enabled { return; }
        if self.settings.disable_if_fullscreen && win::fullscreen_active() { return; }
        self.sync_master();
        let idx = WinKind::Volume.idx();
        let hwnd = self.ensure_popup(WinKind::Volume);
        if hwnd.0.is_null() { return; }
        self.apply_visual_prefs_kind(WinKind::Volume);
        if self.vol_expanded && self.settings.volume_mixer_enabled {
            self.sessions = self.audio.as_ref().map(|a| a.sessions()).unwrap_or_default();
            self.monitors = crate::brightness::enumerate(&self.settings.monitor_names);
        }
        let (w, h) = self.volume_size();
        let (x, y) = self.volume_position(w, h);
        self.anim_base_pos[idx] = (x, y);
        if !self.shown[idx] && self.anim_duration() > 0.0 {
            unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA); }
        }
        unsafe { let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w as i32, h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        let was_shown = self.shown[idx];
        self.shown[idx] = true;
        self.invalidate_kind(WinKind::Volume);
        unsafe { let _ = UpdateWindow(hwnd); }
        if !was_shown { self.start_open_anim(WinKind::Volume); } else { self.anim[idx].closing = false; }
        self.shown[idx] = true;
        self.vol_idle = 0;
        let dur = self.settings.volume_control_duration.max(300) as u32;
        let app = self.hwnds[0].unwrap();
        unsafe { let _ = KillTimer(Some(app), T_VOLHIDE); let _ = SetTimer(Some(app), T_VOLHIDE, dur, None); }
        self.invalidate_kind(WinKind::Volume);
    }

    pub fn sync_master(&mut self) {
        if let Some(a) = &self.audio { self.master = a.master(); }
    }

    pub fn volume_size(&mut self) -> (f32, f32) {
        let w = 240.0;
        if self.vol_expanded && self.settings.volume_mixer_enabled {
            let rows = self.sessions.len().min(5) as f32;
            let base = if !self.sessions.is_empty() { 98.0 + rows * 36.0 } else { 98.0 + 20.0 };
            let mon_n = self.monitors.len().min(4) as f32;
            let bright_h = if mon_n > 0.0 { 36.0 + mon_n * 36.0 + 6.0 } else { 0.0 };
            (w, base + bright_h)
        } else { (w, 50.0) }
    }

    pub fn volume_position(&self, w: f32, h: f32) -> (i32, i32) {
        if self.settings.volume_control_above_media_flyout && self.shown[WinKind::Media.idx()] {
            if let Some(mh) = self.hwnds[WinKind::Media.idx()] {
                let mut r = RECT::default();
                if unsafe { GetWindowRect(mh, &mut r) }.is_ok() {
                    let x = ((r.left + r.right) as f32 / 2.0 - w / 2.0).round() as i32;
                    let y = r.top - h.round() as i32 - 8;
                    return (x.max(0), y.max(0));
                }
            }
        }
        let wa = win::work_area(self.settings.flyout_selected_monitor);
        let x = (wa.left + wa.right) as f32 / 2.0 - w / 2.0;
        let y = wa.bottom as f32 - h - 16.0;
        (x.round() as i32, y.round() as i32)
    }

    pub fn reposition_volume(&mut self) {
        if let Some(vh) = self.hwnds[WinKind::Volume.idx()] {
            if self.shown[WinKind::Volume.idx()] {
                let (w, h) = self.volume_size();
                let (x, y) = self.volume_position(w, h);
                unsafe { let _ = SetWindowPos(vh, Some(HWND_TOPMOST), x, y, w as i32, h as i32, SWP_NOACTIVATE); }
                self.invalidate_kind(WinKind::Volume);
            }
        }
    }

    // ---------- taskbar widget ----------

    pub fn update_taskbar(&mut self) {
        let app = self.hwnds[0].unwrap();
        if !self.settings.taskbar_widget_enabled {
            unsafe { let _ = KillTimer(Some(app), T_TASKBAR); }
            if let Some(v) = &self.visualizer { v.set_active(false); }
            self.taskbar_fast = false;
            self.hide_taskbar();
            return;
        }
        if !self.settings.taskbar_visualizer_enabled {
            if let Some(v) = &self.visualizer { v.set_active(false); }
        }
        unsafe { let _ = SetTimer(Some(app), T_TASKBAR, if self.taskbar_fast { 10 } else { 500 }, None); }
        self.ensure_taskbar_window();
        self.layout_taskbar();
    }

    fn ensure_taskbar_window(&mut self) {
        let idx = WinKind::Taskbar.idx();
        let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
        if taskbar.0.is_null() {
            if let Some(h) = self.hwnds[idx] { unsafe { let _ = ShowWindow(h, SW_HIDE); } }
            return;
        }
        if self.hwnds[idx].is_none() {
            let h = self.ensure_popup(WinKind::Taskbar);
            if h.0.is_null() { return; }
            win::set_border_color_none(h);
            win::round_corners(h, false);
            win::extend_frame_glass(h);
            win::apply_acrylic(h, self.dark, 0);
            // Make Shell_TrayWnd the owner (not parent) so Win32 mathematically keeps
            // the widget strictly above the taskbar even when ^ / Start / tray is clicked.
            unsafe { let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, taskbar.0 as isize); }
        }
    }

    fn hide_taskbar(&mut self) {
        if let Some(h) = self.hwnds[WinKind::Taskbar.idx()] {
            unsafe { let _ = ShowWindow(h, SW_HIDE); }
        }
        self.surfs[WinKind::Taskbar.idx()] = None;
    }

    pub fn layout_taskbar(&mut self) {
        let idx = WinKind::Taskbar.idx();
        let Some(h) = self.hwnds[idx] else { return; };
        let taskbar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
        if taskbar.0.is_null() || !self.settings.taskbar_widget_enabled { return; }
        unsafe {
            if GetWindowLongPtrW(h, GWLP_HWNDPARENT) != taskbar.0 as isize {
                let _ = SetWindowLongPtrW(h, GWLP_HWNDPARENT, taskbar.0 as isize);
            }
        }
        let snap = media::current(&self.media);
        let allowed = self.session_allowed(&snap);
        let no_media = !allowed;
        let paused = allowed && !snap.playing;
        let fs = self.settings.disable_if_fullscreen && win::fullscreen_active_on(Some(taskbar));
        let hide = fs || (no_media && self.settings.taskbar_widget_hide_completely) || (paused && self.settings.taskbar_widget_auto_hide);
        if hide {
            if self.shown[idx] {
                unsafe { let _ = ShowWindow(h, SW_HIDE); }
                self.shown[idx] = false;
            }
            return;
        }
        let (w, wh) = self.taskbar_size();
        let mut tr = RECT::default();
        if unsafe { GetWindowRect(taskbar, &mut tr) }.is_err() { return; }
        let tb_w = tr.right - tr.left; let tb_h = tr.bottom - tr.top;
        let mut x_screen = match self.settings.taskbar_widget_position {
            0 => tr.left + 20 + self.manual_padding(),
            1 => tr.left + (tb_w - w as i32) / 2 + self.manual_padding() / 2,
            _ => {
                let tray = unsafe { FindWindowExW(Some(taskbar), None, w!("TrayNotifyWnd"), None) }.unwrap_or_default();
                let mut base = tr.right - w as i32 - 12 - self.manual_padding();
                if !tray.0.is_null() {
                    let mut rr = RECT::default();
                    let pad = if self.settings.taskbar_widget_padding { 6 } else { 0 };
                    if unsafe { GetWindowRect(tray, &mut rr) }.is_ok() && rr.left > tr.left {
                        base = rr.left - w as i32 - pad - self.manual_padding();
                    }
                }
                base
            }
        };
        if x_screen < tr.left { x_screen = tr.left; }
        let y_screen = tr.top + (tb_h - wh as i32) / 2;
        let iw = w as i32;
        let ih = wh as i32;
        let mut cur = RECT::default();
        let moved = unsafe { GetWindowRect(h, &mut cur) }.is_err()
            || cur.left != x_screen || cur.top != y_screen
            || (cur.right - cur.left) != iw || (cur.bottom - cur.top) != ih
            || !self.shown[idx];
        if moved {
            unsafe {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), x_screen, y_screen, iw, ih, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        } else {
            // Keep the widget above Shell_TrayWnd whenever the taskbar raises itself.
            let mut above = false;
            let mut cur = unsafe { GetWindow(taskbar, GW_HWNDPREV) }.ok();
            let mut steps = 0;
            while let Some(w) = cur {
                if w.0.is_null() || steps >= 64 { break; }
                if w == h { above = true; break; }
                cur = unsafe { GetWindow(w, GW_HWNDPREV) }.ok();
                steps += 1;
            }
            if !above {
                unsafe {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
        }
        self.shown[idx] = true;
    }

    fn manual_padding(&self) -> i32 { self.settings.taskbar_widget_manual_padding.clamp(-200, 400) }

    pub fn taskbar_size(&mut self) -> (f32, f32) {
        let snap = media::current(&self.media);
        if !self.session_allowed(&snap) { return (40.0, 40.0); }
        if self.settings.taskbar_widget_fixed_width { return (if self.settings.taskbar_widget_controls_enabled { 320.0 } else { 220.0 }, 40.0); }
        let family = self.settings.font_family.split(',').next().unwrap_or("Segoe UI Variable Text").trim().to_string();
        let tw = self.gfx.measure(&snap.title, 12.5, 500, &family).max(self.gfx.measure(&snap.artist, 11.5, 400, &family));
        let text_w = (tw + 8.0).clamp(64.0, 185.0);
        let controls = if self.settings.taskbar_widget_controls_enabled { 96.0 } else { 0.0 };
        let vis = if self.settings.taskbar_visualizer_enabled { 62.0 } else { 0.0 };
        ((6.0 + 32.0 + 8.0 + text_w + controls + 8.0 + vis + 6.0).ceil(), 40.0)
    }

    pub fn taskbar_click_region(&mut self, px: f32, py: f32) -> Option<TaskbarHit> {
        let snap = media::current(&self.media);
        if !self.session_allowed(&snap) { return None; }
        let (w, _) = self.taskbar_size();
        let controls = self.settings.taskbar_widget_controls_enabled;
        let ctrl_w = if controls { 96.0 } else { 0.0 };
        let vis_w = if self.settings.taskbar_visualizer_enabled { 62.0 } else { 0.0 };
        let visualizer_left = self.settings.taskbar_visualizer_position == 0;
        let base_x = if visualizer_left { vis_w } else { 0.0 };
        if controls {
            let right_of_widget = w - vis_w;
            let cx = if self.settings.taskbar_widget_controls_position == 1 { right_of_widget - ctrl_w } else { base_x + 2.0 };
            if px >= cx && px < cx + ctrl_w {
                let slot = ((px - cx) / 32.0).floor() as i32;
                if slot == 0 { return Some(TaskbarHit::Prev); }
                if slot == 1 { return Some(TaskbarHit::Play); }
                if slot == 2 { return Some(TaskbarHit::Next); }
            }
        }
        if self.settings.taskbar_visualizer_enabled && self.settings.taskbar_visualizer_clickable {
            if (visualizer_left && px < vis_w) || (!visualizer_left && px > w - vis_w) { return Some(TaskbarHit::Visualizer); }
        }
        let _ = py;
        Some(TaskbarHit::Open)
    }

    // ---------- events ----------

    pub fn on_key(&mut self, vk: u32, msg: u32, mods: u32) {
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if vk == 0x56 { // V
            if is_down {
                let ctrl = (mods & 1) != 0;
                let alt = (mods & 2) != 0;
                if ctrl && alt && self.settings.volume_flyout_shortcut_enabled {
                    let snap = media::current(&self.media);
                    if self.session_allowed(&snap) { self.show_media_flyout(false, false, true); }
                    else { self.show_volume_flyout(); }
                }
            }
            return;
        }
        let media_keys = [VK_MEDIA_PLAY_PAUSE.0 as u32, VK_MEDIA_NEXT_TRACK.0 as u32, VK_MEDIA_PREV_TRACK.0 as u32, VK_MEDIA_STOP.0 as u32];
        let volume_keys = [VK_VOLUME_MUTE.0 as u32, VK_VOLUME_DOWN.0 as u32, VK_VOLUME_UP.0 as u32];
        if is_down && self.settings.media_volume_flyout_keyboard_hook_enabled && (media_keys.contains(&vk) || volume_keys.contains(&vk)) {
            let is_vol = volume_keys.contains(&vk);
            if is_vol && self.settings.volume_control_enabled {
                if let Some(a) = &self.audio {
                    let mut info = a.master();
                    if vk == VK_VOLUME_MUTE.0 as u32 {
                        info.muted = !info.muted;
                        a.set_master_muted(info.muted);
                    } else {
                        let delta = if vk == VK_VOLUME_UP.0 as u32 { 0.02 } else { -0.02 };
                        info.volume = (info.volume + delta).clamp(0.0, 1.0);
                        if info.muted && delta > 0.0 {
                            info.muted = false;
                            a.set_master_muted(false);
                        }
                        a.set_master(info.volume);
                    }
                    self.master = info;
                }
            }
            let show_media = media_keys.contains(&vk) || !self.settings.media_flyout_volume_keys_excluded;
            if show_media { let _ = self.try_show_media_debounced(); }
            if is_vol && self.settings.volume_control_enabled {
                self.show_volume_flyout();
                unsafe { let _ = SetTimer(Some(self.hwnds[0].unwrap()), T_VOL_REFRESH, 60, None); }
            }
        }
        if is_up && self.settings.lock_keys_enabled {
            if self.settings.disable_if_fullscreen && win::fullscreen_active() { return; }
            let caps_on = unsafe { GetKeyState(0x14) & 1 != 0 };
            let num_on = unsafe { GetKeyState(0x90) & 1 != 0 };
            let scroll_on = unsafe { GetKeyState(0x91) & 1 != 0 };
            match vk {
                0x14 if self.settings.lock_keys_caps_enabled => { let n = self.i18n.t("LockWindow_CapsLock"); self.show_lock_flyout(&n, caps_on, false); }
                0x90 if self.settings.lock_keys_num_enabled => { let n = self.i18n.t("LockWindow_NumLock"); self.show_lock_flyout(&n, num_on, false); }
                0x91 if self.settings.lock_keys_scroll_enabled => { let n = self.i18n.t("LockWindow_ScrollLock"); self.show_lock_flyout(&n, scroll_on, false); }
                0x2D if self.settings.lock_keys_insert_enabled => { self.show_lock_flyout("", true, true); }
                _ => {}
            }
        }
    }

    pub fn on_media_message(&mut self, kind: usize) {
        let snap = media::current(&self.media);
        let prev = self.last_media_snapshot.clone();
        let allowed = self.session_allowed(&snap);
        let prev_allowed = self.session_allowed(&prev);
        let title_changed = snap.title_seq != prev.title_seq || snap.available != prev.available;
        self.last_media_snapshot = snap.clone();

        let cur_allowed = allowed;
        if cur_allowed {
            // next up: when a new track starts while the main flyout is hidden
            let next_idx = WinKind::NextUp.idx();
            let media_idx = WinKind::Media.idx();
            if self.settings.next_up_enabled && snap.playing && snap.thumb_key != 0 && !self.shown[media_idx] && (self.next_title_seq != snap.title_seq || self.shown[next_idx]) && snap.title != self.next_title && title_changed && !(self.settings.disable_if_fullscreen && win::fullscreen_active()) {
                if self.shown[next_idx] {
                    self.anim[next_idx] = AnimState { active: false, closing: false, start: 0, dur: 0.0, p: 1.0 };
                }
                self.next_title_seq = snap.title_seq;
                self.next_title = snap.title.clone();
                self.show_next_up(&snap.title, &snap.artist);
            } else if self.shown[next_idx] && (title_changed || kind == 4) && !snap.playing {
                self.hide_next_up();
            }
            if self.settings.pause_other_sessions_enabled && title_changed && kind == 1 {
                // best-effort: focus follows the new active session in Windows already
            }
            if self.shown[media_idx] {
                let l = self.media_layout();
                if let Some(h) = self.hwnds[media_idx] {
                    let mut r = RECT::default();
                    if unsafe { GetWindowRect(h, &mut r) }.is_ok() {
                        if ((r.right - r.left) as f32 - l.w).abs() > 0.5 || ((r.bottom - r.top) as f32 - l.h).abs() > 0.5 {
                            let (x, y) = self.final_position(l.w, l.h, self.settings.position, self.settings.flyout_selected_monitor, true);
                            unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, l.w as i32, l.h as i32, SWP_NOACTIVATE); }
                        }
                    }
                }
                self.invalidate_kind(WinKind::Media);
            }
        } else if !cur_allowed && prev_allowed {
            // active app got filtered out or media closed
            if self.shown[WinKind::Media.idx()] { self.start_close_anim(WinKind::Media); }
            if self.shown[WinKind::NextUp.idx()] { self.start_close_anim(WinKind::NextUp); }
        }
        if self.settings.taskbar_widget_enabled {
            self.layout_taskbar();
            if kind != 3 { self.invalidate_kind(WinKind::Taskbar); } else { self.invalidate_kind(WinKind::Taskbar); }
        }
    }

    pub fn on_timer(&mut self, id: usize) {
        let now = self.now_ms();
        let app = self.hwnds[0].unwrap();
        match id {
            T_ANIM => {
                let mut more = false;
                let kinds = [WinKind::Media, WinKind::NextUp, WinKind::Lock, WinKind::Volume];
                for k in kinds {
                    let idx = k.idx();
                    let mut a = self.anim[idx];
                    if !a.active { continue; }
                    let t = if a.dur <= 0.0 { 1.0 } else { ((now - a.start) as f32 / a.dur).clamp(0.0, 1.0) };
                    let p = if a.closing { self.ease_out(1.0 - t) } else { self.ease_out(t) };
                    a.p = p;
                    if t >= 1.0 {
                        a.active = false;
                        self.anim[idx] = a;
                        if a.closing {
                            let h = self.hwnds[idx];
                            self.hide_kind(k, h);
                        } else if let Some(h) = self.hwnds[idx] {
                            unsafe { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); }
                        }
                    } else {
                        self.anim[idx] = a;
                        more = true;
                        if let Some(h) = self.hwnds[idx] {
                            let alpha = (p.clamp(0.0, 1.0) * 255.0).round() as u8;
                            unsafe { let _ = SetLayeredWindowAttributes(h, COLORREF(0), alpha, LWA_ALPHA); }
                        }
                        if k == WinKind::Lock {
                            self.invalidate_kind(k);
                        }
                    }
                }
                if !more && self.shown[WinKind::Lock.idx()] && self.settings.lock_keys_animated && self.lock_anim_p < 1.0 {
                    self.invalidate_kind(WinKind::Lock);
                    more = true;
                }
                if !more {
                    unsafe { let _ = KillTimer(Some(app), T_ANIM); }
                    if self.anim_hires { win::end_high_res_timer(); self.anim_hires = false; }
                }
            }
            T_HIDE => {
                let idx = WinKind::Media.idx();
                if !self.shown[idx] || self.anim[idx].closing { unsafe { let _ = KillTimer(Some(app), T_HIDE); } return; }
                if self.settings.media_flyout_always_display { unsafe { let _ = KillTimer(Some(app), T_HIDE); } return; }
                let over_media = self.hwnds[idx].map(win::cursor_in).unwrap_or(false);
                let over_vol = self.settings.volume_control_enabled && self.settings.volume_control_above_media_flyout && self.shown[WinKind::Volume.idx()] && self.hwnds[WinKind::Volume.idx()].map(win::cursor_in).unwrap_or(false);
                if over_media || over_vol { self.media_idle = 0; }
                else {
                    self.media_idle += 100;
                    if self.media_idle >= self.settings.duration.max(0) {
                        self.start_close_anim(WinKind::Media);
                    }
                }
            }
            T_VOLHIDE => {
                let idx = WinKind::Volume.idx();
                if !self.shown[idx] || self.anim[idx].closing { unsafe { let _ = KillTimer(Some(app), T_VOLHIDE); } return; }
                let over = self.hwnds[idx].map(win::cursor_in).unwrap_or(false) || self.drag_master || self.drag_session.is_some();
                if over {
                    self.vol_idle = 0;
                    unsafe { let _ = KillTimer(Some(app), T_VOLHIDE); let _ = SetTimer(Some(app), T_VOLHIDE, self.settings.volume_control_duration.max(300) as u32, None); }
                    return;
                }
                self.start_close_anim(WinKind::Volume);
            }
            T_SEEK => {
                let idx = WinKind::Media.idx();
                if !self.shown[idx] { unsafe { let _ = KillTimer(Some(app), T_SEEK); } return; }
                let snap = self.last_media_snapshot.clone();
                if self.settings.seekbar_enabled && snap.available && snap.playing && !self.drag_seek {
                    if media::refresh_timeline_now(&self.media) {
                        self.last_media_snapshot = media::current(&self.media);
                        self.invalidate_kind(WinKind::Media);
                    }
                }
            }
            T_NEXTUP => {
                unsafe { let _ = KillTimer(Some(app), T_NEXTUP); }
                if self.shown[WinKind::NextUp.idx()] { self.start_close_anim(WinKind::NextUp); }
            }
            T_LOCKHIDE => {
                unsafe { let _ = KillTimer(Some(app), T_LOCKHIDE); }
                if self.shown[WinKind::Lock.idx()] { self.start_close_anim(WinKind::Lock); }
            }
            T_SAVE => {
                unsafe { let _ = KillTimer(Some(app), T_SAVE); }
                if self.dirty { self.dirty = false; self.settings.save(); }
            }
            T_TASKBAR => {
                if !self.settings.taskbar_widget_enabled {
                    unsafe { let _ = KillTimer(Some(app), T_TASKBAR); }
                    if let Some(v) = &self.visualizer { v.set_active(false); }
                    return;
                }
                let snap = media::current(&self.media);
                let fs_hide = self.settings.disable_if_fullscreen && {
                    let tb = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
                    !tb.0.is_null() && win::fullscreen_active_on(Some(tb))
                };
                if fs_hide {
                    if let Some(v) = &self.visualizer { v.set_active(false); }
                    self.taskbar_fast = false;
                    unsafe { let _ = SetTimer(Some(app), T_TASKBAR, 500, None); }
                    self.layout_taskbar();
                    return;
                }
                let vis_wanted = self.settings.taskbar_visualizer_enabled && snap.available && snap.playing;
                if vis_wanted {
                    if self.visualizer.is_none() {
                        self.visualizer = Some(crate::visualizer::Visualizer::start());
                    }
                    if let Some(v) = &self.visualizer { v.set_active(true); }
                } else if let Some(v) = &self.visualizer {
                    v.set_active(false);
                }
                let dt = ((now - self.vis_last_ms) as f32 / 1000.0).clamp(0.004, 0.08);
                self.vis_last_ms = now;
                let mut any_bar = false;
                if self.settings.taskbar_visualizer_enabled {
                    let bars = self.settings.taskbar_visualizer_bar_count.clamp(3, crate::visualizer::MAX_BANDS as i32) as usize;
                    let raw = if vis_wanted {
                        self.visualizer.as_ref().map(|v| v.bands()).unwrap_or([0.0; crate::visualizer::MAX_BANDS])
                    } else {
                        [0.0; crate::visualizer::MAX_BANDS]
                    };
                    let sens = match self.settings.taskbar_visualizer_audio_sensitivity { 1 => 0.72, 2 => 1.05, _ => 1.55 };
                    let peak_scale = match self.settings.taskbar_visualizer_audio_peak_level { 1 => 0.65, 2 => 0.85, 3 => 1.0, 4 => 1.2, _ => 1.4 };
                    let gain = sens * peak_scale;
                    let attack = 1.0 - (-dt * 28.0).exp();
                    let release = 1.0 - (-dt * 9.5).exp();
                    for i in 0..bars {
                        let start = i * crate::visualizer::MAX_BANDS / bars;
                        let end = ((i + 1) * crate::visualizer::MAX_BANDS / bars).max(start + 1).min(crate::visualizer::MAX_BANDS);
                        let mut target = 0.0f32;
                        for b in start..end {
                            if raw[b] > target { target = raw[b]; }
                        }
                        target = (target * gain).clamp(0.0, 1.0);
                        let cur = self.vis_bars[i];
                        let k = if target > cur { attack } else { release };
                        let next = cur + (target - cur) * k;
                        self.vis_bars[i] = if next < 0.004 { 0.0 } else { next };
                        if self.vis_bars[i] > 0.0 { any_bar = true; }
                    }
                    for i in bars..crate::visualizer::MAX_BANDS {
                        self.vis_bars[i] = 0.0;
                    }
                } else {
                    self.vis_bars = [0.0; crate::visualizer::MAX_BANDS];
                }
                let fast = vis_wanted || any_bar;
                if fast != self.taskbar_fast {
                    self.taskbar_fast = fast;
                    unsafe { let _ = SetTimer(Some(app), T_TASKBAR, if fast { 10 } else { 500 }, None); }
                    self.taskbar_tick = 0;
                }
                self.taskbar_tick = self.taskbar_tick.wrapping_add(1);
                if fast && self.taskbar_tick % 48 != 0 {
                    self.invalidate_kind(WinKind::Taskbar);
                    return;
                }
                if snap.available && snap.playing && (self.settings.taskbar_widget_seekbar_mode != 0 || self.settings.taskbar_visualizer_enabled) {
                    let _ = media::refresh_timeline_now(&self.media);
                    self.last_media_snapshot = media::current(&self.media);
                } else if snap.title_seq != self.last_media_snapshot.title_seq || snap.available != self.last_media_snapshot.available {
                    self.last_media_snapshot = snap;
                }
                self.ensure_taskbar_window();
                self.layout_taskbar();
                if self.taskbar_hover {
                    let inside = self.hwnds[WinKind::Taskbar.idx()].map(win::cursor_in).unwrap_or(false);
                    if !inside { self.taskbar_hover = false; }
                }
                if self.settings.taskbar_widget_enabled { self.invalidate_kind(WinKind::Taskbar); }
            }
            T_VOL_REFRESH => {
                unsafe { let _ = KillTimer(Some(app), T_VOL_REFRESH); }
                self.sync_master();
                if self.shown[WinKind::Volume.idx()] { self.invalidate_kind(WinKind::Volume); }
            }
            _ => {}
        }
    }

    pub fn on_tray(&mut self, lparam: LPARAM) {
        let ev = (lparam.0 as u32) & 0xFFFF;
        match ev {
            WM_LBUTTONUP => {
                if self.settings.n_icon_left_click == 0 { self.open_settings(); }
                else { self.show_media_flyout(true, true, false); }
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => self.show_tray_menu(),
            _ => {}
        }
    }

    fn show_tray_menu(&mut self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return; };
            let s: Vec<u16> = self.i18n.t("TrayIcon_SettingsOption").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(s.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let s: Vec<u16> = self.i18n.t("TrayIcon_GitHubRepositoryOption").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(s.as_ptr()));
            let s: Vec<u16> = self.i18n.t("TrayIcon_ViewLogsOption").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 3, PCWSTR(s.as_ptr()));
            let s: Vec<u16> = self.i18n.t("TrayIcon_ReportBugOption").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 4, PCWSTR(s.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let s: Vec<u16> = self.i18n.t("TrayIcon_QuitOption").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 5, PCWSTR(s.as_ptr()));
            let app = self.hwnds[0].unwrap();
            let _ = SetForegroundWindow(app);
            let p = win::cursor_pos();
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, Some(0), app, None);
            let _ = PostMessageW(Some(app), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            match cmd.0 {
                1 => self.open_settings(),
                2 => win::open_url("https://github.com/unchihugo/FluentFlyout"),
                3 => { let dir = crate::settings::config_dir(); let _ = std::fs::create_dir_all(&dir); win::open_url(&dir.to_string_lossy()); }
                4 => win::open_url("https://github.com/unchihugo/FluentFlyout/issues"),
                5 => { self.settings.save(); unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &self.tray.data); } unsafe { PostQuitMessage(0); } }
                _ => {}
            }
        }
    }

    pub fn hide_volume(&mut self) { self.start_close_anim(WinKind::Volume); }

    pub fn on_lbutton_down(&mut self, kind: WinKind, hwnd: HWND, x: f32, y: f32) {
        match kind {
            WinKind::Media => {
                let l = self.media_layout();
                if l.seek_visible && l.seek_hit.contains(x, y) {
                    self.drag_seek = true;
                    self.drag_ratio = ((x - l.seek_x) / l.seek_w).clamp(0.0, 1.0);
                    unsafe { SetCapture(hwnd); }
                    self.media_idle = 0;
                    self.invalidate_kind(WinKind::Media);
                } else {
                    self.media_idle = 0;
                }
            }
            WinKind::Volume => {
                let vl = self.volume_layout();
                if vl.master_slider.contains(x, y) {
                    self.drag_master = true;
                    let v = ((x - vl.master_slider.x) / vl.master_slider.w).clamp(0.0, 1.0);
                    self.master.volume = v;
                    if let Some(a) = &self.audio { a.set_master(v); }
                    unsafe { SetCapture(hwnd); }
                    self.invalidate_kind(WinKind::Volume);
                } else if vl.expanded {
                    let mut hit = false;
                    for (i, row) in vl.session_sliders.iter().enumerate() {
                        if row.contains(x, y) {
                            self.drag_session = Some(i);
                            let v = ((x - row.x) / row.w).clamp(0.0, 1.0);
                            if let Some(s) = self.sessions.get_mut(i) { s.volume = v; s.set_volume(v); }
                            unsafe { SetCapture(hwnd); }
                            self.invalidate_kind(WinKind::Volume);
                            hit = true;
                            break;
                        }
                    }
                    if !hit {
                        for (i, row) in vl.brightness_sliders.iter().enumerate() {
                            if row.contains(x, y) {
                                self.drag_brightness = Some(i);
                                let v = ((x - row.x) / row.w).clamp(0.0, 1.0);
                                if let Some(m) = self.monitors.get_mut(i) { m.set_ratio(v); }
                                unsafe { SetCapture(hwnd); }
                                self.invalidate_kind(WinKind::Volume);
                                break;
                            }
                        }
                    }
                }
                self.vol_idle = 0;
            }
            WinKind::Taskbar => {
                let hit = self.taskbar_click_region(x, y);
                match hit {
                    Some(TaskbarHit::Prev) => media::skip_prev(&self.media),
                    Some(TaskbarHit::Play) => media::toggle_play_pause(&self.media),
                    Some(TaskbarHit::Next) => media::skip_next(&self.media),
                    Some(TaskbarHit::Visualizer) => { self.open_settings_page(4); }
                    Some(TaskbarHit::Open) => {
                        let now = self.now_ms();
                        if now - self.self_triggered_click > 200 {
                            self.self_triggered_click = now;
                            let toggle = self.settings.taskbar_widget_enabled;
                            self.show_media_flyout(toggle, true, false);
                        }
                    }
                    None => {}
                }
            }
            WinKind::Settings => self.settings_mouse_down(x, y),
            WinKind::Spotlight => {
                let top = crate::spotlight::SPOT_INPUT_H + 8.0;
                if y >= top {
                    let idx = ((y - top) / crate::spotlight::SPOT_ROW_H).floor() as usize;
                    if self.spotlight.launch_index(idx) { self.hide_spotlight(); }
                }
            }
            _ => {}
        }
    }

    pub fn on_lbutton_up(&mut self, kind: WinKind, hwnd: HWND, x: f32, y: f32) {
        match kind {
            WinKind::Media => {
                if self.drag_seek {
                    self.drag_seek = false;
                    unsafe { let _ = ReleaseCapture(); }
                    let snap = self.last_media_snapshot.clone();
                    if snap.dur_ms > 0 { media::seek_ms(&self.media, (self.drag_ratio as f64 * snap.dur_ms as f64) as i64); }
                    self.invalidate_kind(WinKind::Media);
                    self.media_idle = 0;
                    return;
                }
                let l = self.media_layout();
                if l.close_btn.map(|r| r.contains(x, y)).unwrap_or(false) { self.start_close_anim(WinKind::Media); return; }
                if l.back.contains(x, y) { media::skip_prev(&self.media); }
                else if l.play.contains(x, y) { media::toggle_play_pause(&self.media); }
                else if l.next.contains(x, y) { media::skip_next(&self.media); }
                else if l.repeat.map(|r| r.contains(x, y)).unwrap_or(false) { media::cycle_repeat(&self.media); }
                else if l.shuffle.map(|r| r.contains(x, y)).unwrap_or(false) { media::toggle_shuffle(&self.media); }
                else if l.app_btn.map(|r| r.contains(x, y)).unwrap_or(false) { media::open_player(&self.media); }
                self.media_idle = 0;
                self.invalidate_kind(WinKind::Media);
            }
            WinKind::Volume => {
                if self.drag_master {
                    self.drag_master = false; unsafe { let _ = ReleaseCapture(); }
                    self.invalidate_kind(WinKind::Volume); self.vol_idle = 0; return;
                }
                if let Some(i) = self.drag_session.take() {
                    let _ = i; unsafe { let _ = ReleaseCapture(); }
                    self.invalidate_kind(WinKind::Volume); self.vol_idle = 0; return;
                }
                if let Some(i) = self.drag_brightness.take() {
                    let _ = i; unsafe { let _ = ReleaseCapture(); }
                    self.invalidate_kind(WinKind::Volume); self.vol_idle = 0; return;
                }
                let vl = self.volume_layout();
                if vl.mute_btn.contains(x, y) {
                    self.master.muted = !self.master.muted;
                    if let Some(a) = &self.audio { a.set_master_muted(self.master.muted); }
                } else if vl.chevron_btn.map(|r| r.contains(x, y)).unwrap_or(false) && self.settings.volume_mixer_enabled {
                    self.vol_expanded = !self.vol_expanded;
                    if self.vol_expanded {
                        self.sessions = self.audio.as_ref().map(|a| a.sessions()).unwrap_or_default();
                        self.monitors = crate::brightness::enumerate(&self.settings.monitor_names);
                    } else {
                        self.monitors.clear();
                    }
                    let (w, h) = self.volume_size();
                    let (vx, vy) = self.volume_position(w, h);
                    self.anim_base_pos[WinKind::Volume.idx()] = (vx, vy);
                    if let Some(vh) = self.hwnds[WinKind::Volume.idx()] { unsafe { let _ = SetWindowPos(vh, Some(HWND_TOPMOST), vx, vy, w as i32, h as i32, SWP_NOACTIVATE); } }
                } else if vl.expanded {
                    for (i, b) in vl.session_mute_btns.iter().enumerate() {
                        if b.contains(x, y) {
                            if let Some(s) = self.sessions.get_mut(i) { s.muted = !s.muted; s.set_muted(s.muted); }
                            break;
                        }
                    }
                }
                self.vol_idle = 0;
                self.invalidate_kind(WinKind::Volume);
            }
            WinKind::Settings => self.settings_mouse_up(x, y),
            _ => {}
        }
        let _ = hwnd;
    }

    pub fn on_mousemove(&mut self, kind: WinKind, hwnd: HWND, x: f32, y: f32, buttons: u32) {
        match kind {
            WinKind::Media => {
                if self.drag_seek && (buttons & 1) != 0 {
                    let l = self.media_layout();
                    self.drag_ratio = ((x - l.seek_x) / l.seek_w).clamp(0.0, 1.0);
                    self.invalidate_kind(WinKind::Media);
                }
            }
            WinKind::Volume => {
                if self.drag_master && (buttons & 1) != 0 {
                    let vl = self.volume_layout();
                    let v = ((x - vl.master_slider.x) / vl.master_slider.w).clamp(0.0, 1.0);
                    self.master.volume = v;
                    if let Some(a) = &self.audio { a.set_master(v); }
                    self.invalidate_kind(WinKind::Volume);
                } else if let Some(i) = self.drag_session {
                    if (buttons & 1) != 0 {
                        let vl = self.volume_layout();
                        if let Some(row) = vl.session_sliders.get(i) {
                            let v = ((x - row.x) / row.w).clamp(0.0, 1.0);
                            if let Some(s) = self.sessions.get_mut(i) { s.volume = v; s.set_volume(v); }
                            self.invalidate_kind(WinKind::Volume);
                        }
                    }
                } else if let Some(i) = self.drag_brightness {
                    if (buttons & 1) != 0 {
                        let vl = self.volume_layout();
                        if let Some(row) = vl.brightness_sliders.get(i) {
                            let v = ((x - row.x) / row.w).clamp(0.0, 1.0);
                            if let Some(m) = self.monitors.get_mut(i) { m.set_ratio(v); }
                            self.invalidate_kind(WinKind::Volume);
                        }
                    }
                } else if self.vol_expanded && self.settings.volume_mixer_enabled {
                    let vl = self.volume_layout();
                    let hovered = vl.rows.iter().enumerate().find_map(|(i, &ry)| {
                        if y >= ry && y < ry + 36.0 { Some(i) } else { None }
                    });
                    let hovered_mon = vl.brightness_rows.iter().enumerate().find_map(|(i, &ry)| {
                        if y >= ry && y < ry + 36.0 { Some(i) } else { None }
                    });
                    if hovered != self.vol_hover_row || hovered_mon != self.vol_hover_mon {
                        self.vol_hover_row = hovered;
                        self.vol_hover_mon = hovered_mon;
                        self.invalidate_kind(WinKind::Volume);
                    }
                }
            }
            WinKind::Settings => self.settings_mouse_move(x, y),
            WinKind::Spotlight => {
                let top = crate::spotlight::SPOT_INPUT_H + 8.0;
                if y >= top {
                    let idx = ((y - top) / crate::spotlight::SPOT_ROW_H).floor() as usize;
                    if idx < self.spotlight.results.len() && self.spotlight.selected != idx {
                        self.spotlight.selected = idx;
                        self.invalidate_kind(WinKind::Spotlight);
                    }
                }
            }
            WinKind::Taskbar => {
                if !self.taskbar_hover {
                    self.taskbar_hover = true;
                    self.invalidate_kind(WinKind::Taskbar);
                }
            }
            _ => {}
        }
        let _ = hwnd;
    }

    pub fn on_mousewheel(&mut self, kind: WinKind, delta: i32, _x: f32, _y: f32) {
        match kind {
            WinKind::Volume => {
                let d = if delta > 0 { 0.02 } else { -0.02 };
                self.master.volume = (self.master.volume + d).clamp(0.0, 1.0);
                if let Some(a) = &self.audio { a.set_master(self.master.volume); }
                self.vol_idle = 0;
                self.invalidate_kind(WinKind::Volume);
            }
            WinKind::Taskbar => {
                if self.settings.taskbar_widget_scroll_volume_mode == 0 { return; }
                let d = if delta > 0 { 0.05 } else { -0.05 };
                let cur = self.audio.as_ref().map(|a| a.master().volume).unwrap_or(self.master.volume);
                let nv = (cur + d).clamp(0.0, 1.0);
                if let Some(a) = &self.audio { a.set_master(nv); }
                self.sync_master();
                self.invalidate_kind(WinKind::Taskbar);
            }
            WinKind::Settings => {
                let step = if delta > 0 { -70.0 } else { 70.0 };
                self.settings_scroll = (self.settings_scroll + step).max(0.0);
                self.settings_clamp_scroll();
                self.invalidate_kind(WinKind::Settings);
            }
            _ => {}
        }
    }

    pub fn on_message(&mut self, kind: WinKind, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == self.taskbar_created_msg && msg != 0 {
            unsafe { self.tray.recreate(); }
            if self.settings.taskbar_widget_enabled { self.update_taskbar(); }
            return LRESULT(0);
        }
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe { let _ = BeginPaint(hwnd, &mut ps); }
                if kind != WinKind::App { self.paint_window(kind, hwnd); }
                unsafe { let _ = EndPaint(hwnd, &ps); }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_TIMER => { self.on_timer(wparam.0); LRESULT(0) }
            WM_APP_MEDIA => { self.on_media_message(wparam.0); LRESULT(0) }
            WM_APP_KEY => { let msg = lparam.0 as u32 & 0xFFFF; let mods = (lparam.0 as u32 >> 16) & 0xFFFF; self.on_key(wparam.0 as u32, msg, mods); LRESULT(0) }
            WM_APP_TRAY => { self.on_tray(lparam); LRESULT(0) }
            WM_APP_SHOW_SETTINGS => { self.open_settings(); LRESULT(0) }
            WM_APP_SPOTLIGHT => { self.toggle_spotlight(); LRESULT(0) }
            WM_LBUTTONDOWN => { let x = (lparam.0 & 0xFFFF) as i16 as f32; let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32; self.on_lbutton_down(kind, hwnd, x, y); LRESULT(0) }
            WM_LBUTTONUP => { let x = (lparam.0 & 0xFFFF) as i16 as f32; let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32; self.on_lbutton_up(kind, hwnd, x, y); LRESULT(0) }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32; let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                self.on_mousemove(kind, hwnd, x, y, wparam.0 as u32);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let (x, y) = client_point(hwnd, (lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
                self.on_mousewheel(kind, delta, x, y);
                LRESULT(0)
            }
            WM_RBUTTONUP if kind == WinKind::Taskbar => {
                self.show_taskbar_menu();
                LRESULT(0)
            }
            WM_CLOSE if kind == WinKind::Settings => {
                self.close_settings();
                LRESULT(0)
            }
            WM_DESTROY if kind == WinKind::App => {
                unsafe { PostQuitMessage(0); }
                LRESULT(0)
            }
            WM_CHAR | WM_KEYDOWN | WM_SYSKEYDOWN if kind == WinKind::Settings => {
                self.settings_key(msg, wparam.0, lparam.0);
                LRESULT(0)
            }
            WM_CHAR | WM_KEYDOWN | WM_SYSKEYDOWN if kind == WinKind::Spotlight => {
                self.spotlight_key(msg, wparam.0);
                LRESULT(0)
            }
            WM_ACTIVATE if kind == WinKind::Spotlight => {
                if (wparam.0 & 0xFFFF) == 0 {
                    self.hide_spotlight();
                }
                LRESULT(0)
            }
            WM_NCHITTEST if kind == WinKind::Settings => self.settings_hittest(hwnd, lparam),
            WM_NCCALCSIZE if kind == WinKind::Settings => {
                if wparam.0 != 0 { LRESULT(0) } else { unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) } }
            }
            WM_GETMINMAXINFO if kind == WinKind::Settings => {
                let mmi = lparam.0 as *mut MINMAXINFO;
                if !mmi.is_null() { unsafe { (*mmi).ptMinTrackSize = POINT { x: 760, y: 560 }; } }
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn show_taskbar_menu(&mut self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return; };
            let s: Vec<u16> = self.i18n.t("OpenMediaPlayerText").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(s.as_ptr()));
            let s: Vec<u16> = self.i18n.t("TrayIcon_SettingsOption").encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(s.as_ptr()));
            let app = self.hwnds[0].unwrap();
            let p = win::cursor_pos();
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, Some(0), app, None);
            let _ = DestroyMenu(menu);
            match cmd.0 { 1 => media::open_player(&self.media), 2 => self.open_settings(), _ => {} }
        }
    }

    pub fn paint_window(&mut self, kind: WinKind, hwnd: HWND) {
        let idx = kind.idx();
        let mut rc = RECT::default();
        if unsafe { GetClientRect(hwnd, &mut rc) }.is_err() { return; }
        let w = (rc.right - rc.left).max(1) as f32;
        let h = (rc.bottom - rc.top).max(1) as f32;
        if self.surfs[idx].is_none() {
            match Surface::new(&self.gfx, hwnd, w, h) {
                Ok(s) => self.surfs[idx] = Some(s),
                Err(_) => return,
            }
        }
        let Some(mut s) = self.surfs[idx].take() else { return; };
        s.resize(&self.gfx, w, h);
        match kind {
            WinKind::Media => self.paint_media(&mut s),
            WinKind::NextUp => self.paint_next(&mut s),
            WinKind::Lock => self.paint_lock(&mut s),
            WinKind::Volume => self.paint_volume(&mut s),
            WinKind::Taskbar => self.paint_taskbar(&mut s),
            WinKind::Settings => self.paint_settings(&mut s),
            WinKind::Spotlight => {
                let family = crate::paint::font_family(&self.settings);
                let accent = crate::paint::accent_color(self);
                crate::spotlight::paint_spotlight(&self.spotlight, &mut s, &mut self.gfx, self.dark, accent, &family);
            }
            _ => {}
        }
        self.surfs[idx] = Some(s);
    }

    fn ensure_spotlight(&mut self) -> HWND {
        let idx = WinKind::Spotlight.idx();
        if let Some(h) = self.hwnds[idx] { return h; }
        let ex = WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0;
        let h = win::create_window(ex, "FluentFlyoutNativePopup", "Spotlight", WS_POPUP.0, -32000, -32000, crate::spotlight::SPOT_W as i32, 60, None, idx).unwrap_or_default();
        if h.0.is_null() { return h; }
        self.hwnds[idx] = Some(h);
        win::dark_frame(h, self.dark);
        win::round_corners(h, true);
        win::apply_acrylic(h, self.dark, if self.dark { 205 } else { 225 });
        h
    }

    pub fn toggle_spotlight(&mut self) {
        if self.spotlight.visible {
            self.hide_spotlight();
            return;
        }
        self.spotlight.ensure_indexed();
        self.spotlight.query.clear();
        self.spotlight.selected = 0;
        self.spotlight.refresh();
        let hwnd = self.ensure_spotlight();
        if hwnd.0.is_null() { return; }
        win::dark_frame(hwnd, self.dark);
        win::apply_acrylic(hwnd, self.dark, if self.dark { 205 } else { 225 });
        let w = crate::spotlight::SPOT_W as i32;
        let h = self.spotlight.height().ceil() as i32;
        let wa = win::monitor_at_point(win::cursor_pos());
        let x = wa.left + (wa.right - wa.left - w) / 2;
        let y = wa.top + ((wa.bottom - wa.top) as f32 * 0.20) as i32;
        self.spotlight.visible = true;
        self.shown[WinKind::Spotlight.idx()] = true;
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_SHOWWINDOW);
        }
        win::set_foreground(hwnd);
        win::focus_window(hwnd);
        self.invalidate_kind(WinKind::Spotlight);
    }

    pub fn hide_spotlight(&mut self) {
        if !self.spotlight.visible { return; }
        self.spotlight.visible = false;
        self.shown[WinKind::Spotlight.idx()] = false;
        if let Some(h) = self.hwnds[WinKind::Spotlight.idx()] {
            unsafe { let _ = ShowWindow(h, SW_HIDE); }
        }
        self.surfs[WinKind::Spotlight.idx()] = None;
    }

    fn resize_spotlight(&mut self) {
        if let Some(hwnd) = self.hwnds[WinKind::Spotlight.idx()] {
            let w = crate::spotlight::SPOT_W as i32;
            let h = self.spotlight.height().ceil() as i32;
            unsafe {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, w, h, SWP_NOMOVE | SWP_NOACTIVATE);
            }
        }
    }

    pub fn spotlight_key(&mut self, msg: u32, vk: usize) {
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            match vk {
                0x1B => { // ESC
                    if !self.spotlight.query.is_empty() {
                        self.spotlight.query.clear();
                        self.spotlight.refresh();
                        self.resize_spotlight();
                        self.invalidate_kind(WinKind::Spotlight);
                    } else {
                        self.hide_spotlight();
                    }
                }
                0x26 => { // UP
                    if !self.spotlight.results.is_empty() {
                        if self.spotlight.selected == 0 {
                            self.spotlight.selected = self.spotlight.results.len() - 1;
                        } else {
                            self.spotlight.selected -= 1;
                        }
                        self.invalidate_kind(WinKind::Spotlight);
                    }
                }
                0x28 => { // DOWN
                    if !self.spotlight.results.is_empty() {
                        self.spotlight.selected = (self.spotlight.selected + 1) % self.spotlight.results.len();
                        self.invalidate_kind(WinKind::Spotlight);
                    }
                }
                0x0D => { // ENTER
                    if self.spotlight.launch_selected() {
                        self.hide_spotlight();
                    }
                }
                0x08 => { // BACKSPACE
                    self.spotlight.query.pop();
                    self.spotlight.selected = 0;
                    self.spotlight.refresh();
                    self.resize_spotlight();
                    self.invalidate_kind(WinKind::Spotlight);
                }
                _ => {}
            }
        } else if msg == WM_CHAR {
            if let Some(ch) = char::from_u32(vk as u32) {
                if !ch.is_control() {
                    self.spotlight.query.push(ch);
                    self.spotlight.selected = 0;
                    self.spotlight.refresh();
                    self.resize_spotlight();
                    self.invalidate_kind(WinKind::Spotlight);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TaskbarHit { Prev, Play, Next, Open, Visualizer }

pub fn resolve_dark(settings: &Settings) -> bool {
    match settings.app_theme { 1 => false, 2 => true, _ => !win::is_light_theme() }
}

pub fn install_hook() -> HHOOK {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).map(|h| h.into()).unwrap_or_default();
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(hinst), 0) {
            Ok(h) => h,
            Err(_) => HHOOK::default(),
        }
    }
}

fn relevant_key(vk: u32) -> bool {
    matches!(vk, 0x56 | 0x14 | 0x90 | 0x91 | 0x2D | 0xAD | 0xAE | 0xAF | 0xB0 | 0xB1 | 0xB2 | 0xB3)
}

fn ensure_numlock_on() {
    unsafe {
        if (GetKeyState(0x90) & 1) == 0 {
            let mut inputs = [INPUT::default(); 2];
            for (i, inp) in inputs.iter_mut().enumerate() {
                inp.r#type = INPUT_KEYBOARD;
                inp.Anonymous.ki.wVk = VIRTUAL_KEY(0x90);
                inp.Anonymous.ki.dwFlags = if i == 1 { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
            }
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

fn tap_noop_key() {
    unsafe {
        let mut inputs = [INPUT::default(); 2];
        for (i, inp) in inputs.iter_mut().enumerate() {
            inp.r#type = INPUT_KEYBOARD;
            inp.Anonymous.ki.wVk = VIRTUAL_KEY(0xE8);
            inp.Anonymous.ki.dwFlags = if i == 1 { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        }
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        let injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
        let msg = wparam.0 as u32;
        if !injected && kb.vkCode == 0x90 {
            // Keep Num Lock always ON: swallow physical Num Lock presses.
            return LRESULT(1);
        }
        if !injected {
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            let is_win = kb.vkCode == 0x5B || kb.vkCode == 0x5C;
            if is_win {
                if is_down {
                    if !WIN_DOWN.swap(true, Ordering::Relaxed) {
                        WIN_DIRTY.store(false, Ordering::Relaxed);
                    }
                } else if is_up && WIN_DOWN.swap(false, Ordering::Relaxed) {
                    let other_mod = ((GetAsyncKeyState(0x11) as u16) & 0x8000) != 0
                        || ((GetAsyncKeyState(0x12) as u16) & 0x8000) != 0
                        || ((GetAsyncKeyState(0x10) as u16) & 0x8000) != 0;
                    if !WIN_DIRTY.load(Ordering::Relaxed) && !other_mod {
                        let h = APP_HWND.load(Ordering::Relaxed);
                        if h != 0 {
                            tap_noop_key();
                            let _ = PostMessageW(Some(HWND(h as *mut core::ffi::c_void)), WM_APP_SPOTLIGHT, WPARAM(0), LPARAM(0));
                        }
                    }
                }
            } else if is_down && WIN_DOWN.load(Ordering::Relaxed) {
                WIN_DIRTY.store(true, Ordering::Relaxed);
            }
        }
        if relevant_key(kb.vkCode) {
            let h = APP_HWND.load(Ordering::Relaxed);
            if h != 0 {
                let ctrl = if (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0 { 1u32 } else { 0 };
                let alt = if (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0 { 2u32 } else { 0 };
                // VK_CONTROL's own key event arrives after/before V; state is sampled at hook time.
                let mods = if kb.vkCode == 0x11 || kb.vkCode == 0xA2 || kb.vkCode == 0xA3 { ctrl } else { ctrl | alt };
                let lp = (wparam.0 as isize & 0xFFFF) | ((mods as isize) << 16);
                let _ = PostMessageW(Some(HWND(h as *mut core::ffi::c_void)), WM_APP_KEY, WPARAM(kb.vkCode as usize), LPARAM(lp));
                let is_vol = matches!(kb.vkCode, 0xAD | 0xAE | 0xAF);
                if is_vol && SUPPRESS_VOL.load(Ordering::Relaxed) {
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam.0 as *const CREATESTRUCTW;
        if !cs.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let kind = WinKind::from_usize(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize);
    APP.with(|cell| {
        match cell.try_borrow_mut() {
            Ok(mut guard) => {
                if let Some(app) = guard.as_mut() { app.on_message(kind, hwnd, msg, wparam, lparam) }
                else { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            Err(_) => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    })
}

pub fn run() {
    win::init_process();
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
    let _mutex = unsafe { CreateMutexW(None, false, w!("FluentFlyoutNative")) };
    let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already {
        if let Ok(h) = unsafe { FindWindowW(w!("FluentFlyoutNativeApp"), w!("FluentFlyoutNative")) } {
            if !h.0.is_null() { unsafe { let _ = PostMessageW(Some(h), WM_APP_SHOW_SETTINGS, WPARAM(0), LPARAM(0)); } }
        }
        return;
    }
    let _ = win::make_class("FluentFlyoutNativePopup", Some(wnd_proc));
    let _ = win::make_class("FluentFlyoutNativeApp", Some(wnd_proc));
    let Ok(hwnd_app) = win::create_window(0, "FluentFlyoutNativeApp", "FluentFlyoutNative", 0, 0, 0, 0, 0, None, 0) else { return; };
    APP_HWND.store(hwnd_app.0 as isize, Ordering::Relaxed);
    let app = App::new(hwnd_app);
    APP.with(|c| *c.borrow_mut() = Some(app));
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with(|c| {
        if let Some(app) = c.borrow_mut().as_mut() {
            if app.dirty { app.settings.save(); }
            unsafe {
                if let Some(h) = app.hwnds[0] { let _ = KillTimer(Some(h), T_SAVE); }
                if !app.hook.0.is_null() { let _ = UnhookWindowsHookEx(app.hook); }
                let _ = Shell_NotifyIconW(NIM_DELETE, &app.tray.data);
            }
        }
        *c.borrow_mut() = None;
    });
}
