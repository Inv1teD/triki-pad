use crate::Button;
use crate::keymap::{win_extended, win_vk};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use triki_core::mouse::System;
use windows::Win32::Foundation::{GetLastError, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HGDIOBJ,
    ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS, MOUSEEVENTF_HWHEEL,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    MapVirtualKeyW, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, w};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    base.join("TrikiPad")
}

pub fn input_allowed(_prompt: bool) -> bool {
    true
}

fn send(input: INPUT) -> Result<(), String> {
    // SAFETY: один коректно заповнений INPUT і його справжній розмір.
    let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    if sent == 1 {
        Ok(())
    } else {
        // SAFETY: код помилки читається одразу після SendInput.
        let code = unsafe { GetLastError() }.0;
        Err(crate::text("rejected", &[&code.to_string()]))
    }
}

fn mouse_input(data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    mouse_move_input(0, 0, data, flags)
}

fn mouse_move_input(dx: i32, dy: i32, data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn button_flags(button: Button, down: bool) -> MOUSE_EVENT_FLAGS {
    match (button, down) {
        (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (Button::Left, false) => MOUSEEVENTF_LEFTUP,
        (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
        (Button::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (Button::Middle, false) => MOUSEEVENTF_MIDDLEUP,
    }
}

#[derive(Default)]
pub struct SystemKeys;

impl SystemKeys {
    pub fn new() -> Self {
        SystemKeys
    }

    pub fn key(&mut self, name: &str, down: bool) -> Result<(), String> {
        let vk = win_vk(name).ok_or_else(|| crate::text("no_key", &[name]))?;
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if win_extended(vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        // SAFETY: звичайний виклик Win32 без вказівників.
        let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
        send(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        })
    }

    pub fn scroll(&mut self, up: bool) -> Result<(), String> {
        let delta: i32 = if up { 120 } else { -120 };
        send(mouse_input(delta as u32, MOUSEEVENTF_WHEEL))
    }

    pub fn lock(&mut self) -> Result<(), String> {
        // SAFETY: звичайний виклик Win32 без вказівників.
        unsafe { LockWorkStation() }.map_err(|e| e.to_string())
    }

    pub fn mouse(&mut self, button: Button, down: bool) -> Result<(), String> {
        send(mouse_input(0, button_flags(button, down)))
    }

    pub fn run(&mut self, target: &str) -> Result<(), String> {
        let _ = send(mouse_input(0, MOUSE_EVENT_FLAGS(0)));
        launch(target)
    }
}

#[derive(Default)]
pub struct SystemMouse;

impl SystemMouse {
    pub fn new() -> Self {
        SystemMouse
    }

    pub fn move_by(&mut self, dx: i32, dy: i32) {
        let _ = send(mouse_move_input(dx, dy, 0, MOUSEEVENTF_MOVE));
    }

    pub fn button(&mut self, right: bool, down: bool) {
        let button = if right { Button::Right } else { Button::Left };
        let _ = send(mouse_input(0, button_flags(button, down)));
    }

    pub fn system(&mut self, what: System) {
        let keys: &[&str] = match what {
            System::Overview | System::AppWindows => &["win", "tab"],
            System::PreviousDesktop => &["ctrl", "win", "left"],
            System::NextDesktop => &["ctrl", "win", "right"],
            System::Apps => &["win"],
            System::ShowDesktop => &["win", "d"],
            System::Notifications => &["win", "n"],
        };
        let mut keyboard = SystemKeys::new();
        for key in keys {
            let _ = keyboard.key(key, true);
        }
        for key in keys.iter().rev() {
            let _ = keyboard.key(key, false);
        }
    }

    pub fn wheel(&mut self, delta: i32, sideways: bool) {
        let flags = if sideways {
            MOUSEEVENTF_HWHEEL
        } else {
            MOUSEEVENTF_WHEEL
        };
        let _ = send(mouse_input(delta as u32, flags));
    }
}

pub fn natural_scroll() -> bool {
    true
}

pub fn launch(target: &str) -> Result<(), String> {
    // SAFETY: звичайний виклик Win32 без вказівників.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let file = HSTRING::from(target);
    // SAFETY: рядки живуть до кінця виклику, вікна-власника немає.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &file,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code > 32 {
        return Ok(());
    }
    let reason = std::io::Error::from_raw_os_error(code as i32).to_string();
    Err(crate::text("no_run", &[target, &reason]))
}

pub fn parse_start_apps(json: &str) -> Vec<(String, String)> {
    let json = json.trim_start_matches('\u{feff}');
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json)
    else {
        return Vec::new();
    };
    let mut apps = std::collections::BTreeMap::new();
    for item in items {
        let (Some(name), Some(id)) = (
            item.get("Name").and_then(|v| v.as_str()),
            item.get("AppID").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        let target = if id.contains("://") {
            id.to_string()
        } else {
            format!("shell:AppsFolder\\{id}")
        };
        apps.insert(name.to_string(), target);
    }
    let mut apps: Vec<_> = apps.into_iter().collect();
    apps.sort_by_key(|(name, _)| name.to_lowercase());
    apps
}

pub fn installed_apps() -> Vec<(String, String)> {
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8; ConvertTo-Json @(Get-StartApps)",
        ])
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match output {
        Ok(out) if out.status.success() => parse_start_apps(&String::from_utf8_lossy(&out.stdout)),
        _ => Vec::new(),
    }
}

pub fn app_icon(target: &str, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    if size == 0 {
        return None;
    }
    let target = if target.contains("://") {
        format!("shell:AppsFolder\\{target}")
    } else {
        target.to_string()
    };
    // SAFETY: COM можна ініціалізувати повторно, помилку «вже ініціалізовано» ігноруємо.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    // SAFETY: рядок живе до кінця виклику.
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(target), None) }.ok()?;
    let side = size as i32;
    // SAFETY: COM-об'єкт чинний; 0x4 просить лише іконку, не ескіз.
    let bitmap = unsafe { factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY) }.ok()?;
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    // SAFETY: буфер рівно на size*size*4 байтів, bitmap чинний і звільняється нижче.
    let lines = unsafe {
        let screen = GetDC(None);
        let lines = GetDIBits(
            screen,
            bitmap,
            0,
            size,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        lines
    };
    if lines == 0 {
        return None;
    }
    for px in pixels.as_chunks_mut::<4>().0 {
        let (b, g, r, a) = (px[0], px[1], px[2], u32::from(px[3]));
        let un = |c: u8| -> u8 {
            if a == 0 || a == 255 {
                c
            } else {
                ((u32::from(c) * 255 + a / 2) / a).min(255) as u8
            }
        };
        *px = [un(r), un(g), un(b), a as u8];
    }
    if pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        return None;
    }
    Some((size, size, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_apps_json_is_parsed() {
        let json = "\u{feff}[{\"Name\":\"b app\",\"AppID\":\"Pkg!App\"},{\"Name\":\"A game\",\"AppID\":\"steam://rungameid/1\"}]";
        assert_eq!(
            parse_start_apps(json),
            [
                ("A game".to_string(), "steam://rungameid/1".to_string()),
                ("b app".to_string(), "shell:AppsFolder\\Pkg!App".to_string()),
            ]
        );
    }
}
