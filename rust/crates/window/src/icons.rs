use egui::{Color32, Image, ImageSource, Rect, Ui, Vec2, load::Bytes};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">"##;

fn svg(inside: &str) -> String {
    format!("{OPEN}{inside}</svg>")
}

fn dot(x: f32, y: f32, r: f32) -> String {
    format!(r##"<circle cx="{x}" cy="{y}" r="{r}" fill="#fff" stroke="none"/>"##)
}

const SPEAKER: &str = r#"<path d="M3.5 9.6h2.9l4.3-3.7c.5-.4 1.1 0 1.1.6v11c0 .6-.6 1-1.1.6l-4.3-3.7H3.5a.6.6 0 0 1-.6-.6v-3.6c0-.3.3-.6.6-.6z"/>"#;
const SCREEN: &str =
    r#"<rect x="3" y="4.5" width="18" height="12" rx="2"/><path d="M9 20h6M12 16.5V20"/>"#;
const NEXT: &str = r#"<path d="M5 6.7v10.6c0 .7.8 1.1 1.4.7l7.4-5.3c.5-.4.5-1 0-1.4L6.4 6c-.6-.4-1.4 0-1.4.7z"/><path d="M18.5 6v12"/>"#;
const MOUSE_BODY: &str =
    r#"<rect x="6.5" y="3" width="11" height="18" rx="5.5"/><path d="M12 3v6"/>"#;

fn icon_table() -> Vec<(&'static str, String)> {
    let light_down = {
        let dots: String = (0..8)
            .map(|i| {
                let a = (i as f32 * 45.0).to_radians();
                let (x, y) = (12.0 + 7.6 * a.cos(), 12.0 + 7.6 * a.sin());
                dot((x * 10.0).round() / 10.0, (y * 10.0).round() / 10.0, 0.9)
            })
            .collect();
        svg(&format!(r#"<circle cx="12" cy="12" r="3.8"/>{dots}"#))
    };
    let keys: String = [6.0f32, 9.3, 12.6, 15.9]
        .iter()
        .map(|x| dot(x + 0.8, 10.0, 0.9))
        .collect();
    vec![
        (
            "volume_up",
            svg(&format!(
                r#"{SPEAKER}<path d="M15.5 9.2a4 4 0 0 1 0 5.6"/><path d="M18.3 6.6a7.6 7.6 0 0 1 0 10.8"/>"#
            )),
        ),
        (
            "volume_down",
            svg(&format!(
                r#"{SPEAKER}<path d="M15.5 9.2a4 4 0 0 1 0 5.6"/>"#
            )),
        ),
        (
            "mute",
            svg(&format!(
                r#"{SPEAKER}<path d="M15.5 9.5l5 5M20.5 9.5l-5 5"/>"#
            )),
        ),
        (
            "play",
            svg(
                r#"<path d="M4.5 7.2v9.6c0 .7.8 1.1 1.4.7l6.4-4.8c.5-.4.5-1 0-1.4L5.9 6.5c-.6-.4-1.4 0-1.4.7z"/><path d="M16 6.5v11M20 6.5v11"/>"#,
            ),
        ),
        ("next", svg(NEXT)),
        (
            "prev",
            svg(&format!(
                r#"<g transform="matrix(-1 0 0 1 24 0)">{NEXT}</g>"#
            )),
        ),
        (
            "scroll_up",
            svg(
                r#"<rect x="6.5" y="3.5" width="11" height="17" rx="5.5"/><path d="M9.5 14.5l2.5-2.5 2.5 2.5M12 7v2"/>"#,
            ),
        ),
        (
            "scroll_down",
            svg(
                r#"<rect x="6.5" y="3.5" width="11" height="17" rx="5.5"/><path d="M9.5 12l2.5 2.5 2.5-2.5M12 7v2"/>"#,
            ),
        ),
        (
            "screenshot",
            svg(
                r#"<path d="M3.5 8V5.5c0-1.1.9-2 2-2H8M16 3.5h2.5c1.1 0 2 .9 2 2V8M20.5 16v2.5c0 1.1-.9 2-2 2H16M8 20.5H5.5c-1.1 0-2-.9-2-2V16"/><circle cx="12" cy="12" r="3.2"/>"#,
            ),
        ),
        (
            "desktop",
            svg(&format!(
                r#"{SCREEN}<path d="M12 7.5v5M9.7 10.4l2.3 2.3 2.3-2.3"/>"#
            )),
        ),
        (
            "task_manager",
            svg(
                r#"<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M6 13h2.5l1.7-3.5 2.8 6.5 2-4.5 1 1.5H18"/>"#,
            ),
        ),
        (
            "alt_tab",
            svg(
                r#"<path d="M8 3.5h10.5c1.1 0 2 .9 2 2V14"/><rect x="3.5" y="7.5" width="13" height="13" rx="2"/><path d="M3.5 11h13"/>"#,
            ),
        ),
        (
            "lock",
            svg(&format!(
                r#"<rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7"/>{}"#,
                dot(12.0, 15.5, 1.3)
            )),
        ),
        (
            "light_up",
            svg(
                r#"<circle cx="12" cy="12" r="3.8"/><path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.5 5.5l1.7 1.7M16.8 16.8l1.7 1.7M18.5 5.5l-1.7 1.7M7.2 16.8l-1.7 1.7"/>"#,
            ),
        ),
        ("light_down", light_down),
        (
            "profiles",
            svg(
                r#"<path d="M12 3.8l8.5 4.4L12 12.6 3.5 8.2z"/><path d="M4.5 12.3L12 16.2l7.5-3.9"/><path d="M4.5 16.2L12 20.1l7.5-3.9"/>"#,
            ),
        ),
        ("plus", svg(r#"<path d="M12 6v12M6 12h12"/>"#)),
        (
            "warning",
            svg(&format!(
                r#"<path d="M10.3 4.6 3.4 17a2 2 0 0 0 1.7 3h13.8a2 2 0 0 0 1.7-3L13.7 4.6a2 2 0 0 0-3.4 0z"/><path d="M12 9.5v4"/>{}"#,
                dot(12.0, 16.8, 1.1)
            )),
        ),
        (
            "web",
            svg(
                r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17"/><path d="M12 3.5c2.3 2.3 3.4 5.2 3.4 8.5s-1.1 6.2-3.4 8.5c-2.3-2.3-3.4-5.2-3.4-8.5s1.1-6.2 3.4-8.5z"/>"#,
            ),
        ),
        (
            "app",
            svg(&format!(
                r#"<rect x="4" y="4" width="16" height="16" rx="3.5"/><path d="M4 9h16"/>{}{}"#,
                dot(7.0, 6.5, 0.8),
                dot(9.5, 6.5, 0.8)
            )),
        ),
        (
            "keyboard",
            svg(&format!(
                r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/>{keys}<path d="M8 14.5h8"/>"#
            )),
        ),
        (
            "folder",
            svg(
                r#"<path d="M3.5 7.5c0-.8.7-1.5 1.5-1.5h4l2 2h8c.8 0 1.5.7 1.5 1.5v8c0 .8-.7 1.5-1.5 1.5H5c-.8 0-1.5-.7-1.5-1.5z"/>"#,
            ),
        ),
        (
            "trash",
            svg(
                r#"<path d="M4.5 7h15M9.5 7V5.2c0-.4.3-.7.7-.7h3.6c.4 0 .7.3.7.7V7M6.5 7l.8 11.6c.1.8.7 1.4 1.5 1.4h6.4c.8 0 1.4-.6 1.5-1.4L17.5 7M10.2 10.5v6M13.8 10.5v6"/>"#,
            ),
        ),
        (
            "close",
            svg(r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#),
        ),
        (
            "search",
            svg(r#"<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5 5"/>"#),
        ),
        (
            "flip",
            svg(r#"<path d="M8 4v15M4.5 15.5 8 19l3.5-3.5M16 20V5M12.5 8.5 16 5l3.5 3.5"/>"#),
        ),
        (
            "align",
            svg(&format!(
                r#"<circle cx="12" cy="12" r="7"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3"/>{}"#,
                dot(12.0, 12.0, 1.6)
            )),
        ),
        (
            "power",
            svg(r#"<path d="M12 3.5v7.5"/><path d="M7.2 6.3a7.5 7.5 0 1 0 9.6 0"/>"#),
        ),
        (
            "pencil",
            svg(
                r#"<path d="M4.5 19.5l.9-4L15.8 5.1a1.9 1.9 0 0 1 2.7 0l.4.4a1.9 1.9 0 0 1 0 2.7L8.5 18.6z"/><path d="M13.8 7.1l3.1 3.1"/>"#,
            ),
        ),
        ("check", svg(r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#)),
        ("chevron", svg(r#"<path d="M8 10l4 4 4-4"/>"#)),
        ("mouse", svg(MOUSE_BODY)),
        (
            "mouse_left",
            svg(&format!(
                r##"{MOUSE_BODY}<path d="M12 3.6a5 5 0 0 0-5 5V9h5z" fill="#fff" stroke="none"/>"##
            )),
        ),
        (
            "mouse_right",
            svg(&format!(
                r##"{MOUSE_BODY}<path d="M12 3.6a5 5 0 0 1 5 5V9h-5z" fill="#fff" stroke="none"/>"##
            )),
        ),
        (
            "mouse_middle",
            svg(
                r##"<rect x="6.5" y="3" width="11" height="18" rx="5.5"/><rect x="10.9" y="5.8" width="2.2" height="4.4" rx="1.1" fill="#fff" stroke="none"/>"##,
            ),
        ),
        (
            "drag",
            svg(
                r#"<path d="M12 3v18M3 12h18M9.5 5.5 12 3l2.5 2.5M9.5 18.5 12 21l2.5-2.5M5.5 9.5 3 12l2.5 2.5M18.5 9.5 21 12l-2.5 2.5"/>"#,
            ),
        ),
        (
            "scroll_side",
            svg(r#"<path d="M4 12h16M7.5 8.5 4 12l3.5 3.5M16.5 8.5 20 12l-3.5 3.5"/>"#),
        ),
        (
            "arrow_right",
            svg(r#"<path d="M5 12h14M13.5 6.5 19 12l-5.5 5.5"/>"#),
        ),
        (
            "arrow_left",
            svg(r#"<path d="M19 12H5M10.5 6.5 5 12l5.5 5.5"/>"#),
        ),
        (
            "arrow_up",
            svg(r#"<path d="M12 19V5M6.5 10.5 12 5l5.5 5.5"/>"#),
        ),
        (
            "arrow_down",
            svg(r#"<path d="M12 5v14M6.5 13.5 12 19l5.5-5.5"/>"#),
        ),
    ]
}

pub const PRESET_ICONS: &[(&str, &str)] = &[
    ("Гучність +", "volume_up"),
    ("Гучність −", "volume_down"),
    ("Вимкнути / увімкнути звук", "mute"),
    ("Пауза / відтворення", "play"),
    ("Наступний трек", "next"),
    ("Попередній трек", "prev"),
    ("Прокрутка вгору", "scroll_up"),
    ("Прокрутка вниз", "scroll_down"),
    ("Лівий клік мишею", "mouse_left"),
    ("Правий клік мишею", "mouse_right"),
    ("Середній клік мишею", "mouse_middle"),
    ("Знімок екрана", "screenshot"),
    ("Показати робочий стіл", "desktop"),
    ("Диспетчер завдань", "task_manager"),
    ("Попереднє вікно (Alt+Tab)", "alt_tab"),
    ("Заблокувати комп'ютер", "lock"),
    ("Підсвітка клавіатури +", "light_up"),
    ("Підсвітка клавіатури −", "light_down"),
    ("Наступний профіль", "profiles"),
    ("Мишка: увімкнути / вимкнути", "mouse"),
];

pub fn preset_icon(value: &str) -> Option<&'static str> {
    PRESET_ICONS
        .iter()
        .find(|(k, _)| *k == value)
        .map(|(_, v)| *v)
}

fn glyph_table() -> Vec<(&'static str, String)> {
    let svg = |inside: &str| {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{inside}</svg>"##
        )
    };
    let dot = |x: f32, r: f32| {
        format!(r##"<circle cx="{x}" cy="14" r="{r}" fill="#fff" stroke="none"/>"##)
    };
    let ring = r#"<circle cx="14" cy="14" r="10"/>"#;
    let turn = r#"<path d="M23.4 14a9.4 9.4 0 1 1-2.9-6.8"/><path d="M21.2 2.6v5h-5"/>"#;
    let left = |inside: &str| format!(r#"<g transform="matrix(-1 0 0 1 28 0)">{inside}</g>"#);
    let side = r#"<path d="M7.2 16.2c0-1.6 1.1-2.7 2.7-2.7h8.2c1.6 0 2.7 1.1 2.7 2.7z"/><path d="M6.6 16.2h14.8l-.8 4.3-1.8-1.1-1.8 1.1-1.8-1.1-1.7 1.1-1.8-1.1-1.8 1.1-1.8-1.1-1.8 1.1z"/>"#;
    let body = r#"<circle cx="13" cy="15" r="8.5"/>"#;
    let ripple = r#"<path d="M17.96 5.14A4 4 0 0 1 22.86 10.04"/>"#;
    let ripple2 = r#"<path d="M17.06 1.76A7.5 7.5 0 0 1 26.24 10.94"/>"#;
    let arc = r#"<path d="M7.5 9.5C10 4.8 18 4.8 20.5 9.5"/><path d="M21.2 5.4l-.7 4.1-4.1-.7"/>"#;
    vec![
        ("click", svg(&format!("{ring}{}", dot(14.0, 2.1)))),
        (
            "click2",
            svg(&format!("{ring}{}{}", dot(11.0, 2.1), dot(17.0, 2.1))),
        ),
        (
            "click3",
            svg(&format!(
                "{ring}{}{}{}",
                dot(9.0, 2.1),
                dot(14.0, 2.1),
                dot(19.0, 2.1)
            )),
        ),
        (
            "hold",
            svg(&format!(
                r#"<circle cx="14" cy="14" r="10" opacity=".35"/><path d="M14 4a10 10 0 1 1-10 10"/>{}"#,
                dot(14.0, 3.0)
            )),
        ),
        ("button_held", svg(&format!("{ring}{}", dot(14.0, 5.6)))),
        ("rot_right", svg(turn)),
        ("rot_left", svg(&left(turn))),
        ("rot_right_held", svg(&format!("{turn}{}", dot(14.0, 3.0)))),
        (
            "rot_left_held",
            svg(&format!("{}{}", left(turn), dot(14.0, 3.0))),
        ),
        (
            "flip_down",
            svg(&format!(
                r#"<g transform="matrix(1 0 0 -1 0 34)">{side}</g>{arc}"#
            )),
        ),
        ("flip_up", svg(&format!("{side}{}", left(arc)))),
        ("tap", svg(&format!("{body}{ripple}"))),
        ("tap2", svg(&format!("{body}{ripple}{ripple2}"))),
        (
            "shake",
            svg(
                r#"<circle cx="14" cy="14" r="6"/><path d="M5.2 8.5a11 11 0 0 0 0 11M22.8 8.5a11 11 0 0 1 0 11"/><path d="M1.7 10.5a14 14 0 0 0 0 7M26.3 10.5a14 14 0 0 1 0 7" opacity=".5"/>"#,
            ),
        ),
    ]
}

type Cache = HashMap<String, (&'static str, Arc<[u8]>)>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut map = Cache::new();
        let mut add = |kind: &str, name: &str, text: String| {
            let uri: &'static str =
                Box::leak(format!("bytes://{kind}/{name}.svg").into_boxed_str());
            map.insert(
                format!("{kind}/{name}"),
                (uri, Arc::from(text.into_bytes())),
            );
        };
        for (name, text) in icon_table() {
            add("icon", name, text);
        }
        for (name, text) in glyph_table() {
            add("glyph", name, text);
        }
        map
    })
}

fn source(kind: &str, name: &str) -> Option<ImageSource<'static>> {
    cache()
        .get(&format!("{kind}/{name}"))
        .map(|(uri, bytes)| ImageSource::Bytes {
            uri: Cow::Borrowed(uri),
            bytes: Bytes::Shared(bytes.clone()),
        })
}

pub fn icon(name: &str) -> Image<'static> {
    let src = source("icon", name)
        .or_else(|| source("icon", "app"))
        .unwrap_or(ImageSource::Uri(Cow::Borrowed("")));
    Image::new(src)
}

pub fn glyph(name: &str) -> Image<'static> {
    let src = source("glyph", name)
        .or_else(|| source("icon", "app"))
        .unwrap_or(ImageSource::Uri(Cow::Borrowed("")));
    Image::new(src)
}

pub fn paint_icon(ui: &Ui, name: &str, rect: Rect, tint: Color32) {
    icon(name).tint(tint).paint_at(ui, rect);
}

pub fn paint_glyph(ui: &Ui, name: &str, rect: Rect, tint: Color32) {
    glyph(name).tint(tint).paint_at(ui, rect);
}

pub fn square(center: egui::Pos2, size: f32) -> Rect {
    Rect::from_center_size(center, Vec2::splat(size))
}
