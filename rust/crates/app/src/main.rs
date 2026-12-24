#![cfg_attr(windows, windows_subsystem = "windows")]

mod icon;
mod link;
mod tray;
mod window_port;

use std::path::PathBuf;

use crossbeam_channel::unbounded;
use triki_core::actions::Sender as Keys;
use triki_core::app::{App, Inbox};
use triki_core::mouse::Pointer;
use triki_core::trackpad::Trackpad;

fn main() {
    if std::env::args().any(|a| a == "--window") {
        if let Err(e) = triki_window::run() {
            triki_platform::show_error("Triki Pad", &e.to_string());
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = background() {
        triki_platform::show_error("Triki Pad не запустився", &e);
        std::process::exit(1);
    }
}

fn background() -> Result<(), String> {
    let (inbox, rx) = unbounded::<Inbox>();
    let show = inbox.clone();
    let Some(_single) = triki_platform::SingleInstance::acquire(move || {
        let _ = show.send(Inbox::Show);
    }) else {
        return Ok(());
    };

    let event_loop = tray::event_loop()?;
    let tray_handle = tray::handle(&event_loop);
    let link_handle = link::LinkHandle::default();
    let mut link = link::Link::start(
        &link_handle,
        inbox.clone(),
        triki_platform::config_dir().join("computer.key"),
    );

    let notes = inbox.clone();
    let keys = Keys::new(
        Box::new(triki_platform::SystemKeys::new()),
        Box::new(move |text| {
            let _ = notes.send(Inbox::Note(text));
        }),
    );
    let pointer = Pointer::new(Box::new(triki_platform::SystemMouse::new()));
    let trackpad = Trackpad::new(Box::new(triki_platform::SystemMouse::new()));
    trackpad.set_natural(triki_platform::natural_scroll());
    let config: PathBuf = triki_platform::config_dir().join("config.json");
    let app = App::new(
        config,
        inbox.clone(),
        Box::new(link_handle),
        keys,
        pointer,
        Some(Box::new(tray_handle.clone())),
        Some(Box::new(window_port::Window::new(inbox.clone()))),
    )
    .with_trackpad(trackpad);
    if !std::env::args().any(|a| a == "--tray") {
        let _ = inbox.send(Inbox::Show);
    }
    let worker = std::thread::Builder::new()
        .name("app".into())
        .spawn(move || {
            app.run(rx);
            tray_handle.exit();
        })
        .map_err(|e| e.to_string())?;

    let result = tray::run(event_loop, inbox);
    let _ = worker.join();
    link.close();
    result
}
