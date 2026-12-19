use crossbeam_channel::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use triki_core::app::{Inbox, TrayView};
use triki_core::lang::tr;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::icon::{self, Style};

#[cfg(target_os = "macos")]
const SIZE: u32 = 36;
#[cfg(not(target_os = "macos"))]
const SIZE: u32 = 32;
const STYLE: Style = if cfg!(target_os = "macos") {
    Style::Template
} else {
    Style::Color
};

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub connected: bool,
    pub battery: Option<u8>,
    pub details: String,
    pub toggle: String,
    pub profile: String,
}

pub enum UserEvent {
    Shown(Shown),
    Menu(MenuEvent),
    Tray(TrayIconEvent),
    Exit,
}

#[derive(Clone)]
pub struct TrayHandle(EventLoopProxy<UserEvent>);

impl TrayHandle {
    pub fn exit(&self) {
        let _ = self.0.send_event(UserEvent::Exit);
    }
}

impl TrayView for TrayHandle {
    fn show(
        &mut self,
        connected: bool,
        battery: Option<u8>,
        details: &str,
        toggle: &str,
        profile: &str,
    ) {
        let shown = Shown {
            connected,
            battery,
            details: details.into(),
            toggle: toggle.into(),
            profile: profile.into(),
        };
        let _ = self.0.send_event(UserEvent::Shown(shown));
    }
}

pub fn event_loop() -> Result<EventLoop<UserEvent>, String> {
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
        builder.with_activate_ignoring_other_apps(false);
    }
    builder.build().map_err(|e| e.to_string())
}

pub fn handle(event_loop: &EventLoop<UserEvent>) -> TrayHandle {
    TrayHandle(event_loop.create_proxy())
}

pub fn run(event_loop: EventLoop<UserEvent>, inbox: Sender<Inbox>) -> Result<(), String> {
    let proxy = event_loop.create_proxy();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = menu_proxy.send_event(UserEvent::Menu(e));
    })));
    TrayIconEvent::set_event_handler(Some(move |e| {
        let _ = proxy.send_event(UserEvent::Tray(e));
    }));
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut tray = Tray {
        inbox,
        shown: None,
        drawn: None,
        parts: None,
    };
    event_loop.run_app(&mut tray).map_err(|e| e.to_string())
}

struct Parts {
    icon: TrayIcon,
    open: MenuItem,
    toggle: MenuItem,
    quit: MenuItem,
}

struct Tray {
    inbox: Sender<Inbox>,
    shown: Option<Shown>,
    drawn: Option<(bool, Option<u8>)>,
    parts: Option<Parts>,
}

impl Tray {
    fn create(&mut self) {
        let shown = self.shown.clone().unwrap_or(Shown {
            connected: false,
            battery: None,
            details: String::new(),
            toggle: String::new(),
            profile: String::new(),
        });
        let open = MenuItem::new(tr("open", &[]), true, None);
        let toggle = MenuItem::new(&shown.toggle, true, None);
        let quit = MenuItem::new(tr("quit", &[]), true, None);
        let menu = Menu::new();
        if menu.append_items(&[&open, &toggle, &quit]).is_err() {
            return;
        }
        let Some(image) = icon_for(shown.connected, shown.battery) else {
            return;
        };
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(cfg!(target_os = "macos"));
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(image);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(image);
        let built = builder
            .with_tooltip(icon::tooltip(
                shown.connected,
                shown.battery,
                &shown.details,
                &shown.profile,
            ))
            .build();
        match built {
            Ok(icon) => {
                self.drawn = Some((shown.connected, shown.battery));
                self.parts = Some(Parts {
                    icon,
                    open,
                    toggle,
                    quit,
                });
            }
            Err(e) => triki_platform::show_error("Triki Pad", &e.to_string()),
        }
    }

    fn update(&mut self, shown: Shown) {
        let Some(parts) = &self.parts else {
            self.shown = Some(shown);
            return;
        };
        if self.shown.as_ref() != Some(&shown) {
            let key = (shown.connected, shown.battery);
            if self.drawn != Some(key) {
                if let Some(image) = icon_for(shown.connected, shown.battery) {
                    #[cfg(target_os = "macos")]
                    let _ = parts.icon.set_icon_templated(Some(image));
                    #[cfg(not(target_os = "macos"))]
                    let _ = parts.icon.set_icon(Some(image));
                }
                self.drawn = Some(key);
            }
            let _ = parts.icon.set_tooltip(Some(icon::tooltip(
                shown.connected,
                shown.battery,
                &shown.details,
                &shown.profile,
            )));
            parts.toggle.set_text(&shown.toggle);
            parts.open.set_text(tr("open", &[]));
            parts.quit.set_text(tr("quit", &[]));
            self.shown = Some(shown);
        }
    }

    fn post(&self, message: Inbox) {
        let _ = self.inbox.send(message);
    }
}

fn icon_for(connected: bool, battery: Option<u8>) -> Option<Icon> {
    Icon::from_rgba(icon::draw(connected, battery, SIZE, STYLE), SIZE, SIZE).ok()
}

impl ApplicationHandler<UserEvent> for Tray {
    fn resumed(&mut self, _: &ActiveEventLoop) {
        if self.parts.is_none() {
            self.create();
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Shown(shown) => self.update(shown),
            UserEvent::Menu(event) => {
                if let Some(parts) = &self.parts {
                    let id: &MenuId = &event.id;
                    if *id == *parts.open.id() {
                        self.post(Inbox::Show);
                    } else if *id == *parts.toggle.id() {
                        self.post(Inbox::Toggle);
                    } else if *id == *parts.quit.id() {
                        self.post(Inbox::Quit);
                    }
                }
            }
            UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }) if cfg!(not(target_os = "macos")) => self.post(Inbox::Show),
            UserEvent::Tray(_) => {}
            UserEvent::Exit => event_loop.exit(),
        }
    }
}
