use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Media::MediaPlaybackAutoRepeatMode;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::win::*;

pub struct Boxed<T>(pub T);
unsafe impl<T> Send for Boxed<T> {}
unsafe impl<T> Sync for Boxed<T> {}

#[derive(Clone)]
pub struct MediaSnapshot {
    pub available: bool,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    pub can_repeat: bool,
    pub can_shuffle: bool,
    pub repeat_mode: i32,
    pub shuffle: bool,
    pub pos_ms: i64,
    pub dur_ms: i64,
    pub app_id: String,
    pub app_name: String,
    pub thumb_key: u64,
    pub thumb: Arc<Vec<u8>>,
    pub title_seq: u64,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            available: false, title: String::new(), artist: String::new(), playing: false,
            can_play: false, can_pause: false, can_next: false, can_prev: false, can_seek: false,
            can_repeat: false, can_shuffle: false, repeat_mode: 0, shuffle: false,
            pos_ms: 0, dur_ms: 0, app_id: String::new(), app_name: String::new(),
            thumb_key: 0, thumb: Arc::new(Vec::new()), title_seq: 0,
        }
    }
}

pub struct MediaShared {
    pub snap: Mutex<MediaSnapshot>,
    pub session: Mutex<Option<Boxed<GlobalSystemMediaTransportControlsSession>>>,
    hwnd: AtomicIsize,
    generation: AtomicU64,
    thumb_seq: AtomicU64,
    title_seq: AtomicU64,
}

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

fn post(shared: &Arc<MediaShared>, kind: usize) {
    let h = shared.hwnd.load(Ordering::Relaxed);
    if h != 0 {
        unsafe { let _ = PostMessageW(Some(HWND(h as *mut core::ffi::c_void)), WM_APP_MEDIA, WPARAM(kind), LPARAM(0)); }
    }
}

pub fn friendly_app_name(app_id: &str) -> String {
    let low = app_id.to_lowercase();
    let known = [
        ("spotify", "Spotify"), ("chrome", "Google Chrome"), ("msedge", "Microsoft Edge"),
        ("firefox", "Firefox"), ("zunemusic", "Media Player"), ("music.ui", "Media Player"),
        ("vlc", "VLC"), ("foobar", "foobar2000"), ("applemusic", "Apple Music"), ("itunes", "iTunes"),
        ("deezer", "Deezer"), ("tidal", "TIDAL"), ("youtube", "YouTube"), ("opera", "Opera"),
        ("brave", "Brave"), ("vivaldi", "Vivaldi"), ("aimp", "AIMP"), ("winamp", "Winamp"),
        ("mpc-hc", "MPC-HC"), ("mpv", "mpv"), ("potplayer", "PotPlayer"), ("code", "VS Code"),
    ];
    for (k, v) in known { if low.contains(k) { return v.to_string(); } }
    let tail = app_id.rsplit(['!', '\\', '/']).next().unwrap_or(app_id);
    let tail = tail.trim_end_matches(".exe");
    if tail.is_empty() { return "Media".into(); }
    let mut c = tail.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => "Media".into() }
}

fn read_playback(sess: &Session, snap: &mut MediaSnapshot) {
    if let Ok(info) = sess.GetPlaybackInfo() {
        let status = info.PlaybackStatus().unwrap_or(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed);
        snap.playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        if let Ok(c) = info.Controls() {
            snap.can_play = c.IsPlayEnabled().unwrap_or(false);
            snap.can_pause = c.IsPauseEnabled().unwrap_or(false);
            snap.can_next = c.IsNextEnabled().unwrap_or(false);
            snap.can_prev = c.IsPreviousEnabled().unwrap_or(false);
            snap.can_repeat = c.IsRepeatEnabled().unwrap_or(false);
            snap.can_shuffle = c.IsShuffleEnabled().unwrap_or(false);
        }
        snap.repeat_mode = info.AutoRepeatMode().ok().and_then(|r| r.Value().ok()).map(|r| r.0).unwrap_or(0);
        snap.shuffle = info.IsShuffleActive().ok().and_then(|r| r.Value().ok()).unwrap_or(false);
    }
}

fn read_timeline(sess: &Session, snap: &mut MediaSnapshot) {
    if let Ok(t) = sess.GetTimelineProperties() {
        let start = t.StartTime().map(|x| x.Duration).unwrap_or(0);
        let end = t.EndTime().map(|x| x.Duration).unwrap_or(0);
        let max_seek = t.MaxSeekTime().map(|x| x.Duration).unwrap_or(0);
        let min_seek = t.MinSeekTime().map(|x| x.Duration).unwrap_or(0);
        let pos = t.Position().map(|x| x.Duration).unwrap_or(0);
        let dur = if max_seek > 0 { max_seek } else { end - start };
        snap.dur_ms = (dur / 10_000).max(0);
        snap.pos_ms = ((pos - min_seek.max(start)) / 10_000).max(0);
        snap.can_seek = dur >= 10_000_000;
    }
}

fn load_thumbnail(props: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 12 * 1024 * 1024 { return None; }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let _ = reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn refresh_props(shared: &Arc<MediaShared>, sess: &Session) {
    let Ok(props) = sess.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else { return; };
    let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|h| h.to_string()).unwrap_or_else(|_| props.Subtitle().map(|h| h.to_string()).unwrap_or_default());
    let thumb = load_thumbnail(&props);
    let app_id = sess.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
    let mut s = shared.snap.lock().unwrap();
    let title_changed = s.title != title || s.artist != artist || !s.available;
    if title_changed { s.title_seq = shared.title_seq.fetch_add(1, Ordering::SeqCst) + 1; }
    s.title = title; s.artist = artist; s.available = true;
    s.app_id = app_id.clone(); s.app_name = friendly_app_name(&app_id);
    if let Some(bytes) = thumb {
        let key = shared.thumb_seq.fetch_add(1, Ordering::SeqCst) + 1;
        s.thumb_key = key; s.thumb = Arc::new(bytes);
    }
    read_playback(sess, &mut s);
    read_timeline(sess, &mut s);
    drop(s);
    post(shared, if title_changed { 1 } else { 2 });
}

fn refresh_playback(shared: &Arc<MediaShared>, sess: &Session) {
    let mut s = shared.snap.lock().unwrap();
    read_playback(sess, &mut s);
    read_timeline(sess, &mut s);
    drop(s);
    post(shared, 2);
}

fn refresh_timeline(shared: &Arc<MediaShared>, sess: &Session) {
    let mut s = shared.snap.lock().unwrap();
    if !s.available { return; }
    read_timeline(sess, &mut s);
    drop(s);
    post(shared, 3);
}

fn attach_current(shared: &Arc<MediaShared>, manager: &Manager) {
    let mygen = shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let sess = match manager.GetCurrentSession() {
        Ok(s) => s,
        Err(_) => {
            *shared.session.lock().unwrap() = None;
            let mut s = shared.snap.lock().unwrap();
            let was = s.available;
            *s = MediaSnapshot::default();
            let _ = was;
            drop(s);
            post(shared, 4);
            return;
        }
    };
    *shared.session.lock().unwrap() = Some(Boxed(sess.clone()));
    // properties and thumbnail may take a moment; refresh them before marking available
    {
        let mut s = shared.snap.lock().unwrap();
        s.available = true;
        read_playback(&sess, &mut s);
        read_timeline(&sess, &mut s);
        s.app_id = sess.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        s.app_name = friendly_app_name(&s.app_id);
        s.title_seq = shared.title_seq.fetch_add(1, Ordering::SeqCst) + 1;
        s.thumb_key = 0; s.thumb = Arc::new(Vec::new());
    }
    post(shared, 4);

    let s1 = shared.clone();
    let g1 = sess.clone();
    let h_props = TypedEventHandler::<Session, MediaPropertiesChangedEventArgs>::new(move |_sender, _args| {
        if s1.generation.load(Ordering::SeqCst) == mygen { refresh_props(&s1, &g1); }
        Ok(())
    });
    if let Ok(t) = sess.MediaPropertiesChanged(&h_props) {
        // keep the handler alive by leaking nothing: the event source holds a reference until the session is gone
        let _ = t;
    }

    let s2 = shared.clone();
    let g2 = sess.clone();
    let h_play = TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(move |_sender, _args| {
        if s2.generation.load(Ordering::SeqCst) == mygen { refresh_playback(&s2, &g2); }
        Ok(())
    });
    let _ = sess.PlaybackInfoChanged(&h_play);

    let s3 = shared.clone();
    let g3 = sess.clone();
    let h_time = TypedEventHandler::<Session, TimelinePropertiesChangedEventArgs>::new(move |_sender, _args| {
        if s3.generation.load(Ordering::SeqCst) == mygen { refresh_timeline(&s3, &g3); }
        Ok(())
    });
    let _ = sess.TimelinePropertiesChanged(&h_time);

    refresh_props(shared, &sess);
}

pub fn start(hwnd: HWND) -> Arc<MediaShared> {
    let shared = Arc::new(MediaShared {
        snap: Mutex::new(MediaSnapshot::default()),
        session: Mutex::new(None),
        hwnd: AtomicIsize::new(hwnd.0 as isize),
        generation: AtomicU64::new(0),
        thumb_seq: AtomicU64::new(0),
        title_seq: AtomicU64::new(0),
    });
    let s = shared.clone();
    std::thread::Builder::new().name("gsm-media".into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        loop {
            match GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|op| op.get()) {
                Ok(mgr) => {
                    let m1 = mgr.clone(); let s1 = s.clone();
                    let h_cur = TypedEventHandler::<Manager, CurrentSessionChangedEventArgs>::new(move |_sender, _args| {
                        attach_current(&s1, &m1);
                        Ok(())
                    });
                    let _ = mgr.CurrentSessionChanged(&h_cur);
                    let m2 = mgr.clone(); let s2 = s.clone();
                    let h_ses = TypedEventHandler::<Manager, SessionsChangedEventArgs>::new(move |_sender, _args| {
                        // if the current session changed without an event, reattach and refresh metadata
                        let current_id = s2.session.lock().unwrap().as_ref().map(|x| x.0.clone());
                        let now_id = m2.GetCurrentSession().ok();
                        if current_id != now_id {
                            attach_current(&s2, &m2);
                        } else if let Some(cur) = now_id {
                            // session list changed; refresh properties of the current one
                            let mut snap = s2.snap.lock().unwrap();
                            if snap.available { read_playback(&cur, &mut snap); read_timeline(&cur, &mut snap); }
                            drop(snap);
                            post(&s2, 2);
                        }
                        Ok(())
                    });
                    let _ = mgr.SessionsChanged(&h_ses);
                    attach_current(&s, &mgr);
                    // keep manager and event handlers alive for the life of the process
                    loop { std::thread::sleep(Duration::from_secs(3600)); }
                }
                Err(_) => { std::thread::sleep(Duration::from_secs(30)); }
            }
        }
    }).ok();
    shared
}

pub fn current(shared: &MediaShared) -> MediaSnapshot {
    shared.snap.lock().unwrap().clone()
}

pub fn with_session<F: FnOnce(&Session)>(shared: &MediaShared, f: F) -> bool {
    let guard = shared.session.lock().unwrap();
    if let Some(s) = guard.as_ref() { f(&s.0); true } else { false }
}

pub fn toggle_play_pause(shared: &MediaShared) {
    let playing = shared.snap.lock().unwrap().playing;
    with_session(shared, |s| {
        let r = if playing { s.TryPauseAsync().and_then(|o| o.get()) } else { s.TryPlayAsync().and_then(|o| o.get()) };
        let _ = r;
    });
}

pub fn skip_next(shared: &MediaShared) { with_session(shared, |s| { let _ = s.TrySkipNextAsync().and_then(|o| o.get()); }); }
pub fn skip_prev(shared: &MediaShared) { with_session(shared, |s| { let _ = s.TrySkipPreviousAsync().and_then(|o| o.get()); }); }

pub fn cycle_repeat(shared: &MediaShared) {
    let cur = shared.snap.lock().unwrap().repeat_mode;
    let next = match cur { 0 => MediaPlaybackAutoRepeatMode::List, 2 => MediaPlaybackAutoRepeatMode::Track, _ => MediaPlaybackAutoRepeatMode::None };
    with_session(shared, |s| { let _ = s.TryChangeAutoRepeatModeAsync(next).and_then(|o| o.get()); });
    shared.snap.lock().unwrap().repeat_mode = next.0;
}

pub fn toggle_shuffle(shared: &MediaShared) {
    let cur = shared.snap.lock().unwrap().shuffle;
    with_session(shared, |s| { let _ = s.TryChangeShuffleActiveAsync(!cur).and_then(|o| o.get()); });
    shared.snap.lock().unwrap().shuffle = !cur;
}

pub fn seek_ms(shared: &MediaShared, ms: i64) {
    with_session(shared, |s| { let _ = s.TryChangePlaybackPositionAsync(ms * 10_000).and_then(|o| o.get()); });
    shared.snap.lock().unwrap().pos_ms = ms.max(0);
}

pub fn refresh_timeline_now(shared: &MediaShared) -> bool {
    let guard = shared.session.lock().unwrap();
    let Some(s) = guard.as_ref() else { return false; };
    let mut snap = shared.snap.lock().unwrap();
    if !snap.available { return false; }
    read_timeline(&s.0, &mut snap);
    true
}

pub fn open_player(shared: &MediaShared) {
    let app_id = shared.snap.lock().unwrap().app_id.clone();
    if app_id.is_empty() { return; }
    unsafe {
        if std::path::Path::new(&app_id).exists() {
            let w = wide(&app_id);
            let _ = windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(w.as_ptr()), PCWSTR::null(), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
        } else {
            let params = wide(&format!("shell:AppsFolder\\{}", app_id));
            let exe = wide("explorer.exe");
            let _ = windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(exe.as_ptr()), PCWSTR(params.as_ptr()), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
        }
    }
}
