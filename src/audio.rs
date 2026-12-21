use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Audio::Endpoints::*;

use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;

use crate::media::friendly_app_name;

pub struct AudioManager {
    enumerator: IMMDeviceEnumerator,
}

#[derive(Clone, Copy)]
pub struct MasterInfo { pub volume: f32, pub muted: bool }

pub struct AudioSession {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
    pub icon_path: String,
    pub volume: f32,
    pub muted: bool,
    pub active: bool,
    simple: ISimpleAudioVolume,
    ctrl: Option<IAudioSessionControl2>,
}

impl AudioSession {
    pub fn set_volume(&self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        unsafe { let _ = self.simple.SetMasterVolume(v, std::ptr::null()); }
    }
    pub fn set_muted(&self, m: bool) {
        unsafe { let _ = self.simple.SetMute(m, std::ptr::null()); }
    }
    pub fn refresh(&mut self) {
        unsafe {
            if let Ok(v) = self.simple.GetMasterVolume() { self.volume = v; }
            if let Ok(m) = self.simple.GetMute() { self.muted = m.as_bool(); }
            if let Some(c) = &self.ctrl {
                if let Ok(st) = c.GetState() { self.active = st == AudioSessionStateActive; }
            }
        }
    }
}

fn process_info(pid: u32) -> Option<(String, String)> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 { return None; }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let name = friendly_app_name(&path);
        Some((name, path))
    }
}

impl AudioManager {
    pub fn new() -> Option<Self> {
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            Some(Self { enumerator })
        }
    }

    fn endpoint(&self) -> Option<IAudioEndpointVolume> {
        unsafe {
            let dev = self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
        }
    }

    pub fn master(&self) -> MasterInfo {
        let Some(ep) = self.endpoint() else { return MasterInfo { volume: 0.0, muted: false }; };
        unsafe {
            let volume = ep.GetMasterVolumeLevelScalar().unwrap_or(0.0).clamp(0.0, 1.0);
            let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            MasterInfo { volume, muted }
        }
    }

    pub fn set_master(&self, v: f32) {
        if let Some(ep) = self.endpoint() {
            unsafe { let _ = ep.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null()); }
        }
    }

    /// Current peak output level of the default render endpoint (0..1).
    pub fn peak(&self) -> f32 {
        let Some(ep) = self.endpoint() else { return 0.0; };
        unsafe {
            match ep.cast::<IAudioMeterInformation>() {
                Ok(meter) => meter.GetPeakValue().unwrap_or(0.0).clamp(0.0, 1.0),
                Err(_) => 0.0,
            }
        }
    }

    pub fn set_master_muted(&self, m: bool) {
        if let Some(ep) = self.endpoint() {
            unsafe { let _ = ep.SetMute(m, std::ptr::null()); }
        }
    }

    pub fn sessions(&self) -> Vec<AudioSession> {
        let mut out = Vec::new();
        let Ok(device) = (unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }) else { return out; };
        let Ok(mgr) = (unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }) else { return out; };
        let Ok(list) = (unsafe { mgr.GetSessionEnumerator() }) else { return out; };
        let count = unsafe { list.GetCount().unwrap_or(0) };
        for i in 0..count {
            let Ok(ctrl) = (unsafe { list.GetSession(i) }) else { continue; };
            let c2: IAudioSessionControl2 = match ctrl.cast() { Ok(c) => c, Err(_) => continue };
            let Ok(simple) = ctrl.cast::<ISimpleAudioVolume>() else { continue; };
            let pid = unsafe { c2.GetProcessId().unwrap_or(0) };
            if pid == 0 { continue; }
            let active = unsafe { ctrl.GetState().map(|s| s == AudioSessionStateActive).unwrap_or(false) };
            let vol = unsafe { simple.GetMasterVolume().unwrap_or(0.0) };
            let muted = unsafe { simple.GetMute().map(|b| b.as_bool()).unwrap_or(false) };
            let icon_path = unsafe { ctrl.GetIconPath().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s }).unwrap_or_default() };
            let (name, exe_path) = process_info(pid).unwrap_or_else(|| (format!("App {}", pid), String::new()));
            out.push(AudioSession { pid, name, exe_path, icon_path, volume: vol, muted, active, simple, ctrl: Some(c2) });
        }
        // merge duplicate PIDs (Chromium creates several audio sessions)
        let mut merged: Vec<AudioSession> = Vec::new();
        for s in out {
            if let Some(existing) = merged.iter_mut().find(|m| m.pid == s.pid) {
                existing.active |= s.active;
                if s.active { existing.volume = s.volume; existing.muted = s.muted; existing.simple = s.simple; existing.ctrl = s.ctrl; }
            } else { merged.push(s); }
        }
        merged.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        merged.truncate(8);
        merged
    }
}
