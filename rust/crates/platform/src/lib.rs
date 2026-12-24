pub mod backlight;
pub mod keymap;
mod single;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod mac_gestures;
#[cfg(windows)]
mod win;

#[cfg(target_os = "macos")]
use mac as os;
#[cfg(windows)]
use win as os;

use std::path::PathBuf;
use triki_core::actions::{KeyBackend, MouseButton, Special};
use triki_core::keys::Key;
#[cfg(target_os = "macos")]
use triki_core::mouse::{Axis, ScrollPhase, SwipePhase};
use triki_core::mouse::{MouseBackend, System};

pub use os::{
    SystemKeys, SystemMouse, app_icon, input_allowed, installed_apps, launch, natural_scroll,
};
pub use single::SingleInstance;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
    Middle,
}

pub fn config_dir() -> PathBuf {
    os::config_dir()
}

pub fn pick_file() -> Option<String> {
    rfd::FileDialog::new()
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

pub fn show_error(title: &str, text: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

pub(crate) fn text(key: &str, args: &[&str]) -> String {
    triki_core::lang::tr(key, args)
}

impl KeyBackend for SystemKeys {
    fn key(&mut self, key: Key, down: bool) -> Result<(), String> {
        SystemKeys::key(self, key.name(), down)
    }

    fn special(&mut self, s: Special) -> Result<(), String> {
        match s {
            Special::WheelUp => self.scroll(true),
            Special::WheelDown => self.scroll(false),
            Special::Lock => self.lock(),
        }
    }

    fn mouse(&mut self, b: MouseButton, down: bool) -> Result<(), String> {
        let button = match b {
            MouseButton::Left => Button::Left,
            MouseButton::Right => Button::Right,
            MouseButton::Middle => Button::Middle,
        };
        SystemKeys::mouse(self, button, down)
    }

    fn light(&mut self, percent: i32) -> Result<(), String> {
        backlight::turn(percent)
    }

    fn run(&mut self, target: &str) -> Result<(), String> {
        SystemKeys::run(self, target)
    }
}

impl MouseBackend for SystemMouse {
    fn move_by(&mut self, dx: i32, dy: i32) {
        SystemMouse::move_by(self, dx, dy);
    }

    fn button(&mut self, right: bool, down: bool) {
        SystemMouse::button(self, right, down);
    }

    fn wheel(&mut self, delta: i32, sideways: bool) {
        SystemMouse::wheel(self, delta, sideways);
    }

    #[cfg(target_os = "macos")]
    fn follows(&self, axis: Axis) -> bool {
        mac_gestures::follows(axis)
    }

    #[cfg(target_os = "macos")]
    fn swipe(&mut self, axis: Axis, progress: f64, phase: SwipePhase) {
        mac_gestures::swipe(axis, progress, phase);
    }

    #[cfg(target_os = "macos")]
    fn system(&mut self, what: System) {
        mac_gestures::system(what);
    }

    #[cfg(windows)]
    fn system(&mut self, what: System) {
        SystemMouse::system(self, what);
    }

    #[cfg(target_os = "macos")]
    fn grab(&mut self) {
        SystemMouse::grab(self);
    }

    #[cfg(target_os = "macos")]
    fn scroll(&mut self, dx: i32, dy: i32, phase: ScrollPhase) {
        SystemMouse::scroll(self, dx, dy, phase);
    }
}
