#![windows_subsystem = "windows"]

mod app;
mod audio;
mod brightness;
mod gfx;
mod i18n;
mod icons;
mod media;
mod paint;
mod settings;
mod settings_ui;
mod spotlight;
mod visualizer;
mod win;

fn main() {
    app::run();
}
