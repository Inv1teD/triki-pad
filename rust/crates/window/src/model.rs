use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Profile {
    pub name: String,
    pub actions: HashMap<String, String>,
}

#[derive(Clone)]
pub struct Config {
    pub profiles: Vec<Profile>,
    pub profile: usize,
    pub switch: String,
    pub apps: HashMap<String, String>,
    pub mouse: bool,
    pub mouse_by: String,
    pub mouse_speed: i64,
    pub enabled: bool,
    pub reverse: bool,
    pub step: i64,
    pub mount: f64,
    pub up_sign: i64,
    pub lang: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profiles: vec![Profile::default()],
            profile: 0,
            switch: String::new(),
            apps: HashMap::new(),
            mouse: false,
            mouse_by: "tilt".into(),
            mouse_speed: 5,
            enabled: true,
            reverse: false,
            step: 15,
            mount: 0.0,
            up_sign: 1,
            lang: "uk".into(),
        }
    }
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn int(v: &Value, key: &str) -> Option<i64> {
    v.get(key)
        .and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64)))
}

fn flag(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(Value::as_bool)
}

fn strings(v: Option<&Value>) -> HashMap<String, String> {
    v.and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

impl Config {
    pub fn from_json(v: &Value) -> Self {
        let d = Self::default();
        let mut profiles: Vec<Profile> = v
            .get("profiles")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|p| Profile {
                        name: text(p, "name").unwrap_or_default(),
                        actions: strings(p.get("actions")),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if profiles.is_empty() {
            profiles.push(Profile::default());
        }
        let profile = (int(v, "profile").unwrap_or(0).max(0) as usize).min(profiles.len() - 1);
        Self {
            profiles,
            profile,
            switch: text(v, "switch").unwrap_or_default(),
            apps: strings(v.get("apps")),
            mouse: flag(v, "mouse").unwrap_or(d.mouse),
            mouse_by: text(v, "mouse_by").unwrap_or(d.mouse_by),
            mouse_speed: int(v, "mouse_speed").unwrap_or(d.mouse_speed),
            enabled: flag(v, "enabled").unwrap_or(d.enabled),
            reverse: flag(v, "reverse").unwrap_or(d.reverse),
            step: int(v, "step").unwrap_or(d.step),
            mount: v.get("mount").and_then(Value::as_f64).unwrap_or(d.mount),
            up_sign: int(v, "up_sign").unwrap_or(d.up_sign),
            lang: text(v, "lang").unwrap_or(d.lang),
        }
    }
}

#[derive(Clone, Default)]
pub struct Words {
    pub gestures: Vec<String>,
    pub nothing: String,
    pub run: String,
    pub next: String,
    pub most_profiles: usize,
    pub langs: Vec<(String, String)>,
    pub presets: Vec<String>,
}

impl Words {
    pub fn from_json(v: &Value) -> Self {
        let gestures = match v.get("gestures") {
            Some(Value::Object(o)) => o.keys().cloned().collect(),
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|x| match x {
                    Value::String(s) => Some(s.clone()),
                    Value::Array(p) => p.first().and_then(Value::as_str).map(str::to_string),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let mut langs: Vec<(String, String)> = match v.get("langs") {
            Some(Value::Object(o)) => o
                .iter()
                .filter_map(|(k, n)| n.as_str().map(|n| (k.clone(), n.to_string())))
                .collect(),
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some((
                        p.first()?.as_str()?.to_string(),
                        p.get(1)?.as_str()?.to_string(),
                    ))
                })
                .collect(),
            _ => Vec::new(),
        };
        if langs.is_empty() {
            langs.push(("uk".into(), "Українська".into()));
        }
        Self {
            gestures,
            nothing: text(v, "nothing").unwrap_or_default(),
            run: text(v, "run").unwrap_or_default(),
            next: text(v, "next").unwrap_or_default(),
            most_profiles: int(v, "most_profiles").unwrap_or(0).max(0) as usize,
            langs,
            presets: v
                .get("presets")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Default)]
pub struct LinkState {
    pub state: String,
    pub text: String,
    pub toggle: String,
    pub name: String,
    pub battery: Option<i64>,
    pub trackpad: Option<bool>,
}

impl LinkState {
    pub fn from_json(v: &Value) -> Self {
        Self {
            state: text(v, "state").unwrap_or_default(),
            text: text(v, "text").unwrap_or_default(),
            toggle: text(v, "toggle").unwrap_or_default(),
            name: text(v, "name").unwrap_or_default(),
            battery: int(v, "battery"),
            trackpad: flag(v, "trackpad"),
        }
    }
}

pub fn problems(v: &Value) -> HashMap<String, String> {
    strings(v.get("problems"))
}

pub enum Item {
    Program {
        label: String,
        target: Option<String>,
    },
    Link {
        label: String,
        target: String,
    },
    Preset {
        label: String,
        glyph: &'static str,
    },
    Keys(Vec<String>),
}

pub fn is_link(text: &str) -> bool {
    let t = text.strip_prefix('"').unwrap_or(text);
    let b = t.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
        return true;
    }
    if !b.first().is_some_and(u8::is_ascii_alphabetic) {
        return false;
    }
    let Some(end) = t.find("://") else {
        return false;
    };
    end >= 2
        && t[1..end]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn is_drive_path(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

pub fn is_scheme_url(text: &str) -> bool {
    let b = text.as_bytes();
    if !b.first().is_some_and(u8::is_ascii_alphabetic) {
        return false;
    }
    let Some(end) = text.find("://") else {
        return false;
    };
    end >= 1
        && text[1..end]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn is_combo(text: &str) -> bool {
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || ";=,-./`[]\\'".contains(c))
    };
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    if !parts.iter().all(|p| ok(p)) {
        return false;
    }
    text.contains('+')
        || (text.len() > 1
            && text[..1].eq_ignore_ascii_case("f")
            && text[1..].bytes().all(|b| b.is_ascii_digit()))
}

pub fn key_label(key: &str) -> String {
    if cfg!(target_os = "macos") {
        match key.to_lowercase().as_str() {
            "win" => return "⌘".into(),
            "alt" => return "⌥".into(),
            "ctrl" => return "⌃".into(),
            "shift" => return "⇧".into(),
            _ => {}
        }
    }
    let mut chars = key.chars();
    match (chars.next(), key.chars().count()) {
        (Some(first), n) if n > 1 => first.to_uppercase().collect::<String>() + chars.as_str(),
        (Some(first), _) => first.to_uppercase().collect(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_combos() {
        assert!(is_link("https://github.com"));
        assert!(is_link("\"C:\\Games\\a.exe\""));
        assert!(!is_link("ctrl+m"));
        assert!(is_combo("ctrl+shift+m"));
        assert!(is_combo("f13"));
        assert!(!is_combo("hello"));
    }

    #[test]
    fn config_defaults() {
        let c = Config::from_json(
            &serde_json::json!({"profile": 5, "profiles": [{"name": "a", "actions": {"click": "F13"}}]}),
        );
        assert_eq!(c.profile, 0);
        assert_eq!(c.step, 15);
        assert_eq!(c.profiles[0].actions["click"], "F13");
    }
}
