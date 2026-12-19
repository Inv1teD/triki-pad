#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacKey {
    Code(u16),
    Modifier(u16, u64),
    Media(u32),
}

pub const SHIFT: u64 = 0x0002_0000;
pub const CONTROL: u64 = 0x0004_0000;
pub const OPTION: u64 = 0x0008_0000;
pub const COMMAND: u64 = 0x0010_0000;

pub const NX_SOUND_UP: u32 = 0;
pub const NX_SOUND_DOWN: u32 = 1;
pub const NX_MUTE: u32 = 7;
pub const NX_PLAY: u32 = 16;
pub const NX_NEXT: u32 = 17;
pub const NX_PREVIOUS: u32 = 18;

pub fn mac_key(name: &str) -> Result<MacKey, String> {
    use MacKey::{Code, Media, Modifier};
    let key = match name {
        "a" => Code(0x00),
        "s" => Code(0x01),
        "d" => Code(0x02),
        "f" => Code(0x03),
        "h" => Code(0x04),
        "g" => Code(0x05),
        "z" => Code(0x06),
        "x" => Code(0x07),
        "c" => Code(0x08),
        "v" => Code(0x09),
        "b" => Code(0x0B),
        "q" => Code(0x0C),
        "w" => Code(0x0D),
        "e" => Code(0x0E),
        "r" => Code(0x0F),
        "y" => Code(0x10),
        "t" => Code(0x11),
        "1" => Code(0x12),
        "2" => Code(0x13),
        "3" => Code(0x14),
        "4" => Code(0x15),
        "6" => Code(0x16),
        "5" => Code(0x17),
        "=" => Code(0x18),
        "9" => Code(0x19),
        "7" => Code(0x1A),
        "-" => Code(0x1B),
        "8" => Code(0x1C),
        "0" => Code(0x1D),
        "]" => Code(0x1E),
        "o" => Code(0x1F),
        "u" => Code(0x20),
        "[" => Code(0x21),
        "i" => Code(0x22),
        "p" => Code(0x23),
        "enter" => Code(0x24),
        "l" => Code(0x25),
        "j" => Code(0x26),
        "'" => Code(0x27),
        "k" => Code(0x28),
        ";" => Code(0x29),
        "\\" => Code(0x2A),
        "," => Code(0x2B),
        "/" => Code(0x2C),
        "n" => Code(0x2D),
        "m" => Code(0x2E),
        "." => Code(0x2F),
        "tab" => Code(0x30),
        "space" => Code(0x31),
        "`" => Code(0x32),
        "backspace" => Code(0x33),
        "esc" => Code(0x35),
        "win" => Modifier(0x37, COMMAND),
        "shift" => Modifier(0x38, SHIFT),
        "capslock" => Code(0x39),
        "alt" => Modifier(0x3A, OPTION),
        "ctrl" => Modifier(0x3B, CONTROL),
        "rshift" => Modifier(0x3C, SHIFT),
        "ralt" => Modifier(0x3D, OPTION),
        "rctrl" => Modifier(0x3E, CONTROL),
        "f17" => Code(0x40),
        "f18" => Code(0x4F),
        "f19" => Code(0x50),
        "f20" => Code(0x5A),
        "f5" => Code(0x60),
        "f6" => Code(0x61),
        "f7" => Code(0x62),
        "f3" => Code(0x63),
        "f8" => Code(0x64),
        "f9" => Code(0x65),
        "f11" => Code(0x67),
        "f13" | "printscreen" => Code(0x69),
        "f16" => Code(0x6A),
        "f14" | "scrolllock" => Code(0x6B),
        "f10" => Code(0x6D),
        "f12" => Code(0x6F),
        "f15" | "pause" => Code(0x71),
        "insert" => Code(0x72),
        "home" => Code(0x73),
        "pageup" => Code(0x74),
        "delete" => Code(0x75),
        "f4" => Code(0x76),
        "end" => Code(0x77),
        "f2" => Code(0x78),
        "pagedown" => Code(0x79),
        "f1" => Code(0x7A),
        "left" => Code(0x7B),
        "right" => Code(0x7C),
        "down" => Code(0x7D),
        "up" => Code(0x7E),
        "volume_up" => Media(NX_SOUND_UP),
        "volume_down" => Media(NX_SOUND_DOWN),
        "volume_mute" => Media(NX_MUTE),
        "media_play" => Media(NX_PLAY),
        "media_next" => Media(NX_NEXT),
        "media_prev" => Media(NX_PREVIOUS),
        "f21" | "f22" | "f23" | "f24" => {
            return Err(format!("На macOS немає клавіші {}", name.to_uppercase()));
        }
        "media_stop" => return Err("На macOS немає клавіші Stop".into()),
        _ => return Err(crate::text("no_key", &[name])),
    };
    Ok(key)
}

pub fn win_vk(name: &str) -> Option<u16> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_lowercase() {
            return Some(c.to_ascii_uppercase() as u16);
        }
        if c.is_ascii_digit() {
            return Some(0x30 + (c as u16 - '0' as u16));
        }
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    Some(match name {
        "ctrl" => 0xA2,
        "shift" => 0xA0,
        "alt" => 0xA4,
        "win" => 0x5B,
        "rctrl" => 0xA3,
        "rshift" => 0xA1,
        "ralt" => 0xA5,
        "enter" => 0x0D,
        "esc" => 0x1B,
        "space" => 0x20,
        "tab" => 0x09,
        "backspace" => 0x08,
        "capslock" => 0x14,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "printscreen" => 0x2C,
        "pause" => 0x13,
        "scrolllock" => 0x91,
        "volume_mute" => 0xAD,
        "volume_down" => 0xAE,
        "volume_up" => 0xAF,
        "media_next" => 0xB0,
        "media_prev" => 0xB1,
        "media_stop" => 0xB2,
        "media_play" => 0xB3,
        ";" => 0xBA,
        "=" => 0xBB,
        "," => 0xBC,
        "-" => 0xBD,
        "." => 0xBE,
        "/" => 0xBF,
        "`" => 0xC0,
        "[" => 0xDB,
        "\\" => 0xDC,
        "]" => 0xDD,
        "'" => 0xDE,
        _ => return None,
    })
}

pub fn win_extended(vk: u16) -> bool {
    matches!(vk, 0xA3 | 0xA5 | 0x5B | 0x2C | 0x21..=0x28 | 0x2D | 0x2E | 0xAD..=0xB3)
}

#[cfg(test)]
pub fn all_names() -> Vec<String> {
    let mut names: Vec<String> = ('a'..='z').map(String::from).collect();
    names.extend((0..10).map(|d| d.to_string()));
    names.extend((1..=24).map(|n| format!("f{n}")));
    names.extend(
        [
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
        ]
        .map(String::from),
    );
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_name_list_matches_the_core_one() {
        let mut ours = all_names();
        let mut core: Vec<String> = triki_core::keys::KEY_NAMES
            .iter()
            .map(|n| n.to_string())
            .collect();
        ours.sort();
        core.sort();
        assert_eq!(ours, core);
    }

    #[test]
    fn windows_table_covers_every_name() {
        for name in all_names() {
            assert!(win_vk(&name).is_some(), "{name}");
        }
        assert_eq!(win_vk("a"), Some(0x41));
        assert_eq!(win_vk("f24"), Some(0x87));
        assert_eq!(win_vk("0"), Some(0x30));
        assert_eq!(win_vk("f25"), None);
        assert!(win_extended(0x25) && win_extended(0x5B) && !win_extended(0x0D));
    }

    #[test]
    fn mac_table_covers_every_name_but_the_missing_keys() {
        let missing = ["f21", "f22", "f23", "f24", "media_stop"];
        for name in all_names() {
            assert_eq!(
                mac_key(&name).is_err(),
                missing.contains(&name.as_str()),
                "{name}"
            );
        }
        assert!(mac_key("f21").unwrap_err().contains("F21"));
    }

    #[test]
    fn mac_codes_are_unique_except_for_aliases() {
        let aliases = ["printscreen", "scrolllock", "pause"];
        let mut seen = std::collections::HashMap::new();
        for name in all_names() {
            if let Ok(MacKey::Code(c) | MacKey::Modifier(c, _)) = mac_key(&name)
                && let Some(other) = seen.insert(c, name.clone())
            {
                assert!(
                    aliases.contains(&name.as_str()) || aliases.contains(&other.as_str()),
                    "{name} and {other}"
                );
            }
        }
        assert_eq!(mac_key("win"), Ok(MacKey::Modifier(0x37, COMMAND)));
        assert_eq!(mac_key("a"), Ok(MacKey::Code(0)));
    }
}
