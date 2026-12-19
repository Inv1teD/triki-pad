mod app;
mod art;
mod dialogs;
mod draw;
pub mod host;
mod i18n;
mod icons;
mod model;
pub mod proto;
mod theme;
mod view;
mod widgets;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossbeam_channel::{Receiver, Sender};
use serde_json::json;

pub use host::{Host, SystemHost};
pub use proto::{Feed, Incoming, Sink};

use app::App;

pub struct Link {
    pub tx: Sender<Incoming>,
    pub rx: Receiver<Incoming>,
    pub out: Sink,
    pub host: Arc<dyn Host>,
    pub start: Box<dyn FnOnce(Feed) + Send>,
    pub screenshot: Option<std::path::PathBuf>,
}

impl Link {
    pub fn new(out: Sink, host: Arc<dyn Host>, start: Box<dyn FnOnce(Feed) + Send>) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            tx,
            rx,
            out,
            host,
            start,
            screenshot: None,
        }
    }

    pub fn stdio() -> Self {
        Self::new(
            proto::stdout_sink(),
            Arc::new(SystemHost),
            Box::new(proto::read_stdin),
        )
    }
}

pub fn run() -> eframe::Result {
    run_with(Link::stdio())
}

fn window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../../assets/icon.ico");
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico)
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Some(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

pub fn run_with(link: Link) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 820.0])
        .with_min_inner_size([1000.0, 720.0])
        .with_title("Triki Pad")
        .with_app_id("TrikiPad");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(target_os = "macos")]
            {
                use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
                builder.with_activation_policy(ActivationPolicy::Regular);
            }
            let _ = builder;
        })),
        ..Default::default()
    };
    let Link {
        tx,
        rx,
        out,
        host,
        start,
        screenshot,
    } = link;
    eframe::run_native(
        "Triki Pad",
        options,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            ctx.set_fonts(theme::fonts());
            ctx.set_visuals(theme::visuals());
            ctx.set_theme(egui::ThemePreference::Dark);
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.25);
            egui_extras::install_image_loaders(ctx);
            if let Some(state) = &cc.wgpu_render_state {
                triki_render::init(state);
            }
            let busy = Arc::new(AtomicBool::new(false));
            let feed = Feed::new(tx, ctx.clone(), busy.clone());
            start(feed.clone());
            let mut app = App::new(rx, out, host, feed, busy);
            app.shot = screenshot;
            app.send(json!({"do": "ready"}));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            Ok(Box::new(Shell(app)))
        }),
    )
}

struct Shell(App);

impl eframe::App for Shell {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.047, 0.051, 0.059, 1.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        let app = &mut self.0;
        let now = ctx.input(|i| i.time);
        app.anim.set(false);
        while let Ok(item) = app.rx.try_recv() {
            app.handle(ctx, frame, item, now);
        }
        if app.running {
            let dt = app
                .last_step
                .map_or(1.0 / 60.0, |t| (now - t).clamp(0.0, app::FRAME_PROBE));
            app.last_step = Some(now);
            app.running = app.scene.step(dt);
        } else {
            app.last_step = None;
        }
        app.busy.store(app.running, Ordering::Relaxed);

        let mut events = app.draw(ui, now);
        events.extend(app.dialogs(ctx, now));
        for event in events {
            app.apply(ctx, event, now);
        }
        app.finish(ctx, now);
    }

    fn on_exit(&mut self) {
        if !self.0.closing {
            self.0.send(json!({"do": "closed"}));
        }
    }
}
