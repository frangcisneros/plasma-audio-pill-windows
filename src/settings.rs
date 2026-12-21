use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn t() -> bool { true }
fn default_lang() -> String { "system".into() }
fn default_font() -> String { "Segoe UI Variable Text, Segoe UI".into() }
fn default_duration() -> i32 { 3000 }
fn default_animation_speed() -> i32 { 2 }
fn default_easing() -> i32 { 2 }
fn default_acrylic_opacity() -> u32 { 175 }
fn default_scroll_speed() -> i32 { 20 }
fn default_visualizer_bars() -> i32 { 10 }
fn default_visualizer_bar_width() -> i32 { 2 }
fn default_visualizer_sensitivity() -> i32 { 2 }
fn default_visualizer_peak() -> i32 { 3 }
fn default_controls_position() -> i32 { 1 }
fn default_visualizer_position() -> i32 { 1 }
fn default_scroll_volume() -> i32 { 1 }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // General / media flyout
    pub app_theme: i32,
    pub app_language: String,
    pub font_family: String,
    pub startup: bool,
    pub compact_layout: bool,
    pub flyout_selected_monitor: i32,
    pub position: i32,
    pub flyout_animation_speed: i32,
    pub flyout_animation_easing_style: i32,
    pub player_info_enabled: bool,
    pub repeat_enabled: bool,
    pub shuffle_enabled: bool,
    pub center_title_artist: bool,
    pub media_flyout_enabled: bool,
    pub media_flyout_always_display: bool,
    pub duration: i32,
    pub media_flyout_volume_keys_excluded: bool,
    pub media_volume_flyout_keyboard_hook_enabled: bool,
    pub disable_if_fullscreen: bool,
    pub seekbar_enabled: bool,
    pub pause_other_sessions_enabled: bool,
    pub pinned_session_id: String,
    pub media_flyout_background_blur: i32,
    pub media_flyout_acrylic_window_enabled: bool,
    pub acrylic_blur_opacity: u32,
    pub use_album_art_as_accent_color: bool,
    pub show_update_notifications: bool,
    pub legacy_taskbar_width_enabled: bool,
    // Tray
    pub n_icon_left_click: i32,
    pub n_icon_symbol: bool,
    pub n_icon_hide: bool,
    // Next up
    pub next_up_enabled: bool,
    pub next_up_duration: i32,
    pub next_up_acrylic_window_enabled: bool,
    // Lock keys
    pub lock_keys_enabled: bool,
    pub lock_keys_caps_enabled: bool,
    pub lock_keys_num_enabled: bool,
    pub lock_keys_scroll_enabled: bool,
    pub lock_keys_insert_enabled: bool,
    pub lock_keys_position: i32,
    pub lock_keys_duration: i32,
    pub lock_keys_bold_ui: bool,
    pub lock_keys_monitor_preference: i32,
    pub lock_keys_animated: bool,
    pub lock_keys_acrylic_window_enabled: bool,
    // Taskbar widget
    pub taskbar_widget_enabled: bool,
    pub taskbar_widget_selected_monitor: i32,
    pub taskbar_widget_auto_hide: bool,
    pub taskbar_widget_position: i32,
    pub taskbar_widget_padding: bool,
    pub taskbar_widget_manual_padding: i32,
    pub taskbar_widget_background_blur: bool,
    pub taskbar_widget_transparent: bool,
    pub taskbar_widget_hide_completely: bool,
    pub taskbar_widget_fixed_width: bool,
    pub taskbar_widget_show_pause_overlay: bool,
    pub taskbar_widget_show_media_player_icon: bool,
    pub taskbar_widget_controls_enabled: bool,
    pub taskbar_widget_controls_position: i32,
    pub taskbar_widget_seekbar_mode: i32,
    pub taskbar_widget_animated: bool,
    pub taskbar_widget_scrolling_enabled: bool,
    pub taskbar_widget_scroll_volume_mode: i32,
    pub taskbar_widget_scrolling_text_loop_forever: bool,
    pub taskbar_widget_scrolling_text_speed: i32,
    // Visualizer
    pub taskbar_visualizer_enabled: bool,
    pub taskbar_visualizer_position: i32,
    pub taskbar_visualizer_clickable: bool,
    pub taskbar_visualizer_bar_count: i32,
    pub taskbar_visualizer_bar_width: i32,
    pub taskbar_visualizer_centered_bars: bool,
    pub taskbar_visualizer_baseline: bool,
    pub taskbar_visualizer_audio_sensitivity: i32,
    pub taskbar_visualizer_baseline_auto_hide: bool,
    pub taskbar_visualizer_audio_peak_level: i32,
    // Volume flyout / mixer
    pub volume_control_enabled: bool,
    pub volume_flyout_shortcut_enabled: bool,
    pub volume_control_above_media_flyout: bool,
    pub volume_control_duration: i32,
    pub volume_mixer_enabled: bool,
    pub volume_mixer_highlight_active_apps: bool,
    pub volume_mixer_acrylic_window_enabled: bool,
    // App filtering
    pub app_filtering_enabled: bool,
    pub app_filtering_mode: i32,
    pub allowed_apps: Vec<String>,
    pub blocked_apps: Vec<String>,
    pub monitor_names: Vec<String>,
    // Window persistence
    pub settings_window_width: f64,
    pub settings_window_height: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            app_theme: 0, app_language: default_lang(), font_family: default_font(), startup: true,
            compact_layout: false, flyout_selected_monitor: 0, position: 0,
            flyout_animation_speed: default_animation_speed(), flyout_animation_easing_style: default_easing(),
            player_info_enabled: true, repeat_enabled: false, shuffle_enabled: false,
            center_title_artist: false, media_flyout_enabled: true, media_flyout_always_display: false,
            duration: default_duration(), media_flyout_volume_keys_excluded: false,
            media_volume_flyout_keyboard_hook_enabled: true, disable_if_fullscreen: true,
            seekbar_enabled: false, pause_other_sessions_enabled: false, pinned_session_id: String::new(),
            media_flyout_background_blur: 0, media_flyout_acrylic_window_enabled: true,
            acrylic_blur_opacity: default_acrylic_opacity(), use_album_art_as_accent_color: false,
            show_update_notifications: true, legacy_taskbar_width_enabled: false,
            n_icon_left_click: 0, n_icon_symbol: false, n_icon_hide: false,
            next_up_enabled: false, next_up_duration: 2000, next_up_acrylic_window_enabled: true,
            lock_keys_enabled: true, lock_keys_caps_enabled: true, lock_keys_num_enabled: true,
            lock_keys_scroll_enabled: true, lock_keys_insert_enabled: true, lock_keys_position: 0,
            lock_keys_duration: 2000, lock_keys_bold_ui: false, lock_keys_monitor_preference: 0,
            lock_keys_animated: true, lock_keys_acrylic_window_enabled: true,
            taskbar_widget_enabled: false, taskbar_widget_selected_monitor: 0, taskbar_widget_auto_hide: false,
            taskbar_widget_position: 0, taskbar_widget_padding: true, taskbar_widget_manual_padding: 0,
            taskbar_widget_background_blur: false, taskbar_widget_transparent: false, taskbar_widget_hide_completely: false,
            taskbar_widget_fixed_width: false, taskbar_widget_show_pause_overlay: true,
            taskbar_widget_show_media_player_icon: true, taskbar_widget_controls_enabled: false,
            taskbar_widget_controls_position: default_controls_position(), taskbar_widget_seekbar_mode: 0,
            taskbar_widget_animated: true, taskbar_widget_scrolling_enabled: false,
            taskbar_widget_scroll_volume_mode: default_scroll_volume(),
            taskbar_widget_scrolling_text_loop_forever: false,
            taskbar_widget_scrolling_text_speed: default_scroll_speed(),
            taskbar_visualizer_enabled: false, taskbar_visualizer_position: default_visualizer_position(),
            taskbar_visualizer_clickable: true, taskbar_visualizer_bar_count: default_visualizer_bars(),
            taskbar_visualizer_bar_width: default_visualizer_bar_width(),
            taskbar_visualizer_centered_bars: false, taskbar_visualizer_baseline: false,
            taskbar_visualizer_audio_sensitivity: default_visualizer_sensitivity(),
            taskbar_visualizer_baseline_auto_hide: false, taskbar_visualizer_audio_peak_level: default_visualizer_peak(),
            volume_control_enabled: false, volume_flyout_shortcut_enabled: true,
            volume_control_above_media_flyout: false, volume_control_duration: default_duration(),
            volume_mixer_enabled: false, volume_mixer_highlight_active_apps: false,
            volume_mixer_acrylic_window_enabled: true,
            app_filtering_enabled: false, app_filtering_mode: 0, allowed_apps: Vec::new(), blocked_apps: Vec::new(),
            monitor_names: Vec::new(),
            settings_window_width: 900.0, settings_window_height: 700.0,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(appdata).join("FluentFlyout")
}

impl Settings {
    fn json_path() -> PathBuf { config_dir().join("settings-native.json") }
    fn legacy_xml_path() -> PathBuf { config_dir().join("settings.xml") }

    pub fn load() -> Self {
        if let Ok(text) = std::fs::read_to_string(Self::json_path()) {
            if let Ok(s) = serde_json::from_str::<Settings>(&text) { return s; }
        }
        // First run: honour the settings of an existing FluentFlyout installation.
        if let Ok(xml) = std::fs::read_to_string(Self::legacy_xml_path()) {
            return Self::from_legacy_xml(&xml);
        }
        Self::default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = Self::json_path();
        let tmp = path.with_extension("json.tmp");
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::rename(&tmp, &path); }
        }
    }

    fn from_legacy_xml(xml: &str) -> Self {
        let mut s = Settings::default();
        let get = |name: &str| -> Option<String> {
            let open = format!("<{name}>");
            let close = format!("</{name}>");
            let a = xml.find(&open)? + open.len();
            let b = xml[a..].find(&close)? + a;
            Some(xml[a..b].trim().to_string())
        };
        let gb = |name: &str, dst: &mut bool| { if let Some(v) = get(name) { *dst = v == "true"; } };
        let gi = |name: &str, dst: &mut i32| { if let Some(v) = get(name) { if let Ok(n) = v.parse() { *dst = n; } } };
        let gs = |name: &str, dst: &mut String| { if let Some(v) = get(name) { *dst = v; } };
        gi("AppTheme", &mut s.app_theme); gs("AppLanguage", &mut s.app_language);
        gb("Startup", &mut s.startup); gb("CompactLayout", &mut s.compact_layout);
        gi("FlyoutSelectedMonitor", &mut s.flyout_selected_monitor); gi("Position", &mut s.position);
        gi("FlyoutAnimationSpeed", &mut s.flyout_animation_speed); gi("FlyoutAnimationEasingStyle", &mut s.flyout_animation_easing_style);
        gb("PlayerInfoEnabled", &mut s.player_info_enabled); gb("RepeatEnabled", &mut s.repeat_enabled);
        gb("ShuffleEnabled", &mut s.shuffle_enabled); gb("CenterTitleArtist", &mut s.center_title_artist);
        gb("MediaFlyoutEnabled", &mut s.media_flyout_enabled); gb("MediaFlyoutAlwaysDisplay", &mut s.media_flyout_always_display);
        gi("Duration", &mut s.duration); gb("MediaFlyoutVolumeKeysExcluded", &mut s.media_flyout_volume_keys_excluded);
        gb("MediaVolumeFlyoutKeyboardHookEnabled", &mut s.media_volume_flyout_keyboard_hook_enabled);
        gb("DisableIfFullscreen", &mut s.disable_if_fullscreen); gb("SeekbarEnabled", &mut s.seekbar_enabled);
        gb("PauseOtherSessionsEnabled", &mut s.pause_other_sessions_enabled);
        gs("PinnedSessionId", &mut s.pinned_session_id);
        gi("MediaFlyoutBackgroundBlur", &mut s.media_flyout_background_blur);
        gb("MediaFlyoutAcrylicWindowEnabled", &mut s.media_flyout_acrylic_window_enabled);
        gb("UseAlbumArtAsAccentColor", &mut s.use_album_art_as_accent_color);
        if let Some(v) = get("nIconLeftClick").or_else(|| get("NIconLeftClick")) { s.n_icon_left_click = v.parse().unwrap_or(0); }
        gb("NIconSymbol", &mut s.n_icon_symbol); gb("nIconSymbol", &mut s.n_icon_symbol);
        gb("NIconHide", &mut s.n_icon_hide);
        gb("NextUpEnabled", &mut s.next_up_enabled); gi("NextUpDuration", &mut s.next_up_duration);
        gb("NextUpAcrylicWindowEnabled", &mut s.next_up_acrylic_window_enabled);
        gb("LockKeysEnabled", &mut s.lock_keys_enabled); gb("LockKeysCapsEnabled", &mut s.lock_keys_caps_enabled);
        gb("LockKeysNumEnabled", &mut s.lock_keys_num_enabled); gb("LockKeysScrollEnabled", &mut s.lock_keys_scroll_enabled);
        gb("LockKeysInsertEnabled", &mut s.lock_keys_insert_enabled); gi("LockKeysPosition", &mut s.lock_keys_position);
        gi("LockKeysDuration", &mut s.lock_keys_duration); gb("LockKeysBoldUI", &mut s.lock_keys_bold_ui);
        gi("LockKeysMonitorPreference", &mut s.lock_keys_monitor_preference); gb("LockKeysAnimated", &mut s.lock_keys_animated);
        gb("LockKeysAcrylicWindowEnabled", &mut s.lock_keys_acrylic_window_enabled);
        gb("TaskbarWidgetEnabled", &mut s.taskbar_widget_enabled);
        gi("TaskbarWidgetSelectedMonitor", &mut s.taskbar_widget_selected_monitor);
        gb("TaskbarWidgetAutoHide", &mut s.taskbar_widget_auto_hide); gi("TaskbarWidgetPosition", &mut s.taskbar_widget_position);
        gb("TaskbarWidgetPadding", &mut s.taskbar_widget_padding); gi("TaskbarWidgetManualPadding", &mut s.taskbar_widget_manual_padding);
        gb("TaskbarWidgetBackgroundBlur", &mut s.taskbar_widget_background_blur);
        gb("TaskbarWidgetHideCompletely", &mut s.taskbar_widget_hide_completely);
        gb("TaskbarWidgetFixedWidth", &mut s.taskbar_widget_fixed_width);
        gb("TaskbarWidgetShowPauseOverlay", &mut s.taskbar_widget_show_pause_overlay);
        gb("TaskbarWidgetShowMediaPlayerIcon", &mut s.taskbar_widget_show_media_player_icon);
        gb("TaskbarWidgetControlsEnabled", &mut s.taskbar_widget_controls_enabled);
        gi("TaskbarWidgetControlsPosition", &mut s.taskbar_widget_controls_position);
        gi("TaskbarWidgetSeekbarMode", &mut s.taskbar_widget_seekbar_mode); gb("TaskbarWidgetAnimated", &mut s.taskbar_widget_animated);
        gb("TaskbarWidgetScrollingEnabled", &mut s.taskbar_widget_scrolling_enabled);
        gi("TaskbarWidgetScrollVolumeMode", &mut s.taskbar_widget_scroll_volume_mode);
        gi("TaskbarWidgetScrollingTextSpeed", &mut s.taskbar_widget_scrolling_text_speed);
        gb("TaskbarVisualizerEnabled", &mut s.taskbar_visualizer_enabled); gi("TaskbarVisualizerPosition", &mut s.taskbar_visualizer_position);
        gb("TaskbarVisualizerClickable", &mut s.taskbar_visualizer_clickable); gi("TaskbarVisualizerBarCount", &mut s.taskbar_visualizer_bar_count);
        gb("TaskbarVisualizerCenteredBars", &mut s.taskbar_visualizer_centered_bars); gb("TaskbarVisualizerBaseline", &mut s.taskbar_visualizer_baseline);
        gi("TaskbarVisualizerAudioSensitivity", &mut s.taskbar_visualizer_audio_sensitivity);
        gi("TaskbarVisualizerAudioPeakLevel", &mut s.taskbar_visualizer_audio_peak_level);
        gb("VolumeControlEnabled", &mut s.volume_control_enabled); gb("VolumeFlyoutShortcutEnabled", &mut s.volume_flyout_shortcut_enabled);
        gb("VolumeControlAboveMediaFlyout", &mut s.volume_control_above_media_flyout); gi("VolumeControlDuration", &mut s.volume_control_duration);
        gb("VolumeMixerEnabled", &mut s.volume_mixer_enabled); gb("VolumeMixerHighlightActiveApps", &mut s.volume_mixer_highlight_active_apps);
        gb("VolumeMixerAcrylicWindowEnabled", &mut s.volume_mixer_acrylic_window_enabled);
        gb("AppFilteringEnabled", &mut s.app_filtering_enabled); gi("AppFilteringMode", &mut s.app_filtering_mode);
        // keep privacy-safe: no telemetry in this rewrite
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_xml_is_imported() {
        let xml = r#"<UserSettings>
            <Startup>true</Startup>
            <Duration>4500</Duration>
            <TaskbarWidgetEnabled>true</TaskbarWidgetEnabled>
            <TaskbarVisualizerEnabled>true</TaskbarVisualizerEnabled>
            <VolumeControlEnabled>true</VolumeControlEnabled>
            <AppLanguage>es</AppLanguage>
            <AppTheme>2</AppTheme>
            <Position>4</Position>
            <SeekbarEnabled>true</SeekbarEnabled>
        </UserSettings>"#;
        let s = Settings::from_legacy_xml(xml);
        assert!(s.startup);
        assert_eq!(s.duration, 4500);
        assert!(s.taskbar_widget_enabled);
        assert!(s.taskbar_visualizer_enabled);
        assert!(s.volume_control_enabled);
        assert_eq!(s.app_language, "es");
        assert_eq!(s.app_theme, 2);
        assert_eq!(s.position, 4);
        assert!(s.seekbar_enabled);
        // untouched values keep their defaults
        assert!(!s.next_up_enabled);
        assert_eq!(s.lock_keys_duration, 2000);
    }

    #[test]
    fn defaults_roundtrip_through_json() {
        let s = Settings::default();
        let text = serde_json::to_string(&s).expect("serialize");
        let back: Settings = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back.duration, s.duration);
        assert_eq!(back.position, s.position);
        assert_eq!(back.media_flyout_enabled, s.media_flyout_enabled);
        assert_eq!(back.taskbar_widget_position, s.taskbar_widget_position);
    }
}
