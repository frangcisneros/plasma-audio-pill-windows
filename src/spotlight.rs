use std::collections::HashSet;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::gfx::{rgba, Gfx, Surface};
use crate::paint::{primary, secondary, with_alpha};

pub const SPOT_W: f32 = 620.0;
pub const SPOT_INPUT_H: f32 = 58.0;
pub const SPOT_ROW_H: f32 = 44.0;
pub const MAX_RESULTS: usize = 7;

#[derive(Clone)]
pub struct AppEntry {
    pub name: String,
    pub name_lower: String,
    pub path: String,
}

#[derive(Clone, Copy)]
pub enum SysAction {
    Shutdown,
    Sleep,
    Restart,
    Lock,
}

#[derive(Clone)]
pub enum SpotItem {
    Calc { expr: String, value: String },
    System(SysAction, &'static str, &'static str),
    Uri(&'static str, &'static str, &'static str),
    App(AppEntry),
}

const SETTINGS_ITEMS: &[(&str, &str, &str, &[&str])] = &[
    ("Configuración", "Ajustes de Windows", "ms-settings:", &["settings", "configuracion", "configuración", "ajustes"]),
    ("Pantalla", "Resolución, escala y monitores", "ms-settings:display", &["display", "pantalla", "monitor", "resolucion", "resolución"]),
    ("Sonido", "Salida, entrada y volumen", "ms-settings:sound", &["sound", "sonido", "audio", "microfono", "micrófono"]),
    ("Red e Internet", "Wi-Fi, Ethernet y VPN", "ms-settings:network", &["network", "red", "wifi", "wi-fi", "internet", "ethernet", "vpn"]),
    ("Bluetooth y dispositivos", "Auriculares, mouse y teclado", "ms-settings:bluetooth", &["bluetooth", "dispositivos", "devices", "mouse", "auriculares"]),
    ("Personalización", "Fondo, colores y temas", "ms-settings:personalization", &["personalization", "personalizacion", "personalización", "tema", "wallpaper", "fondo", "colores"]),
    ("Aplicaciones", "Apps instaladas y desinstalar", "ms-settings:appsfeatures", &["apps", "aplicaciones", "desinstalar", "uninstall", "uninstall programs", "add or remove", "remove", "programs"]),
    ("Programas y características", "Panel de control clásico", "appwiz.cpl", &["uninstall programs", "programs and features", "programas y caracteristicas", "panel de control", "appwiz"]),
    ("Aplicaciones de inicio", "Programas al arrancar Windows", "ms-settings:startupapps", &["startup", "arranque", "inicio automatico"]),
    ("Hora e idioma", "Teclado, región e idioma", "ms-settings:regionlanguage", &["language", "idioma", "teclado", "keyboard", "region", "región"]),
    ("Windows Update", "Buscar actualizaciones", "ms-settings:windowsupdate", &["update", "actualizaciones", "windows update"]),
    ("Energía y suspensión", "Plan de energía y pantalla", "ms-settings:powersleep", &["power", "energia", "energía", "bateria", "batería", "battery"]),
    ("Almacenamiento", "Espacio en disco", "ms-settings:storagesense", &["storage", "almacenamiento", "espacio", "disco"]),
    ("Notificaciones", "Alertas y No molestar", "ms-settings:notifications", &["notifications", "notificaciones", "alertas"]),
    ("Privacidad y seguridad", "Permisos y Windows Security", "ms-settings:privacy", &["privacy", "privacidad", "seguridad", "security"]),
    ("Acerca de", "Especificaciones del equipo", "ms-settings:about", &["about", "acerca", "specs", "equipo", "sistema"]),
];

const SYS_ACTIONS: &[(SysAction, &str, &str, &[&str])] = &[
    (SysAction::Shutdown, "Apagar", "Apagar la PC", &["shutdown", "apagar", "power off", "poweroff"]),
    (SysAction::Sleep, "Suspender", "Poner en suspensión", &["sleep", "suspender", "suspend"]),
    (SysAction::Restart, "Reiniciar", "Reiniciar la PC", &["restart", "reiniciar", "reboot"]),
    (SysAction::Lock, "Bloquear", "Bloquear sesión", &["lock", "bloquear"]),
];

pub struct SpotlightState {
    pub entries: Vec<AppEntry>,
    pub indexed: bool,
    pub query: String,
    pub results: Vec<SpotItem>,
    pub selected: usize,
    pub visible: bool,
}

impl Default for SpotlightState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            indexed: false,
            query: String::new(),
            results: Vec::new(),
            selected: 0,
            visible: false,
        }
    }
}

impl SpotlightState {
    pub fn ensure_indexed(&mut self) {
        if self.indexed {
            return;
        }
        self.indexed = true;
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            let p = PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs");
            scan_dir(&p, &mut seen, &mut entries, 0);
        }
        if let Ok(progdata) = std::env::var("ProgramData") {
            let p = PathBuf::from(progdata).join("Microsoft\\Windows\\Start Menu\\Programs");
            scan_dir(&p, &mut seen, &mut entries, 0);
        }
        entries.sort_by(|a, b| a.name_lower.cmp(&b.name_lower));
        self.entries = entries;
        self.refresh();
    }

    pub fn refresh(&mut self) {
        self.results.clear();
        let q = self.query.trim();
        let ql = q.to_lowercase();

        // Inline math calculator
        if !q.is_empty() {
            if let Some(val) = eval_expr(q) {
                let s = if (val.fract()).abs() < 1e-9 && val.abs() < 1e15 {
                    format!("{}", val.round() as i64)
                } else {
                    format!("{:.6}", val)
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string()
                };
                self.results.push(SpotItem::Calc {
                    expr: q.to_string(),
                    value: s,
                });
            }
        }

        if ql.is_empty() {
            // Keep Spotlight minimal on open: only the search bar until the user types.
        } else {
            // Match built-in system power actions first (English & Spanish).
            for &(act, label, desc, aliases) in SYS_ACTIONS {
                if aliases.iter().any(|a| a.starts_with(&ql) || a.contains(&ql) || ql == *a) {
                    self.results.push(SpotItem::System(act, label, desc));
                }
            }
            // Match Windows Settings pages (ms-settings: URIs).
            for &(label, desc, uri, aliases) in SETTINGS_ITEMS {
                let ll = label.to_lowercase();
                if ll.starts_with(&ql) || aliases.iter().any(|a| a.starts_with(&ql) || a.contains(&ql)) {
                    self.results.push(SpotItem::Uri(label, desc, uri));
                    if self.results.len() >= MAX_RESULTS { break; }
                }
            }
            let mut scored: Vec<(i32, &AppEntry)> = self
                .entries
                .iter()
                .filter_map(|e| score(&e.name_lower, &ql).map(|sc| (sc, e)))
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name_lower.cmp(&b.1.name_lower)));
            let cap = MAX_RESULTS.saturating_sub(self.results.len());
            for (_, e) in scored.into_iter().take(cap) {
                self.results.push(SpotItem::App(e.clone()));
            }
        }

        if self.selected >= self.results.len() {
            self.selected = 0;
        }
    }

    pub fn height(&self) -> f32 {
        if self.results.is_empty() {
            SPOT_INPUT_H
        } else {
            SPOT_INPUT_H + 8.0 + self.results.len() as f32 * SPOT_ROW_H + 10.0
        }
    }

    pub fn launch_selected(&self) -> bool {
        let Some(item) = self.results.get(self.selected) else {
            return false;
        };
        launch_item(item)
    }

    pub fn launch_index(&self, idx: usize) -> bool {
        let Some(item) = self.results.get(idx) else {
            return false;
        };
        launch_item(item)
    }
}

fn launch_item(item: &SpotItem) -> bool {
    match item {
        SpotItem::App(e) => {
            let wp: Vec<u16> = e.path.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = ShellExecuteW(
                    None,
                    PCWSTR::null(),
                    PCWSTR(wp.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
            }
            true
        }
        SpotItem::Calc { value, .. } => {
            copy_to_clipboard(value);
            true
        }
        SpotItem::System(act, _, _) => {
            run_sys_action(*act);
            true
        }
        SpotItem::Uri(_, _, uri) => {
            let wu: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = ShellExecuteW(None, PCWSTR::null(), PCWSTR(wu.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
            }
            true
        }
    }
}

fn run_sys_action(act: SysAction) {
    match act {
        SysAction::Shutdown => unsafe {
            let cmd: Vec<u16> = "shutdown.exe".encode_utf16().chain(std::iter::once(0)).collect();
            let args: Vec<u16> = "/s /t 0".encode_utf16().chain(std::iter::once(0)).collect();
            let _ = ShellExecuteW(None, PCWSTR::null(), PCWSTR(cmd.as_ptr()), PCWSTR(args.as_ptr()), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
        },
        SysAction::Restart => unsafe {
            let cmd: Vec<u16> = "shutdown.exe".encode_utf16().chain(std::iter::once(0)).collect();
            let args: Vec<u16> = "/r /t 0".encode_utf16().chain(std::iter::once(0)).collect();
            let _ = ShellExecuteW(None, PCWSTR::null(), PCWSTR(cmd.as_ptr()), PCWSTR(args.as_ptr()), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
        },
        SysAction::Sleep => {
            #[link(name = "powrprof")]
            extern "system" { fn SetSuspendState(hibernate: u8, force: u8, wakeup_disabled: u8) -> u8; }
            unsafe { let _ = SetSuspendState(0, 0, 0); }
        }
        SysAction::Lock => {
            #[link(name = "user32")]
            extern "system" { fn LockWorkStation() -> i32; }
            unsafe { let _ = LockWorkStation(); }
        }
    }
}

fn copy_to_clipboard(text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: *mut core::ffi::c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(fmt: u32, mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut core::ffi::c_void;
        fn GlobalLock(mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn GlobalUnlock(mem: *mut core::ffi::c_void) -> i32;
    }
    let w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(0x0002, w.len() * 2);
        if !mem.is_null() {
            let ptr = GlobalLock(mem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), ptr, w.len());
                GlobalUnlock(mem);
                SetClipboardData(13, mem);
            }
        }
        CloseClipboard();
    }
}

fn scan_dir(dir: &Path, seen: &mut HashSet<String>, out: &mut Vec<AppEntry>, depth: u32) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let path = ent.path();
        if path.is_dir() {
            scan_dir(&path, seen, out, depth + 1);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = stem.to_lowercase();
            if lower.contains("uninstall") || lower.contains("desinstalar") || lower.contains("readme") {
                continue;
            }
            if seen.insert(lower.clone()) {
                out.push(AppEntry {
                    name: stem.to_string(),
                    name_lower: lower,
                    path: path.to_string_lossy().to_string(),
                });
            }
        }
    }
}

fn score(name: &str, q: &str) -> Option<i32> {
    if name == q {
        return Some(1000);
    }
    if name.starts_with(q) {
        return Some(800 - name.len() as i32);
    }
    if let Some(pos) = name.find(q) {
        let prev = if pos == 0 {
            ' '
        } else {
            name[..pos].chars().last().unwrap_or(' ')
        };
        let bonus = if prev == ' ' || prev == '-' || prev == '_' {
            150
        } else {
            0
        };
        return Some(500 + bonus - pos as i32 * 2 - name.len() as i32);
    }
    // Subsequence fuzzy match
    let mut qi = q.chars().peekable();
    let mut streak = 0i32;
    let mut total = 0i32;
    let mut prev_matched = false;
    for ch in name.chars() {
        if qi.peek() == Some(&ch) {
            qi.next();
            streak = if prev_matched { streak + 1 } else { 1 };
            total += 10 + streak * 8;
            prev_matched = true;
        } else {
            prev_matched = false;
        }
    }
    if qi.peek().is_none() {
        Some(100 + total - name.len() as i32)
    } else {
        None
    }
}

// Tiny recursive-descent calculator (+, -, *, /, parentheses)
fn eval_expr(input: &str) -> Option<f64> {
    if !input.chars().any(|c| matches!(c, '+' | '-' | '*' | '/' | '^')) {
        return None;
    }
    let bytes: Vec<char> = input.chars().filter(|c| !c.is_whitespace()).collect();
    if bytes.is_empty() {
        return None;
    }
    let mut pos = 0usize;
    let v = parse_add(&bytes, &mut pos)?;
    if pos == bytes.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn parse_add(s: &[char], p: &mut usize) -> Option<f64> {
    let mut v = parse_mul(s, p)?;
    while *p < s.len() && (s[*p] == '+' || s[*p] == '-') {
        let op = s[*p];
        *p += 1;
        let rhs = parse_mul(s, p)?;
        v = if op == '+' { v + rhs } else { v - rhs };
    }
    Some(v)
}

fn parse_mul(s: &[char], p: &mut usize) -> Option<f64> {
    let mut v = parse_pow(s, p)?;
    while *p < s.len() && (s[*p] == '*' || s[*p] == '/') {
        let op = s[*p];
        *p += 1;
        let rhs = parse_pow(s, p)?;
        v = if op == '*' {
            v * rhs
        } else if rhs.abs() > 1e-12 {
            v / rhs
        } else {
            return None;
        };
    }
    Some(v)
}

fn parse_pow(s: &[char], p: &mut usize) -> Option<f64> {
    let base = parse_atom(s, p)?;
    if *p < s.len() && s[*p] == '^' {
        *p += 1;
        let exp = parse_pow(s, p)?;
        Some(base.powf(exp))
    } else {
        Some(base)
    }
}

fn parse_atom(s: &[char], p: &mut usize) -> Option<f64> {
    if *p >= s.len() {
        return None;
    }
    if s[*p] == '-' {
        *p += 1;
        return Some(-parse_atom(s, p)?);
    }
    if s[*p] == '(' {
        *p += 1;
        let v = parse_add(s, p)?;
        if *p < s.len() && s[*p] == ')' {
            *p += 1;
            return Some(v);
        }
        return None;
    }
    let start = *p;
    while *p < s.len() && (s[*p].is_ascii_digit() || s[*p] == '.') {
        *p += 1;
    }
    if *p == start {
        return None;
    }
    s[start..*p].iter().collect::<String>().parse::<f64>().ok()
}

pub fn paint_spotlight(
    st: &SpotlightState,
    s: &mut Surface,
    gfx: &mut Gfx,
    dark: bool,
    accent: D2D1_COLOR_F,
    family: &str,
) {
    let w = s.w;
    let h = s.h;
    let prim = primary(dark);
    let sec = secondary(dark, if dark { 0.58 } else { 0.54 });
    if s.begin().is_err() {
        return;
    }
    s.clear(rgba(0, 0, 0, 0.0));

    // Magnifying glass icon
    let mcx = 30.0;
    let mcy = SPOT_INPUT_H / 2.0 - 1.0;
    let ic = with_alpha(prim, 0.62);
    s.stroke_circle(mcx, mcy, 7.0, 1.8, ic);
    s.line(mcx + 5.2, mcy + 5.2, mcx + 10.5, mcy + 10.5, 1.9, ic);

    // Search input text / placeholder
    let tx = 54.0;
    let tw = w - tx - 24.0;
    if st.query.is_empty() {
        s.text(gfx, "Buscar apps o calcular…", tx, 0.0, tw, SPOT_INPUT_H, 19.0, 400, family, sec, 0);
    } else {
        s.text(gfx, &st.query, tx, 0.0, tw, SPOT_INPUT_H, 19.0, 400, family, prim, 0);
        let qw = gfx.measure(&st.query, 19.0, 400, family).min(tw - 2.0);
        s.fill_round(tx + qw + 1.5, 17.0, 2.0, SPOT_INPUT_H - 34.0, 1.0, accent);
    }

    if !st.results.is_empty() {
        s.line(18.0, SPOT_INPUT_H, w - 18.0, SPOT_INPUT_H, 1.0, with_alpha(prim, 0.10));
        for (i, item) in st.results.iter().enumerate() {
            let y = SPOT_INPUT_H + 8.0 + i as f32 * SPOT_ROW_H;
            if i == st.selected {
                s.fill_round(10.0, y, w - 20.0, SPOT_ROW_H - 2.0, 8.0, with_alpha(accent, if dark { 0.30 } else { 0.16 }));
            }
            match item {
                SpotItem::Calc { expr, value } => {
                    let badge_bg = with_alpha(accent, 0.20);
                    s.fill_round(22.0, y + 9.0, 24.0, 24.0, 6.0, badge_bg);
                    s.text(gfx, "=", 22.0, y + 9.0, 24.0, 24.0, 15.0, 600, family, accent, 1);
                    let display = format!("{}  =  {}", expr, value);
                    s.text(gfx, &display, 58.0, y, w - 160.0, SPOT_ROW_H - 2.0, 15.0, 600, family, prim, 0);
                    s.text(gfx, "Enter para copiar", w - 150.0, y, 128.0, SPOT_ROW_H - 2.0, 11.5, 400, family, sec, 2);
                }
                SpotItem::System(act, label, desc) => {
                    let glyph = match act {
                        SysAction::Shutdown => "⏻",
                        SysAction::Sleep => "☾",
                        SysAction::Restart => "↻",
                        SysAction::Lock => "🔒",
                    };
                    let badge_c = match act {
                        SysAction::Shutdown => rgba(215, 58, 73, 1.0),
                        _ => accent,
                    };
                    s.fill_round(22.0, y + 9.0, 24.0, 24.0, 6.0, with_alpha(badge_c, if dark { 0.28 } else { 0.16 }));
                    s.text(gfx, glyph, 22.0, y + 9.0, 24.0, 24.0, 13.0, 600, family, badge_c, 1);
                    s.text(gfx, label, 58.0, y, w - 200.0, SPOT_ROW_H - 2.0, 14.5, 500, family, prim, 0);
                    s.text(gfx, desc, w - 190.0, y, 168.0, SPOT_ROW_H - 2.0, 11.5, 400, family, sec, 2);
                }
                SpotItem::Uri(label, desc, _) => {
                    s.fill_round(22.0, y + 9.0, 24.0, 24.0, 6.0, with_alpha(accent, if dark { 0.24 } else { 0.14 }));
                    crate::icons::gear(s, gfx, 34.0, y + 21.0, 16.0, accent);
                    s.text(gfx, label, 58.0, y, w - 230.0, SPOT_ROW_H - 2.0, 14.5, 500, family, prim, 0);
                    s.text(gfx, desc, w - 220.0, y, 198.0, SPOT_ROW_H - 2.0, 11.5, 400, family, sec, 2);
                }
                SpotItem::App(app) => {
                    if !s.draw_exe_icon(gfx, &app.path, "", 22.0, y + 9.0, 24.0, 1.0) {
                        let gc = with_alpha(prim, 0.65);
                        s.fill_round(24.0, y + 12.0, 20.0, 17.0, 3.0, with_alpha(prim, 0.08));
                        s.stroke_round(24.0, y + 12.0, 20.0, 17.0, 3.0, 1.3, gc);
                    }
                    s.text(gfx, &app.name, 58.0, y, w - 160.0, SPOT_ROW_H - 2.0, 14.5, 500, family, prim, 0);
                    s.text(gfx, "App", w - 100.0, y, 78.0, SPOT_ROW_H - 2.0, 11.5, 400, family, sec, 2);
                }
            }
        }
    }

    // Crisp WinUI 3 rim border
    let rim = if dark { rgba(255, 255, 255, 0.11) } else { rgba(0, 0, 0, 0.09) };
    s.stroke_round(0.5, 0.5, w - 1.0, h - 1.0, 8.0, 1.0, rim);
    s.end();
}
