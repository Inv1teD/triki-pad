use crate::Button;
use crate::keymap::{self, COMMAND, CONTROL, MacKey};
use objc2::AnyThread;
use objc2_app_kit::{
    NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSEvent, NSEventModifierFlags,
    NSEventType, NSGraphicsContext, NSWorkspace,
};
use objc2_application_services::{AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CGPoint, CGRect};
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayBounds, CGEvent, CGEventField, CGEventFlags, CGEventTapLocation,
    CGEventType, CGGetActiveDisplayList, CGMouseButton, CGScrollEventUnit,
};
use objc2_foundation::{NSBundle, NSPoint, NSRect, NSSize, NSString, NSURL, NSUserDefaults};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};
use triki_core::mouse::ScrollPhase;

const TAP: CGEventTapLocation = CGEventTapLocation::HIDEventTap;
const LINES_PER_PRESS: i32 = 3;
const PIXELS_PER_NOTCH: f64 = 40.0;
const MULTI_CLICK: Duration = Duration::from_millis(500);

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const MIDDLE: u8 = 4;
static HELD: AtomicU8 = AtomicU8::new(0);

impl Button {
    fn bit(self) -> u8 {
        match self {
            Button::Left => LEFT,
            Button::Right => RIGHT,
            Button::Middle => MIDDLE,
        }
    }

    fn cg(self) -> CGMouseButton {
        match self {
            Button::Left => CGMouseButton::Left,
            Button::Right => CGMouseButton::Right,
            Button::Middle => CGMouseButton::Center,
        }
    }

    fn event(self, down: bool) -> CGEventType {
        match (self, down) {
            (Button::Left, true) => CGEventType::LeftMouseDown,
            (Button::Left, false) => CGEventType::LeftMouseUp,
            (Button::Right, true) => CGEventType::RightMouseDown,
            (Button::Right, false) => CGEventType::RightMouseUp,
            (Button::Middle, true) => CGEventType::OtherMouseDown,
            (Button::Middle, false) => CGEventType::OtherMouseUp,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library/Application Support/TrikiPad")
}

pub fn input_allowed(prompt: bool) -> bool {
    let key: &CFString = unsafe { kAXTrustedCheckOptionPrompt };
    let value = CFBoolean::new(prompt);
    let options = CFDictionary::<CFString, CFBoolean>::from_slices(&[key], &[value]);
    // SAFETY: словник має ключ і значення типів, яких чекає AXIsProcessTrustedWithOptions.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

pub fn natural_scroll() -> bool {
    let key = NSString::from_str("com.apple.swipescrolldirection");
    let defaults = NSUserDefaults::standardUserDefaults();
    defaults.objectForKey(&key).is_none() || defaults.boolForKey(&key)
}

const FRESH: Duration = Duration::from_millis(60);
static POSTED: Mutex<Option<(Instant, CGPoint)>> = Mutex::new(None);

// macOS оновлює положення курсора із запізненням, і рух поспіль губив би пікселі.
fn pointer_position() -> CGPoint {
    let posted = POSTED.lock().ok().and_then(|p| *p);
    match posted {
        Some((when, at)) if when.elapsed() < FRESH => at,
        _ => current_position(),
    }
}

fn current_position() -> CGPoint {
    CGEvent::new(None)
        .map(|e| CGEvent::location(Some(&e)))
        .unwrap_or(CGPoint { x: 0.0, y: 0.0 })
}

fn displays() -> Vec<CGRect> {
    let mut ids = [0 as CGDirectDisplayID; 16];
    let mut count = 0u32;
    // SAFETY: буфер на 16 елементів, count вказує на живу змінну.
    let status = unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
    if status.0 != 0 {
        return Vec::new();
    }
    ids[..count as usize]
        .iter()
        .map(|id| CGDisplayBounds(*id))
        .collect()
}

pub fn clamp_to_displays(point: (f64, f64), rects: &[(f64, f64, f64, f64)]) -> (f64, f64) {
    let mut best = point;
    let mut best_distance = f64::INFINITY;
    for &(x, y, w, h) in rects {
        let inside = (point.0.clamp(x, x + w - 1.0), point.1.clamp(y, y + h - 1.0));
        let distance = (inside.0 - point.0).powi(2) + (inside.1 - point.1).powi(2);
        if distance < best_distance {
            best = inside;
            best_distance = distance;
        }
    }
    best
}

fn post(event: Option<objc2_core_foundation::CFRetained<CGEvent>>) -> Result<(), String> {
    let event = event.ok_or_else(|| "macOS не створила подію".to_string())?;
    CGEvent::post(TAP, Some(&event));
    Ok(())
}

fn mouse_event(
    kind: CGEventType,
    at: CGPoint,
    button: Button,
    click_state: Option<i64>,
    delta: Option<(i64, i64)>,
) -> Result<(), String> {
    let event = CGEvent::new_mouse_event(None, kind, at, button.cg());
    if let Some(event) = &event {
        if let Some(state) = click_state {
            CGEvent::set_integer_value_field(
                Some(event),
                CGEventField::MouseEventClickState,
                state,
            );
        }
        if let Some((dx, dy)) = delta {
            CGEvent::set_integer_value_field(Some(event), CGEventField::MouseEventDeltaX, dx);
            CGEvent::set_integer_value_field(Some(event), CGEventField::MouseEventDeltaY, dy);
        }
    }
    post(event)
}

#[derive(Default)]
struct Clicks {
    last: Option<(Instant, Button, (i64, i64))>,
    count: i64,
}

impl Clicks {
    fn down(&mut self, button: Button, at: CGPoint) -> i64 {
        let spot = (at.x.round() as i64, at.y.round() as i64);
        let repeat = self.last.is_some_and(|(when, b, s)| {
            b == button
                && when.elapsed() < MULTI_CLICK
                && (s.0 - spot.0).abs() < 5
                && (s.1 - spot.1).abs() < 5
        });
        self.count = if repeat { self.count + 1 } else { 1 };
        self.last = Some((Instant::now(), button, spot));
        self.count
    }
}

static CLICKS: Mutex<Clicks> = Mutex::new(Clicks {
    last: None,
    count: 0,
});

fn click(button: Button, down: bool) -> Result<(), String> {
    let at = pointer_position();
    let state = if down {
        let mut clicks = CLICKS
            .lock()
            .map_err(|_| "замок миші зламано".to_string())?;
        clicks.down(button, at)
    } else {
        CLICKS.lock().map(|c| c.count.max(1)).unwrap_or(1)
    };
    if down {
        HELD.fetch_or(button.bit(), Ordering::SeqCst);
    } else {
        HELD.fetch_and(!button.bit(), Ordering::SeqCst);
    }
    mouse_event(button.event(down), at, button, Some(state), None)
}

fn move_by(dx: i32, dy: i32) {
    let now = pointer_position();
    let rects: Vec<_> = displays()
        .iter()
        .map(|r| (r.origin.x, r.origin.y, r.size.width, r.size.height))
        .collect();
    let target = (now.x + f64::from(dx), now.y + f64::from(dy));
    let (x, y) = if rects.is_empty() {
        target
    } else {
        clamp_to_displays(target, &rects)
    };
    if let Ok(mut posted) = POSTED.lock() {
        *posted = Some((Instant::now(), CGPoint { x, y }));
    }
    let held = HELD.load(Ordering::SeqCst);
    let (kind, button) = if held & LEFT != 0 {
        (CGEventType::LeftMouseDragged, Button::Left)
    } else if held & RIGHT != 0 {
        (CGEventType::RightMouseDragged, Button::Right)
    } else if held & MIDDLE != 0 {
        (CGEventType::OtherMouseDragged, Button::Middle)
    } else {
        (CGEventType::MouseMoved, Button::Left)
    };
    let _ = mouse_event(
        kind,
        CGPoint { x, y },
        button,
        None,
        Some((i64::from(dx), i64::from(dy))),
    );
}

fn scroll(dx: i32, dy: i32, phase: ScrollPhase) {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 2, dy, dx, 0);
    let (finger, momentum) = match phase {
        ScrollPhase::Began => (1, 0),
        ScrollPhase::Changed => (2, 0),
        ScrollPhase::Ended => (4, 0),
        ScrollPhase::MomentumBegan => (0, 1),
        ScrollPhase::MomentumChanged => (0, 2),
        ScrollPhase::MomentumEnded => (0, 3),
    };
    if let Some(event) = &event {
        for (field, value) in [
            (CGEventField::ScrollWheelEventIsContinuous, 1),
            (CGEventField::ScrollWheelEventScrollPhase, finger),
            (CGEventField::ScrollWheelEventMomentumPhase, momentum),
        ] {
            CGEvent::set_integer_value_field(Some(event), field, value);
        }
    }
    let _ = post(event);
}

fn wheel(delta: i32, sideways: bool) {
    let pixels = (f64::from(delta) * PIXELS_PER_NOTCH / 120.0).round() as i32;
    if pixels == 0 {
        return;
    }
    let (vertical, horizontal) = if sideways { (0, -pixels) } else { (pixels, 0) };
    let _ = post(CGEvent::new_scroll_wheel_event2(
        None,
        CGScrollEventUnit::Pixel,
        2,
        vertical,
        horizontal,
        0,
    ));
}

pub struct SystemKeys {
    modifiers: u64,
}

impl SystemKeys {
    pub fn run(&mut self, target: &str) -> Result<(), String> {
        launch(target)
    }

    pub fn mouse(&mut self, button: Button, down: bool) -> Result<(), String> {
        click(button, down)
    }

    pub fn new() -> Self {
        SystemKeys { modifiers: 0 }
    }

    pub fn key(&mut self, name: &str, down: bool) -> Result<(), String> {
        match keymap::mac_key(name)? {
            MacKey::Code(code) => self.keyboard(code, down),
            MacKey::Modifier(code, mask) => {
                if down {
                    self.modifiers |= mask;
                } else {
                    self.modifiers &= !mask;
                }
                self.keyboard(code, down)
            }
            MacKey::Media(nx) => media(nx, down),
        }
    }

    fn keyboard(&self, code: u16, down: bool) -> Result<(), String> {
        let event = CGEvent::new_keyboard_event(None, code, down);
        if let Some(event) = &event {
            CGEvent::set_flags(Some(event), CGEventFlags(self.modifiers));
        }
        post(event)
    }

    pub fn scroll(&mut self, up: bool) -> Result<(), String> {
        let lines = if up {
            LINES_PER_PRESS
        } else {
            -LINES_PER_PRESS
        };
        post(CGEvent::new_scroll_wheel_event2(
            None,
            CGScrollEventUnit::Line,
            1,
            lines,
            0,
            0,
        ))
    }

    pub fn lock(&mut self) -> Result<(), String> {
        let flags = CGEventFlags(CONTROL | COMMAND);
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, 0x0C, down);
            if let Some(event) = &event {
                CGEvent::set_flags(Some(event), flags);
            }
            post(event)?;
        }
        Ok(())
    }
}

fn media(nx: u32, down: bool) -> Result<(), String> {
    let state: isize = if down { 0xA } else { 0xB };
    let data1 = ((nx as isize) << 16) | (state << 8);
    let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::SystemDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags(((state as usize) << 8) as _),
        0.0,
        0,
        None,
        8,
        data1,
        -1,
    )
    .ok_or_else(|| "macOS не створила подію".to_string())?;
    let cg = event
        .CGEvent()
        .ok_or_else(|| "macOS не створила подію".to_string())?;
    CGEvent::post(TAP, Some(&cg));
    Ok(())
}

fn bundle_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(&path.to_string_lossy()));
    let Some(bundle) = bundle else { return stem };
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        let value = bundle.objectForInfoDictionaryKey(&NSString::from_str(key));
        if let Some(text) = value.and_then(|v| v.downcast::<NSString>().ok()) {
            let text = text.to_string();
            if !text.trim().is_empty() {
                return text;
            }
        }
    }
    stem
}

fn scan(dir: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "app") {
            found.push((bundle_name(&path), path.to_string_lossy().into_owned()));
        }
    }
}

pub fn app_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    vec![
        "/Applications".into(),
        "/Applications/Utilities".into(),
        "/System/Applications".into(),
        "/System/Applications/Utilities".into(),
        home.join("Applications"),
        home.join("Applications/Utilities"),
    ]
}

pub fn installed_apps_in(dirs: &[PathBuf]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for dir in dirs {
        scan(dir, &mut found);
    }
    let mut seen = std::collections::HashSet::new();
    found.retain(|(name, _)| seen.insert(name.to_lowercase()));
    found.sort_by_key(|(name, _)| name.to_lowercase());
    found
}

pub fn installed_apps() -> Vec<(String, String)> {
    installed_apps_in(&app_dirs())
}

pub fn launch(target: &str) -> Result<(), String> {
    let url = if target.contains("://") {
        NSURL::URLWithString(&NSString::from_str(target))
    } else {
        Some(NSURL::fileURLWithPath(&NSString::from_str(target)))
    };
    let opened = url.is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    if opened {
        return Ok(());
    }
    let status = std::process::Command::new("/usr/bin/open")
        .arg(target)
        .output()
        .map_err(|e| crate::text("no_run", &[target, &e.to_string()]))?;
    if status.status.success() {
        Ok(())
    } else {
        let reason = String::from_utf8_lossy(&status.stderr).trim().to_string();
        Err(crate::text("no_run", &[target, &reason]))
    }
}

pub fn app_icon(target: &str, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    if target.contains("://") || size == 0 {
        return None;
    }
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(target));
    let side = size as isize;
    // SAFETY: нульові вказівники означають, що пам'ять під бітмап виділить сам AppKit.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    let full = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(f64::from(size), f64::from(size)),
    );
    image.drawInRect_fromRect_operation_fraction(
        full,
        NSRect::ZERO,
        NSCompositingOperation::SourceOver,
        1.0,
    );
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();

    let stride = rep.bytesPerRow() as usize;
    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size as usize {
        // SAFETY: бітмап має size рядків по stride байтів, кожен рядок містить size RGBA пікселів.
        let line = unsafe { std::slice::from_raw_parts(data.add(row * stride), size as usize * 4) };
        for px in line.as_chunks::<4>().0 {
            let a = u32::from(px[3]);
            let un = |c: u8| -> u8 {
                if a == 0 || a == 255 {
                    c
                } else {
                    ((u32::from(c) * 255 + a / 2) / a).min(255) as u8
                }
            };
            out.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), px[3]]);
        }
    }
    if out.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        return None;
    }
    Some((size, size, out))
}

pub struct SystemMouse;

impl SystemMouse {
    pub fn new() -> Self {
        SystemMouse
    }

    pub fn move_by(&mut self, dx: i32, dy: i32) {
        move_by(dx, dy);
    }

    pub fn button(&mut self, right: bool, down: bool) {
        let button = if right { Button::Right } else { Button::Left };
        let _ = click(button, down);
    }

    pub fn wheel(&mut self, delta: i32, sideways: bool) {
        wheel(delta, sideways);
    }

    pub fn grab(&mut self) {
        if let Ok(mut clicks) = CLICKS.lock() {
            clicks.last = None;
        }
        let _ = click(Button::Left, true);
    }

    pub fn scroll(&mut self, dx: i32, dy: i32, phase: ScrollPhase) {
        scroll(dx, dy, phase);
    }
}

impl Default for SystemKeys {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for SystemMouse {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_listed_sorted_and_unique() {
        let apps = installed_apps();
        assert!(apps.len() > 10, "{}", apps.len());
        let names: Vec<_> = apps.iter().map(|(n, _)| n.to_lowercase()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        sorted.dedup();
        assert_eq!(names.len(), sorted.len());
        assert!(
            apps.iter()
                .any(|(n, t)| n == "Calculator" && t.ends_with("Calculator.app"))
        );
        assert!(apps.iter().all(|(_, t)| t.ends_with(".app")));
    }

    #[test]
    fn icon_of_calculator_is_a_real_image() {
        let (w, h, rgba) = app_icon("/System/Applications/Calculator.app", 64).unwrap();
        assert_eq!((w, h), (64, 64));
        assert_eq!(rgba.len(), 64 * 64 * 4);
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] == 255)
                .count()
                > 500
        );
        assert!(app_icon("steam://rungameid/1", 64).is_none());
    }

    #[test]
    fn pointer_stays_on_the_screen() {
        let displays = [(0.0, 0.0, 1000.0, 800.0), (1000.0, 100.0, 500.0, 600.0)];
        assert_eq!(clamp_to_displays((-5.0, 10.0), &displays), (0.0, 10.0));
        assert_eq!(
            clamp_to_displays((1200.0, 50.0), &displays),
            (1200.0, 100.0)
        );
        assert_eq!(
            clamp_to_displays((2000.0, 2000.0), &displays),
            (1499.0, 699.0)
        );
        assert_eq!(clamp_to_displays((500.0, 400.0), &displays), (500.0, 400.0));
    }

    #[test]
    fn config_dir_is_in_application_support() {
        assert!(config_dir().ends_with("Library/Application Support/TrikiPad"));
    }
}
