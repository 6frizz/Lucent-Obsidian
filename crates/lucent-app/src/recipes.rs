//! Recipe files (`.lucent-recipe.json`): a dock layout and look in one shareable file, the same format the old
//! Lucent exported. An imported file is untrusted: only the whitelisted appearance settings below are read, each
//! checked for type and range, unknown widgets are dropped and spans fall back to the widget's first size.
//! Nothing else in the file is looked at — no accounts, no paths, no secrets, no custom CSS — and an export
//! writes that same whitelist and nothing more.

use lucent_core::storage::settings::Settings;
use serde_json::{Map, Value, json};

use crate::picker;
use crate::widgets::Item;

/// A recipe file larger than this is refused unread.
pub const MAX_BYTES: usize = 256 * 1024;
const MAX_ITEMS: usize = 60;

/// Themes a recipe may name: every theme the dock paints, the `old-*` set included. The old Lucent's `white`
/// and `midnight` land on the themes that replaced them, as a migrated settings file's do.
const THEMES: &[&str] = &[
    "liquid-glass", "matte-glass", "beige", "obsidian", "cobalt", "purple", "teal", "frost", "rose", "orange", "cerulean", "black", "transparent", "old-beige", "old-obsidian", "old-cobalt", "old-purple", "old-teal", "old-frost", "old-rose", "old-orange", "old-cerulean",
];
const SIZES: &[&str] = &["xs", "compact", "medium", "large"];
const POSITIONS: &[&str] = &["bottom", "top", "left", "right"];
const TINTS: &[&str] = &["clear", "azure", "violet", "mint", "smoke", "rose", "amber", "ocean"];

/// A recipe that passed validation, ready to confirm and apply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    pub name: String,
    pub description: String,
    /// The whitelisted settings it carries, by their recipe key (`theme`, `glassTint`, …), already normalized.
    pub settings: Map<String, Value>,
    /// `(widgetId, span)` in bar order; empty = keep the current layout.
    pub layout: Vec<(String, String)>,
}

impl Imported {
    /// The settings half: only the keys the recipe carries change.
    pub fn apply(&self, s: &mut Settings) {
        let text = |k: &str| self.settings.get(k).and_then(Value::as_str);
        let num = |k: &str| self.settings.get(k).and_then(Value::as_f64);
        let flag = |k: &str| self.settings.get(k).and_then(Value::as_bool);
        if let Some(v) = text("theme") {
            s.theme = v.into();
        }
        if let Some(v) = text("size") {
            s.size = v.into();
        }
        if let Some(v) = text("position") {
            s.position = v.into();
        }
        if let Some(v) = text("glassTint") {
            s.glass_tint = v.into();
        }
        if let Some(v) = num("glassFrostLevel") {
            s.glass_frost_level = v;
        }
        if let Some(v) = num("glassRefraction") {
            s.glass_refraction = v;
        }
        if let Some(v) = num("dockRadius") {
            s.dock_radius = v;
        }
        if let Some(v) = flag("glassBulge") {
            s.glass_bulge = v;
        }
        if let Some(v) = flag("clearMode") {
            s.clear_mode = v;
        }
        if let Some(v) = flag("musicAmbiance") {
            s.music_ambiance = v;
        }
        if let Some(v) = flag("autoHideDock") {
            s.auto_hide_dock = v;
        }
    }

    /// The layout half, with fresh instance ids.
    pub fn items(&self) -> Vec<Item> {
        let stamp = chrono::Utc::now().timestamp_millis();
        self.layout.iter().enumerate().map(|(i, (w, span))| Item { instance: format!("{w}-{stamp:x}{i:x}"), widget: w.clone(), span: picker::span_of(span) }).collect()
    }

    /// Through the data topics, between the file dialog and the confirm card.
    pub fn to_value(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "settings": self.settings,
            "layout": self.layout.iter().map(|(w, span)| json!({ "widgetId": w, "span": span })).collect::<Vec<_>>(),
        })
    }

    pub fn from_value(v: &Value) -> Option<Imported> {
        Some(Imported {
            name: v.get("name")?.as_str()?.into(),
            description: v.get("description").and_then(Value::as_str).unwrap_or_default().into(),
            settings: v.get("settings")?.as_object()?.clone(),
            layout: v
                .get("layout")?
                .as_array()?
                .iter()
                .filter_map(|i| Some((i.get("widgetId")?.as_str()?.into(), i.get("span")?.as_str()?.into())))
                .collect(),
        })
    }
}

/// Read a recipe file. The error is a code (`size`, `json`, `format`, `version`, `empty`) the Settings card
/// turns into `recipes.error.<code>`.
pub fn parse(raw: &str) -> Result<Imported, &'static str> {
    if raw.len() > MAX_BYTES {
        return Err("size");
    }
    let v: Value = serde_json::from_str(raw).map_err(|_| "json")?;
    let obj = v.as_object().ok_or("format")?;
    if !matches!(obj.get("format").and_then(Value::as_str), Some("lucent-recipe" | "wingloss-recipe" | "winglass-recipe")) {
        return Err("format");
    }
    match obj.get("version").and_then(Value::as_f64) {
        Some(n) if (1.0..=1.0).contains(&n) => {}
        _ => return Err("version"),
    }
    let settings = whitelist(obj.get("settings"));
    let layout = layout(obj.get("layout"));
    if settings.is_empty() && layout.is_empty() {
        return Err("empty");
    }
    Ok(Imported { name: clean(obj.get("name"), 60), description: clean(obj.get("description"), 200), settings, layout })
}

/// A name / description as shown: control characters flattened, trimmed, capped.
fn clean(v: Option<&Value>, max: usize) -> String {
    let text: String = v.and_then(Value::as_str).unwrap_or_default().chars().map(|c| if (c as u32) < 0x20 { ' ' } else { c }).collect();
    text.trim().chars().take(max).collect::<String>().trim().into()
}

fn theme_id(v: &str) -> Option<&str> {
    match v {
        "white" => Some("frost"),
        "midnight" => Some("obsidian"),
        _ => THEMES.contains(&v).then_some(v),
    }
}

/// A size the dock's `size()` reads: a preset, a bar height in px, or `scale/extra` (room the rim added).
fn valid_size(v: &str) -> bool {
    let height = |s: &str| s.parse::<f32>().is_ok_and(|n| n.is_finite() && (30.0..=96.0).contains(&n));
    match v.split_once('/') {
        Some((scale, extra)) => (SIZES.contains(&scale) || height(scale)) && extra.parse::<f32>().is_ok_and(|n| n.is_finite() && (0.0..=48.0).contains(&n)),
        None => SIZES.contains(&v) || height(v),
    }
}

/// The whitelisted appearance settings, each only when its type and range are right.
fn whitelist(v: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(obj) = v.and_then(Value::as_object) else { return out };
    let text = |out: &mut Map<String, Value>, key: &str, allowed: &[&str]| {
        if let Some(s) = obj.get(key).and_then(Value::as_str).filter(|s| allowed.contains(s)) {
            out.insert(key.into(), json!(s));
        }
    };
    if let Some(t) = obj.get("theme").and_then(Value::as_str).and_then(theme_id) {
        out.insert("theme".into(), json!(t));
    }
    if let Some(s) = obj.get("size").and_then(Value::as_str).filter(|s| valid_size(s)) {
        out.insert("size".into(), json!(s));
    }
    text(&mut out, "position", POSITIONS);
    text(&mut out, "glassTint", TINTS);
    for (key, lo, hi) in [("glassFrostLevel", 0.0, 1.0), ("glassRefraction", 0.5, 2.0), ("dockRadius", 8.0, 34.0)] {
        if let Some(n) = obj.get(key).and_then(Value::as_f64).filter(|n| n.is_finite() && (lo..=hi).contains(n)) {
            out.insert(key.into(), json!(n));
        }
    }
    for key in ["glassBulge", "clearMode", "musicAmbiance", "autoHideDock"] {
        if let Some(b) = obj.get(key).and_then(Value::as_bool) {
            out.insert(key.into(), json!(b));
        }
    }
    out
}

/// The layout against the real widget catalog: unknown widgets dropped, a span the widget does not take becomes
/// its first size, one `apps` at most, `MAX_ITEMS` at most.
fn layout(v: Option<&Value>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for item in v.and_then(Value::as_array).into_iter().flatten().take(MAX_ITEMS) {
        let Some(id) = item.get("widgetId").and_then(Value::as_str) else { continue };
        let Some(def) = picker::def(id) else { continue };
        if id == "apps" && out.iter().any(|(w, _)| w == "apps") {
            continue;
        }
        let span = item.get("span").and_then(Value::as_str).filter(|s| def.sizes.contains(s)).unwrap_or(def.sizes[0]);
        out.push((id.into(), span.into()));
    }
    out
}

/// The current dock as a recipe file: the whitelisted look and the layout's widget ids and spans. Nothing else
/// about the machine or its accounts goes in.
pub fn export(name: &str, s: &Settings, layout: &[Item]) -> String {
    let mut settings = Map::new();
    if let Some(t) = theme_id(&s.theme) {
        settings.insert("theme".into(), json!(t));
    }
    if valid_size(&s.size) {
        settings.insert("size".into(), json!(s.size));
    }
    if POSITIONS.contains(&s.position.as_str()) {
        settings.insert("position".into(), json!(s.position));
    }
    if TINTS.contains(&s.glass_tint.as_str()) {
        settings.insert("glassTint".into(), json!(s.glass_tint));
    }
    for (key, n, lo, hi) in [("glassFrostLevel", s.glass_frost_level, 0.0, 1.0), ("glassRefraction", s.glass_refraction, 0.5, 2.0), ("dockRadius", s.dock_radius, 8.0, 34.0)] {
        if n.is_finite() {
            settings.insert(key.into(), json!(n.clamp(lo, hi)));
        }
    }
    settings.insert("glassBulge".into(), json!(s.glass_bulge));
    settings.insert("clearMode".into(), json!(s.clear_mode));
    settings.insert("musicAmbiance".into(), json!(s.music_ambiance));
    settings.insert("autoHideDock".into(), json!(s.auto_hide_dock));
    let items: Vec<Value> = layout.iter().take(MAX_ITEMS).map(|i| json!({ "widgetId": i.widget, "span": i.span.as_str() })).collect();
    let recipe = json!({ "format": "lucent-recipe", "version": 1, "name": clean(Some(&json!(name)), 60), "description": "", "settings": settings, "layout": items });
    serde_json::to_string_pretty(&recipe).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(settings: Value, layout: Value) -> String {
        json!({ "format": "lucent-recipe", "version": 1, "name": "Mine", "settings": settings, "layout": layout }).to_string()
    }

    #[test]
    fn an_old_lucent_recipe_imports() {
        let raw = r#"{"format":"winglass-recipe","version":1,"name":"Old dock","description":"from before",
            "settings":{"theme":"white","size":"compact","position":"left","glassTint":"azure","glassFrostLevel":0.4,
                        "glassRefraction":1.2,"dockRadius":18,"glassBulge":true,"clearMode":false,
                        "musicAmbiance":true,"autoHideDock":true},
            "layout":[{"widgetId":"apps","span":"auto"},{"widgetId":"clock","span":"2x1"}]}"#;
        let r = parse(raw).unwrap();
        assert_eq!(r.name, "Old dock");
        assert_eq!(r.settings["theme"], "frost", "the replaced theme lands on its successor");
        assert_eq!(r.layout, vec![("apps".into(), "auto".into()), ("clock".into(), "2x1".into())]);
        let mut s = Settings::default();
        r.apply(&mut s);
        assert_eq!((s.theme.as_str(), s.position.as_str(), s.auto_hide_dock), ("frost", "left", true));
        assert_eq!(r.items().len(), 2);
    }

    #[test]
    fn nothing_unwhitelisted_survives() {
        let raw = recipe(
            json!({ "theme": "obsidian", "customCss": "--lb-text: red", "accent": "#ff0000", "weatherCity": "Paris",
                    "glassFrostLevel": 7, "dockRadius": "wide", "glassBulge": "yes", "size": "huge", "position": "middle" }),
            json!([{ "widgetId": "clock", "span": "9x9" }, { "widgetId": "not-a-widget", "span": "1x1" },
                   { "widgetId": "apps", "span": "auto" }, { "widgetId": "apps", "span": "auto" }, { "span": "1x1" }, "junk"]),
        );
        let r = parse(&raw).unwrap();
        assert_eq!(r.settings.len(), 1);
        assert_eq!(r.settings["theme"], "obsidian");
        assert_eq!(r.layout, vec![("clock".into(), "1x1".into()), ("apps".into(), "auto".into())], "bad span falls back, unknown and second apps dropped");
    }

    #[test]
    fn current_sizes_and_themes_are_accepted() {
        for size in ["xs", "62", "62.5", "medium/20", "62/14"] {
            assert!(parse(&recipe(json!({ "size": size }), json!([]))).is_ok(), "{size}");
        }
        for size in ["29", "97", "medium/49", "medium/", "/20", ""] {
            assert_eq!(parse(&recipe(json!({ "size": size }), json!([]))), Err("empty"), "{size}");
        }
        assert!(parse(&recipe(json!({ "theme": "old-cobalt" }), json!([]))).is_ok());
        assert_eq!(parse(&recipe(json!({ "theme": "neon" }), json!([]))), Err("empty"));
    }

    #[test]
    fn the_error_codes() {
        assert_eq!(parse(&"x".repeat(MAX_BYTES + 1)), Err("size"));
        assert_eq!(parse("not json"), Err("json"));
        assert_eq!(parse("[1,2]"), Err("format"));
        assert_eq!(parse(r#"{"format":"other","version":1}"#), Err("format"));
        assert_eq!(parse(r#"{"format":"lucent-recipe","version":2}"#), Err("version"));
        assert_eq!(parse(r#"{"format":"lucent-recipe"}"#), Err("version"));
        assert_eq!(parse(&recipe(json!({}), json!([]))), Err("empty"));
    }

    #[test]
    fn names_are_cleaned_and_capped() {
        let raw = json!({ "format": "lucent-recipe", "version": 1, "name": format!("  a\u{7}b{}  ", "x".repeat(80)),
                          "description": "d".repeat(300), "settings": { "theme": "frost" }, "layout": [] })
        .to_string();
        let r = parse(&raw).unwrap();
        assert!(r.name.starts_with("a b") && r.name.chars().count() <= 60);
        assert_eq!(r.description.chars().count(), 200);
    }

    #[test]
    fn an_export_round_trips_and_carries_nothing_else() {
        let s = Settings { theme: "old-teal".into(), size: "medium/12".into(), custom_css: "--lb-text: red".into(), ..Settings::default() };
        let items = vec![Item { instance: "apps-1".into(), widget: "apps".into(), span: picker::span_of("auto") }];
        let raw = export("My dock", &s, &items);
        assert!(!raw.contains("customCss") && !raw.contains("--lb-text") && !raw.contains("apps-1"));
        let r = parse(&raw).unwrap();
        assert_eq!(r.name, "My dock");
        assert_eq!(r.settings["theme"], "old-teal");
        assert_eq!(r.settings["size"], "medium/12");
        assert_eq!(r.layout, vec![("apps".into(), "auto".into())]);
        assert_eq!(Imported::from_value(&r.to_value()), Some(r));
    }
}
