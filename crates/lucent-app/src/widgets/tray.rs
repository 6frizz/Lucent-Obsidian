//! Tray icons and USB Eject (UsbEjectWidget.tsx).
//!
//! The tray apps Windows keeps on its taskbar sit inline on the bar (Settings › Widgets can turn that off); the
//! overflow ones stay behind the ^ chevron, whose card is a grid of compact 28 px tiles (lucent-core `tray_icons`,
//! never the Windows tray itself). Click = Open, right click = Lucent's own Open / Settings / Quit menu, hover = the
//! app's name. Plugged USB drives are listed under the grid. Icons are PNG data URLs, decoded into the dock's icon
//! layers like app icons.

use lucent_core::win32::tray_icons::Action;
use lucent_render::Quad;
use serde_json::Value;

use super::data::{flag, num, text};
use super::format;
use super::ui::{RED, Ui, glyph};
use super::{Act, Cx, DockWidget, Need, Span};
use crate::dock::{Button, Measure};
use crate::ui::paint::Align;
use crate::ui::theme::{Size, with_alpha};

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    match id {
        "hidden-tray" => Some(Box::new(Tray::default())),
        "usb" => Some(Box::new(Usb::default())),
        _ => None,
    }
}

const COLUMNS: usize = 5;
const CELL: f32 = 28.0;
const GAP: f32 = 10.0;
/// Most tray icons kept inline on the bar; promoted ones past the cap join the overflow grid, so a tray full of
/// promoted apps cannot stretch the capsule across the screen.
const MAX_INLINE: usize = 8;

/// The tile's width: the icon size + 10 px (`calc(var(--lb-icon) + 10px)`), the USB pill the same.
fn chevron_width(size: &Size) -> f32 {
    size.icon + 10.0
}

/// One inline tray cell (icon + its hit area), scaled with the tile height.
fn cell(size: &Size) -> f32 {
    ((size.height - 2.0 * size.padding) * 0.74).clamp(20.0, 34.0)
}

/// Which icons sit inline and which go to the overflow grid, as indices into a list of `isHiddenOverflow` flags:
/// promoted icons inline (at most `cap`), everything else in the grid, order kept. Off = all in the grid.
fn partition(hidden: &[bool], on_bar: bool, cap: usize) -> (Vec<usize>, Vec<usize>) {
    let (mut inline, mut overflow) = (Vec::new(), Vec::new());
    for (i, &h) in hidden.iter().enumerate() {
        if on_bar && !h && inline.len() < cap {
            inline.push(i);
        } else {
            overflow.push(i);
        }
    }
    (inline, overflow)
}

/// The hover name's top in the flyout grid: above the icon, unless that would leave the card's content (the top
/// row, whose name used to be cut off by the card's clip) — then below it, over whatever follows.
fn tip_y(icon_top: f32, icon_h: f32, small: f32, content_top: f32) -> f32 {
    let above = icon_top - small - 12.0;
    if above >= content_top { above } else { icon_top + icon_h + 3.0 }
}

struct Tray {
    /// The icon whose menu is open (its id).
    menu: Option<String>,
    /// The menu was just asked for from an inline icon: the flyout opening for it must not clear it.
    menu_fresh: bool,
    /// Apps just quit: hidden until the list drops them (5 s at most), so the next one can be quit at once.
    quitting: Vec<(String, std::time::Instant)>,
    /// `Settings.tray_on_bar` as last painted (`needs` has no settings to read).
    on_bar: bool,
}

impl Default for Tray {
    fn default() -> Self {
        Tray { menu: None, menu_fresh: false, quitting: Vec::new(), on_bar: true }
    }
}

impl Tray {
    /// The tray apps to show (Lucent's own entry left out, just-quit ones hidden), split inline / overflow.
    fn split<'a>(&mut self, cx: &Cx<'a>) -> (Vec<&'a Value>, Vec<&'a Value>) {
        self.on_bar = cx.settings.tray_on_bar;
        self.quitting.retain(|(_, at)| at.elapsed().as_secs() < 5);
        let quitting = &self.quitting;
        let icons: Vec<&Value> = cx
            .data
            .get("tray")
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| !flag(i, "isSelf") && !quitting.iter().any(|(q, _)| q == text(i, "id")))
            .collect();
        // A side column is one tile wide: one inline icon and the chevron fit, the rest overflow.
        let cap = if cx.settings.side() { 1 } else { MAX_INLINE };
        let hidden: Vec<bool> = icons.iter().map(|i| flag(i, "isHiddenOverflow")).collect();
        let (inline, overflow) = partition(&hidden, self.on_bar, cap);
        (inline.iter().map(|&i| icons[i]).collect(), overflow.iter().map(|&i| icons[i]).collect())
    }

    /// The chevron shows while anything lives behind it (overflow icons, USB drives), or while nothing is inline
    /// yet (no data, no promoted apps) so the widget keeps its place and its card.
    fn chevron(&self, cx: &Cx, inline: &[&Value], overflow: &[&Value]) -> bool {
        !self.on_bar || inline.is_empty() || !overflow.is_empty() || !drives(cx).is_empty()
    }
}

fn drives(cx: &Cx) -> Vec<Value> {
    cx.data.get("usb").as_array().cloned().unwrap_or_default()
}

/// One row per drive: name + letter, used space, Eject (`UsbDriveRows`). Returns the height used.
fn drive_rows(ui: &mut Ui, r: [f32; 4], y0: f32, list: &[Value]) -> f32 {
    let cx = ui.cx;
    let (text_c, faint, accent, track, card) = (cx.theme.text, cx.theme.faint, cx.theme.accent, cx.theme.track, cx.theme.card);
    let l = cx.lang;
    let mut y = y0;
    for d in list {
        let b = [r[0], y, r[2], 52.0];
        ui.quad(Quad::new(b[0], b[1], b[2], b[3], card).radius(8.0));
        ui.glyph(glyph::USB, 16.0, ui.at(b, 8.0, 16.0) + 8.0, y + 26.0, accent);
        let (free, total) = (num(d, "freeBytes").unwrap_or(0.0), num(d, "totalBytes").unwrap_or(0.0));
        let used = if total > 0.0 { 1.0 - free / total } else { 0.0 };
        let label = match text(d, "label") {
            "" => cx.t("usb.drive"),
            s => s,
        };
        let eject = cx.t("usb.eject");
        let bw = ui.measure(eject, 12.0, 600) + 20.0;
        let x = 8.0 + 16.0 + 10.0;
        let w = b[2] - x - bw - 16.0;
        ui.label(&format!("{label} ({})", text(d, "letter")), 12.5, 600, ui.at(b, x, w), w, y + 12.0, Align::Start, text_c);
        ui.progress([ui.at(b, x, w), y + 23.0, w, 4.0], used as f32, if used > 0.9 { RED } else { accent });
        let s = cx.tf("storage.freeOf", &[("free", &format::gb(l, free / 1024f64.powi(3))), ("total", &format::gb(l, total / 1024f64.powi(3)))]);
        ui.label_ltr(&s, 10.5, 400, ui.at(b, x, w), w, y + 39.0, if cx.rtl { Align::End } else { Align::Start }, faint);
        let eb = [ui.at(b, b[2] - 8.0 - bw, bw), y + 12.0, bw, 28.0];
        let hover = ui.hovered(eb);
        ui.quad(Quad::new(eb[0], eb[1], eb[2], eb[3], if hover { cx.theme.card_hover } else { track }).radius(8.0));
        ui.label(eject, 12.0, 600, eb[0], eb[2], eb[1] + 14.0, Align::Center, text_c);
        if ui.clicked(eb) {
            ui.act(Act::Eject(text(d, "id").to_string()));
        }
        y += 56.0;
    }
    y - y0
}

/// The last eject's answer: « safe to remove » or why not.
fn eject_status(ui: &mut Ui, r: [f32; 4], y: f32) -> f32 {
    let cx = ui.cx;
    let e = cx.data.get("usb:ejected");
    if e.is_null() {
        return 0.0;
    }
    let (msg, c) = match e.get("error").and_then(Value::as_str) {
        None => (cx.t("usb.safe").to_string(), cx.theme.muted),
        Some("Device is currently in use") => (cx.t("usb.inUse").to_string(), RED),
        Some(err) => (err.to_string(), RED),
    };
    ui.label(&msg, 11.5, 500, r[0], r[2], y + 8.0, Align::Start, c);
    18.0
}

impl DockWidget for Tray {
    fn width(&mut self, cx: &Cx, _m: &mut dyn Measure, _span: Span, size: &Size) -> f32 {
        let (inline, overflow) = self.split(cx);
        if inline.is_empty() {
            return chevron_width(size);
        }
        let cells = inline.len() + usize::from(self.chevron(cx, &inline, &overflow));
        cells as f32 * cell(size) + 8.0
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], _span: Span) {
        let cx = ui.cx;
        let (inline, overflow) = self.split(cx);
        let chevron = self.chevron(cx, &inline, &overflow);
        ui.card(r, false);
        let (muted, hover_c) = (ui.t().muted, ui.t().card_hover);
        let cell = cell(cx.size);
        let mut tip: Option<([f32; 4], String)> = None;
        for (i, icon) in inline.iter().enumerate() {
            let b = [ui.at(r, 4.0 + i as f32 * cell, cell), r[1], cell, r[3]];
            let id = text(icon, "id").to_string();
            let hovered = ui.hovered(b);
            if hovered || self.menu.as_deref() == Some(&id) {
                ui.quad(Quad::new(b[0] + 2.0, b[1] + 3.0, b[2] - 4.0, b[3] - 6.0, hover_c).radius(8.0));
            }
            let d = cell * 0.64;
            let inner = [b[0] + (cell - d) / 2.0, b[1] + (b[3] - d) / 2.0, d, d];
            match icon.get("iconPng").and_then(Value::as_str) {
                Some(png) => ui.app_icon(png, inner),
                None => ui.glyph(glyph::LAYERS, d * 0.85, b[0] + cell / 2.0, b[1] + b[3] / 2.0, muted),
            }
            if hovered {
                tip = Some((b, text(icon, "name").to_string()));
            }
            ui.a11y_name(text(icon, "name"));
            if ui.clicked(b) {
                self.menu = None;
                ui.act(Act::Tray(id, Action::Open));
                if ui.open {
                    ui.toggle_flyout = true;
                }
            } else if ui.clicked_with(b, Button::Right) {
                // The app's menu, in the flyout card (the grid there holds only the overflow icons).
                self.menu = Some(id);
                self.menu_fresh = true;
                if !ui.open {
                    ui.toggle_flyout = true;
                }
            }
        }
        if chevron {
            let b = if inline.is_empty() {
                r
            } else {
                [ui.at(r, 4.0 + inline.len() as f32 * cell, cell), r[1], cell, r[3]]
            };
            if ui.hovered(b) && !inline.is_empty() {
                ui.quad(Quad::new(b[0] + 2.0, b[1] + 3.0, b[2] - 4.0, b[3] - 6.0, hover_c).radius(8.0));
            }
            // The chevron points where the card opens: up from a bottom bar, down from a top one, out of a column.
            let g = match cx.settings.position.as_str() {
                "top" => glyph::DOWN,
                "left" => glyph::CHEVRON_RIGHT,
                "right" => glyph::CHEVRON_LEFT,
                _ => glyph::UP,
            };
            ui.glyph(g, 13.0, b[0] + b[2] / 2.0, b[1] + b[3] / 2.0 - 1.0, muted);
            ui.a11y_name(cx.t("tray.showHidden"));
            if ui.clicked(b) {
                ui.toggle_flyout = true;
            }
        }
        // Hover name over the icon, like the flyout grid's. A side column's fold would stretch a label drawn
        // outside the tile, so there the name waits in the card's menu.
        if let Some((b, name)) = tip.filter(|(_, n)| !n.is_empty() && !cx.settings.side()) {
            let small = cx.size.small;
            let w = (ui.measure(&name, small, 500) + 16.0).min(240.0);
            let x = (b[0] + b[2] / 2.0 - w / 2.0).max(4.0);
            let y = if cx.settings.position == "top" { r[1] + r[3] + 8.0 } else { r[1] - small - 17.0 };
            let menu = cx.theme.menu;
            ui.quad(Quad::new(x, y, w, small + 9.0, [menu[0], menu[1], menu[2], 0.97]).radius(6.0).border(1.0, cx.theme.border));
            ui.label(&name, small, 500, x + 8.0, w - 16.0, y + (small + 9.0) / 2.0, Align::Center, cx.theme.text);
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(COLUMNS as f32 * CELL + (COLUMNS as f32 - 1.0) * GAP + 2.0 * 16.0 + 24.0)
    }

    fn opened(&mut self, _acts: &mut Vec<Act>) {
        // A menu asked for from an inline icon survives the opening it caused; a stale one does not.
        if !std::mem::take(&mut self.menu_fresh) {
            self.menu = None;
        }
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let (text_c, muted_c, hover_c) = (cx.theme.text, cx.theme.muted, cx.theme.card_hover);
        let tray = cx.data.get("tray");
        let (inline, overflow) = self.split(cx);
        // On the bar the promoted icons are already showing: the grid holds the overflow. Off, it holds them all.
        let icons: Vec<&Value> = if self.on_bar { overflow } else { inline.into_iter().chain(overflow).collect() };
        let mut y = r[1];
        if icons.is_empty() && self.menu.is_none() && drives(cx).is_empty() {
            ui.label(cx.t(if tray.is_null() { "tray.loading" } else { "tray.none" }), cx.size.small, 400, r[0], r[2], y + 10.0, Align::Center, muted_c);
            y += 24.0;
        }
        let grid_w = COLUMNS as f32 * CELL + (COLUMNS as f32 - 1.0) * GAP;
        let gx = r[0] + (r[2] - grid_w) / 2.0;
        let mut tip: Option<([f32; 4], String)> = None;
        for (i, icon) in icons.iter().enumerate() {
            let (col, row) = (i % COLUMNS, i / COLUMNS);
            // Reading order: the first icon at the reading start.
            let col = if cx.rtl { COLUMNS - 1 - col } else { col };
            let b = [gx + col as f32 * (CELL + GAP), y + row as f32 * (CELL + GAP), CELL, CELL];
            let id = text(icon, "id").to_string();
            let hovered = ui.hovered(b);
            if hovered || self.menu.as_deref() == Some(&id) {
                ui.quad(Quad::new(b[0] - 3.0, b[1] - 3.0, b[2] + 6.0, b[3] + 6.0, hover_c).radius(8.0));
            }
            let inner = [b[0] + 3.0, b[1] + 3.0, CELL - 6.0, CELL - 6.0];
            match icon.get("iconPng").and_then(Value::as_str) {
                Some(png) => ui.app_icon(png, inner),
                None => ui.glyph(glyph::LAYERS, 15.0, b[0] + CELL / 2.0, b[1] + CELL / 2.0, muted_c),
            }
            if hovered {
                tip = Some((b, text(icon, "name").to_string()));
            }
            if ui.clicked(b) {
                self.menu = None;
                ui.act(Act::Tray(id.clone(), Action::Open));
                ui.close_flyout = true;
            } else if ui.clicked_with(b, Button::Right) {
                self.menu = if self.menu.as_deref() == Some(&id) { None } else { Some(id) };
            }
        }
        if !icons.is_empty() {
            y += icons.len().div_ceil(COLUMNS) as f32 * (CELL + GAP) - GAP;
        }
        // The app's own menu (Open · Settings · Quit), under the grid. Its icon may be inline on the bar
        // (right-clicked there) rather than in the grid.
        if let Some(id) = self.menu.clone() {
            let (inline, _) = self.split(cx);
            if let Some(icon) = icons.iter().chain(inline.iter()).find(|i| text(i, "id") == id) {
                y += 10.0;
                ui.hairline(r[0], y, r[2]);
                y += 6.0;
                ui.label(text(icon, "name"), cx.size.small, 600, r[0] + 4.0, r[2] - 8.0, y + 10.0, Align::Start, text_c);
                y += 22.0;
                for (action, key, g, danger) in [(Action::Open, "tray.open", glyph::OPEN, false), (Action::Settings, "tray.settings", glyph::SETTINGS, false), (Action::Quit, "tray.quit", glyph::POWER, true)] {
                    let b = [r[0], y, r[2], 30.0];
                    let c = if danger { RED } else { text_c };
                    if ui.row(b) {
                        ui.act(Act::Tray(id.clone(), action));
                        self.menu = None;
                        if action == Action::Quit {
                            // The card stays open: several apps can be quit in a row.
                            self.quitting.push((id.clone(), std::time::Instant::now()));
                        } else {
                            ui.close_flyout = true;
                        }
                    }
                    ui.glyph(g, 13.0, ui.at(b, 10.0, 14.0) + 7.0, y + 15.0, with_alpha(c, 0.8));
                    ui.label(cx.t(key), cx.size.small, 500, ui.at(b, 32.0, b[2] - 40.0), b[2] - 40.0, y + 15.0, Align::Start, c);
                    y += 30.0;
                }
            } else {
                self.menu = None;
            }
        }
        let usb = drives(cx);
        if !usb.is_empty() {
            y += 12.0;
            ui.label(cx.t("widget.usb.name"), 11.0, 600, r[0], r[2], y + 6.0, Align::Start, muted_c);
            y += 16.0;
            y += drive_rows(ui, r, y, &usb);
            y += eject_status(ui, r, y);
        }
        // Hover name, over the grid (drawn last). The top row's name goes below its icon: above it is outside
        // the card, where the clip cut the name off. A name flipped below the last thing in the card (a single
        // row, no menu or drives under it) stretches the card to hold it instead of clipping at the bottom.
        if let Some((b, name)) = tip.filter(|(_, n)| !n.is_empty()) {
            let small = cx.size.small;
            let w = (ui.measure(&name, small, 500) + 16.0).min(r[2]);
            let x = (b[0] + b[2] / 2.0 - w / 2.0).clamp(r[0], r[0] + r[2] - w);
            let ty = tip_y(b[1], b[3], small, r[1]);
            let menu = cx.theme.menu;
            ui.quad(Quad::new(x, ty, w, small + 9.0, [menu[0], menu[1], menu[2], 0.97]).radius(6.0).border(1.0, cx.theme.border));
            ui.label(&name, small, 500, x + 8.0, w - 16.0, ty + (small + 9.0) / 2.0, Align::Center, text_c);
            y = y.max(ty + small + 9.0);
        }
        y - r[1]
    }

    fn needs(&self, open: bool) -> Vec<Need> {
        // Inline icons (and the chevron's USB drives) are read while the card is closed too.
        if open || self.on_bar { vec![Need::Tray, Need::Usb] } else { Vec::new() }
    }
}

#[derive(Default)]
struct Usb;

impl DockWidget for Usb {
    fn width(&mut self, _cx: &Cx, _m: &mut dyn Measure, _span: Span, size: &Size) -> f32 {
        chevron_width(size) + 4.0
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], _span: Span) {
        let cx = ui.cx;
        let count = drives(cx).len();
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let c = if count > 0 { cx.theme.text } else { cx.theme.muted };
        ui.glyph(glyph::USB, 17.0, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, c);
        if count > 0 {
            // Count badge at the top end corner.
            let n = count.to_string();
            let w = (ui.measure(&n, 9.5, 700) + 8.0).max(15.0);
            let x = ui.at(r, r[2] - 4.0 - w, w);
            let accent = cx.theme.accent;
            ui.quad(Quad::new(x, r[1] + 4.0, w, 15.0, accent).radius(7.5));
            ui.label_ltr(&n, 9.5, 700, x, w, r[1] + 11.5, Align::Center, [1.0; 4]);
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(300.0)
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let (text_c, muted_c) = (cx.theme.text, cx.theme.muted);
        let mut y = r[1];
        ui.label(cx.t("widget.usb.name"), cx.size.font, 600, r[0], r[2], y + 9.0, Align::Start, text_c);
        y += 26.0;
        let usb = cx.data.get("usb");
        let list = drives(cx);
        if usb.is_null() || list.is_empty() {
            ui.label(cx.t(if usb.is_null() { "common.loading" } else { "usb.none" }), 12.0, 400, r[0], r[2], y + 18.0, Align::Center, muted_c);
            y += 40.0;
        } else {
            y += drive_rows(ui, r, y, &list);
        }
        y += eject_status(ui, r, y);
        y - r[1]
    }

    fn needs(&self, _open: bool) -> Vec<Need> {
        vec![Need::Usb]
    }
}

#[cfg(test)]
mod tests {
    use super::{partition, tip_y};

    #[test]
    fn promoted_icons_sit_inline_and_the_rest_overflow() {
        // promoted, hidden, promoted, hidden
        let hidden = [false, true, false, true];
        assert_eq!(partition(&hidden, true, 8), (vec![0, 2], vec![1, 3]));
        // Off: the chevron holds everything, as before.
        assert_eq!(partition(&hidden, false, 8), (vec![], vec![0, 1, 2, 3]));
        // The cap sends extra promoted icons to the grid instead of stretching the bar.
        assert_eq!(partition(&[false; 10], true, 8), ((0..8).collect::<Vec<_>>(), vec![8, 9]));
        // A side column keeps one inline.
        assert_eq!(partition(&hidden, true, 1), (vec![0], vec![1, 2, 3]));
        assert_eq!(partition(&[], true, 8), (vec![], vec![]));
    }

    #[test]
    fn hover_name_stays_inside_the_card() {
        // Content top 100, 28 px cells on a 38 px pitch, small font 11 (name 20 tall).
        // Top row: above would start at 77, outside the card — the name goes below the icon.
        assert_eq!(tip_y(100.0, 28.0, 11.0, 100.0), 131.0);
        // Second row has room: above, as before.
        assert_eq!(tip_y(138.0, 28.0, 11.0, 100.0), 115.0);
        // A bigger small font eats the room a row lower down too.
        assert_eq!(tip_y(138.0, 28.0, 30.0, 100.0), 169.0);
        // Exactly fitting above the content top stays above.
        assert_eq!(tip_y(123.0, 28.0, 11.0, 100.0), 100.0);
    }
}
