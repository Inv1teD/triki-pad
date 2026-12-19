#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Key(pub &'static str);

impl Key {
    pub fn from_name(name: &str) -> Option<Key> {
        KEY_NAMES.iter().find(|k| **k == name).map(|k| Key(k))
    }

    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn is_media(&self) -> bool {
        matches!(
            self.0,
            "volume_mute"
                | "volume_down"
                | "volume_up"
                | "media_next"
                | "media_prev"
                | "media_stop"
                | "media_play"
        )
    }
}

pub const KEY_NAMES: &[&str] = &[
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
    "f13",
    "f14",
    "f15",
    "f16",
    "f17",
    "f18",
    "f19",
    "f20",
    "f21",
    "f22",
    "f23",
    "f24",
    "ctrl",
    "shift",
    "alt",
    "win",
    "rctrl",
    "rshift",
    "ralt",
    "enter",
    "esc",
    "space",
    "tab",
    "backspace",
    "capslock",
    "left",
    "up",
    "right",
    "down",
    "pageup",
    "pagedown",
    "end",
    "home",
    "insert",
    "delete",
    "printscreen",
    "pause",
    "scrolllock",
    "volume_mute",
    "volume_down",
    "volume_up",
    "media_next",
    "media_prev",
    "media_stop",
    "media_play",
    ";",
    "=",
    ",",
    "-",
    ".",
    "/",
    "`",
    "[",
    "\\",
    "]",
    "'",
];
