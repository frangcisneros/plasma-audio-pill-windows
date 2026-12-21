use windows::core::BOOL;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};

#[repr(C)]
#[derive(Clone, Copy)]
struct PhysicalMonitor {
    handle: isize,
    desc: [u16; 128],
}

#[link(name = "dxva2")]
extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(hmon: HMONITOR, count: *mut u32) -> i32;
    fn GetPhysicalMonitorsFromHMONITOR(hmon: HMONITOR, len: u32, arr: *mut PhysicalMonitor) -> i32;
    fn GetMonitorBrightness(
        hphys: isize,
        min: *mut u32,
        cur: *mut u32,
        max: *mut u32,
    ) -> i32;
    fn SetMonitorBrightness(hphys: isize, new_brightness: u32) -> i32;
    fn DestroyPhysicalMonitors(len: u32, arr: *mut PhysicalMonitor) -> i32;
}

pub struct MonitorBrightness {
    handle: isize,
    pub name: String,
    pub min: u32,
    pub max: u32,
    pub cur: u32,
    pub ratio: f32,
}

impl MonitorBrightness {
    pub fn set_ratio(&mut self, ratio: f32) {
        let r = ratio.clamp(0.0, 1.0);
        let span = self.max.saturating_sub(self.min).max(1);
        let target = self.min + (r * span as f32).round() as u32;
        if target == self.cur && (self.ratio - r).abs() < 0.01 {
            return;
        }
        self.ratio = r;
        self.cur = target;
        unsafe {
            let _ = SetMonitorBrightness(self.handle, target);
        }
    }
}

impl Drop for MonitorBrightness {
    fn drop(&mut self) {
        let mut pm = PhysicalMonitor {
            handle: self.handle,
            desc: [0u16; 128],
        };
        unsafe {
            let _ = DestroyPhysicalMonitors(1, &mut pm);
        }
    }
}

pub fn enumerate(custom_names: &[String]) -> Vec<MonitorBrightness> {
    unsafe extern "system" fn cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let v = &mut *(lparam.0 as *mut Vec<(HMONITOR, bool)>);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let is_primary = GetMonitorInfoW(hmon, &mut mi).as_bool() && (mi.dwFlags & 1) != 0;
        v.push((hmon, is_primary));
        BOOL(1)
    }

    let mut hmons: Vec<(HMONITOR, bool)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut hmons as *mut _ as isize));
    }
    // Primary monitor always comes first so custom_names[0] is primary, [1] secondary, etc.
    hmons.sort_by_key(|&(_, prim)| !prim);

    let mut out = Vec::new();
    for (idx, (hmon, is_primary)) in hmons.into_iter().enumerate() {
        let mut count: u32 = 0;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) } == 0 || count == 0 {
            continue;
        }
        let mut pms = vec![
            PhysicalMonitor {
                handle: 0,
                desc: [0u16; 128],
            };
            count as usize
        ];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(hmon, count, pms.as_mut_ptr()) } == 0 {
            continue;
        }
        for pm in pms {
            let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
            if unsafe { GetMonitorBrightness(pm.handle, &mut min, &mut cur, &mut max) } != 0
                && max > min
            {
                let slot = out.len();
                let custom = custom_names.get(slot).map(|s| s.trim()).filter(|s| !s.is_empty());
                let name = if let Some(cn) = custom {
                    cn.to_string()
                } else {
                    let nul = pm.desc.iter().position(|&c| c == 0).unwrap_or(pm.desc.len());
                    let raw = String::from_utf16_lossy(&pm.desc[..nul]).trim().to_string();
                    let generic = raw.is_empty() || raw.to_lowercase().contains("generic pnp");
                    if generic {
                        if is_primary { "Monitor principal".to_string() } else { format!("Monitor {}", idx + 1) }
                    } else {
                        raw
                    }
                };
                let ratio = ((cur.saturating_sub(min)) as f32 / (max - min) as f32).clamp(0.0, 1.0);
                out.push(MonitorBrightness {
                    handle: pm.handle,
                    name,
                    min,
                    max,
                    cur,
                    ratio,
                });
            } else {
                let mut drop_pm = pm;
                unsafe {
                    let _ = DestroyPhysicalMonitors(1, &mut drop_pm);
                }
            }
        }
    }
    out
}
