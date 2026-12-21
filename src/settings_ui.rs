use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::{App, WinKind};
use crate::gfx::{rgba, Rect, Surface};
use crate::i18n::LOCALES;
use crate::icons;
use crate::win;

pub const SIDEBAR_W: f32 = 250.0;
pub const TITLE_H: f32 = 48.0;
pub const CONTENT_X: f32 = 282.0;
pub const ROWS_TOP: f32 = 148.0;
const ROW_H: f32 = 76.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingId {
    MediaEnabled, MediaAlwaysDisplay, MediaDuration, FlyoutPosition, FlyoutMonitor, BackgroundBlur, MediaAcrylic,
    CompactLayout, CenterTitle, RepeatEnabled, ShuffleEnabled, PlayerInfo, SeekbarEnabled, PauseOthers,
    ExcludeVolumeKeys, KeyboardHook, AnimationSpeed, AnimationEasing, AppFilteringEnabled, AppFilteringMode,
    VolumeEnabled, VolumeShortcut, VolumeAboveMedia, VolumeDuration, MixerEnabled, MixerHighlight, VolumeAcrylic,
    NextUpEnabled, NextUpDuration, NextUpAcrylic,
    LockEnabled, LockCaps, LockNum, LockScroll, LockInsert, LockPosition, LockDuration, LockBold, LockMonitor,
    LockAnimated, LockAcrylic,
    TaskbarEnabled, TaskbarMonitor, TaskbarPosition, TaskbarAutoHide, TaskbarPadding, TaskbarManualPadding,
    TaskbarBlur, TaskbarTransparent, TaskbarHideCompletely, TaskbarFixedWidth, TaskbarPauseOverlay, TaskbarPlayerIcon, TaskbarControls,
    TaskbarControlsPosition, TaskbarSeekbarMode, TaskbarAnimated, TaskbarScrolling, TaskbarScrollLoop,
    TaskbarScrollSpeed, TaskbarScrollVolume, LegacyTaskbarWidth,
    VisEnabled, VisPosition, VisClickable, VisBarCount, VisBarWidth, VisCentered, VisBaseline, VisBaselineAutoHide,
    VisSensitivity, VisPeak,
    Theme, Language, Startup, TrayLeftClick, TraySymbol, TrayHide, AcrylicOpacity, UseAlbumArtAccent,
    UpdateNotifications,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Bool,
    Choice(&'static [&'static str]),
    Int { min: i32, max: i32, step: i32 },
    Monitor,
    LockMonitor,
    Language,
}

#[derive(Clone, Copy)]
pub struct RowDef { pub id: SettingId, pub label: &'static str, pub desc: &'static str, pub kind: Kind }

#[derive(Clone, Copy)]
pub struct PageDef { pub title: &'static str, pub desc: &'static str, pub rows: &'static [RowDef] }

#[derive(Clone, Copy, Debug)]
pub enum HitAction {
    Nav(usize), Close, Minimize, Maximize, SearchFocus, SearchResult(usize, SettingId),
    Toggle(SettingId), Choice(SettingId), IntDec(SettingId), IntInc(SettingId), Action(ActionId),
}

#[derive(Clone, Copy, Debug)]
pub enum ActionId { GitHub, ReportBug, Logs }

#[derive(Clone, Copy, Debug)]
pub struct Hit { pub rect: Rect, pub action: HitAction }

const POSITIONS: &[&str] = &["PositionBottomLeft", "PositionBottomCenter", "PositionBottomRight", "PositionTopLeft", "PositionTopCenter", "PositionTopRight"];
const LOCK_POSITIONS: &[&str] = &["DefaultLockLayoutPosition", "PositionBottomLeft", "PositionBottomCenter", "PositionBottomRight", "PositionTopLeft", "PositionTopCenter", "PositionTopRight"];
const BLURS: &[&str] = &["BackgroundBlurOption1", "BackgroundBlurOption2", "BackgroundBlurOption3", "BackgroundBlurOption4"];
const SPEEDS: &[&str] = &["AnimationSpeedOff", "AnimationSpeedHalf|0.5x", "AnimationSpeed1x|1x", "AnimationSpeed1_5x|1.5x", "AnimationSpeed2x|2x", "AnimationSpeed3x|3x"];
const EASINGS: &[&str] = &["EasingLinear", "EasingSine", "EasingQuadratic", "EasingCubic"];
const THEMES: &[&str] = &["AppThemeDefault", "AppThemeLight", "AppThemeDark"];
const TASKBAR_POS: &[&str] = &["PositionLeft", "PositionCenter|Center", "PositionRight"];
const LEFT_RIGHT: &[&str] = &["PositionLeft", "PositionRight"];
const SEEK_MODE: &[&str] = &["SeekbarModeOff|Off", "SeekbarModeBottom|Bottom line", "SeekbarModeCover|Cover progress"];
const SCROLL_VOL: &[&str] = &["ScrollVolumeOff|Off", "TaskbarWidgetScrollVolumeMaster", "TaskbarWidgetScrollVolumePlayer"];
const TRAY_CLICK: &[&str] = &["TrayIconLeftClickOption1", "TrayIconLeftClickOption2"];
const FILTER_MODE: &[&str] = &["FilterModeWhitelist|Whitelist", "FilterModeBlacklist|Blacklist"];
const LOCK_MON: &[&str] = &["DefaultLockLayoutPosition", "MonitorWithFocusedWindow", "MonitorWithCursor"];

const fn b(id: SettingId, label: &'static str, desc: &'static str) -> RowDef { RowDef { id, label, desc, kind: Kind::Bool } }
const fn c(id: SettingId, label: &'static str, desc: &'static str, opts: &'static [&'static str]) -> RowDef { RowDef { id, label, desc, kind: Kind::Choice(opts) } }
const fn i(id: SettingId, label: &'static str, desc: &'static str, min: i32, max: i32, step: i32) -> RowDef { RowDef { id, label, desc, kind: Kind::Int { min, max, step } } }

const MEDIA_ROWS: &[RowDef] = &[
    b(SettingId::MediaEnabled, "TextBlockText1", "TextBlockText3"),
    b(SettingId::MediaAlwaysDisplay, "MediaFlyoutAlwaysDisplay", "MediaFlyoutAlwaysDisplayDescription"),
    i(SettingId::MediaDuration, "FlyoutStayDurationTitle", "FlyoutStayDurationDescription", 300, 10000, 250),
    c(SettingId::FlyoutPosition, "FlyoutPositionTitle", "", POSITIONS),
    RowDef { id: SettingId::FlyoutMonitor, label: "SelectedMonitorTitle", desc: "", kind: Kind::Monitor },
    c(SettingId::BackgroundBlur, "BackgroundBlurTitle", "TextBlockText2", BLURS),
    b(SettingId::MediaAcrylic, "AcrylicWindowTitle", "AcrylicWindowDescription"),
    b(SettingId::CompactLayout, "CompactLayoutTitle", "CompactLayoutDescription"),
    b(SettingId::CenterTitle, "CenterTitleArtistTitle", "CenterTitleArtistDescription"),
    b(SettingId::RepeatEnabled, "RepeatButtonTitle", "RepeatButtonDescription"),
    b(SettingId::ShuffleEnabled, "ShuffleButtonTitle", "ShuffleButtonDescription"),
    b(SettingId::PlayerInfo, "ShowMediaPlayerNameTitle", ""),
    b(SettingId::SeekbarEnabled, "ShowSeekbarTitle", "ShowSeekbarDescription"),
    b(SettingId::PauseOthers, "PauseOtherMediaTitle", "PauseOtherMediaDescription"),
    b(SettingId::ExcludeVolumeKeys, "MediaFlyoutExcludeVolumeTitle", "MediaFlyoutExcludeVolumeDescription"),
    b(SettingId::KeyboardHook, "KeyboardHookFlyoutActivationTitle", "KeyboardHookFlyoutActivationDescription"),
    c(SettingId::AnimationSpeed, "AnimationDurationScaleTitle", "AnimationDurationScaleDescription", SPEEDS),
    c(SettingId::AnimationEasing, "AnimationEasingStyleTitle", "AnimationEasingStyleDescription", EASINGS),
    b(SettingId::AppFilteringEnabled, "EnableAppFilteringTitle", "FilterEnabledDesc|Only show or hide media flyouts for selected apps"),
    c(SettingId::AppFilteringMode, "FilterModeTitle|Filter Mode", "FilterModeDesc|Whitelist allows only listed apps; blacklist blocks listed apps", FILTER_MODE),
];

const VOLUME_ROWS: &[RowDef] = &[
    b(SettingId::VolumeEnabled, "EnableVolumeFlyoutTitle", "EnableVolumeFlyoutDescription"),
    b(SettingId::VolumeShortcut, "VolumeFlyoutShortcutTitle", "VolumeFlyoutShortcutDescription"),
    b(SettingId::VolumeAboveMedia, "VolumeAboveMediaFlyoutTitle", ""),
    i(SettingId::VolumeDuration, "VolumeFlyoutStayDurationTitle", "(default: 3000 ms)", 300, 10000, 250),
    b(SettingId::MixerEnabled, "EnableVolumeMixerTitle", "EnableVolumeMixerDescription"),
    b(SettingId::MixerHighlight, "VolumeMixerHighlightTitle", "VolumeMixerHighlightDescription"),
    b(SettingId::VolumeAcrylic, "AcrylicWindowTitle", "AcrylicWindowDescription"),
];

const TASKBAR_ROWS: &[RowDef] = &[
    b(SettingId::TaskbarEnabled, "TaskbarWidgetEnabledTitle", "TaskbarWidgetEnabledDescription"),
    RowDef { id: SettingId::TaskbarMonitor, label: "TaskbarWidgetSelectedMonitorTitle", desc: "", kind: Kind::Monitor },
    c(SettingId::TaskbarPosition, "TaskbarWidgetPosition", "TaskbarWidgetVisualIssuesWarning", TASKBAR_POS),
    b(SettingId::TaskbarAutoHide, "TaskbarWidgetAutoHideTitle", "TaskbarWidgetAutoHideDescription"),
    b(SettingId::TaskbarPadding, "TaskbarWidgetPaddingTitle", "TaskbarWidgetPaddingDescription"),
    i(SettingId::TaskbarManualPadding, "TaskbarWidgetManualPaddingTitle", "TaskbarWidgetManualPaddingDescription", -100, 400, 2),
    b(SettingId::TaskbarBlur, "TaskbarWidgetBackgroundBlurTitle", "TaskbarWidgetBackgroundBlurDescription"),
    b(SettingId::TaskbarTransparent, "TaskbarWidgetTransparentTitle|Transparent Background", "TaskbarWidgetTransparentDesc|Hide pill background and border so it blends directly into the taskbar"),
    b(SettingId::TaskbarHideCompletely, "TaskbarWidgetHideCompletelyTitle", "TaskbarWidgetHideCompletelyDescription"),
    b(SettingId::TaskbarFixedWidth, "TaskbarWidgetFixedWidthTitle", "TaskbarWidgetFixedWidthDescription"),
    b(SettingId::TaskbarPauseOverlay, "TaskbarWidgetShowPauseOverlayTitle", "TaskbarWidgetShowPauseOverlayDescription"),
    b(SettingId::TaskbarPlayerIcon, "TaskbarWidgetShowMediaPlayerIconTitle", "TaskbarWidgetShowMediaPlayerIconDescription"),
    b(SettingId::TaskbarControls, "TaskbarWidgetControlsTitle", "TaskbarWidgetControlsDescription"),
    c(SettingId::TaskbarControlsPosition, "TaskbarWidgetControlsPositionTitle", "TaskbarWidgetControlsPositionDescription", LEFT_RIGHT),
    c(SettingId::TaskbarSeekbarMode, "TaskbarWidgetSeekbarModeTitle", "TaskbarWidgetSeekbarModeDescription", SEEK_MODE),
    b(SettingId::TaskbarAnimated, "TaskbarWidgetAnimatedTitle", "TaskbarWidgetAnimatedDescription"),
    b(SettingId::TaskbarScrolling, "TaskbarWidgetScrollingTitle", "TaskbarWidgetScrollingTextDescription"),
    b(SettingId::TaskbarScrollLoop, "TaskbarWidgetScrollingTextLoopForeverTitle", "TaskbarWidgetScrollingTextLoopForeverDescription"),
    i(SettingId::TaskbarScrollSpeed, "TaskbarWidgetScrollingTextSpeedTitle", "TaskbarWidgetScrollingTextSpeedDescription", 1, 100, 5),
    c(SettingId::TaskbarScrollVolume, "TaskbarWidgetScrollVolumeTitle", "TaskbarWidgetScrollVolumeDescription", SCROLL_VOL),
    b(SettingId::LegacyTaskbarWidth, "LegacyTaskbarWidthTitle", "LegacyTaskbarWidthDescription"),
];

const VIS_ROWS: &[RowDef] = &[
    b(SettingId::VisEnabled, "TaskbarVisualizerEnabledTitle", "TaskbarVisualizerEnabledDescription"),
    c(SettingId::VisPosition, "TaskbarVisualizerPositionTitle", "", LEFT_RIGHT),
    b(SettingId::VisClickable, "TaskbarVisualizerClickableTitle", "TaskbarVisualizerClickableDescription"),
    i(SettingId::VisBarCount, "TaskbarVisualizerBarCountTitle", "TaskbarVisualizerBarCountDescription", 3, 24, 1),
    i(SettingId::VisBarWidth, "TaskbarVisualizerBarWidthTitle|Bar Thickness", "TaskbarVisualizerBarWidthDesc|Width of each visualizer bar in pixels (1-5)", 1, 5, 1),
    b(SettingId::VisCentered, "TaskbarVisualizerCenteredBarsTitle", "TaskbarVisualizerCenteredBarsDescription"),
    b(SettingId::VisBaseline, "TaskbarVisualizerBaselineTitle", "TaskbarVisualizerBaselineDescription"),
    b(SettingId::VisBaselineAutoHide, "TaskbarVisualizerBaselineAutoHideTitle|Auto-hide Baseline", "TaskbarVisualizerBaselineAutoHideDescription"),
    i(SettingId::VisSensitivity, "TaskbarVisualizerAudioSensitivityTitle", "TaskbarVisualizerAudioSensitivityDescription", 1, 3, 1),
    i(SettingId::VisPeak, "TaskbarVisualizerAudioPeakLevelTitle", "TaskbarVisualizerAudioPeakLevelDescription", 1, 5, 1),
];

const NEXTUP_ROWS: &[RowDef] = &[
    b(SettingId::NextUpEnabled, "EnableNextUpTitle", "EnableNextUpDescription"),
    i(SettingId::NextUpDuration, "NextUpStayDurationTitle", "NextUpStayDurationDescription", 300, 10000, 250),
    b(SettingId::NextUpAcrylic, "AcrylicWindowTitle", "AcrylicWindowDescription"),
];

const LOCK_ROWS: &[RowDef] = &[
    b(SettingId::LockEnabled, "EnableLockKeysTitle", "EnableLockKeysDescription"),
    b(SettingId::LockCaps, "EnableCapsTitle", "EnableCapsDescription"),
    b(SettingId::LockNum, "EnableNumTitle", "EnableNumDescription"),
    b(SettingId::LockScroll, "EnableScrollTitle", "EnableScrollDescription"),
    b(SettingId::LockInsert, "EnableInsertKeyTitle", "EnableInsertKeyDescription"),
    c(SettingId::LockPosition, "LockKeysPositionTitle", "", LOCK_POSITIONS),
    i(SettingId::LockDuration, "LockKeysStayDurationTitle", "LockKeysStayDurationDescription", 300, 10000, 250),
    b(SettingId::LockBold, "LockKeysBoldUITitle", "LockKeysBoldUIDescription"),
    RowDef { id: SettingId::LockMonitor, label: "LockKeysCursorUITitle", desc: "LockKeysCursorUIDescription", kind: Kind::LockMonitor },
    b(SettingId::LockAnimated, "LockKeysAnimatedTitle", "LockKeysAnimatedDescription"),
    b(SettingId::LockAcrylic, "AcrylicWindowTitle", "AcrylicWindowDescription"),
];

const SYSTEM_ROWS: &[RowDef] = &[
    c(SettingId::Theme, "AppThemeTitle", "", THEMES),
    RowDef { id: SettingId::Language, label: "AppLanguageTitle", desc: "AppLanguageDescription", kind: Kind::Language },
    b(SettingId::Startup, "LaunchOnStartupTitle", "LaunchOnStartupDescription"),
    c(SettingId::TrayLeftClick, "TrayIconLeftClickBehaviorTitle", "TrayIconLeftClickBehaviorDescription", TRAY_CLICK),
    b(SettingId::TraySymbol, "Win11TrayIconTitle", "Win11TrayIconDescription"),
    b(SettingId::TrayHide, "HideTrayIconTitle", "HideTrayIconDescription"),
    i(SettingId::AcrylicOpacity, "AcrylicBlurOpacityTitle", "AcrylicBlurOpacityDescription", 0, 255, 5),
    b(SettingId::UseAlbumArtAccent, "UseAlbumArtAccentColorTitle", "UseAlbumArtAccentColorDescription"),
    b(SettingId::UpdateNotifications, "ShowUpdateNotificationsTitle", "UpdateNotificationsDesc|Notify when a new version is available"),
];

pub static PAGES: &[PageDef] = &[
    PageDef { title: "HomeTitle", desc: "HomeDashboardTitle", rows: &[] },
    PageDef { title: "MediaFlyoutTitle", desc: "MediaFlyoutDescription", rows: MEDIA_ROWS },
    PageDef { title: "VolumeFlyoutTitle", desc: "VolumeFlyoutDescription", rows: VOLUME_ROWS },
    PageDef { title: "TaskbarWidgetCustomizationTitle", desc: "TaskbarWidgetDescription", rows: TASKBAR_ROWS },
    PageDef { title: "TaskbarVisualizerTitle", desc: "TaskbarVisualizerDescription", rows: VIS_ROWS },
    PageDef { title: "NextUpCustomizationTitle", desc: "NextUpDescription", rows: NEXTUP_ROWS },
    PageDef { title: "LockKeysCustomizationTitle", desc: "LockKeysDescription", rows: LOCK_ROWS },
    PageDef { title: "SystemSettingsTitle", desc: "", rows: SYSTEM_ROWS },
    PageDef { title: "AboutTitle", desc: "", rows: &[] },
];

const NAV_LABELS: &[&str] = &["HomeTitle", "MediaFlyoutTitle", "VolumeFlyoutTitle", "TaskbarWidgetCustomizationTitle", "TaskbarVisualizerTitle", "NextUpCustomizationTitle", "LockKeysCustomizationTitle", "SystemSettingsTitle", "AboutTitle"];

fn find_def(id: SettingId) -> Option<&'static RowDef> {
    for p in PAGES { for r in p.rows { if r.id == id { return Some(r); } } }
    None
}

fn options_for(id: SettingId, kind: Kind) -> Vec<(String, String)> {
    // returns (value, display) pairs
    match kind {
        Kind::Choice(opts) => opts.iter().map(|o| (o.to_string(), o.to_string())).collect(),
        Kind::Monitor => {
            let n = win::monitors().len().max(1);
            (0..n).map(|i| (i.to_string(), format!("Display {}", i + 1))).collect()
        }
        Kind::LockMonitor => LOCK_MON.iter().map(|o| (o.to_string(), o.to_string())).collect(),
        Kind::Language => {
            let mut v = vec![("system".to_string(), "System".to_string())];
            for (code, name, _) in LOCALES { v.push((code.to_string(), name.to_string())); }
            v
        }
        Kind::Bool | Kind::Int { .. } => Vec::new(),
    }
    .into_iter().map(|(a, b)| { let _ = id; (a, b) }).collect()
}

pub fn kind_of(id: SettingId) -> Kind {
    if let Some(d) = find_def(id) { return d.kind; }
    match id {
        SettingId::MediaEnabled | SettingId::VolumeEnabled | SettingId::NextUpEnabled | SettingId::LockEnabled | SettingId::TaskbarEnabled | SettingId::VisEnabled => Kind::Bool,
        _ => Kind::Bool,
    }
}

fn get_bool(s: &crate::settings::Settings, id: SettingId) -> bool {
    use SettingId::*;
    match id {
        MediaEnabled => s.media_flyout_enabled, MediaAlwaysDisplay => s.media_flyout_always_display,
        MediaAcrylic => s.media_flyout_acrylic_window_enabled, CompactLayout => s.compact_layout,
        CenterTitle => s.center_title_artist, RepeatEnabled => s.repeat_enabled, ShuffleEnabled => s.shuffle_enabled,
        PlayerInfo => s.player_info_enabled, SeekbarEnabled => s.seekbar_enabled, PauseOthers => s.pause_other_sessions_enabled,
        ExcludeVolumeKeys => s.media_flyout_volume_keys_excluded, KeyboardHook => s.media_volume_flyout_keyboard_hook_enabled,
        AppFilteringEnabled => s.app_filtering_enabled,
        VolumeEnabled => s.volume_control_enabled, VolumeShortcut => s.volume_flyout_shortcut_enabled,
        VolumeAboveMedia => s.volume_control_above_media_flyout, MixerEnabled => s.volume_mixer_enabled,
        MixerHighlight => s.volume_mixer_highlight_active_apps, VolumeAcrylic => s.volume_mixer_acrylic_window_enabled,
        NextUpEnabled => s.next_up_enabled, NextUpAcrylic => s.next_up_acrylic_window_enabled,
        LockEnabled => s.lock_keys_enabled, LockCaps => s.lock_keys_caps_enabled, LockNum => s.lock_keys_num_enabled,
        LockScroll => s.lock_keys_scroll_enabled, LockInsert => s.lock_keys_insert_enabled, LockBold => s.lock_keys_bold_ui,
        LockAnimated => s.lock_keys_animated, LockAcrylic => s.lock_keys_acrylic_window_enabled,
        TaskbarEnabled => s.taskbar_widget_enabled, TaskbarAutoHide => s.taskbar_widget_auto_hide, TaskbarPadding => s.taskbar_widget_padding,
        TaskbarBlur => s.taskbar_widget_background_blur, TaskbarTransparent => s.taskbar_widget_transparent, TaskbarHideCompletely => s.taskbar_widget_hide_completely,
        TaskbarFixedWidth => s.taskbar_widget_fixed_width, TaskbarPauseOverlay => s.taskbar_widget_show_pause_overlay,
        TaskbarPlayerIcon => s.taskbar_widget_show_media_player_icon, TaskbarControls => s.taskbar_widget_controls_enabled,
        TaskbarAnimated => s.taskbar_widget_animated, TaskbarScrolling => s.taskbar_widget_scrolling_enabled,
        TaskbarScrollLoop => s.taskbar_widget_scrolling_text_loop_forever, LegacyTaskbarWidth => s.legacy_taskbar_width_enabled,
        VisEnabled => s.taskbar_visualizer_enabled, VisClickable => s.taskbar_visualizer_clickable,
        VisCentered => s.taskbar_visualizer_centered_bars, VisBaseline => s.taskbar_visualizer_baseline,
        VisBaselineAutoHide => s.taskbar_visualizer_baseline_auto_hide,
        Startup => s.startup, TraySymbol => s.n_icon_symbol, TrayHide => s.n_icon_hide,
        UseAlbumArtAccent => s.use_album_art_as_accent_color, UpdateNotifications => s.show_update_notifications,
        _ => false,
    }
}
fn set_bool(s: &mut crate::settings::Settings, id: SettingId, v: bool) {
    use SettingId::*;
    match id {
        MediaEnabled => s.media_flyout_enabled = v, MediaAlwaysDisplay => s.media_flyout_always_display = v,
        MediaAcrylic => s.media_flyout_acrylic_window_enabled = v, CompactLayout => s.compact_layout = v,
        CenterTitle => s.center_title_artist = v, RepeatEnabled => s.repeat_enabled = v, ShuffleEnabled => s.shuffle_enabled = v,
        PlayerInfo => s.player_info_enabled = v, SeekbarEnabled => s.seekbar_enabled = v, PauseOthers => s.pause_other_sessions_enabled = v,
        ExcludeVolumeKeys => s.media_flyout_volume_keys_excluded = v, KeyboardHook => s.media_volume_flyout_keyboard_hook_enabled = v,
        AppFilteringEnabled => s.app_filtering_enabled = v,
        VolumeEnabled => s.volume_control_enabled = v, VolumeShortcut => s.volume_flyout_shortcut_enabled = v,
        VolumeAboveMedia => s.volume_control_above_media_flyout = v, MixerEnabled => s.volume_mixer_enabled = v,
        MixerHighlight => s.volume_mixer_highlight_active_apps = v, VolumeAcrylic => s.volume_mixer_acrylic_window_enabled = v,
        NextUpEnabled => s.next_up_enabled = v, NextUpAcrylic => s.next_up_acrylic_window_enabled = v,
        LockEnabled => s.lock_keys_enabled = v, LockCaps => s.lock_keys_caps_enabled = v, LockNum => s.lock_keys_num_enabled = v,
        LockScroll => s.lock_keys_scroll_enabled = v, LockInsert => s.lock_keys_insert_enabled = v, LockBold => s.lock_keys_bold_ui = v,
        LockAnimated => s.lock_keys_animated = v, LockAcrylic => s.lock_keys_acrylic_window_enabled = v,
        TaskbarEnabled => s.taskbar_widget_enabled = v, TaskbarAutoHide => s.taskbar_widget_auto_hide = v, TaskbarPadding => s.taskbar_widget_padding = v,
        TaskbarBlur => s.taskbar_widget_background_blur = v,
        TaskbarTransparent => s.taskbar_widget_transparent = v, TaskbarHideCompletely => s.taskbar_widget_hide_completely = v,
        TaskbarFixedWidth => s.taskbar_widget_fixed_width = v, TaskbarPauseOverlay => s.taskbar_widget_show_pause_overlay = v,
        TaskbarPlayerIcon => s.taskbar_widget_show_media_player_icon = v, TaskbarControls => s.taskbar_widget_controls_enabled = v,
        TaskbarAnimated => s.taskbar_widget_animated = v, TaskbarScrolling => s.taskbar_widget_scrolling_enabled = v,
        TaskbarScrollLoop => s.taskbar_widget_scrolling_text_loop_forever = v, LegacyTaskbarWidth => s.legacy_taskbar_width_enabled = v,
        VisEnabled => s.taskbar_visualizer_enabled = v, VisClickable => s.taskbar_visualizer_clickable = v,
        VisCentered => s.taskbar_visualizer_centered_bars = v, VisBaseline => s.taskbar_visualizer_baseline = v,
        VisBaselineAutoHide => s.taskbar_visualizer_baseline_auto_hide = v,
        Startup => s.startup = v, TraySymbol => s.n_icon_symbol = v, TrayHide => s.n_icon_hide = v,
        UseAlbumArtAccent => s.use_album_art_as_accent_color = v, UpdateNotifications => s.show_update_notifications = v,
        _ => {}
    }
}
pub fn get_int(s: &crate::settings::Settings, id: SettingId) -> i32 {
    use SettingId::*;
    match id {
        MediaDuration => s.duration, BackgroundBlur => s.media_flyout_background_blur, FlyoutPosition => s.position,
        FlyoutMonitor => s.flyout_selected_monitor, AnimationSpeed => s.flyout_animation_speed,
        AnimationEasing => s.flyout_animation_easing_style, AppFilteringMode => s.app_filtering_mode,
        VolumeDuration => s.volume_control_duration, NextUpDuration => s.next_up_duration,
        LockPosition => s.lock_keys_position, LockDuration => s.lock_keys_duration, LockMonitor => s.lock_keys_monitor_preference,
        TaskbarMonitor => s.taskbar_widget_selected_monitor, TaskbarPosition => s.taskbar_widget_position,
        TaskbarManualPadding => s.taskbar_widget_manual_padding, TaskbarControlsPosition => s.taskbar_widget_controls_position,
        TaskbarSeekbarMode => s.taskbar_widget_seekbar_mode, TaskbarScrollSpeed => s.taskbar_widget_scrolling_text_speed,
        TaskbarScrollVolume => s.taskbar_widget_scroll_volume_mode, VisPosition => s.taskbar_visualizer_position,
        VisBarCount => s.taskbar_visualizer_bar_count, VisBarWidth => s.taskbar_visualizer_bar_width, VisSensitivity => s.taskbar_visualizer_audio_sensitivity,
        VisPeak => s.taskbar_visualizer_audio_peak_level, Theme => s.app_theme, TrayLeftClick => s.n_icon_left_click,
        AcrylicOpacity => s.acrylic_blur_opacity as i32,
        _ => 0,
    }
}
pub fn set_int(s: &mut crate::settings::Settings, id: SettingId, v: i32) {
    use SettingId::*;
    match id {
        MediaDuration => s.duration = v.clamp(0, 10000), BackgroundBlur => s.media_flyout_background_blur = v.clamp(0, 3),
        FlyoutPosition => s.position = v.clamp(0, 5), FlyoutMonitor => s.flyout_selected_monitor = v.max(0),
        AnimationSpeed => s.flyout_animation_speed = v.clamp(0, 5), AnimationEasing => s.flyout_animation_easing_style = v.clamp(0, 3),
        AppFilteringMode => s.app_filtering_mode = v.clamp(0, 1), VolumeDuration => s.volume_control_duration = v.clamp(0, 10000),
        NextUpDuration => s.next_up_duration = v.clamp(0, 10000), LockPosition => s.lock_keys_position = v.clamp(0, 6),
        LockDuration => s.lock_keys_duration = v.clamp(0, 10000), LockMonitor => s.lock_keys_monitor_preference = v.clamp(0, 2),
        TaskbarMonitor => s.taskbar_widget_selected_monitor = v.max(0), TaskbarPosition => s.taskbar_widget_position = v.clamp(0, 2),
        TaskbarManualPadding => s.taskbar_widget_manual_padding = v.clamp(-9999, 9999),
        TaskbarControlsPosition => s.taskbar_widget_controls_position = v.clamp(0, 1),
        TaskbarSeekbarMode => s.taskbar_widget_seekbar_mode = v.clamp(0, 2),
        TaskbarScrollSpeed => s.taskbar_widget_scrolling_text_speed = v.clamp(1, 100),
        TaskbarScrollVolume => s.taskbar_widget_scroll_volume_mode = v.clamp(0, 2),
        VisPosition => s.taskbar_visualizer_position = v.clamp(0, 1),
        VisBarCount => s.taskbar_visualizer_bar_count = v.clamp(3, 24),
        VisBarWidth => s.taskbar_visualizer_bar_width = v.clamp(1, 5),
        VisSensitivity => s.taskbar_visualizer_audio_sensitivity = v.clamp(1, 3),
        VisPeak => s.taskbar_visualizer_audio_peak_level = v.clamp(1, 5),
        Theme => s.app_theme = v.clamp(0, 2), TrayLeftClick => s.n_icon_left_click = v.clamp(0, 1),
        AcrylicOpacity => s.acrylic_blur_opacity = v.clamp(0, 255) as u32,
        _ => {}
    }
}

impl App {
    pub fn tr2(&self, spec: &str) -> String {
        if let Some((k, f)) = spec.split_once('|') {
            if self.i18n.has(k) { self.i18n.t(k) } else { f.to_string() }
        } else { self.i18n.t(spec) }
    }

    pub fn open_settings(&mut self) {
        if let Some(h) = self.hwnds[WinKind::Settings.idx()] {
            self.settings_visible = true;
            unsafe { let _ = ShowWindow(h, SW_SHOW); let _ = SetForegroundWindow(h); }
            self.invalidate_kind(WinKind::Settings);
            return;
        }
        let wa = win::work_area(0);
        let ww = wa.right - wa.left; let wh = wa.bottom - wa.top;
        let sw = (self.settings.settings_window_width.max(780.0).min((ww - 40) as f64)) as i32;
        let sh = (self.settings.settings_window_height.max(560.0).min((wh - 40) as f64)) as i32;
        let x = wa.left + (ww - sw) / 2; let y = wa.top + (wh - sh) / 2;
        let style = WS_POPUP.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_SYSMENU.0;
        let Ok(h) = win::create_window(WS_EX_APPWINDOW.0, "FluentFlyoutNativePopup", "FluentFlyout", style, x, y, sw, sh, None, WinKind::Settings.idx()) else { return; };
        if h.0.is_null() { return; }
        self.hwnds[WinKind::Settings.idx()] = Some(h);
        win::dark_frame(h, self.dark); win::round_corners(h, true); win::apply_acrylic(h, self.dark, 235);
        self.settings_visible = true;
        self.prev_fg = win::foreground_window().0 as isize;
        unsafe { let _ = ShowWindow(h, SW_SHOW); }
        win::set_foreground(h);
        win::focus_window(h);
        self.invalidate_kind(WinKind::Settings);
    }

    pub fn open_settings_page(&mut self, page: usize) {
        self.settings_page = page.min(PAGES.len() - 1);
        self.settings_scroll = 0.0;
        self.settings_query.clear();
        self.settings_search_focus = false;
        self.open_settings();
        self.invalidate_kind(WinKind::Settings);
    }

    pub fn close_settings(&mut self) {
        if let Some(h) = self.hwnds[WinKind::Settings.idx()] {
            let mut rc = RECT::default();
            if unsafe { GetWindowRect(h, &mut rc) }.is_ok() {
                self.settings.settings_window_width = (rc.right - rc.left) as f64;
                self.settings.settings_window_height = (rc.bottom - rc.top) as f64;
            }
            if unsafe { IsZoomed(h).as_bool() } { unsafe { let _ = ShowWindow(h, SW_RESTORE); } }
            let mut rc2 = RECT::default();
            if unsafe { GetWindowRect(h, &mut rc2) }.is_ok() {
                self.settings.settings_window_width = (rc2.right - rc2.left) as f64;
                self.settings.settings_window_height = (rc2.bottom - rc2.top) as f64;
            }
            unsafe { let _ = ShowWindow(h, SW_HIDE); }
        }
        self.settings_visible = false;
        self.settings_search_focus = false;
        self.surfs[WinKind::Settings.idx()] = None;
        self.settings.save();
        if self.prev_fg != 0 { win::set_foreground(HWND(self.prev_fg as *mut core::ffi::c_void)); }
    }

    pub fn settings_scroll_area(&self) -> (f32, f32) {
        let Some(h) = self.hwnds[WinKind::Settings.idx()] else { return (148.0, 700.0); };
        let mut rc = RECT::default();
        unsafe { let _ = GetClientRect(h, &mut rc); }
        (if self.settings_page == 0 { 112.0 } else if self.settings_page == 8 { 112.0 } else { ROWS_TOP }, (rc.bottom - rc.top) as f32)
    }

    pub fn settings_clamp_scroll(&mut self) {
        let (top, h) = self.settings_scroll_area();
        let vis = (h - top - 8.0).max(10.0);
        let total = if !self.settings_query.is_empty() {
            (self.search_results().len() as f32) * 66.0
        } else {
            match self.settings_page { 0 => 520.0, 8 => 560.0, p => PAGES[p].rows.len() as f32 * ROW_H + 12.0 }
        };
        let max = (total - vis).max(0.0);
        self.settings_scroll = self.settings_scroll.clamp(0.0, max);
    }

    pub fn search_results(&self) -> Vec<(usize, &'static RowDef)> {
        let q = self.settings_query.trim().to_lowercase();
        if q.is_empty() { return Vec::new(); }
        let mut out = Vec::new();
        for (pi, p) in PAGES.iter().enumerate() {
            if pi == 0 || pi == 8 { continue; }
            let ptitle = self.tr2(p.title).to_lowercase();
            for r in p.rows {
                let label = self.tr2(r.label).to_lowercase();
                let desc = self.tr2(r.desc).to_lowercase();
                if label.contains(&q) || desc.contains(&q) || ptitle.contains(&q) { out.push((pi, r)); }
            }
        }
        out.truncate(40);
        out
    }

    fn apply_setting_change(&mut self, id: SettingId) {
        use SettingId::*;
        if id == Language || id == Theme {
            self.i18n = crate::i18n::I18n::new(&self.settings.app_language);
            self.apply_visual_prefs();
        }
        if id == Startup { win::set_startup(self.settings.startup, "FluentFlyoutNative"); }
        if id == TrayHide {
            if self.settings.n_icon_hide { self.tray.hide(); } else { self.tray.show(); }
        }
        let taskbar_related = matches!(id, TaskbarEnabled | TaskbarMonitor | TaskbarPosition | TaskbarAutoHide | TaskbarPadding | TaskbarManualPadding | TaskbarBlur | TaskbarTransparent | TaskbarHideCompletely | TaskbarFixedWidth | TaskbarPauseOverlay | TaskbarPlayerIcon | TaskbarControls | TaskbarControlsPosition | TaskbarSeekbarMode | TaskbarAnimated | TaskbarScrolling | TaskbarScrollLoop | TaskbarScrollSpeed | TaskbarScrollVolume | LegacyTaskbarWidth | VisEnabled | VisPosition | VisClickable | VisBarCount | VisBarWidth | VisCentered | VisBaseline | VisBaselineAutoHide | VisSensitivity | VisPeak | MediaEnabled | VolumeEnabled | NextUpEnabled | LockEnabled | LockMonitor);
        if taskbar_related {
            if self.settings.taskbar_widget_enabled { self.update_taskbar(); } else { self.update_taskbar(); }
        }
        self.apply_visual_prefs();
        if self.shown[WinKind::Media.idx()] {
            let l = self.media_layout();
            if let Some(h) = self.hwnds[WinKind::Media.idx()] {
                let (x, y) = self.final_position(l.w, l.h, self.settings.position, self.settings.flyout_selected_monitor, true);
                unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, l.w as i32, l.h as i32, SWP_NOACTIVATE); }
            }
            self.invalidate_kind(WinKind::Media);
        }
        if self.shown[WinKind::Volume.idx()] {
            let (w, h) = self.volume_size();
            let (x, y) = self.volume_position(w, h);
            if let Some(vh) = self.hwnds[WinKind::Volume.idx()] { unsafe { let _ = SetWindowPos(vh, Some(HWND_TOPMOST), x, y, w as i32, h as i32, SWP_NOACTIVATE); } }
            self.invalidate_kind(WinKind::Volume);
        }
        for i in 1..7 { if self.shown[i] { crate::win::invalidate(self.hwnds[i].unwrap()); } }
        self.set_dirty();
    }

    fn toggle_setting(&mut self, id: SettingId) {
        let v = get_bool(&self.settings, id);
        set_bool(&mut self.settings, id, !v);
        self.apply_setting_change(id);
    }

    fn cycle_choice(&mut self, id: SettingId, dir: i32) {
        let kind = kind_of(id);
        match kind {
            Kind::Bool => self.toggle_setting(id),
            Kind::Int { min, max, step } => {
                let cur = get_int(&self.settings, id);
                let nv = (cur + dir * step).clamp(min, max);
                set_int(&mut self.settings, id, nv);
                self.apply_setting_change(id);
            }
            Kind::Language => {
                let opts = options_for(id, kind);
                let cur = opts.iter().position(|(v, _)| *v == self.settings.app_language).unwrap_or(0) as i32;
                let n = opts.len() as i32;
                let nv = (cur + dir).rem_euclid(n) as usize;
                self.settings.app_language = opts[nv].0.clone();
                self.apply_setting_change(id);
            }
            _ => {
                let opts = options_for(id, kind);
                if opts.is_empty() { return; }
                let n = opts.len() as i32;
                let cur = get_int(&self.settings, id);
                let nv = (cur + dir).rem_euclid(n);
                set_int(&mut self.settings, id, nv);
                self.apply_setting_change(id);
            }
        }
    }

    pub fn settings_mouse_down(&mut self, x: f32, y: f32) {
        let action = self.settings_hits.iter().rev().find(|h| h.rect.contains(x, y)).map(|h| h.action);
        let Some(action) = action else {
            if self.settings_search_focus { self.settings_search_focus = false; self.invalidate_kind(WinKind::Settings); }
            return;
        };
        match action {
            HitAction::Nav(page) => {
                self.settings_page = page; self.settings_scroll = 0.0; self.settings_query.clear(); self.settings_search_focus = false;
                self.invalidate_kind(WinKind::Settings);
            }
            HitAction::Close => self.close_settings(),
            HitAction::Minimize => { if let Some(h) = self.hwnds[WinKind::Settings.idx()] { unsafe { let _ = ShowWindow(h, SW_MINIMIZE); } } }
            HitAction::Maximize => {
                if let Some(h) = self.hwnds[WinKind::Settings.idx()] { unsafe { if IsZoomed(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } else { let _ = ShowWindow(h, SW_MAXIMIZE); } } }
            }
            HitAction::SearchFocus => { self.settings_search_focus = true; if let Some(h) = self.hwnds[WinKind::Settings.idx()] { win::focus_window(h); } self.invalidate_kind(WinKind::Settings); }
            HitAction::SearchResult(page, _id) => {
                self.settings_page = page; self.settings_scroll = 0.0; self.settings_query.clear(); self.settings_search_focus = false;
                self.invalidate_kind(WinKind::Settings);
            }
            HitAction::Toggle(id) => self.toggle_setting(id),
            HitAction::Choice(id) => self.cycle_choice(id, 1),
            HitAction::IntDec(id) => self.cycle_choice(id, -1),
            HitAction::IntInc(id) => self.cycle_choice(id, 1),
            HitAction::Action(a) => match a {
                ActionId::GitHub => win::open_url("https://github.com/unchihugo/FluentFlyout"),
                ActionId::ReportBug => win::open_url("https://github.com/unchihugo/FluentFlyout/issues"),
                ActionId::Logs => { let d = crate::settings::config_dir(); let _ = std::fs::create_dir_all(&d); win::open_url(&d.to_string_lossy()); }
            },
        }
        self.invalidate_kind(WinKind::Settings);
    }

    pub fn settings_mouse_up(&mut self, _x: f32, _y: f32) {}

    pub fn settings_mouse_move(&mut self, _x: f32, _y: f32) {}

    pub fn settings_key(&mut self, msg: u32, wparam: usize, _lparam: isize) {
        if !self.settings_search_focus { return; }
        if msg == WM_CHAR {
            let ch = wparam as u32;
            if ch == 8 { self.settings_query.pop(); }
            else if ch >= 32 && ch != 127 {
                if let Some(c) = char::from_u32(ch) { if self.settings_query.chars().count() < 40 { self.settings_query.push(c); } }
            }
            self.settings_scroll = 0.0;
            self.invalidate_kind(WinKind::Settings);
        } else if msg == WM_KEYDOWN {
            match wparam as u32 {
                0x1B => { self.settings_search_focus = false; self.settings_query.clear(); }
                0x0D => { if let Some((pi, r)) = self.search_results().first().copied() { self.settings_page = pi; self.settings_scroll = 0.0; self.settings_query.clear(); self.settings_search_focus = false; let _ = r; } }
                _ => {}
            }
            self.invalidate_kind(WinKind::Settings);
        }
    }

    pub fn settings_hittest(&mut self, hwnd: HWND, lparam: LPARAM) -> LRESULT {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rc);
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let zoomed = IsZoomed(hwnd).as_bool();
            if !zoomed {
                let e = 6;
                let left = sx < rc.left + e; let right = sx >= rc.right - e;
                let top = sy < rc.top + e; let bottom = sy >= rc.bottom - e;
                if left && top { return LRESULT(HTTOPLEFT as isize); }
                if right && top { return LRESULT(HTTOPRIGHT as isize); }
                if left && bottom { return LRESULT(HTBOTTOMLEFT as isize); }
                if right && bottom { return LRESULT(HTBOTTOMRIGHT as isize); }
                if left { return LRESULT(HTLEFT as isize); }
                if right { return LRESULT(HTRIGHT as isize); }
                if top { return LRESULT(HTTOP as isize); }
                if bottom { return LRESULT(HTBOTTOM as isize); }
            }
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let w = rc.right - rc.left;
            if pt.y < TITLE_H as i32 && pt.x < w - 138 && pt.x > SIDEBAR_W as i32 { return LRESULT(HTCAPTION as isize); }
            LRESULT(HTCLIENT as isize)
        }
    }

    pub fn paint_settings(&mut self, s: &mut Surface) {
        use crate::paint::{accent_color, font_family, primary, secondary, with_alpha};
        let w = s.w; let h = s.h;
        let dark = self.dark;
        let family = font_family(&self.settings);
        let prim = primary(dark); let sec = secondary(dark, 0.5);
        let accent = accent_color(self);
        self.settings_hits.clear();
        if s.begin().is_err() { return; }
        s.clear(rgba(0, 0, 0, 0.0));

        // sidebar + titlebar painting
        let side_bg = if dark { rgba(255, 255, 255, 0.035) } else { rgba(0, 0, 0, 0.035) };
        s.fill_rect(0.0, TITLE_H, SIDEBAR_W, h - TITLE_H, side_bg);
        s.line(SIDEBAR_W, 0.0, SIDEBAR_W, h, 1.0, with_alpha(primary(dark), 0.06));

        // title bar: icon + title
        icons::music_note(s, &mut self.gfx, 20.0, TITLE_H / 2.0, 16.0, accent);
        let app_title = "FluentFlyout";
        s.text(&mut self.gfx, app_title, 32.0, 10.0, 180.0, 28.0, 13.0, 600, &family, prim, 0);
        // search box
        let sb_w = 360.0f32.min((w - 2.0 * 250.0).max(180.0));
        let sb = Rect::new((w - sb_w) / 2.0, 8.0, sb_w, 32.0);
        let sb_bg = if self.settings_search_focus { with_alpha(accent, 0.10) } else if dark { rgba(255, 255, 255, 0.055) } else { rgba(0, 0, 0, 0.045) };
        s.fill_round(sb.x, sb.y, sb.w, sb.h, 4.0, sb_bg);
        if self.settings_search_focus { s.stroke_round(sb.x, sb.y, sb.w, sb.h, 4.0, 1.0, with_alpha(accent, 0.8)); }
        let query = self.settings_query.clone();
        if query.is_empty() {
            let ph = self.i18n.t("SearchSettings");
            s.text(&mut self.gfx, &ph, sb.x + 12.0, sb.y, sb.w - 24.0, sb.h, 12.5, 400, &family, with_alpha(prim, 0.45), 0);
        } else {
            s.text(&mut self.gfx, &query, sb.x + 12.0, sb.y, sb.w - 24.0, sb.h, 12.5, 400, &family, prim, 0);
        }
        self.settings_hits.push(Hit { rect: sb, action: HitAction::SearchFocus });

        // titlebar window buttons
        let btn = 46.0;
        let close_r = Rect::new(w - btn, 0.0, btn, TITLE_H);
        let max_r = Rect::new(w - btn * 2.0, 0.0, btn, TITLE_H);
        let min_r = Rect::new(w - btn * 3.0, 0.0, btn, TITLE_H);
        icons::close(s, &mut self.gfx, close_r.x + btn / 2.0, TITLE_H / 2.0, 15.0, prim);
        let max_zoomed = self.hwnds[WinKind::Settings.idx()].map(|hw| unsafe { IsZoomed(hw).as_bool() }).unwrap_or(false);
        if max_zoomed {
            s.stroke_round(max_r.x + 17.0, TITLE_H / 2.0 - 4.5, 8.0, 8.0, 1.5, 1.2, prim);
            s.stroke_round(max_r.x + 14.0, TITLE_H / 2.0 - 7.0, 8.0, 8.0, 1.5, 1.2, prim);
        } else {
            s.stroke_round(max_r.x + 15.0, TITLE_H / 2.0 - 7.0, 12.0, 12.0, 2.0, 1.2, prim);
        }
        s.line(min_r.x + 14.0, TITLE_H / 2.0, min_r.x + 27.0, TITLE_H / 2.0, 1.2, prim);
        self.settings_hits.push(Hit { rect: close_r, action: HitAction::Close });
        self.settings_hits.push(Hit { rect: max_r, action: HitAction::Maximize });
        self.settings_hits.push(Hit { rect: min_r, action: HitAction::Minimize });

        // navigation
        let nav_sel_bg = if dark { rgba(255, 255, 255, 0.075) } else { rgba(0, 0, 0, 0.065) };
        for i in 0..NAV_LABELS.len() {
            let item = if i < 8 {
                Rect::new(6.0, TITLE_H + 12.0 + i as f32 * 40.0, SIDEBAR_W - 12.0, 38.0)
            } else {
                Rect::new(6.0, h - 48.0, SIDEBAR_W - 12.0, 38.0)
            };
            if self.settings_page == i && self.settings_query.is_empty() {
                s.fill_round(item.x, item.y, item.w, item.h, 6.0, nav_sel_bg);
                s.stroke_round(item.x + 0.5, item.y + 0.5, item.w - 1.0, item.h - 1.0, 6.0, 1.0, with_alpha(prim, 0.05));
                s.fill_round(item.x + 1.0, item.y + 11.0, 3.0, 16.0, 1.5, accent);
            }
            draw_nav_icon(s, &mut self.gfx, i, item.x + 22.0, item.y + 19.0, if self.settings_page == i { prim } else { with_alpha(prim, 0.8) }, accent);
            let label = self.tr2(NAV_LABELS[i]);
            s.text(&mut self.gfx, &label, item.x + 40.0, item.y, item.w - 48.0, item.h, 13.0, 500, &family, if self.settings_page == i { prim } else { with_alpha(prim, 0.85) }, 0);
            self.settings_hits.push(Hit { rect: item, action: HitAction::Nav(i) });
        }

        // content
        if !self.settings_query.is_empty() {
            self.paint_settings_search(s, w, h, &family, prim, sec, accent);
            s.end();
            return;
        }
        match self.settings_page {
            0 => self.paint_settings_home(s, w, h, &family, prim, sec, accent),
            8 => self.paint_settings_about(s, w, h, &family, prim, sec, accent),
            page => self.paint_settings_page(s, page, w, h, &family, prim, sec, accent),
        }
        s.end();
    }

    fn paint_settings_search(&mut self, s: &mut Surface, w: f32, h: f32, family: &str, prim: D2D1_COLOR_F, sec: D2D1_COLOR_F, accent: D2D1_COLOR_F) {
        use crate::paint::{primary, secondary, with_alpha};
        let dark = self.dark;
        let results: Vec<(usize, &'static RowDef)> = self.search_results();
        let top = 104.0f32; let bottom = h - 8.0;
        let clip = D2D_RECT_F { left: CONTENT_X - 8.0, top, right: w - 20.0, bottom };
        unsafe { s.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        if results.is_empty() {
            s.text(&mut self.gfx, &self.i18n.t("NoResults|No results found"), CONTENT_X, 132.0, w - CONTENT_X - 40.0, 30.0, 14.0, 400, family, sec, 0);
        } else {
            let x = CONTENT_X; let rw = w - CONTENT_X - 36.0;
            for (idx, (pi, r)) in results.iter().enumerate() {
                let y = top + idx as f32 * 66.0 - self.settings_scroll;
                if y + 66.0 < top || y > bottom { continue; }
                let label = self.tr2(r.label);
                let page = self.tr2(PAGES[*pi].title);
                let desc = self.tr2(r.desc);
                s.text(&mut self.gfx, &label, x, y + 8.0, rw, 24.0, 14.0, 600, family, prim, 0);
                let sub = if desc.is_empty() { page } else { format!("{}  ·  {}", page, desc) };
                s.text(&mut self.gfx, &sub, x, y + 32.0, rw, 22.0, 12.0, 400, family, sec, 0);
                s.line(x, y + 65.0, x + rw, y + 65.0, 1.0, with_alpha(primary(dark), 0.06));
                let hr = Rect::new(x, y.max(top), rw, (y + 64.0).min(bottom) - y.max(top));
                self.settings_hits.push(Hit { rect: hr, action: HitAction::SearchResult(*pi, r.id) });
            }
        }
        unsafe { s.rt.PopAxisAlignedClip(); }
        let _ = accent;
    }

    fn paint_settings_page(&mut self, s: &mut Surface, page: usize, w: f32, h: f32, family: &str, prim: D2D1_COLOR_F, sec: D2D1_COLOR_F, accent: D2D1_COLOR_F) {
        use crate::paint::{primary, secondary, with_alpha};
        let dark = self.dark;
        let p = &PAGES[page];
        let cx = CONTENT_X; let cw = w - CONTENT_X - 32.0;
        let title = self.tr2(p.title);
        s.text(&mut self.gfx, &title, cx, 62.0, cw, 34.0, 24.0, 600, family, prim, 0);
        if !p.desc.is_empty() {
            let desc = self.tr2(p.desc);
            let lines = wrap_text(&mut self.gfx, &desc, 12.5, 400, family, cw, 2);
            for (i, line) in lines.iter().enumerate() {
                s.text(&mut self.gfx, line, cx, 98.0 + i as f32 * 16.0, cw, 16.0, 12.5, 400, family, with_alpha(prim, 0.65), 0);
            }
        }
        // scroll region
        let clip = D2D_RECT_F { left: cx - 8.0, top: ROWS_TOP - 6.0, right: w - 16.0, bottom: h - 8.0 };
        unsafe { s.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let scroll = self.settings_scroll;
        // clamp scroll so bottom doesn't overscroll
        let max_scroll = (p.rows.len() as f32 * ROW_H - (h - ROWS_TOP - 12.0)).max(0.0);
        let scroll = scroll.min(max_scroll);
        for (idx, r) in p.rows.iter().enumerate() {
            let y = ROWS_TOP + idx as f32 * ROW_H - scroll;
            if y + ROW_H < ROWS_TOP || y > h { continue; }
            let label = self.tr2(r.label);
            let desc = self.tr2(r.desc);
            let cy = y + ROW_H / 2.0;
            let control_w = match r.kind { Kind::Bool => 52.0, Kind::Choice(_) | Kind::Monitor | Kind::LockMonitor | Kind::Language => 190.0, Kind::Int { .. } => 126.0 };
            let text_w = cw - control_w - 14.0;
            s.text(&mut self.gfx, &label, cx, y + 10.0, text_w, 24.0, 14.0, 600, family, prim, 0);
            if !desc.is_empty() {
                let lines = wrap_text(&mut self.gfx, &desc, 12.0, 400, family, text_w, 2);
                for (li, line) in lines.iter().enumerate() {
                    s.text(&mut self.gfx, line, cx, y + 34.0 + li as f32 * 15.0, text_w, 15.0, 12.0, 400, family, with_alpha(prim, 0.62), 0);
                }
            }
            s.line(cx, y + ROW_H - 1.0, cx + cw, y + ROW_H - 1.0, 1.0, with_alpha(primary(dark), 0.055));

            let y_top = y.max(ROWS_TOP - 4.0); let y_bot = (y + ROW_H - 2.0).min(h - 8.0);
            let base_hit = Rect::new(cx, y_top, cw, y_bot - y_top);
            match r.kind {
                Kind::Bool => {
                    self.settings_hits.push(Hit { rect: base_hit, action: HitAction::Toggle(r.id) });
                    let on = get_bool(&self.settings, r.id);
                    let px = cx + cw - 44.0; let py = cy - 10.0;
                    draw_toggle(s, px, py, on, accent, primary(dark));
                }
                Kind::Int { .. } => {
                    let cur = get_int(&self.settings, r.id);
                    let sx = cx + cw - 126.0;
                    let minus = Rect::new(sx, cy - 15.0, 28.0, 30.0);
                    let plus = Rect::new(sx + 98.0, cy - 15.0, 28.0, 30.0);
                    let field_bg = if dark { rgba(255, 255, 255, 0.06) } else { rgba(0, 0, 0, 0.05) };
                    s.fill_round(minus.x, minus.y, minus.w, minus.h, 4.0, field_bg);
                    s.fill_round(plus.x, plus.y, plus.w, plus.h, 4.0, field_bg);
                    s.fill_round(sx + 32.0, cy - 15.0, 62.0, 30.0, 4.0, field_bg);
                    s.line(minus.x + 9.0, cy, minus.x + 19.0, cy, 1.3, prim);
                    s.line(plus.x + 14.0, cy - 5.0, plus.x + 14.0, cy + 5.0, 1.3, prim);
                    s.line(plus.x + 9.0, cy, plus.x + 19.0, cy, 1.3, prim);
                    let suffix = if matches!(r.id, SettingId::MediaDuration | SettingId::VolumeDuration | SettingId::NextUpDuration | SettingId::LockDuration) { " ms" } else { "" };
                    let val = format!("{}{}", cur, suffix);
                    s.text(&mut self.gfx, &val, sx + 32.0, cy - 15.0, 62.0, 30.0, 12.5, 500, family, prim, 1);
                    self.settings_hits.push(Hit { rect: minus, action: HitAction::IntDec(r.id) });
                    self.settings_hits.push(Hit { rect: plus, action: HitAction::IntInc(r.id) });
                }
                _ => {
                    // choice / monitor / lock monitor / language
                    let opts = options_for(r.id, r.kind);
                    let (cur_val, cur_idx) = match r.kind {
                        Kind::Language => {
                            let idx = opts.iter().position(|(v, _)| *v == self.settings.app_language).unwrap_or(0);
                            (idx as i32, idx)
                        }
                        _ => {
                            let v = get_int(&self.settings, r.id);
                            let idx = (v.max(0) as usize).min(opts.len().saturating_sub(1));
                            (v, idx)
                        }
                    };
                    let _ = cur_val;
                    let shown_raw = opts.get(cur_idx).map(|(_, d)| d.clone()).unwrap_or_default();
                    let shown = if matches!(r.kind, Kind::Choice(_)) { self.tr2(&shown_raw) } else { shown_raw };
                    let bx = cx + cw - 190.0; let by = cy - 16.0;
                    let field_bg = if dark { rgba(255, 255, 255, 0.06) } else { rgba(0, 0, 0, 0.05) };
                    s.fill_round(bx, by, 190.0, 32.0, 4.0, field_bg);
                    s.stroke_round(bx, by, 190.0, 32.0, 4.0, 1.0, with_alpha(primary(dark), 0.10));
                    s.text(&mut self.gfx, &shown, bx + 10.0, by, 154.0, 32.0, 12.5, 400, family, prim, 0);
                    icons::chevron_down(s, &mut self.gfx, bx + 172.0, by + 16.0, 14.0, with_alpha(prim, 0.7));
                    let hit_rect = Rect::new(bx, by.max(y_top), 190.0, (by + 32.0).min(y_bot) - by.max(y_top));
                    self.settings_hits.push(Hit { rect: hit_rect, action: HitAction::Choice(r.id) });
                }
            }
        }
        unsafe { s.rt.PopAxisAlignedClip(); }
        let _ = accent;
        let _ = sec;
    }

    fn paint_settings_home(&mut self, s: &mut Surface, w: f32, h: f32, family: &str, prim: D2D1_COLOR_F, sec: D2D1_COLOR_F, accent: D2D1_COLOR_F) {
        use crate::paint::with_alpha;
        let dark = self.dark;
        let _ = h;
        let cx = CONTENT_X; let cw = w - CONTENT_X - 32.0;
        let title = self.i18n.t("HomeTitle");
        s.text(&mut self.gfx, &title, cx, 62.0, cw, 34.0, 24.0, 600, family, prim, 0);
        let sub = self.i18n.t("HomeDashboardTitle");
        s.text(&mut self.gfx, &sub, cx, 98.0, cw, 20.0, 12.5, 400, family, with_alpha(prim, 0.62), 0);
        let cards: [(SettingId, &str, &str, u8); 6] = [
            (SettingId::MediaEnabled, "TextBlockText1", "TextBlockText3", 0),
            (SettingId::VolumeEnabled, "EnableVolumeFlyoutTitle", "EnableVolumeFlyoutDescription", 1),
            (SettingId::NextUpEnabled, "EnableNextUpTitle", "EnableNextUpDescription", 2),
            (SettingId::LockEnabled, "EnableLockKeysTitle", "EnableLockKeysDescription", 3),
            (SettingId::TaskbarEnabled, "TaskbarWidgetEnabledTitle", "TaskbarWidgetEnabledDescription", 4),
            (SettingId::VisEnabled, "TaskbarVisualizerEnabledTitle", "TaskbarVisualizerEnabledDescription", 5),
        ];
        let gap = 16.0;
        let card_w = (cw - gap) / 2.0;
        let card_h = 96.0;
        let top = 132.0;
        let clip = D2D_RECT_F { left: cx - 8.0, top: 122.0, right: w - 16.0, bottom: h - 8.0 };
        unsafe { s.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let scroll = self.settings_scroll;
        for (i, (id, lk, dk, icon)) in cards.iter().enumerate() {
            let col = (i % 2) as f32; let row = (i / 2) as f32;
            let x = cx + col * (card_w + gap); let y = top + row * (card_h + gap) - scroll;
            let card_bg = if dark { rgba(255, 255, 255, 0.045) } else { rgba(0, 0, 0, 0.035) };
            let card_border = with_alpha(prim, 0.08);
            s.fill_round(x, y, card_w, card_h, 8.0, card_bg);
            s.stroke_round(x, y, card_w, card_h, 8.0, 1.0, card_border);
            let on = get_bool(&self.settings, *id);
            s.fill_circle(x + 34.0, y + 34.0, 16.0, with_alpha(accent, if on { 0.25 } else { 0.12 }));
            draw_home_icon(s, &mut self.gfx, *icon, x + 34.0, y + 34.0, accent);
            let label = self.tr2(lk);
            let desc = self.tr2(dk);
            s.text(&mut self.gfx, &label, x + 58.0, y + 23.0, card_w - 118.0, 22.0, 13.0, 600, family, prim, 0);
            let lines = wrap_text(&mut self.gfx, &desc, 12.0, 400, family, card_w - 28.0, 2);
            for (li, line) in lines.iter().enumerate() {
                s.text(&mut self.gfx, line, x + 14.0, y + 58.0 + li as f32 * 15.0, card_w - 28.0, 15.0, 12.0, 400, family, with_alpha(prim, 0.62), 0);
            }
            draw_toggle(s, x + card_w - 56.0, y + 24.0, on, accent, prim);
            let hr = Rect::new(x, y.max(122.0), card_w, (y + card_h).min(h - 8.0) - y.max(122.0));
            if hr.h > 4.0 { self.settings_hits.push(Hit { rect: hr, action: HitAction::Toggle(*id) }); }
        }
        unsafe { s.rt.PopAxisAlignedClip(); }
        let _ = sec;
    }

    fn paint_settings_about(&mut self, s: &mut Surface, w: f32, h: f32, family: &str, prim: D2D1_COLOR_F, sec: D2D1_COLOR_F, accent: D2D1_COLOR_F) {
        use crate::paint::with_alpha;
        let dark = self.dark;
        let cx = CONTENT_X; let cw = w - CONTENT_X - 32.0;
        let title = self.i18n.t("AboutTitle");
        s.text(&mut self.gfx, &title, cx, 62.0, cw, 34.0, 24.0, 600, family, prim, 0);
        let scroll = self.settings_scroll;
        let clip = D2D_RECT_F { left: cx - 8.0, top: 112.0, right: w - 16.0, bottom: h - 8.0 };
        unsafe { s.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        s.fill_circle(cx + 30.0, 142.0 - scroll, 26.0, with_alpha(accent, 0.20));
        icons::music_note(s, &mut self.gfx, cx + 30.0, 142.0 - scroll, 28.0, accent);
        s.text(&mut self.gfx, "FluentFlyout Native", cx + 68.0, 122.0 - scroll, cw - 70.0, 28.0, 20.0, 600, family, prim, 0);
        s.text(&mut self.gfx, "Version 0.1.0  ·  GPL-3.0-or-later", cx + 68.0, 148.0 - scroll, cw - 70.0, 20.0, 12.0, 400, family, sec, 0);
        let desc = "A native, low-resource rewrite of FluentFlyouts built with Rust and Direct2D. Same Fluent design, media flyout, volume mixer, lock keys, next up flyout, taskbar widget and settings - without the .NET/WPF runtime overhead.";
        let lines = wrap_text(&mut self.gfx, desc, 13.0, 400, family, cw, 6);
        for (i, line) in lines.iter().enumerate() {
            s.text(&mut self.gfx, line, cx, 190.0 - scroll + i as f32 * 19.0, cw, 20.0, 13.0, 400, family, with_alpha(prim, 0.8), 0);
        }
        let y0 = 300.0 - scroll;
        s.text(&mut self.gfx, &self.i18n.t("AboutOpenSourceLicensesTitle"), cx, y0, cw, 24.0, 14.0, 600, family, prim, 0);
        let lic = "Original design and localization: FluentFlyouts contributors (GPL-3.0-or-later).\nNative implementation: Rust, windows-rs, Direct2D, DirectWrite, WIC, Windows GSMTC and WASAPI.\nNo telemetry, no background polling, no .NET runtime.";
        for (i, line) in lic.split('\n').enumerate() {
            s.text(&mut self.gfx, line, cx, y0 + 30.0 + i as f32 * 19.0, cw, 20.0, 12.5, 400, family, with_alpha(prim, 0.7), 0);
        }
        let mut by = y0 + 110.0;
        for (label_key, action) in [("TrayIcon_GitHubRepositoryOption", ActionId::GitHub), ("TrayIcon_ReportBugOption", ActionId::ReportBug), ("TrayIcon_ViewLogsOption", ActionId::Logs)] {
            let label = self.i18n.t(label_key);
            let bw = 170.0;
            let br = Rect::new(cx, by, bw, 34.0);
            let bg = if dark { rgba(255, 255, 255, 0.06) } else { rgba(0, 0, 0, 0.05) };
            s.fill_round(br.x, br.y, br.w, br.h, 4.0, bg);
            s.stroke_round(br.x, br.y, br.w, br.h, 4.0, 1.0, with_alpha(prim, 0.12));
            s.text(&mut self.gfx, &label, br.x + 10.0, br.y, br.w - 20.0, br.h, 13.0, 500, family, prim, 1);
            let hr = Rect::new(br.x, br.y.max(112.0), br.w, (br.y + br.h).min(h - 8.0) - br.y.max(112.0));
            if hr.h > 4.0 { self.settings_hits.push(Hit { rect: hr, action: HitAction::Action(action) }); }
            by += 44.0;
        }
        unsafe { s.rt.PopAxisAlignedClip(); }
        let _ = sec;
    }
}

impl Kind {
    fn kind_is_choice(&self) -> bool { matches!(self, Kind::Choice(_)) }
}

fn draw_toggle(s: &mut Surface, x: f32, y: f32, on: bool, accent: D2D1_COLOR_F, prim: D2D1_COLOR_F) {
    let w = 40.0; let h = 20.0;
    if on {
        s.fill_round(x, y, w, h, h / 2.0, accent);
        let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        s.fill_circle(x + w - 10.0, y + h / 2.0, 6.0, white);
    } else {
        let track_bg = D2D1_COLOR_F { r: prim.r, g: prim.g, b: prim.b, a: 0.04 };
        let track_bd = D2D1_COLOR_F { r: prim.r, g: prim.g, b: prim.b, a: 0.48 };
        let thumb_c = D2D1_COLOR_F { r: prim.r, g: prim.g, b: prim.b, a: 0.60 };
        s.fill_round(x, y, w, h, h / 2.0, track_bg);
        s.stroke_round(x + 0.5, y + 0.5, w - 1.0, h - 1.0, h / 2.0, 1.0, track_bd);
        s.fill_circle(x + 10.0, y + h / 2.0, 6.0, thumb_c);
    }
}

fn wrap_text(g: &mut crate::gfx::Gfx, text: &str, size: f32, weight: u32, family: &str, max_w: f32, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if text.is_empty() { return lines; }
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let candidate = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
            if g.measure(&candidate, size, weight, family) <= max_w { cur = candidate; }
            else {
                if !cur.is_empty() { lines.push(cur); cur = String::new(); }
                if g.measure(word, size, weight, family) > max_w { cur = g.truncate(word, size, weight, family, max_w); }
                else { cur = word.to_string(); }
                if lines.len() >= max_lines { break; }
            }
        }
        if lines.len() >= max_lines { break; }
        if !cur.is_empty() { lines.push(cur); }
    }
    lines.truncate(max_lines);
    lines
}

fn draw_nav_icon(s: &mut Surface, g: &mut crate::gfx::Gfx, idx: usize, cx: f32, cy: f32, c: D2D1_COLOR_F, accent: D2D1_COLOR_F) {
    use crate::paint::with_alpha;
    match idx {
        0 => { // home
            s.stroke_polyline(g, &[(cx - 8.0, cy), (cx, cy - 8.0), (cx + 8.0, cy)], false, 1.5, c);
            s.stroke_polyline(g, &[(cx - 6.0, cy - 1.0), (cx - 6.0, cy + 7.0), (cx + 6.0, cy + 7.0), (cx + 6.0, cy - 1.0)], false, 1.5, c);
        }
        1 => { s.stroke_circle(cx, cy, 8.0, 1.5, c); icons::play(s, g, cx + 1.0, cy, 9.0, c); }
        2 => { icons::speaker(s, g, cx, cy, 16.0, 0.8, false, c); }
        3 => { s.stroke_round(cx - 8.0, cy - 6.0, 16.0, 12.0, 2.0, 1.5, c); s.line(cx - 4.0, cy + 2.5, cx + 4.0, cy + 2.5, 1.5, c); }
        4 => { for i in 0..4 { let h = [4.0f32, 10.0, 7.0, 13.0][i]; s.fill_round(cx - 7.0 + i as f32 * 4.0, cy + 7.0 - h, 2.4, h, 1.2, c); } }
        5 => { icons::music_note(s, g, cx - 1.0, cy, 16.0, c); icons::play(s, g, cx + 6.0, cy, 7.0, with_alpha(accent, 1.0)); }
        6 => { icons::lock(s, g, cx, cy, 16.0, true, c); }
        7 => { icons::gear(s, g, cx, cy, 16.0, c); }
        _ => { s.stroke_circle(cx, cy, 8.0, 1.5, c); s.fill_circle(cx, cy - 3.0, 1.4, c); s.fill_round(cx - 1.3, cy - 0.5, 2.6, 5.0, 1.0, c); }
    }
}

fn draw_home_icon(s: &mut Surface, g: &mut crate::gfx::Gfx, idx: u8, cx: f32, cy: f32, accent: D2D1_COLOR_F) {
    match idx {
        0 => icons::music_note(s, g, cx, cy, 20.0, accent),
        1 => icons::speaker(s, g, cx, cy, 18.0, 0.8, false, accent),
        2 => icons::next(s, g, cx, cy, 14.0, accent),
        3 => icons::lock(s, g, cx, cy, 18.0, true, accent),
        4 => { s.stroke_round(cx - 9.0, cy - 6.0, 18.0, 12.0, 2.0, 1.6, accent); s.line(cx - 4.0, cy + 2.5, cx + 4.0, cy + 2.5, 1.6, accent); }
        _ => { for i in 0..4 { let h = [4.0f32, 11.0, 7.0, 13.0][i]; s.fill_round(cx - 7.5 + i as f32 * 4.2, cy + 7.0 - h, 2.0, h, 1.0, accent); } }
    }
}
