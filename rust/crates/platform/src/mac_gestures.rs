use objc2_app_kit::NSRunningApplication;
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType};
use objc2_foundation::{NSProcessInfo, NSString};
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;
use triki_core::mouse::{Axis, SwipePhase, System};

const DOCK_SWIPE: u32 = 23;
const VELOCITY: u32 = 9;
const SWIPE_MOTION: u32 = DOCK_SWIPE << 16 | 1;
const SWIPE_PROGRESS: u32 = DOCK_SWIPE << 16 | 2;
const SWIPE_FLAVOR: u32 = DOCK_SWIPE << 16 | 5;
const FLAVOR_DOCK: isize = 3;
const PHASE_SHIFT: u32 = 24;
const GESTURE_EVENT: u32 = 29;
const DOCK_EVENT: u32 = 30;
const CONTROL_CENTER: &str = "com.apple.controlcenter";
const CLOCK: &str = "com.apple.menuextra.clock";
const APPS: &str = "/System/Applications/Apps.app";
const FN: u64 = 0x80_0000;
const CONTROL: u64 = 0x4_0000;
const NUMPAD: u64 = 0x20_0000;

type Create = unsafe extern "C" fn(*const c_void, u32, u64, u32) -> *mut c_void;
type SetInteger = unsafe extern "C" fn(*mut c_void, u32, isize);
type SetFloat = unsafe extern "C" fn(*mut c_void, u32, f64);
type Append = unsafe extern "C" fn(*mut c_void, *mut c_void, u32);
type Attach = unsafe extern "C" fn(*const CGEvent, *mut c_void);
type Release = unsafe extern "C" fn(*mut c_void);
type Notify = unsafe extern "C" fn(*const CFString, i32) -> i32;

struct Hid {
    create: Create,
    integer: SetInteger,
    float: SetFloat,
    append: Append,
    attach: Attach,
    release: Release,
}

fn symbol(library: &CStr, name: &CStr) -> Option<*mut c_void> {
    // SAFETY: рядки з нулем наприкінці; системні бібліотеки лишаються завантаженими.
    let found = unsafe {
        libc::dlsym(
            libc::dlopen(library.as_ptr(), libc::RTLD_LAZY),
            name.as_ptr(),
        )
    };
    (!found.is_null()).then_some(found)
}

fn hid() -> Option<&'static Hid> {
    static HID: OnceLock<Option<Hid>> = OnceLock::new();
    HID.get_or_init(|| {
        let io = c"/System/Library/Frameworks/IOKit.framework/IOKit";
        let sky = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
        let cf = c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";
        // SAFETY: типи збігаються з сигнатурами IOHIDEvent і SkyLight у macOS 27.
        unsafe {
            Some(Hid {
                create: std::mem::transmute::<*mut c_void, Create>(symbol(
                    io,
                    c"IOHIDEventCreate",
                )?),
                integer: std::mem::transmute::<*mut c_void, SetInteger>(symbol(
                    io,
                    c"IOHIDEventSetIntegerValue",
                )?),
                float: std::mem::transmute::<*mut c_void, SetFloat>(symbol(
                    io,
                    c"IOHIDEventSetFloatValue",
                )?),
                append: std::mem::transmute::<*mut c_void, Append>(symbol(
                    io,
                    c"IOHIDEventAppendEvent",
                )?),
                attach: std::mem::transmute::<*mut c_void, Attach>(symbol(
                    sky,
                    c"SLEventSetIOHIDEvent",
                )?),
                release: std::mem::transmute::<*mut c_void, Release>(symbol(cf, c"CFRelease")?),
            })
        }
    })
    .as_ref()
}

fn version() -> isize {
    static VERSION: OnceLock<isize> = OnceLock::new();
    *VERSION.get_or_init(|| {
        NSProcessInfo::processInfo()
            .operatingSystemVersion()
            .majorVersion
    })
}

pub fn follows(axis: Axis) -> bool {
    axis != Axis::Pinch && (version() < 27 || hid().is_some())
}

fn event(kind: u32) -> Option<CFRetained<CGEvent>> {
    let event = CGEvent::new(None)?;
    CGEvent::set_type(Some(&event), CGEventType(kind));
    Some(event)
}

fn post(event: Option<CFRetained<CGEvent>>) {
    if let Some(event) = event {
        CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&event));
    }
}

pub fn swipe(axis: Axis, progress: f64, phase: SwipePhase) {
    let motion = match axis {
        Axis::Horizontal => 1,
        Axis::Vertical => 2,
        Axis::Pinch => 3,
    };
    let (phase, speed) = match phase {
        SwipePhase::Began => (1, None),
        SwipePhase::Changed => (2, None),
        SwipePhase::Ended(speed) => (4, Some(speed)),
        SwipePhase::Cancelled => (8, Some(0.0)),
    };
    post(if version() >= 27 {
        hid().and_then(|hid| dock_swipe(hid, motion, progress, phase, speed))
    } else {
        old_dock_swipe(motion, progress, phase, speed)
    });
    // Без порожньої події жесту слідом Dock не помічає свайпу.
    post(event(GESTURE_EVENT));
}

fn dock_swipe(
    hid: &Hid,
    motion: i32,
    progress: f64,
    phase: u32,
    speed: Option<f64>,
) -> Option<CFRetained<CGEvent>> {
    let event = event(DOCK_EVENT)?;
    // SAFETY: вказівники перевірено на null, кожну створену подію звільняємо один раз.
    unsafe {
        let swipe = (hid.create)(std::ptr::null(), DOCK_SWIPE, 0, phase << PHASE_SHIFT);
        if swipe.is_null() {
            return None;
        }
        (hid.integer)(swipe, SWIPE_MOTION, motion as isize);
        (hid.integer)(swipe, SWIPE_FLAVOR, FLAVOR_DOCK);
        (hid.float)(swipe, SWIPE_PROGRESS, progress);
        if let Some(speed) = speed {
            let velocity = (hid.create)(std::ptr::null(), VELOCITY, 0, 0);
            if !velocity.is_null() {
                (hid.float)(velocity, VELOCITY << 16, speed);
                (hid.float)(velocity, VELOCITY << 16 | 1, speed);
                (hid.append)(swipe, velocity, 0);
                (hid.release)(velocity);
            }
        }
        (hid.attach)(&*event, swipe);
        (hid.release)(swipe);
    }
    Some(event)
}

fn old_dock_swipe(
    motion: i32,
    progress: f64,
    phase: u32,
    speed: Option<f64>,
) -> Option<CFRetained<CGEvent>> {
    let event = event(DOCK_EVENT)?;
    let tiny = f64::from(f32::from_bits(motion as u32));
    for (field, value) in [
        (110, i64::from(DOCK_SWIPE)),
        (132, i64::from(phase)),
        (134, i64::from(phase)),
        (123, i64::from(motion)),
        (165, i64::from(motion)),
        (135, i64::from((progress as f32).to_bits())),
        (136, i64::from(crate::natural_scroll())),
        (41, 33231),
    ] {
        CGEvent::set_integer_value_field(Some(&event), CGEventField(field), value);
    }
    let speed = speed.unwrap_or(0.0);
    for (field, value) in [
        (124, progress),
        (119, tiny),
        (139, tiny),
        (129, speed),
        (130, speed),
    ] {
        CGEvent::set_double_value_field(Some(&event), CGEventField(field), value);
    }
    Some(event)
}

fn dock(name: &str) {
    let library = c"/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices";
    if let Some(send) = symbol(library, c"CoreDockSendNotification") {
        let name = CFString::from_str(name);
        // SAFETY: сигнатура CoreDockSendNotification(CFStringRef, int), рядок живе до кінця виклику.
        unsafe { std::mem::transmute::<*mut c_void, Notify>(send)(&*name, 0) };
    }
}

fn arrow(code: u16) {
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, code, down);
        if let Some(event) = &event {
            CGEvent::set_flags(Some(event), CGEventFlags(CONTROL | FN | NUMPAD));
        }
        post(event);
    }
}

pub fn system(what: System) {
    match what {
        System::Overview => dock("com.apple.expose.awake"),
        System::AppWindows => dock("com.apple.expose.front.awake"),
        System::ShowDesktop => dock("com.apple.showdesktop.awake"),
        System::PreviousDesktop => arrow(0x7B),
        System::NextDesktop => arrow(0x7C),
        System::Apps if std::path::Path::new(APPS).exists() => {
            let _ = crate::launch(APPS);
        }
        System::Apps => dock("com.apple.launchpad.toggle"),
        System::Notifications => {
            std::thread::spawn(press_clock);
        }
    }
}

fn attribute(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = std::ptr::null();
    let name = CFString::from_str(name);
    // SAFETY: value — жива змінна; Copy повертає об'єкт, яким володіємо ми.
    unsafe {
        let status = element.copy_attribute_value(&name, NonNull::from(&mut value));
        (status == AXError::Success)
            .then(|| NonNull::new(value.cast_mut()).map(|v| CFRetained::from_raw(v)))
            .flatten()
    }
}

fn press_clock() {
    let id = NSString::from_str(CONTROL_CENTER);
    for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&id) {
        // SAFETY: елемент чужого процесу лише читаємо і натискаємо.
        let app = unsafe { AXUIElement::new_application(app.processIdentifier()) };
        let items = attribute(&app, "AXExtrasMenuBar")
            .and_then(|bar| bar.downcast::<AXUIElement>().ok())
            .and_then(|bar| attribute(&bar, "AXChildren"))
            .and_then(|items| items.downcast::<CFArray>().ok());
        let Some(items) = items else { continue };
        // SAFETY: AXChildren завжди містить елементи AXUIElement.
        let items = unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(items) };
        for item in items.iter() {
            let clock = attribute(&item, "AXIdentifier")
                .and_then(|id| id.downcast::<CFString>().ok())
                .is_some_and(|id| id.to_string() == CLOCK);
            if clock {
                // SAFETY: дія без вказівників, елемент живий.
                unsafe { item.perform_action(&CFString::from_static_str("AXPress")) };
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_of_a_swipe_can_be_built() {
        for speed in [None, Some(3.0)] {
            assert!(old_dock_swipe(1, 0.5, 2, speed).is_some());
            if let Some(hid) = hid() {
                assert!(dock_swipe(hid, 2, -0.5, 4, speed).is_some());
            }
        }
        assert!(!follows(Axis::Pinch));
        if version() >= 27 {
            assert!(hid().is_some());
        }
    }
}
