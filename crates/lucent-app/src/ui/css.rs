//! Custom CSS (`Settings.custom_css`, the old Lucent stylesheet) for the native dock. There is no WebView and no
//! DOM, so selectors cannot run: what applies is the design tokens the stylesheet sets — the `--lb-*` variables
//! the themes themselves are built from — read from `:root { … }` blocks or bare declarations. Anything else
//! (unknown variables, other properties, malformed values) is ignored declaration by declaration, never an error:
//! a broken stylesheet leaves the bar exactly as it was.
//!
//! Colours: `#rgb` / `#rrggbb` / `#rrggbbaa`, `rgb()` / `rgba()`, `hsl()` / `hsla()`, `oklch()`, a few names, and
//! `var(--mine)` / `var(--mine, fallback)` pointing at another variable of the same sheet. Lengths are px numbers,
//! clamped to what the bar can use.

use lucent_render::Rgba;

use super::theme::{self, Size, Theme};

/// The tokens a stylesheet overrode; `None` = the theme / size preset keeps its own value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
    pub surface: Option<Rgba>,
    pub border: Option<Rgba>,
    pub card: Option<Rgba>,
    pub card_hover: Option<Rgba>,
    pub text: Option<Rgba>,
    pub muted: Option<Rgba>,
    pub faint: Option<Rgba>,
    pub track: Option<Rgba>,
    pub menu: Option<Rgba>,
    pub accent: Option<Rgba>,
    /// Drop-shadow alpha, 0..1.
    pub shadow: Option<f32>,
    pub height: Option<f32>,
    pub padding: Option<f32>,
    pub gap: Option<f32>,
    pub font: Option<f32>,
    pub small: Option<f32>,
    /// Capsule corner radius, px (the dock's `dock_radius`, overridden while the sheet sets it).
    pub radius: Option<f32>,
}

impl Overrides {
    pub fn is_empty(&self) -> bool {
        *self == Overrides::default()
    }

    /// Paint `theme` / `size` with the sheet's tokens.
    pub fn apply(&self, theme: &mut Theme, size: &mut Size) {
        self.apply_theme(theme);
        self.apply_size(size);
    }

    pub fn apply_theme(&self, theme: &mut Theme) {
        if let Some(c) = self.surface {
            theme.surface = c;
        }
        if let Some(c) = self.border {
            theme.border = c;
        }
        if let Some(c) = self.card {
            theme.card = c;
        }
        if let Some(c) = self.card_hover {
            theme.card_hover = c;
        }
        if let Some(c) = self.text {
            theme.text = c;
        }
        if let Some(c) = self.muted {
            theme.muted = c;
        }
        if let Some(c) = self.faint {
            theme.faint = c;
        }
        if let Some(c) = self.track {
            theme.track = c;
        }
        if let Some(c) = self.menu {
            theme.menu = c;
        }
        if let Some(c) = self.accent {
            theme.accent = c;
        }
        if let Some(a) = self.shadow {
            theme.shadow = a;
        }
    }

    pub fn apply_size(&self, size: &mut Size) {
        if let Some(h) = self.height {
            // The sheet's height is the content's; room the rim added (`extra`) stays on top of it.
            size.height = h + size.extra;
        }
        if let Some(p) = self.padding {
            size.padding = p.min((size.height - size.extra) / 2.0 - 4.0).max(0.0);
        }
        if let Some(g) = self.gap {
            size.gap = g;
        }
        if let Some(f) = self.font {
            size.font = f;
        }
        if let Some(f) = self.small {
            size.small = f;
        }
    }

    /// Read a stylesheet. Later declarations win, as in CSS.
    pub fn parse(css: &str) -> Overrides {
        let vars = declarations(css);
        let mut out = Overrides::default();
        for (name, raw) in &vars {
            let Some(value) = resolve(raw, &vars, 0) else { continue };
            let value = value.trim().trim_end_matches("!important").trim();
            match name.as_str() {
                "--lb-surface" => out.surface = color(value).or(out.surface),
                "--lb-border" | "--g-hair" => out.border = color(value).or(out.border),
                "--lb-card" => out.card = color(value).or(out.card),
                "--lb-card-hover" => out.card_hover = color(value).or(out.card_hover),
                "--lb-text" => out.text = color(value).or(out.text),
                "--lb-muted" => out.muted = color(value).or(out.muted),
                "--lb-faint" => out.faint = color(value).or(out.faint),
                "--lb-track" => out.track = color(value).or(out.track),
                "--lb-menu" => out.menu = color(value).or(out.menu),
                "--lb-accent" => out.accent = color(value).or(out.accent),
                "--lb-shadow" => out.shadow = alpha(value).or(out.shadow),
                "--lb-height" => out.height = length(value, 30.0, 96.0).or(out.height),
                "--lb-padding" => out.padding = length(value, 0.0, 16.0).or(out.padding),
                "--lb-gap" => out.gap = length(value, 0.0, 24.0).or(out.gap),
                "--lb-font" => out.font = length(value, 8.0, 24.0).or(out.font),
                "--lb-small" => out.small = length(value, 7.0, 20.0).or(out.small),
                "--lb-radius" => out.radius = length(value, 0.0, 34.0).or(out.radius),
                _ => {}
            }
        }
        out
    }
}

/// Every custom property of the sheet, in order (a name may repeat: the last one wins, but a `var()` reads the
/// last too, so the map keeps the final value and the list keeps the order declarations apply in).
fn declarations(css: &str) -> Vec<(String, String)> {
    let css = strip_comments(css);
    let mut out = Vec::new();
    for chunk in css.split(';') {
        // A chunk may carry a selector and its opening brace (`:root { --lb-text: red`), or a closing one.
        let chunk = chunk.rsplit('{').next().unwrap_or(chunk);
        let chunk = chunk.trim().trim_end_matches('}').trim();
        let Some((name, value)) = chunk.split_once(':') else { continue };
        let name = name.trim().to_ascii_lowercase();
        if name.starts_with("--") && name.len() > 2 && name[2..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            out.push((name, value.trim().to_string()));
        }
    }
    out
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        match rest[at + 2..].find("*/") {
            Some(end) => rest = &rest[at + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// `var(--mine)` / `var(--mine, fallback)` against the sheet's own variables; anything else is itself.
fn resolve(value: &str, vars: &[(String, String)], depth: usize) -> Option<String> {
    let value = value.trim();
    let Some(inner) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) else {
        return Some(value.to_string());
    };
    if depth > 4 {
        return None;
    }
    let (name, fallback) = match inner.split_once(',') {
        Some((n, f)) => (n.trim().to_ascii_lowercase(), Some(f.trim())),
        None => (inner.trim().to_ascii_lowercase(), None),
    };
    match vars.iter().rev().find(|(n, _)| *n == name) {
        Some((_, v)) => resolve(v, vars, depth + 1),
        None => fallback.and_then(|f| resolve(f, vars, depth + 1)),
    }
}

/// A px length (`12px`, `12`, `12.5px`), clamped; other units are not lengths the bar can use.
fn length(value: &str, lo: f32, hi: f32) -> Option<f32> {
    let n: f32 = value.trim().strip_suffix("px").unwrap_or(value.trim()).trim().parse().ok()?;
    n.is_finite().then(|| n.clamp(lo, hi))
}

/// `--lb-shadow`: a plain alpha (`0.4`, `40%`) or a colour whose alpha it is.
fn alpha(value: &str) -> Option<f32> {
    if let Some(p) = value.trim().strip_suffix('%') {
        return p.trim().parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| (n / 100.0).clamp(0.0, 1.0));
    }
    if let Ok(n) = value.trim().parse::<f32>() {
        return n.is_finite().then(|| n.clamp(0.0, 1.0));
    }
    color(value).map(|c| c[3])
}

/// One component of `rgb()` / `hsl()`: a number, or a percent of `full`.
fn component(s: &str, full: f32) -> Option<f32> {
    let s = s.trim();
    match s.strip_suffix('%') {
        Some(p) => p.trim().parse::<f32>().ok().map(|n| n / 100.0 * full),
        None => s.parse().ok(),
    }
}

/// The arguments of a colour function, comma or space separated, alpha after a `/` or as the fourth argument.
fn args(inner: &str) -> Option<(Vec<&str>, Option<&str>)> {
    let (main, alpha) = match inner.split_once('/') {
        Some((m, a)) => (m, Some(a.trim())),
        None => (inner, None),
    };
    let parts: Vec<&str> = if main.contains(',') { main.split(',').map(str::trim).collect() } else { main.split_whitespace().collect() };
    match parts.len() {
        3 => Some((parts, alpha)),
        4 if alpha.is_none() => Some((parts[..3].to_vec(), Some(parts[3]))),
        _ => None,
    }
}

fn alpha_of(s: Option<&str>) -> Option<f32> {
    match s {
        None => Some(1.0),
        Some(a) => component(a, 1.0).map(|n| n.clamp(0.0, 1.0)),
    }
}

/// A CSS colour as the theme's straight sRGB. None = not a colour this dock reads.
pub fn color(value: &str) -> Option<Rgba> {
    let v = value.trim().to_ascii_lowercase();
    if let Some(c) = theme::hex(&v) {
        return Some(c);
    }
    if let Some(h) = v.strip_prefix('#') {
        // #rgba / #rrggbbaa, which the theme's own hex reader does not take.
        let byte = |i: usize, n: usize| u8::from_str_radix(h.get(i..i + n)?, 16).ok();
        return match h.len() {
            4 => Some(theme::rgba(byte(0, 1)? * 17, byte(1, 1)? * 17, byte(2, 1)? * 17, byte(3, 1)? as f32 / 15.0)),
            8 => Some(theme::rgba(byte(0, 2)?, byte(2, 2)?, byte(4, 2)?, byte(6, 2)? as f32 / 255.0)),
            _ => None,
        };
    }
    let named = match v.as_str() {
        "transparent" => return Some([0.0; 4]),
        "white" => (255, 255, 255),
        "black" => (0, 0, 0),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "orange" => (255, 165, 0),
        "purple" => (128, 0, 128),
        "pink" => (255, 192, 203),
        "gray" | "grey" => (128, 128, 128),
        "cyan" => (0, 255, 255),
        "magenta" => (255, 0, 255),
        _ => (0, 0, 0),
    };
    if named != (0, 0, 0) || v == "black" {
        return Some(theme::rgba(named.0, named.1, named.2, 1.0));
    }
    let (name, inner) = v.split_once('(')?;
    let inner = inner.strip_suffix(')')?;
    let (parts, alpha) = args(inner)?;
    let a = alpha_of(alpha)?;
    match name {
        "rgb" | "rgba" => {
            let c = |i: usize| component(parts[i], 255.0).map(|n| (n / 255.0).clamp(0.0, 1.0));
            Some([c(0)?, c(1)?, c(2)?, a])
        }
        "hsl" | "hsla" => {
            let h = hue(parts[0])?;
            let s = component(parts[1], 1.0)?.clamp(0.0, 1.0);
            let l = component(parts[2], 1.0)?.clamp(0.0, 1.0);
            Some(hsl(h, s, l, a))
        }
        "oklch" => {
            let l = component(parts[0], 1.0)?.clamp(0.0, 1.0);
            let c = parts[1].trim().parse::<f32>().ok()?.clamp(0.0, 0.5);
            Some(theme::oklch(l, c, hue(parts[2])?, a))
        }
        _ => None,
    }
}

/// A hue in degrees (`210`, `210deg`, `0.58turn`, `3.66rad`).
fn hue(s: &str) -> Option<f32> {
    let s = s.trim();
    let (n, k) = if let Some(n) = s.strip_suffix("deg") {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix("turn") {
        (n, 360.0)
    } else if let Some(n) = s.strip_suffix("rad") {
        (n, 180.0 / std::f32::consts::PI)
    } else {
        (s, 1.0)
    };
    n.trim().parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| n * k)
}

fn hsl(h: f32, s: f32, l: f32, a: f32) -> Rgba {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m, a]
}

/// A starter sheet for a fresh `custom.css`: every variable, commented out at a readable example value.
pub fn starter() -> String {
    let mut s = String::from("/* Lucent Obsidian custom CSS.\n   The native dock reads the --lb-* variables below (selectors do not run).\n   Uncomment a line, save the file, and the bar follows at once. */\n\n:root {\n");
    for (name, example) in [
        ("--lb-surface", "rgba(16, 18, 24, 0.55)"),
        ("--lb-border", "rgba(255, 255, 255, 0.18)"),
        ("--lb-card", "rgba(255, 255, 255, 0.06)"),
        ("--lb-card-hover", "rgba(255, 255, 255, 0.12)"),
        ("--lb-text", "#f5f5f7"),
        ("--lb-muted", "rgba(235, 235, 245, 0.7)"),
        ("--lb-faint", "rgba(235, 235, 245, 0.4)"),
        ("--lb-track", "rgba(255, 255, 255, 0.16)"),
        ("--lb-menu", "rgba(28, 30, 36, 0.92)"),
        ("--lb-accent", "#0a84ff"),
        ("--lb-shadow", "0.35"),
        ("--lb-height", "52px"),
        ("--lb-padding", "6px"),
        ("--lb-gap", "8px"),
        ("--lb-font", "13px"),
        ("--lb-small", "11px"),
        ("--lb-radius", "24px"),
    ] {
        s.push_str(&format!("  /* {name}: {example}; */\n"));
    }
    s.push_str("}\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Rgba, b: Rgba) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn root_blocks_and_bare_declarations_both_read() {
        let o = Overrides::parse(":root { --lb-text: #ff0000; --lb-gap: 9px; }");
        assert_eq!(o.text, Some([1.0, 0.0, 0.0, 1.0]));
        assert_eq!(o.gap, Some(9.0));
        let bare = Overrides::parse("--lb-accent: rgb(0, 128, 255); --lb-radius: 12px");
        assert!(near(bare.accent.unwrap(), [0.0, 128.0 / 255.0, 1.0, 1.0]));
        assert_eq!(bare.radius, Some(12.0));
        // A selector rule's own properties are not tokens; its variables still count.
        let ruled = Overrides::parse(".lb-card { color: red; --lb-card: #00ff00; }");
        assert_eq!(ruled.card, Some([0.0, 1.0, 0.0, 1.0]));
        assert_eq!(ruled.text, None);
    }

    #[test]
    fn comments_and_broken_declarations_are_ignored() {
        let o = Overrides::parse("/* --lb-text: #00ff00; */ :root { --lb-text: not-a-color; --lb-font: huge; --unknown: 1; --lb-small: 10px } /* never closed");
        assert_eq!(o.text, None);
        assert_eq!(o.font, None);
        assert_eq!(o.small, Some(10.0));
        assert!(Overrides::parse("").is_empty());
        assert!(Overrides::parse("{{{;;;:::").is_empty());
        // Later wins; an invalid later value does not erase a good earlier one.
        let o = Overrides::parse("--lb-gap: 4px; --lb-gap: 8px; --lb-gap: nope;");
        assert_eq!(o.gap, Some(8.0));
    }

    #[test]
    fn colours_in_every_form() {
        assert!(near(color("#f008").unwrap(), [1.0, 0.0, 0.0, 8.0 / 15.0]));
        assert!(near(color("#ff000080").unwrap(), [1.0, 0.0, 0.0, 128.0 / 255.0]));
        assert!(near(color("rgba(255, 0, 0, 0.5)").unwrap(), [1.0, 0.0, 0.0, 0.5]));
        assert!(near(color("rgb(100% 0% 0% / 50%)").unwrap(), [1.0, 0.0, 0.0, 0.5]));
        assert!(near(color("hsl(120, 100%, 50%)").unwrap(), [0.0, 1.0, 0.0, 1.0]));
        assert!(near(color("hsl(0.5turn 100% 50% / 0.25)").unwrap(), [0.0, 1.0, 1.0, 0.25]));
        assert!(near(color("oklch(0.628 0.258 29.23)").unwrap(), [1.0, 0.0, 0.0, 1.0]));
        assert_eq!(color("transparent"), Some([0.0; 4]));
        assert_eq!(color("rebeccapurple"), None);
        assert_eq!(color("url(evil)"), None);
    }

    #[test]
    fn var_points_at_the_sheets_own_variables() {
        let o = Overrides::parse(":root { --mine: #123456; --lb-accent: var(--mine); --lb-text: var(--missing, #ffffff); --lb-card: var(--nope); }");
        assert!(near(o.accent.unwrap(), theme::hex("#123456").unwrap()));
        assert_eq!(o.text, Some([1.0; 4]));
        assert_eq!(o.card, None);
        // A cycle resolves to nothing instead of hanging.
        assert!(Overrides::parse("--a: var(--b); --b: var(--a); --lb-text: var(--a);").text.is_none());
    }

    #[test]
    fn lengths_clamp_and_apply_to_theme_and_size() {
        let o = Overrides::parse("--lb-height: 500px; --lb-padding: 99px; --lb-shadow: 40%; --g-hair: #010203;");
        assert_eq!(o.height, Some(96.0));
        assert_eq!(o.shadow, Some(0.4));
        let (mut t, mut s) = (theme::theme("obsidian", "#0A84FF"), theme::size("medium/10"));
        o.apply(&mut t, &mut s);
        assert_eq!(s.height, 106.0, "the rim's extra room stays on top of the sheet's height");
        assert!(s.padding <= 44.0);
        assert_eq!(t.border, theme::hex("#010203").unwrap());
        assert_eq!(t.shadow, 0.4);
    }

    #[test]
    fn the_starter_sheet_changes_nothing_until_edited() {
        assert!(Overrides::parse(&starter()).is_empty());
        for v in ["--lb-surface", "--lb-border", "--lb-card", "--lb-card-hover", "--lb-text", "--lb-muted", "--lb-faint", "--lb-track", "--lb-menu", "--lb-accent", "--lb-shadow", "--lb-height", "--lb-padding", "--lb-gap", "--lb-font", "--lb-small", "--lb-radius"] {
            assert!(starter().contains(v), "{v}");
        }
    }
}
