use serde_json::{Value, json};
use std::path::Path;

pub fn defaults() -> Value {
    json!({
        "enabled": true,
        "step": 15,
        "reverse": false,
        "up_sign": 1,
        "lang": "uk",
        "mount": 0.0,
        "profiles": [{"name": "", "actions": {"click": "F13", "rot_right_held": "Гучність +", "rot_left_held": "Гучність −"}}],
        "profile": 0,
        "switch": "",
        "mouse": false,
        "mouse_by": "tilt",
        "mouse_speed": 5,
        "apps": {},
        "caps": {}
    })
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Kind {
    Null,
    Bool,
    Int,
    Float,
    Str,
    List,
    Dict,
}

pub fn kind(v: &Value) -> Kind {
    match v {
        Value::Null => Kind::Null,
        Value::Bool(_) => Kind::Bool,
        Value::Number(n) if n.is_f64() => Kind::Float,
        Value::Number(_) => Kind::Int,
        Value::String(_) => Kind::Str,
        Value::Array(_) => Kind::List,
        Value::Object(_) => Kind::Dict,
    }
}

pub fn load(path: &Path) -> Value {
    let mut config = defaults();
    let defaults = defaults();
    let saved = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(Value::Object(mut saved)) = saved {
        if !saved.contains_key("profiles")
            && let Some(actions) = saved.get("actions").cloned()
        {
            saved.insert("profiles".into(), json!([{"name": "", "actions": actions}]));
        }
        if let Value::Object(map) = &mut config {
            for (k, v) in saved {
                let want = defaults.get(&k).map_or(Kind::Null, kind);
                if kind(&v) == want {
                    map.insert(k, v);
                }
            }
        }
    }
    let valid: Vec<Value> = config["profiles"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|p| {
                    p.as_object().is_some_and(|o| {
                        o.get("name").is_some_and(Value::is_string)
                            && o.get("actions").is_some_and(Value::is_object)
                    })
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let profiles = if valid.is_empty() {
        defaults["profiles"].clone()
    } else {
        Value::Array(valid)
    };
    let count = profiles.as_array().map_or(1, Vec::len) as i64;
    let current = config["profile"].as_i64().unwrap_or(0);
    config["profile"] = json!(current.max(0).min(count - 1));
    config["profiles"] = profiles;
    config
}

pub fn to_text(config: &Value) -> String {
    serde_json::to_string_pretty(config).unwrap_or_default()
}

pub fn save(path: &Path, config: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, to_text(config))
}
