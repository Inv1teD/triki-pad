use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x0c, 0x0d, 0x0f);
pub const INK: Color32 = Color32::from_rgb(0xec, 0xee, 0xf0);
pub const DIM: Color32 = Color32::from_rgb(0x96, 0x9c, 0xa4);
pub const FAINT: Color32 = Color32::from_rgb(0x6b, 0x71, 0x78);
pub const LED: Color32 = Color32::from_rgb(0x4d, 0xff, 0x8f);
pub const AMBER: Color32 = Color32::from_rgb(0xf2, 0xb4, 0x5c);

pub fn rgba(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn white(a: f32) -> Color32 {
    rgba(Color32::WHITE, a)
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn read(path: &str) -> Option<memmap2::Mmap> {
    let file = std::fs::File::open(path).ok()?;
    // Системні шрифти не змінюються, поки програма працює.
    unsafe { memmap2::Mmap::map(&file) }.ok()
}

fn add(defs: &mut FontDefinitions, key: &str, data: memmap2::Mmap) {
    defs.font_data
        .insert(key.into(), Arc::new(FontData::from_blob(Arc::new(data), 0)));
}

pub fn fonts() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let (regular_path, bold_path) = if cfg!(target_os = "macos") {
        (
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        )
    } else if cfg!(target_os = "windows") {
        (
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\segoeuib.ttf",
        )
    } else {
        ("", "")
    };
    let mut proportional = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut bold_list: Vec<String> = Vec::new();
    if let Some(data) = read(regular_path) {
        add(&mut defs, "system", data);
        proportional.insert(0, "system".into());
    }
    if let Some(data) = read(bold_path) {
        add(&mut defs, "system-bold", data);
        bold_list.push("system-bold".into());
    }
    // Запасний шрифт для стрілок і значків (⇄ тощо), яких немає в основному.
    let symbols_path = if cfg!(target_os = "macos") {
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"
    } else if cfg!(target_os = "windows") {
        "C:\\Windows\\Fonts\\seguisym.ttf"
    } else {
        ""
    };
    if let Some(data) = read(symbols_path) {
        add(&mut defs, "symbols", data);
        proportional.push("symbols".into());
    }
    bold_list.extend(proportional.iter().cloned());
    defs.families.insert(FontFamily::Proportional, proportional);
    defs.families
        .insert(FontFamily::Name("bold".into()), bold_list);
    defs
}

pub fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.override_text_color = Some(INK);
    v.selection.bg_fill = rgba(LED, 0.28);
    v.selection.stroke = egui::Stroke::new(1.0, LED);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    v
}
