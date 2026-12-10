//! Pomodoro, Stopwatch, Todos, Quick Notes and Quick Folders (UtilityWidgets.tsx; Clock and World Clocks are in
//! clock.rs). Timers wake the dock only while they run; todos and notes live in the core's SQLite tables.
//
// shortcut: Pomodoro and Stopwatch keep their state in memory (the WebView used localStorage), so a restart drops a
// running timer.

use std::time::{Duration, Instant};

use lucent_render::Quad;
use serde_json::Value;

use super::data::{flag, list, num, text};
use super::format;
use super::caret::Caret;
use super::ui::{GREEN, KeyIn, RED, Ui, glyph};
use super::{Act, Cx, DockWidget, Span};
use crate::ui::paint::Align;

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    Some(match id {
        "pomodoro" => Box::new(Pomodoro::default()),
        "stopwatch" => Box::new(Stopwatch::default()),
        "todos" => Box::new(Todos::default()),
        "notes" => Box::new(Notes::default()),
        "folders" => Box::new(Folders),
        _ => return None,
    })
}

/// A two-line tile body (title + muted line) after a glyph, as most utility tiles draw it.
fn two_lines(ui: &mut Ui, r: [f32; 4], x: f32, w: f32, title: &str, sub: &str) {
    let cx = ui.cx;
    let cy = r[1] + r[3] / 2.0;
    ui.label(title, cx.size.font, 600, ui.at(r, x, w), w, cy - crate::widgets::ls(7.0), Align::Start, cx.theme.text);
    ui.label(sub, cx.size.small, 400, ui.at(r, x, w), w, cy + crate::widgets::ls(8.0), Align::Start, cx.theme.muted);
}

// ---------------------------------------------------------------- Pomodoro

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Focus,
    Break,
}

/// Focus n -> break n -> focus n + 1, four rounds then back to 1.
fn next_phase(phase: Phase, round: u32) -> (Phase, u32) {
    match phase {
        Phase::Focus => (Phase::Break, round),
        Phase::Break => (Phase::Focus, if round >= 4 { 1 } else { round + 1 }),
    }
}

#[derive(Debug)]
struct Pomodoro {
    phase: Phase,
    round: u32,
    ends: Option<Instant>,
    /// Left when paused; None = a full round of the current phase (its length follows Settings).
    remaining: Option<Duration>,
}

impl Default for Pomodoro {
    fn default() -> Self {
        Pomodoro { phase: Phase::Focus, round: 1, ends: None, remaining: None }
    }
}

impl Pomodoro {
    fn total(&self, cx: &Cx) -> Duration {
        let m = if self.phase == Phase::Focus { cx.settings.pomodoro_focus_minutes } else { cx.settings.pomodoro_break_minutes };
        Duration::from_secs(m.max(1) as u64 * 60)
    }

    fn left(&self, cx: &Cx) -> Duration {
        match self.ends {
            Some(e) => e.saturating_duration_since(Instant::now()),
            None => self.remaining.unwrap_or_else(|| self.total(cx)),
        }
    }

    /// The running phase ran out: the next one waits for a click, as in the WebView.
    fn finish(&mut self, cx: &Cx) -> crate::toast::Toast {
        let focus_done = self.phase == Phase::Focus;
        let title = if focus_done { cx.tf("pomodoro.focusDone", &[("round", &self.round.to_string())]) } else { cx.t("pomodoro.breakDone").to_string() };
        (self.phase, self.round) = next_phase(self.phase, self.round);
        self.ends = None;
        self.remaining = None;
        let subtitle = if focus_done {
            cx.tf("pomodoro.takeBreak", &[("minutes", &cx.settings.pomodoro_break_minutes.to_string())])
        } else {
            cx.tf("pomodoro.ready", &[("round", &self.round.to_string())])
        };
        crate::toast::Toast::new(format!("pomodoro-{}", cx.now.timestamp_millis()), "system", title, Some(subtitle))
    }
}

impl DockWidget for Pomodoro {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if self.ends.is_some_and(|e| Instant::now() >= e) {
            let toast = self.finish(cx);
            ui.act(Act::Toast(toast));
        }
        ui.card(r, false);
        let running = self.ends.is_some();
        let left = self.left(cx);
        let total = self.total(cx);
        let color = if self.phase == Phase::Focus { RED } else { GREEN };
        let cy = r[1] + r[3] / 2.0;
        let one = span == Span::One;
        // Buttons at the reading end: play / pause (28), reset (24) on 2x1.
        let play = [ui.at(r, r[2] - 8.0 - if one { 28.0 } else { 28.0 + 4.0 + 24.0 }, 28.0), cy - crate::widgets::ls(14.0), 28.0, 28.0];
        if ui.icon_button(play, if running { glyph::PAUSE } else { glyph::PLAY }, 12.0, [1.0; 4], Some(color)) {
            if running {
                self.remaining = Some(left);
                self.ends = None;
            } else {
                self.ends = Some(Instant::now() + left);
            }
        }
        let mut text_w = r[2] - 10.0 - 8.0 - 28.0 - 6.0;
        if !one {
            let reset = [ui.at(r, r[2] - 8.0 - 24.0, 24.0), cy - crate::widgets::ls(12.0), 24.0, 24.0];
            if ui.icon_button(reset, glyph::REFRESH, 12.0, cx.theme.text, None) {
                *self = Pomodoro::default();
            }
            text_w -= 28.0;
        }
        let label = if self.phase == Phase::Focus { cx.tf("pomodoro.focus", &[("round", &self.round.to_string())]) } else { cx.t("pomodoro.break").to_string() };
        let big = cx.size.font + 4.0;
        let top = if one { cy - crate::widgets::ls(7.0) } else { cy - crate::widgets::ls(11.0) };
        ui.label(&label, cx.size.small, 400, ui.at(r, 10.0, text_w), text_w, top - 2.0, Align::Start, cx.theme.muted);
        let clock = format::clock(left.as_secs_f64().ceil());
        ui.label_ltr(&clock, big, 600, ui.at(r, 10.0, text_w), text_w, top + big * 0.75, if cx.rtl { Align::End } else { Align::Start }, if running { color } else { cx.theme.text });
        if !one {
            let frac = 1.0 - left.as_secs_f32() / total.as_secs_f32().max(1.0);
            ui.progress([ui.at(r, 10.0, text_w), top + big * 0.75 + 11.0, text_w, 3.0], frac.clamp(0.0, 1.0), color);
        }
    }

    fn tick(&self, _cx: &Cx, _open: bool) -> Option<f32> {
        // The seconds while it runs (and its end on time); nothing while stopped.
        self.ends.map(|e| e.saturating_duration_since(Instant::now()).as_secs_f32().fract().max(0.02) + 0.01)
    }
}

// ---------------------------------------------------------------- Stopwatch

#[derive(Default, Debug)]
struct Stopwatch {
    started: Option<Instant>,
    accumulated: Duration,
}

impl Stopwatch {
    fn elapsed(&self) -> Duration {
        self.accumulated + self.started.map_or(Duration::ZERO, |s| s.elapsed())
    }
}

impl DockWidget for Stopwatch {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        ui.card(r, false);
        let cy = r[1] + r[3] / 2.0;
        let e = self.elapsed();
        let running = self.started.is_some();
        let show_reset = span != Span::One || (!running && e > Duration::ZERO);
        let mut end = r[2] - 8.0;
        if show_reset {
            let b = [ui.at(r, end - 24.0, 24.0), cy - crate::widgets::ls(12.0), 24.0, 24.0];
            if ui.icon_button(b, glyph::REFRESH, 11.0, cx.theme.text, None) {
                *self = Stopwatch::default();
            }
            end -= 24.0 + 6.0;
        }
        let b = [ui.at(r, end - 24.0, 24.0), cy - crate::widgets::ls(12.0), 24.0, 24.0];
        if ui.icon_button(b, if running { glyph::PAUSE } else { glyph::PLAY }, 11.0, [1.0; 4], Some(cx.theme.accent)) {
            match self.started.take() {
                Some(s) => self.accumulated += s.elapsed(),
                None => self.started = Some(Instant::now()),
            }
        }
        end -= 24.0 + 6.0;
        let e = self.elapsed();
        let big = cx.size.font + 4.0;
        let main = format::clock(e.as_secs_f64());
        let tenths = format!(".{}", e.subsec_millis() / 100);
        let w = end - 10.0;
        // Never mirrored (a clock); fixed slots so the digits never push the tenths around.
        let mw = ui.measure(&"0".repeat(main.len().saturating_sub(1)), big, 600) + ui.measure(":", big, 600);
        let x = ui.at(r, 10.0, w.min(mw + 16.0));
        ui.label_ltr(&main, big, 600, x, mw + 1.0, cy, Align::Start, cx.theme.text);
        ui.label_ltr(&tenths, cx.size.small, 400, x + mw + 1.0, 16.0, cy + crate::widgets::ls(3.0), Align::Start, cx.theme.muted);
    }

    fn tick(&self, _cx: &Cx, _open: bool) -> Option<f32> {
        self.started.map(|_| 0.1)
    }
}

// ---------------------------------------------------------------- Todos

#[derive(Default)]
struct Todos {
    asked: bool,
    draft: String,
    caret: Caret,
}

impl Todos {
    fn topic(cx: &Cx) -> String {
        format!("todos:{}", cx.instance)
    }
}

impl DockWidget for Todos {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if !self.asked {
            self.asked = true;
            ui.act(Act::LoadTodos(cx.instance.to_string()));
        }
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let d = cx.data.get(&Self::topic(cx));
        let items = list(d, "items");
        let pending: Vec<&Value> = items.iter().filter(|t| !flag(t, "done")).collect();
        let cy = r[1] + r[3] / 2.0;
        let accent = cx.theme.accent;
        ui.glyph(glyph::LIST, 17.0, ui.at(r, 10.0, 17.0) + 8.5, cy, accent);
        let x = 10.0 + 17.0 + 8.0;
        let w = r[2] - x - 10.0;
        let title = if pending.is_empty() { cx.t("todos.allDone").to_string() } else { cx.tf("todos.count", &[("count", &pending.len().to_string())]) };
        match (span != Span::One).then(|| pending.first()).flatten() {
            Some(first) => {
                ui.label(&title, cx.size.font, 600, ui.at(r, x, w), w, cy - crate::widgets::ls(7.0), Align::Start, cx.theme.text);
                // The first open task, with a ring that marks it done.
                let line = [ui.at(r, x, w), cy + crate::widgets::ls(1.0), w, 14.0];
                let dot = [ui.at(line, 0.0, 9.0), cy + crate::widgets::ls(3.5), 9.0, 9.0];
                let muted = cx.theme.muted;
                let hover = ui.hovered(line);
                ui.quad(Quad::new(dot[0], dot[1], 9.0, 9.0, if hover { with(accent, 0.25) } else { [0.0; 4] }).radius(4.5).border(1.0, muted));
                ui.label(text(first, "text"), cx.size.small, 400, ui.at(line, 13.0, w - 13.0), w - 13.0, cy + crate::widgets::ls(8.0), Align::Start, muted);
                if ui.clicked(line) {
                    ui.toggle_flyout = false;
                    if let Some(id) = num(first, "id") {
                        ui.act(Act::TodoDone(cx.instance.to_string(), id as i64, true));
                    }
                }
            }
            None => {
                ui.label(&title, cx.size.font, 600, ui.at(r, x, w), w, cy, Align::Start, cx.theme.text);
            }
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(300.0)
    }

    fn opened(&mut self, _acts: &mut Vec<Act>) {
        self.draft.clear();
    }

    fn wants_focus(&self) -> bool {
        true
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let list_id = cx.instance.to_string();
        for k in ui.keys() {
            match k {
                KeyIn::Text(t) if self.draft.chars().count() + t.chars().count() > 500 => {}
                KeyIn::Enter if !self.draft.trim().is_empty() => {
                    ui.act(Act::TodoAdd(list_id.clone(), std::mem::take(&mut self.draft)));
                }
                KeyIn::Escape => ui.close_flyout = true,
                k => {
                    self.caret.key(&mut self.draft, &k);
                }
            }
        }
        let (text_c, muted, faint, accent) = (cx.theme.text, cx.theme.muted, cx.theme.faint, cx.theme.accent);
        let mut y = r[1];
        let field = [r[0], y, r[2] - 32.0 - 6.0, 32.0];
        let field = [ui.at(r, 0.0, field[2]), y, field[2], 32.0];
        ui.text_field(field, &self.draft, cx.t("todos.placeholder"), Some(&mut self.caret), 12.5);
        let add = [ui.at(r, r[2] - 32.0, 32.0), y, 32.0, 32.0];
        if ui.icon_button(add, glyph::ADD, 14.0, [1.0; 4], Some(accent)) && !self.draft.trim().is_empty() {
            ui.act(Act::TodoAdd(list_id.clone(), std::mem::take(&mut self.draft)));
        }
        y += 32.0 + 8.0;
        let d = cx.data.get(&format!("todos:{list_id}"));
        if let Some(e) = d.get("error").and_then(Value::as_str) {
            ui.label(e, 11.0, 400, r[0], r[2], y + 6.0, Align::Start, super::ui::RED);
            y += 16.0;
        }
        let items = list(d, "items");
        if items.is_empty() {
            ui.label(cx.t("todos.empty"), 12.5, 400, r[0], r[2], y + 12.0, Align::Start, muted);
            y += 26.0;
        }
        let row_h = 26.0;
        let view_h = (items.len() as f32 * row_h).min(280.0);
        let body = [r[0], y, r[2], view_h];
        ui.scroll(1, body, items.len() as f32 * row_h, |ui, off| {
            for (i, t) in items.iter().enumerate() {
                let ry = body[1] - off + i as f32 * row_h;
                if ry + row_h < body[1] || ry > body[1] + body[3] {
                    continue;
                }
                let row = [r[0], ry, r[2], row_h - 2.0];
                let hover = ui.hovered(row);
                if hover {
                    let c = ui.t().card;
                    ui.quad(Quad::new(row[0], row[1], row[2], row[3], c).radius(8.0));
                }
                let done = flag(t, "done");
                let id = num(t, "id").unwrap_or(0.0) as i64;
                let cyr = ry + row_h / 2.0 - 1.0;
                let check = [ui.at(row, 6.0, 16.0), cyr - 8.0, 16.0, 16.0];
                ui.quad(Quad::new(check[0], check[1], 16.0, 16.0, if done { accent } else { [0.0; 4] }).radius(8.0).border(1.0, if done { accent } else { muted }));
                if done {
                    ui.glyph(glyph::CHECK, 9.0, check[0] + 8.0, cyr, [1.0; 4]);
                }
                if ui.clicked(check) {
                    ui.act(Act::TodoDone(list_id.clone(), id, !done));
                }
                let tw = r[2] - 6.0 - 16.0 - 8.0 - 26.0;
                let tx = ui.at(row, 6.0 + 16.0 + 8.0, tw);
                let w = ui.label(text(t, "text"), 12.5, 400, tx, tw, cyr, Align::Start, if done { faint } else { text_c });
                if done {
                    let lx = if cx.rtl { tx + tw - w } else { tx };
                    ui.quad(Quad::new(lx, cyr, w, 1.0, faint));
                }
                if hover {
                    let del = [ui.at(row, r[2] - 22.0, 20.0), cyr - 10.0, 20.0, 20.0];
                    if ui.icon_button(del, glyph::CLOSE, 10.0, muted, None) {
                        ui.act(Act::TodoDelete(list_id.clone(), id));
                    }
                }
            }
        });
        y += view_h;
        if items.iter().any(|t| flag(t, "done")) {
            y += 6.0;
            let line = cx.t("todos.clear");
            let w = ui.measure(line, cx.size.small, 400) + 16.0;
            let b = [ui.at(r, 0.0, w), y, w, 18.0];
            let c = if ui.hovered(b) { text_c } else { muted };
            ui.glyph(glyph::DELETE, 10.0, ui.at(b, 0.0, 10.0) + 5.0, y + 9.0, c);
            ui.label(line, cx.size.small, 400, ui.at(b, 14.0, w - 14.0), w - 14.0, y + 9.0, Align::Start, c);
            if ui.clicked(b) {
                ui.act(Act::TodoClearDone(list_id.clone()));
            }
            y += 18.0;
        }
        y - r[1]
    }
}

fn with(c: lucent_render::Rgba, a: f32) -> lucent_render::Rgba {
    [c[0], c[1], c[2], c[3] * a]
}

// ---------------------------------------------------------------- Quick Notes

#[derive(Default)]
struct Notes {
    asked: bool,
    /// The text being edited (None: show the stored note).
    text: Option<String>,
    /// Last keystroke not yet saved.
    dirty: Option<Instant>,
}

/// Saved 400 ms after the last keystroke (and when the flyout closes), as the WebView's debounce.
const NOTE_DEBOUNCE: Duration = Duration::from_millis(400);

impl Notes {
    fn stored<'a>(cx: &'a Cx) -> &'a str {
        cx.data.get(&format!("note:{}", cx.instance)).as_str().unwrap_or("")
    }

    fn flush(&mut self, ui: &mut Ui) {
        if self.dirty.take().is_some() {
            if let Some(t) = &self.text {
                ui.act(Act::NoteSave(ui.cx.instance.to_string(), t.clone()));
            }
        }
    }
}

impl DockWidget for Notes {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], _span: Span) {
        let cx = ui.cx;
        if !self.asked {
            self.asked = true;
            ui.act(Act::LoadNote(cx.instance.to_string()));
        }
        if !ui.open {
            // Closed with unsaved text: save now, then follow the store again.
            self.flush(ui);
            if self.text.as_deref().is_some_and(|t| t == Self::stored(cx)) {
                self.text = None;
            }
        }
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let cy = r[1] + r[3] / 2.0;
        ui.glyph(glyph::NOTE, 17.0, ui.at(r, 10.0, 17.0) + 8.5, cy, super::ui::AMBER);
        let x = 10.0 + 17.0 + 8.0;
        let w = r[2] - x - 8.0;
        let body = self.text.as_deref().unwrap_or(Self::stored(cx));
        let first = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        two_lines(ui, r, x, w, cx.t("notes.title"), if first.is_empty() { cx.t("notes.hint") } else { first });
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(340.0)
    }

    fn opened(&mut self, _acts: &mut Vec<Act>) {
        self.text = None;
    }

    fn wants_focus(&self) -> bool {
        true
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let keys = ui.keys();
        if !keys.is_empty() {
            let mut t = self.text.take().unwrap_or_else(|| Self::stored(cx).to_string());
            for k in keys {
                match k {
                    KeyIn::Text(s) => t.push_str(&s),
                    KeyIn::Enter => t.push('\n'),
                    KeyIn::Tab => t.push_str("    "),
                    KeyIn::Backspace => {
                        t.pop();
                    }
                    KeyIn::Escape => ui.close_flyout = true,
                    _ => {}
                }
            }
            self.text = Some(t);
            self.dirty = Some(Instant::now());
        }
        if let Some(at) = self.dirty {
            let left = NOTE_DEBOUNCE.saturating_sub(at.elapsed());
            if left.is_zero() {
                self.flush(ui);
            } else {
                ui.wake_in(left.as_secs_f32() + 0.01);
            }
        }
        let (text_c, faint) = (cx.theme.text, cx.theme.faint);
        let body = self.text.clone().unwrap_or_else(|| Self::stored(cx).to_string());
        let saved = self.dirty.is_none() && body == Self::stored(cx);
        ui.label(cx.t("widget.notes.name"), 13.0, 600, ui.at(r, 0.0, r[2] - 90.0), r[2] - 90.0, r[1] + 9.0, Align::Start, text_c);
        ui.label(if saved { cx.t("common.saved") } else { cx.t("common.saving") }, cx.size.small, 400, ui.at(r, r[2] - 90.0, 90.0), 90.0, r[1] + 9.0, Align::End, faint);
        let area = [r[0], r[1] + 24.0, r[2], 220.0];
        let (card, accent) = (cx.theme.card, cx.theme.accent);
        ui.quad(Quad::new(area[0], area[1], area[2], area[3], card).radius(8.0).border(1.0, with(accent, 0.6)));
        // shortcut: lines are not word-wrapped (each is ellipsized) and the caret sits at the end of the text;
        // add a wrapping text layout to the painter if long paragraphs become common.
        let lh = 18.0;
        let lines: Vec<&str> = if body.is_empty() { Vec::new() } else { body.split('\n').collect() };
        let inner = [area[0] + 8.0, area[1] + 6.0, area[2] - 16.0, area[3] - 12.0];
        let content = lines.len().max(1) as f32 * lh;
        // Keep the end (where typing happens) in view.
        let off = (content - inner[3]).max(0.0);
        ui.clipped(inner, |ui| {
            if lines.is_empty() {
                ui.label(cx.t("notes.placeholder"), 12.5, 400, inner[0], inner[2], inner[1] + lh / 2.0, Align::Start, faint);
            }
            let mut end_w = 0.0;
            for (i, l) in lines.iter().enumerate() {
                let cy = inner[1] - off + i as f32 * lh + lh / 2.0;
                end_w = ui.label(l, 12.5, 400, inner[0], inner[2], cy, Align::Start, text_c);
            }
            let n = lines.len().max(1) as f32;
            let cy = inner[1] - off + (n - 1.0) * lh + lh / 2.0;
            let x = if cx.rtl { inner[0] + inner[2] - end_w - 2.0 } else { inner[0] + end_w + 1.0 };
            ui.quad(Quad::new(x, cy - crate::widgets::ls(7.5), 1.5, 15.0, accent));
        });
        24.0 + 220.0
    }
}

// ---------------------------------------------------------------- Quick folders

struct Folders;

const FOLDERS: [(&str, &str, &str, char); 4] = [
    ("downloads", "folders.downloads", "folders.downloads", glyph::DOWNLOAD),
    ("screenshots", "folders.screenshots", "folders.screenshotsShort", glyph::PHOTO),
    ("recent", "folders.recent", "folders.recentShort", glyph::HISTORY),
    ("recycle-bin", "folders.recycle", "folders.recycle", glyph::DELETE),
];

impl DockWidget for Folders {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        ui.card(r, false);
        let shown = if span == Span::One { &FOLDERS[..2] } else { &FOLDERS[..] };
        let inner = [r[0] + 4.0, r[1] + 4.0, r[2] - 8.0, r[3] - 8.0];
        let gap = 2.0;
        let bw = (inner[2] - gap * (shown.len() as f32 - 1.0)) / shown.len() as f32;
        for (i, (id, _label, short, g)) in shown.iter().enumerate() {
            let b = [ui.at(inner, i as f32 * (bw + gap), bw), inner[1], bw, inner[3]];
            let hover = ui.hovered(b);
            if hover {
                let c = cx.theme.card_hover;
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], c).radius(10.0));
            }
            let labelled = span == Span::Three;
            let gy = if labelled { b[1] + b[3] / 2.0 - 6.0 } else { b[1] + b[3] / 2.0 };
            ui.glyph(*g, 15.0, b[0] + bw / 2.0, gy, cx.theme.muted);
            if labelled {
                ui.label(cx.t(short), cx.size.small - 1.0, 400, b[0] + 2.0, bw - 4.0, gy + 15.0, Align::Center, cx.theme.text);
            }
            if ui.clicked(b) {
                ui.act(Act::OpenTarget(id.to_string()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pomodoro_rounds_cycle_like_the_webview() {
        assert_eq!(next_phase(Phase::Focus, 4), (Phase::Break, 4));
        assert_eq!(next_phase(Phase::Break, 4), (Phase::Focus, 1));
        assert_eq!(next_phase(Phase::Break, 2), (Phase::Focus, 3));
        let s = Stopwatch { started: None, accumulated: Duration::from_millis(65_400) };
        assert_eq!(format::clock(s.elapsed().as_secs_f64()), "01:05");
        assert_eq!(s.elapsed().subsec_millis() / 100, 4);
    }
}
