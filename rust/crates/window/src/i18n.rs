use serde_json::Value;

fn ui(code: &str) -> Option<&'static Value> {
    triki_core::lang::json(code)?.get("ui")
}

pub struct I18n {
    pub code: String,
    base: Option<&'static Value>,
    cur: Option<&'static Value>,
}

impl I18n {
    pub fn new(code: &str) -> Self {
        Self {
            code: code.into(),
            base: ui("uk"),
            cur: ui(code),
        }
    }

    pub fn set(&mut self, code: &str) {
        self.code = code.into();
        self.cur = ui(code);
    }

    fn text(&self, key: &str) -> Option<&'static str> {
        let find = |v: Option<&'static Value>| v?.get(key)?.as_str();
        find(self.cur).or_else(|| find(self.base))
    }

    pub fn t(&self, key: &str) -> String {
        self.text(key).unwrap_or(key).to_string()
    }

    pub fn tf(&self, key: &str, args: &[&str]) -> String {
        let mut out = self.t(key);
        for arg in args {
            out = out.replacen("{}", arg, 1);
        }
        out
    }

    fn part(&self, group: &str, key: &str) -> Option<String> {
        let find = |v: Option<&'static Value>| Some(v?.get(group)?.get(key)?.as_str()?.to_string());
        find(self.cur).or_else(|| find(self.base))
    }

    pub fn gesture(&self, name: &str) -> String {
        self.part("gestures", name)
            .unwrap_or_else(|| name.to_string())
    }

    pub fn state(&self, state: &str) -> String {
        self.part("states", state).unwrap_or_default()
    }

    pub fn preset(&self, preset: &str) -> String {
        let found = self
            .cur
            .and_then(|v| v.get("presets")?.get(preset)?.as_str());
        found.unwrap_or(preset).to_string()
    }
}
