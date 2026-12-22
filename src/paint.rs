use windows_numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::*;

use crate::app::{App, WinKind};
use crate::gfx::{rgba, Rect, Surface};
use crate::icons;

pub use crate::settings_ui::{Hit, SettingId};

pub fn font_family(s: &crate::settings::Settings) -> String {
    s.font_family.split(',').next().unwrap_or("Segoe UI Variable Text").trim().to_string()
}
pub fn primary(dark: bool) -> D2D1_COLOR_F { if dark { rgba(255, 255, 255, 1.0) } else { rgba(0, 0, 0, 0.92) } }
pub fn secondary(dark: bool, a: f32) -> D2D1_COLOR_F { if dark { rgba(255, 255, 255, a) } else { rgba(0, 0, 0, a) } }
pub fn accent_color(app: &App) -> D2D1_COLOR_F { rgba(app.accent.0, app.accent.1, app.accent.2, 1.0) }
pub fn mix(a: D2D1_COLOR_F, b: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}
pub fn with_alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a * a } }

fn backdrop(s: &mut Surface, dark: bool, acrylic: bool) {
    if acrylic { s.clear(rgba(0, 0, 0, 0.0)); }
    else { s.clear(if dark { rgba(32, 32, 32, 1.0) } else { rgba(243, 243, 243, 1.0) }); }
}

fn fluent_rim(s: &mut Surface, w: f32, h: f32, dark: bool) {
    let rim = if dark { rgba(255, 255, 255, 0.09) } else { rgba(0, 0, 0, 0.07) };
    s.stroke_round(0.5, 0.5, w - 1.0, h - 1.0, 8.0, 1.0, rim);
}

fn fluent_slider_thumb(s: &mut Surface, cx: f32, cy: f32, dark: bool, accent: D2D1_COLOR_F) {
    let outer = if dark { rgba(69, 69, 69, 1.0) } else { rgba(255, 255, 255, 1.0) };
    let ring = if dark { rgba(255, 255, 255, 0.14) } else { rgba(0, 0, 0, 0.14) };
    s.fill_circle(cx, cy, 8.0, outer);
    s.stroke_circle(cx, cy, 8.0, 1.0, ring);
    s.fill_circle(cx, cy, 4.5, accent);
}

fn fmt_time(ms: i64) -> String {
    let secs = (ms / 1000).max(0);
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60) }
    else { format!("{}:{:02}", secs / 60, secs % 60) }
}

pub struct MediaLayout {
    pub w: f32, pub h: f32, pub compact: bool, pub seek_visible: bool,
    pub cover: Rect, pub title: Rect, pub artist: Rect, pub title_align: i32,
    pub back: Rect, pub play: Rect, pub next: Rect, pub repeat: Option<Rect>, pub shuffle: Option<Rect>,
    pub app_btn: Option<Rect>, pub close_btn: Option<Rect>,
    pub seek_x: f32, pub seek_w: f32, pub seek_hit: Rect, pub dur_rect: Rect, pub cur_rect: Rect,
}

impl App {
    pub fn media_layout(&mut self) -> MediaLayout {
        let snap = self.last_media_snapshot.clone();
        let s = &self.settings;
        let seek_visible = s.seekbar_enabled && snap.available && snap.can_seek;
        let compact = s.compact_layout;
        let family = font_family(s);
        let _ = family;
        if compact {
            let w = 400.0;
            let h = 60.0 + if seek_visible { 36.0 } else { 0.0 };
            let cover = Rect::new(10.0, 12.0, 36.0, 36.0);
            let info_x = 54.0; let info_w = 182.0;
            let title = Rect::new(info_x, 11.0, info_w, 20.0);
            let artist = Rect::new(info_x, 30.0, info_w, 18.0);
            let controls_x = info_x + info_w + 2.0;
            let back = Rect::new(controls_x, 16.0, 28.0, 28.0);
            let play = Rect::new(back.x + 28.0 + 8.0, 14.0, 32.0, 32.0);
            let next = Rect::new(play.x + 32.0 + 8.0, 16.0, 28.0, 28.0);
            let close_btn = if s.media_flyout_always_display { Some(Rect::new(next.x + 28.0 + 8.0, 16.0, 28.0, 28.0)) } else { None };
            let (seek_x, seek_w) = (65.0, w - 130.0);
            let seek_hit = Rect::new(55.0, h - 39.0, w - 110.0, 36.0);
            MediaLayout {
                w, h, compact, seek_visible, cover, title, artist,
                title_align: if s.center_title_artist { 1 } else { 0 },
                back, play, next, repeat: None, shuffle: None, app_btn: None, close_btn,
                seek_x, seek_w, seek_hit,
                dur_rect: Rect::new(w - 61.0, h - 30.0, 45.0, 18.0),
                cur_rect: Rect::new(16.0, h - 30.0, 45.0, 18.0),
            }
        } else {
            let mut extra: f32 = 0.0;
            if s.repeat_enabled { extra += 36.0; }
            if s.shuffle_enabled { extra += 36.0; }
            if s.player_info_enabled { extra += 90.0; }
            let extra: f32 = extra.max(72.0);
            let w = 310.0 - 72.0 + extra;
            let h = 112.0 + if seek_visible { 36.0 } else { 0.0 };
            let cover = Rect::new(10.0, 10.0, 82.0, 82.0);
            let info_x = 108.0; let info_w = 182.0 - 72.0 + extra - 6.0;
            let title = Rect::new(info_x, 15.0, info_w, 22.0);
            let artist = Rect::new(info_x, 35.0, info_w, 22.0);
            // controls
            let width_back = 28.0; let width_play = 32.0; let gap = 8.0;
            let stack_w = width_back + gap + width_play + gap + 28.0
                + if s.repeat_enabled { gap + 28.0 } else { 0.0 }
                + if s.shuffle_enabled { gap + 28.0 } else { 0.0 };
            let center_controls = s.center_title_artist && !s.player_info_enabled;
            let start_x = if center_controls { info_x + ((info_w - stack_w) / 2.0).max(0.0) } else { info_x };
            let y_row = 68.0;
            let back = Rect::new(start_x, y_row, 28.0, 28.0);
            let play = Rect::new(back.x + 28.0 + gap, y_row - 2.0, 32.0, 32.0);
            let next = Rect::new(play.x + 32.0 + gap, y_row, 28.0, 28.0);
            let mut cur_x = next.x + 28.0 + gap;
            let repeat = if s.repeat_enabled { let r = Rect::new(cur_x, y_row, 28.0, 28.0); cur_x += 28.0 + gap; Some(r) } else { None };
            let shuffle = if s.shuffle_enabled { Some(Rect::new(cur_x, y_row, 28.0, 28.0)) } else { None };
            let app_btn = if s.player_info_enabled { Some(Rect::new(w - 8.0 - 90.0, y_row, 90.0, 28.0)) } else { None };
            let close_btn = if s.media_flyout_always_display { Some(Rect::new(w - 36.0, 8.0, 28.0, 28.0)) } else { None };
            let (seek_x, seek_w) = (65.0, w - 130.0);
            MediaLayout {
                w, h, compact, seek_visible, cover, title, artist,
                title_align: if s.center_title_artist { 1 } else { 0 },
                back, play, next, repeat, shuffle, app_btn, close_btn,
                seek_x, seek_w, seek_hit: Rect::new(55.0, h - 39.0, w - 110.0, 36.0),
                dur_rect: Rect::new(w - 61.0, h - 30.0, 45.0, 18.0),
                cur_rect: Rect::new(16.0, h - 30.0, 45.0, 18.0),
            }
        }
    }

    pub fn paint_media(&mut self, s: &mut Surface) {
        let l = self.media_layout();
        let snap = self.last_media_snapshot.clone();
        let dark = self.dark;
        let acrylic = self.settings.media_flyout_acrylic_window_enabled;
        let family = font_family(&self.settings);
        let accent = accent_color(self);
        let prim = primary(dark);
        let sec = secondary(dark, 0.5);
        let dy = self.slide_offset(WinKind::Media);
        if s.begin().is_err() { return; }
        backdrop(s, dark, acrylic);
        let _ = s.load_art_checked(&self.gfx, &snap.thumb, snap.thumb_key);
        let _ = dy;

        // blurred cover backgrounds
        if self.settings.media_flyout_background_blur > 0 && snap.thumb_key != 0 {
            let op = match self.settings.media_flyout_background_blur { 1 => 0.42, 2 => 0.5, 3 => 0.6, _ => 0.0 };
            if op > 0.0 {
                s.draw_small_art(&self.gfx, 0.0, 0.0, l.w, l.h, op);
                let veil = if dark { rgba(22, 22, 22, 0.50) } else { rgba(243, 243, 243, 0.55) };
                s.fill_round(0.0, 0.0, l.w, l.h, 0.0, veil);
            }
        }

        // album art
        let cover_rad = if l.compact { 5.0 } else { 6.0 };
        if snap.available && snap.thumb_key != 0 && s.draw_art(&self.gfx, l.cover.x, l.cover.y, l.cover.w, l.cover.h, cover_rad, 1.0) {
            s.stroke_round(l.cover.x + 0.5, l.cover.y + 0.5, l.cover.w - 1.0, l.cover.h - 1.0, cover_rad, 1.0, if dark { rgba(255, 255, 255, 0.10) } else { rgba(0, 0, 0, 0.08) });
        } else {
            let tint = if snap.available { with_alpha(accent, 1.0) } else { with_alpha(prim, 0.08) };
            s.fill_round(l.cover.x, l.cover.y, l.cover.w, l.cover.h, cover_rad, with_alpha(tint, if dark { 0.28 } else { 0.18 }));
            icons::music_note(s, &mut self.gfx, l.cover.x + l.cover.w / 2.0, l.cover.y + l.cover.h / 2.0, l.cover.w * 0.42, with_alpha(accent, 0.9));
        }

        let title = if snap.available && !snap.title.is_empty() { snap.title.clone() } else { self.i18n.t("NoMediaPlaying") };
        s.text(&mut self.gfx, &title, l.title.x, l.title.y, l.title.w, l.title.h, 14.0, 500, &family, prim, l.title_align);
        s.text(&mut self.gfx, &snap.artist, l.artist.x, l.artist.y, l.artist.w, l.artist.h, 14.0, 500, &family, sec, l.title_align);

        // playback controls
        let c_play = if !snap.available || !(snap.can_play || snap.can_pause) { 0.35 } else { 1.0 };
        let c_skip = if !snap.available || !(snap.can_next || snap.can_prev) { 0.35 } else { 1.0 };
        icons::prev(s, &mut self.gfx, l.back.x + 14.0, l.back.y + 14.0, 18.0, with_alpha(prim, c_skip));
        icons::next(s, &mut self.gfx, l.next.x + 14.0, l.next.y + 14.0, 18.0, with_alpha(prim, c_skip));
        // play button circle with album-dominant or system accent
        let use_art_accent = self.settings.use_album_art_as_accent_color && snap.thumb_key != 0;
        let media_accent = if use_art_accent {
            let (r, g, b) = s.dominant;
            rgba((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 1.0)
        } else {
            accent
        };
        let btn_color = media_accent;
        let pcx = l.play.x + 16.0; let pcy = l.play.y + 16.0;
        s.fill_circle(pcx, pcy, 16.0, with_alpha(btn_color, c_play));
        let lum = 0.299 * btn_color.r + 0.587 * btn_color.g + 0.114 * btn_color.b;
        let icon_c = if lum > 0.60 { rgba(0, 0, 0, c_play) } else { rgba(255, 255, 255, c_play) };
        if snap.playing { icons::pause(s, &mut self.gfx, pcx, pcy, 13.0, icon_c); }
        else { icons::play(s, &mut self.gfx, pcx, pcy, 14.0, icon_c); }
        if let Some(r) = l.repeat {
            let enabled = snap.available && snap.can_repeat;
            let col = with_alpha(prim, if !enabled { 0.35 } else if snap.repeat_mode == 0 { 0.50 } else { 1.0 });
            icons::repeat(s, &mut self.gfx, r.x + 14.0, r.y + 14.0, 18.0, snap.repeat_mode, col);
        }
        if let Some(r) = l.shuffle {
            let enabled = snap.available && snap.can_shuffle;
            let col = with_alpha(prim, if !enabled { 0.35 } else if snap.shuffle { 1.0 } else { 0.50 });
            icons::shuffle(s, &mut self.gfx, r.x + 14.0, r.y + 14.0, 18.0, snap.shuffle, col);
        }
        if let Some(r) = l.app_btn {
            // app badge + name
            let badge_c = app_badge_color(&snap.app_id, accent);
            let cx = r.x + 14.0; let cy = r.y + 14.0;
            s.fill_circle(cx, cy, 6.5, badge_c);
            let initial: String = snap.app_name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "M".to_string());
            s.text(&mut self.gfx, &initial, cx - 6.5, cy - 7.0, 13.0, 14.0, 8.0, 700, &family, rgba(255, 255, 255, 0.95), 1);
            let name_x = r.x + 26.0; let name_w = r.w - 26.0;
            s.text(&mut self.gfx, &snap.app_name, name_x, r.y, name_w, r.h, 10.5, 400, &family, with_alpha(prim, 0.55), 0);
        }
        if let Some(r) = l.close_btn {
            icons::close(s, &mut self.gfx, r.x + 14.0, r.y + 14.0, 16.0, prim);
        }

        // seekbar
        if l.seek_visible {
            let ratio = if self.drag_seek { self.drag_ratio } else if snap.dur_ms > 0 { (snap.pos_ms as f32 / snap.dur_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
            let yc = l.h - 21.0;
            let track_c = with_alpha(primary(dark), 0.25);
            s.fill_round(l.seek_x, yc - 1.5, l.seek_w, 3.0, 1.5, track_c);
            s.fill_round(l.seek_x, yc - 1.5, (l.seek_w * ratio).max(0.0), 3.0, 1.5, media_accent);
            let tx = l.seek_x + l.seek_w * ratio;
            fluent_slider_thumb(s, tx, yc, dark, media_accent);
            let cur_ms = if self.drag_seek { (ratio as f64 * snap.dur_ms as f64) as i64 } else { snap.pos_ms };
            s.text(&mut self.gfx, &fmt_time(cur_ms), l.cur_rect.x, l.cur_rect.y, l.cur_rect.w, l.cur_rect.h, 12.0, 400, &family, sec, 0);
            s.text(&mut self.gfx, &fmt_time(snap.dur_ms), l.dur_rect.x, l.dur_rect.y, l.dur_rect.w, l.dur_rect.h, 12.0, 400, &family, sec, 2);
        }

        let _ = s.rt;
        fluent_rim(s, l.w, l.h, dark);
        s.end();
    }

    pub fn next_up_size(&mut self, title: &str, artist: &str) -> (f32, f32) {
        let family = font_family(&self.settings);
        let label = self.i18n.t("NextUpWindow_UpNextText");
        let label_w = self.gfx.measure(&label, 12.0, 500, &family) + 2.0 + 14.0;
        let tw = self.gfx.measure(title, 14.0, 500, &family).max(self.gfx.measure(artist, 14.0, 500, &family)) + 8.0;
        let w = (label_w + 12.0 + 38.0 + 6.0 + tw + 12.0).clamp(200.0, 400.0);
        (w.ceil(), 50.0)
    }

    pub fn paint_next(&mut self, s: &mut Surface) {
        let snap = self.last_media_snapshot.clone();
        let dark = self.dark;
        let acrylic = self.settings.next_up_acrylic_window_enabled;
        let family = font_family(&self.settings);
        let prim = primary(dark); let sec = secondary(dark, 0.5);
        let accent = accent_color(self);
        let w = s.w; let h = 50.0;
        let dy = self.slide_offset(WinKind::NextUp);
        if s.begin().is_err() { return; }
        backdrop(s, dark, acrylic);
        let _ = s.load_art_checked(&self.gfx, &snap.thumb, snap.thumb_key);
        let _ = dy;
        let label = self.i18n.t("NextUpWindow_UpNextText");
        let lw = self.gfx.measure(&label, 12.0, 500, &family) + 2.0 + 14.0;
        icons::music_note(s, &mut self.gfx, 12.0 + 7.0, 25.0, 14.0, prim);
        s.text(&mut self.gfx, &label, 12.0 + 16.0, 0.0, lw, h, 12.0, 500, &family, prim, 0);
        let cover_x = 12.0 + lw + 12.0; let cover = Rect::new(cover_x, 6.0, 38.0, 38.0);
        if snap.thumb_key != 0 && s.draw_art(&self.gfx, cover.x, cover.y, cover.w, cover.h, 5.0, 1.0) {
            s.stroke_round(cover.x + 0.5, cover.y + 0.5, cover.w - 1.0, cover.h - 1.0, 5.0, 1.0, if dark { rgba(255, 255, 255, 0.10) } else { rgba(0, 0, 0, 0.08) });
        } else {
            s.fill_round(cover.x, cover.y, cover.w, cover.h, 5.0, with_alpha(prim, 0.08));
            icons::music_note(s, &mut self.gfx, cover.x + 19.0, cover.y + 19.0, 20.0, with_alpha(accent, 0.9));
        }
        let info_x = cover_x + 38.0 + 6.0; let info_w = w - info_x - 10.0;
        s.text(&mut self.gfx, &snap.title, info_x, 5.0, info_w, 20.0, 14.0, 500, &family, prim, 0);
        s.text(&mut self.gfx, &snap.artist, info_x, 24.0, info_w, 20.0, 14.0, 500, &family, sec, 0);
        let _ = s.rt;
        fluent_rim(s, w, h, dark);
        s.end();
    }

    pub fn lock_metrics(&mut self) -> (f32, f32) {
        let family = font_family(&self.settings);
        let bold = self.settings.lock_keys_bold_ui;
        let weight = if bold { 600 } else { 400 };
        let tw = self.gfx.measure(&self.lock_text, 14.0, weight, &family);
        let w = (tw + 74.0).max(160.0);
        (w.ceil(), 50.0)
    }

    pub fn paint_lock(&mut self, s: &mut Surface) {
        let dark = self.dark;
        let acrylic = self.settings.lock_keys_acrylic_window_enabled;
        let family = font_family(&self.settings);
        let bold = self.settings.lock_keys_bold_ui;
        let weight = if bold { 600 } else { 400 };
        let prim = primary(dark);
        let accent = accent_color(self);
        let w = s.w; let h = 50.0;
        let dy = self.slide_offset(WinKind::Lock);
        let now = self.now_ms();
        let dur = (self.anim_duration() / 1.5).max(1.0);
        let p = if self.settings.lock_keys_animated {
            (((now - self.lock_anim_start) as f32) / dur).clamp(0.0, 1.0)
        } else { 1.0 };
        let cp = 1.0 - (1.0 - p) * (1.0 - p);
        self.lock_anim_p = cp;
        let on = self.lock_on;
        if s.begin().is_err() { return; }
        backdrop(s, dark, acrylic);
        let _ = s.rt;
        icons::lock(s, &mut self.gfx, 27.0, 22.0, 22.0, on, prim);
        let text = self.lock_text.clone();
        s.text(&mut self.gfx, &text, 44.0, 5.0, w - 56.0, 30.0, 14.0, weight, &family, prim, 1);
        let from_w = if on { 36.0 } else { 60.0 }; let to_w = if on { 60.0 } else { 36.0 };
        let iw = from_w + (to_w - from_w) * cp;
        let from_o = if on { 0.2 } else { 1.0 }; let to_o = if on { 1.0 } else { 0.2 };
        let io = from_o + (to_o - from_o) * cp;
        s.fill_round(w / 2.0 - iw / 2.0, h - 10.0, iw, 3.0, 1.5, with_alpha(accent, io));
        let _ = s.rt;
        fluent_rim(s, w, h, dark);
        s.end();
    }

    pub fn volume_layout(&mut self) -> VolumeLayout {
        let w = 240.0;
        let expanded = self.vol_expanded && self.settings.volume_mixer_enabled;
        let mute_btn = Rect::new(4.0, 7.0, 36.0, 36.0);
        let master_slider = Rect::new(44.0, 7.0, w - 44.0 - 66.0, 36.0);
        let chevron_btn = if self.settings.volume_mixer_enabled { Some(Rect::new(w - 38.0, 7.0, 32.0, 36.0)) } else { None };
        let mut session_sliders = Vec::new();
        let mut session_mute_btns = Vec::new();
        let mut rows = Vec::new();
        let mut brightness_sliders = Vec::new();
        let mut brightness_rows = Vec::new();
        let mut brightness_header_y = None;
        let n = self.sessions.len().min(5);
        let mon_n = self.monitors.len().min(4);
        let h = if expanded {
            for i in 0..n {
                let y = 92.0 + i as f32 * 36.0;
                rows.push(y);
                session_mute_btns.push(Rect::new(8.0, y, 32.0, 36.0));
                session_sliders.push(Rect::new(48.0, y, w - 48.0 - 52.0, 36.0));
            }
            let base = if n > 0 { 98.0 + n as f32 * 36.0 } else { 98.0 + 20.0 };
            if mon_n > 0 {
                brightness_header_y = Some(base);
                for i in 0..mon_n {
                    let y = base + 36.0 + i as f32 * 36.0;
                    brightness_rows.push(y);
                    brightness_sliders.push(Rect::new(48.0, y, w - 48.0 - 52.0, 36.0));
                }
                base + 36.0 + mon_n as f32 * 36.0 + 6.0
            } else {
                base
            }
        } else { 50.0 };
        VolumeLayout {
            w, h, expanded, mute_btn, master_slider, chevron_btn,
            session_sliders, session_mute_btns, rows,
            brightness_sliders, brightness_rows, brightness_header_y,
        }
    }

    pub fn paint_volume(&mut self, s: &mut Surface) {
        let vl = self.volume_layout();
        let dark = self.dark;
        let acrylic = self.settings.volume_mixer_acrylic_window_enabled;
        let family = font_family(&self.settings);
        let prim = primary(dark); let sec = secondary(dark, 0.5);
        let accent = accent_color(self);
        let w = vl.w; let h = vl.h;
        let dx = self.slide_offset(WinKind::Volume);
        let _ = dx;
        let master = self.master;
        if s.begin().is_err() { return; }
        backdrop(s, dark, acrylic);
        let _ = s.rt;

        // master row
        icons::speaker(s, &mut self.gfx, 22.0, 25.0, 18.0, master.volume, master.muted, prim);
        let track_x = vl.master_slider.x + 6.0; let track_w = vl.master_slider.w - 12.0; let yc = 25.0;
        s.fill_round(track_x, yc - 2.0, track_w, 4.0, 2.0, with_alpha(primary(dark), 0.22));
        s.fill_round(track_x, yc - 2.0, (track_w * master.volume).max(0.0), 4.0, 2.0, accent);
        fluent_slider_thumb(s, track_x + track_w * master.volume, yc, dark, accent);
        let pct = format!("{}", (master.volume * 100.0).round() as i32);
        s.text(&mut self.gfx, &pct, w - 68.0, 10.0, 30.0, 28.0, 14.0, 400, &family, prim, 1);
        if let Some(cb) = vl.chevron_btn {
            let cx = cb.x + 16.0; let cy = cb.y + 18.0;
            if vl.expanded { icons::chevron_up(s, &mut self.gfx, cx, cy, 16.0, prim); }
            else { icons::chevron_down(s, &mut self.gfx, cx, cy, 16.0, prim); }
        }

        if vl.expanded {
            s.line(0.0, 56.0, w, 56.0, 1.0, with_alpha(primary(dark), 0.10));
            let header = self.vol_hover_row
                .and_then(|i| self.sessions.get(i))
                .map(|sess| sess.name.clone())
                .unwrap_or_else(|| self.i18n.t("VolumeMixerSectionTitle"));
            let header_col = if self.vol_hover_row.is_some() { accent } else { prim };
            s.text(&mut self.gfx, &header, 16.0, 63.0, w - 32.0, 24.0, 14.0, 500, &family, header_col, 0);
            for (i, row_y) in vl.rows.iter().enumerate() {
                let Some(sess) = self.sessions.get(i) else { continue; };
                if self.vol_hover_row == Some(i) {
                    s.fill_round(8.0, row_y + 2.0, w - 16.0, 32.0, 6.0, with_alpha(prim, if dark { 0.08 } else { 0.05 }));
                } else if self.settings.volume_mixer_highlight_active_apps && sess.active {
                    s.fill_round(8.0, row_y + 2.0, w - 16.0, 32.0, 6.0, with_alpha(accent, 0.12));
                }
                let cx = 22.0; let cy = row_y + 18.0;
                let exe_path = sess.exe_path.clone();
                let icon_path = sess.icon_path.clone();
                let icon_alpha = if sess.muted { 0.45 } else { 1.0 };
                if !s.draw_exe_icon(&self.gfx, &exe_path, &icon_path, cx - 10.0, cy - 10.0, 20.0, icon_alpha) {
                    // Clean Fluent 2 generic app window icon
                    let gc = with_alpha(prim, if sess.muted { 0.35 } else { 0.72 });
                    s.fill_round(cx - 8.5, cy - 7.0, 17.0, 14.0, 2.5, with_alpha(prim, 0.08));
                    s.stroke_round(cx - 8.5, cy - 7.0, 17.0, 14.0, 2.5, 1.4, gc);
                    s.line(cx - 8.0, cy - 2.5, cx + 8.0, cy - 2.5, 1.2, gc);
                }
                let sl = vl.session_sliders[i];
                let tx = sl.x + 6.0; let tw = sl.w - 12.0;
                s.fill_round(tx, cy - 2.0, tw, 4.0, 2.0, with_alpha(primary(dark), 0.22));
                s.fill_round(tx, cy - 2.0, (tw * sess.volume).max(0.0), 4.0, 2.0, accent);
                fluent_slider_thumb(s, tx + tw * sess.volume, cy, dark, accent);
                let spct = format!("{}", (sess.volume * 100.0).round() as i32);
                s.text(&mut self.gfx, &spct, w - 50.0, row_y + 8.0, 34.0, 20.0, 12.0, 400, &family, with_alpha(prim, 0.85), 1);
            }
            if let Some(hy) = vl.brightness_header_y {
                s.line(0.0, hy, w, hy, 1.0, with_alpha(primary(dark), 0.10));
                let bheader = self.vol_hover_mon
                    .and_then(|i| self.monitors.get(i))
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Brightness".to_string());
                let bh_col = if self.vol_hover_mon.is_some() { accent } else { prim };
                s.text(&mut self.gfx, &bheader, 16.0, hy + 7.0, w - 32.0, 24.0, 14.0, 500, &family, bh_col, 0);
                for (i, row_y) in vl.brightness_rows.iter().enumerate() {
                    let Some(mon) = self.monitors.get(i) else { continue; };
                    if self.vol_hover_mon == Some(i) {
                        s.fill_round(8.0, row_y + 2.0, w - 16.0, 32.0, 6.0, with_alpha(prim, if dark { 0.08 } else { 0.05 }));
                    }
                    let cx = 22.0; let cy = row_y + 18.0;
                    icons::sun(s, &mut self.gfx, cx, cy, 18.0, with_alpha(prim, 0.85));
                    let sl = vl.brightness_sliders[i];
                    let tx = sl.x + 6.0; let tw = sl.w - 12.0;
                    s.fill_round(tx, cy - 2.0, tw, 4.0, 2.0, with_alpha(primary(dark), 0.22));
                    s.fill_round(tx, cy - 2.0, (tw * mon.ratio).max(0.0), 4.0, 2.0, accent);
                    fluent_slider_thumb(s, tx + tw * mon.ratio, cy, dark, accent);
                    let bpct = format!("{}", (mon.ratio * 100.0).round() as i32);
                    s.text(&mut self.gfx, &bpct, w - 50.0, row_y + 8.0, 34.0, 20.0, 12.0, 400, &family, with_alpha(prim, 0.85), 1);
                }
            }
        }
        let _ = s.rt;
        fluent_rim(s, w, h, dark);
        s.end();
    }

    pub fn paint_taskbar(&mut self, s: &mut Surface) {
        let snap = self.last_media_snapshot.clone();
        let dark = self.dark;
        let family = font_family(&self.settings);
        let prim = primary(dark);
        let sec = secondary(dark, if dark { 0.68 } else { 0.62 });
        let accent = accent_color(self);
        let w = s.w; let h = s.h.max(40.0);
        if s.begin().is_err() { return; }
        // Fully transparent window backdrop (extended glass frame) so the pill blends seamlessly onto the taskbar.
        s.clear(rgba(0, 0, 0, 0.0));
        if !self.session_allowed(&snap) {
            icons::music_note(s, &mut self.gfx, w.min(40.0) / 2.0, h / 2.0, 20.0, with_alpha(accent, 0.95));
            s.end();
            return;
        }
        let _ = s.load_art_checked(&self.gfx, &snap.thumb, snap.thumb_key);
        let vis_w = if self.settings.taskbar_visualizer_enabled { 62.0 } else { 0.0 };
        let vis_left = self.settings.taskbar_visualizer_position == 0;
        let controls_on = self.settings.taskbar_widget_controls_enabled;
        let ctrl_left = controls_on && self.settings.taskbar_widget_controls_position == 0;
        let base_x = if vis_left { vis_w } else { 0.0 };
        let block_x = base_x;
        let block_w = w - vis_w;

        // Album-art dominant color tint (only when "Use Album Art as Accent Color" is enabled).
        let use_art_accent = self.settings.use_album_art_as_accent_color && snap.thumb_key != 0;
        let cover_col = if use_art_accent {
            let (mut r, mut g, mut b) = s.dominant;
            let lum = 0.299 * r + 0.587 * g + 0.114 * b;
            if !dark && lum > 0.72 {
                let k = 0.62;
                r *= k; g *= k; b *= k;
            } else if dark && lum < 0.30 {
                r = (r * 1.45 + 0.12).min(1.0);
                g = (g * 1.45 + 0.12).min(1.0);
                b = (b * 1.45 + 0.12).min(1.0);
            }
            D2D1_COLOR_F { r, g, b, a: 1.0 }
        } else {
            accent
        };

        // Subtle Fluent 2 pill surface: transparent (embedded), album-tinted, or neutral frosted.
        if self.settings.taskbar_widget_transparent {
            if self.taskbar_hover {
                let hover_bg = if dark { rgba(255, 255, 255, 0.08) } else { rgba(255, 255, 255, 0.28) };
                s.fill_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, hover_bg);
            }
        } else if use_art_accent {
            let bg_alpha = if self.taskbar_hover { if dark { 0.26 } else { 0.24 } } else { if dark { 0.18 } else { 0.16 } };
            let pill_bg = with_alpha(cover_col, bg_alpha);
            let pill_stroke = with_alpha(cover_col, if dark { 0.30 } else { 0.24 });
            let base_veil = if dark { rgba(18, 18, 18, 0.22) } else { rgba(255, 255, 255, 0.36) };
            s.fill_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, base_veil);
            s.fill_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, pill_bg);
            s.stroke_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, 1.0, pill_stroke);
        } else {
            let pill_bg = if self.taskbar_hover {
                if dark { rgba(255, 255, 255, 0.11) } else { rgba(255, 255, 255, 0.52) }
            } else {
                if dark { rgba(255, 255, 255, 0.06) } else { rgba(255, 255, 255, 0.30) }
            };
            let pill_stroke = if dark { rgba(255, 255, 255, 0.09) } else { rgba(0, 0, 0, 0.06) };
            s.fill_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, pill_bg);
            s.stroke_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, 1.0, pill_stroke);
        }

        if self.settings.taskbar_widget_background_blur && snap.thumb_key != 0 {
            if let Some((layer, _geo)) = s.push_round_clip_public(&self.gfx, 0.5, 0.5, w - 1.0, h - 1.0, 6.0) {
                s.draw_small_art(&self.gfx, 0.0, 0.0, w, h, 0.30);
                unsafe { let _ = s.rt.PopLayer(); }
                drop(layer);
            }
            let veil = if dark { rgba(20, 20, 20, 0.38) } else { rgba(248, 248, 248, 0.38) };
            s.fill_round(0.5, 0.5, w - 1.0, h - 1.0, 6.0, veil);
        }

        let controls_x = if controls_on { if ctrl_left { block_x + 4.0 } else { block_x + block_w - 96.0 } } else { block_x + block_w };
        let cover_sz = 32.0;
        let cover_x = if ctrl_left { block_x + 100.0 } else { block_x + 6.0 };
        let cover_y = (h - cover_sz) / 2.0;
        let cover = Rect::new(cover_x, cover_y, cover_sz, cover_sz);
        let text_x = cover_x + cover_sz + 8.0;
        let text_w = ((if ctrl_left { block_x + block_w - 6.0 } else { controls_x - 6.0 }) - text_x).max(0.0);
        if snap.thumb_key != 0 && s.draw_art(&self.gfx, cover.x, cover.y, cover_sz, cover_sz, 5.0, 1.0) {
        } else {
            s.fill_round(cover.x, cover.y, cover_sz, cover_sz, 5.0, with_alpha(accent, 0.22));
            icons::music_note(s, &mut self.gfx, cover.x + cover_sz / 2.0, cover.y + cover_sz / 2.0, 18.0, with_alpha(accent, 0.95));
        }
        s.text(&mut self.gfx, &snap.title, text_x, 4.0, text_w, 16.0, 12.5, 500, &family, prim, 0);
        s.text(&mut self.gfx, &snap.artist, text_x, 19.0, text_w, 16.0, 11.5, 400, &family, sec, 0);
        if controls_on {
            let cy = h / 2.0;
            icons::prev(s, &mut self.gfx, controls_x + 16.0, cy, 15.0, prim);
            if snap.playing { icons::pause(s, &mut self.gfx, controls_x + 48.0, cy, 12.5, prim); }
            else { icons::play(s, &mut self.gfx, controls_x + 48.0, cy, 13.5, prim); }
            icons::next(s, &mut self.gfx, controls_x + 80.0, cy, 15.0, prim);
        }
        if !snap.playing && self.settings.taskbar_widget_show_pause_overlay {
            s.fill_circle(cover.x + cover_sz / 2.0, cover.y + cover_sz / 2.0, 9.0, rgba(0, 0, 0, 0.55));
            icons::pause(s, &mut self.gfx, cover.x + cover_sz / 2.0, cover.y + cover_sz / 2.0, 8.0, rgba(255, 255, 255, 0.95));
        }
        if self.settings.taskbar_widget_show_media_player_icon && !snap.app_id.is_empty() {
            let bx = cover.x + cover_sz - 3.5;
            let by = cover.y + cover_sz - 3.5;
            let badge_c = app_badge_color(&snap.app_id, accent);
            s.fill_circle(bx, by, 5.0, if dark { rgba(28, 28, 28, 0.95) } else { rgba(248, 248, 248, 0.95) });
            s.fill_circle(bx, by, 3.8, badge_c);
        }
        let ratio = if snap.dur_ms > 0 { (snap.pos_ms as f32 / snap.dur_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
        match self.settings.taskbar_widget_seekbar_mode {
            1 => {
                s.fill_round(6.0, h - 2.5, w - 12.0, 2.0, 1.0, with_alpha(primary(dark), 0.18));
                s.fill_round(6.0, h - 2.5, ((w - 12.0) * ratio).max(0.0), 2.0, 1.0, accent);
            }
            2 => {
                let cx = cover.x + cover_sz / 2.0; let cy = cover.y + cover_sz / 2.0; let r = cover_sz / 2.0 + 1.5;
                let pts: Vec<(f32, f32)> = (0..=36).map(|i| { let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 36.0) * std::f32::consts::TAU; (cx + a.cos() * r, cy + a.sin() * r) }).collect();
                s.stroke_polyline(&self.gfx, &pts, false, 1.2, with_alpha(primary(dark), 0.18));
                let n = ((ratio * 36.0).ceil() as usize).clamp(0, 36);
                if n >= 1 { s.stroke_polyline(&self.gfx, &pts[..=n.min(36)], false, 2.0, accent); }
            }
            _ => {}
        }
        // Refined Fluent 2 visualizer bars (real WASAPI loopback FFT with smooth attack/release)
        if self.settings.taskbar_visualizer_enabled {
            let vx0 = if vis_left { 8.0 } else { block_x + block_w + 4.0 };
            let area_w = 50.0;
            let bars = self.settings.taskbar_visualizer_bar_count.clamp(3, crate::visualizer::MAX_BANDS as i32) as usize;
            let baseline = self.settings.taskbar_visualizer_baseline;
            let centered = self.settings.taskbar_visualizer_centered_bars;
            let bw = self.settings.taskbar_visualizer_bar_width.clamp(1, 5) as f32;
            let gap = ((area_w - bars as f32 * bw) / (bars.max(2) - 1) as f32).clamp(1.0, 3.5);
            let total = bars as f32 * bw + (bars as f32 - 1.0) * gap;
            let start = vx0 + (area_w - total) / 2.0;
            let any_active = self.vis_bars[..bars].iter().any(|&v| v > 0.004);
            let bar_color = with_alpha(cover_col, if dark { 0.94 } else { 0.90 });
            if !snap.playing && !any_active {
                if baseline && !self.settings.taskbar_visualizer_baseline_auto_hide {
                    let by = if centered { h / 2.0 - 0.75 } else { h - 8.5 };
                    s.fill_round(start, by, total, 1.5, 0.75, with_alpha(primary(dark), 0.35));
                }
            } else {
                let min_h = 3.0;
                let max_h = (h - 14.0).max(min_h);
                for i in 0..bars {
                    let level = self.vis_bars[i].clamp(0.0, 1.0);
                    let bh = min_h + (max_h - min_h) * level;
                    let x = start + i as f32 * (bw + gap);
                    let y = if centered { h / 2.0 - bh / 2.0 } else { h - 7.0 - bh };
                    s.fill_round(x, y, bw, bh, bw * 0.5, bar_color);
                }
            }
        }
        s.end();
    }
}

pub struct VolumeLayout {
    pub w: f32, pub h: f32, pub expanded: bool,
    pub mute_btn: Rect, pub master_slider: Rect, pub chevron_btn: Option<Rect>,
    pub session_sliders: Vec<Rect>, pub session_mute_btns: Vec<Rect>, pub rows: Vec<f32>,
    pub brightness_sliders: Vec<Rect>, pub brightness_rows: Vec<f32>, pub brightness_header_y: Option<f32>,
}

pub fn app_badge_color(app_id: &str, accent: D2D1_COLOR_F) -> D2D1_COLOR_F {
    let low = app_id.to_lowercase();
    if low.contains("spotify") { rgba(30, 215, 96, 1.0) }
    else if low.contains("chrome") { rgba(66, 133, 244, 1.0) }
    else if low.contains("edge") { rgba(0, 120, 212, 1.0) }
    else if low.contains("firefox") { rgba(255, 113, 0, 1.0) }
    else if low.contains("zune") || low.contains("music") { rgba(0, 150, 190, 1.0) }
    else if low.contains("vlc") { rgba(255, 136, 0, 1.0) }
    else { accent }
}
