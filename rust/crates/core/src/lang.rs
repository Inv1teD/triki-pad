use indexmap::IndexMap;
use serde_json::Value;
use std::sync::{LazyLock, Mutex};

pub const BASE: &str = "uk";

static FILES: &[(&str, &str)] = &[
    ("en", include_str!("../../../assets/lang/en.json")),
    ("uk", include_str!("../../../assets/lang/uk.json")),
];

static ALL: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| {
    let mut found: Vec<(String, Value)> = FILES
        .iter()
        .filter_map(|(code, text)| Some((code.to_string(), serde_json::from_str(text).ok()?)))
        .collect();
    found.sort_by(|a, b| (a.0 != BASE, &a.0).cmp(&(b.0 != BASE, &b.0)));
    found.into_iter().collect()
});

static CURRENT: Mutex<String> = Mutex::new(String::new());

pub fn codes() -> Vec<String> {
    ALL.keys().cloned().collect()
}

pub fn has(code: &str) -> bool {
    ALL.contains_key(code)
}

pub fn names() -> IndexMap<String, String> {
    ALL.iter()
        .map(|(code, v)| {
            (
                code.clone(),
                v.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(code)
                    .to_string(),
            )
        })
        .collect()
}

pub fn json(code: &str) -> Option<&'static Value> {
    ALL.get(code)
}

pub fn set_lang(code: &str) {
    let mut cur = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    *cur = if has(code) {
        code.to_string()
    } else {
        BASE.to_string()
    };
}

pub fn current() -> String {
    let cur = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    if cur.is_empty() {
        BASE.to_string()
    } else {
        cur.clone()
    }
}

fn lookup(code: &str, key: &str) -> Option<&'static str> {
    ALL.get(code)?
        .get("app")?
        .get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
}

pub fn tr(key: &str, args: &[&str]) -> String {
    let text = lookup(&current(), key)
        .or_else(|| lookup(BASE, key))
        .unwrap_or(key);
    format(text, args)
}

fn format(text: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut next = args.iter();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('{', Some('{')) | ('}', Some('}')) => {
                out.push(c);
                chars.next();
            }
            ('{', Some('}')) => {
                chars.next();
                out.push_str(next.next().copied().unwrap_or(""));
            }
            _ => out.push(c),
        }
    }
    out
}
