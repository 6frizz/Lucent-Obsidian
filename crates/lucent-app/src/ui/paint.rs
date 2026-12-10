//! Scene builder shared by the dock and its widgets: CSS px in, physical px out, with an optional clip rect
//! (scrolling lists, flyouts) applied to quads and strings alike.

use lucent_render::{Quad, Rgba, TextDraw, TextStyle};

use crate::dock::Measure;

pub struct Painter {
    /// CSS -> physical px.
    pub s: f32,
    pub quads: Vec<Quad>,
    pub texts: Vec<TextDraw>,
    /// The whole window, physical px `[left, top, right, bottom]`.
    pub window: [f32; 4],
    /// Current clip, CSS px `[x, y, w, h]` (None = the window).
    clip: Option<[f32; 4]>,
}

/// Horizontal alignment of a string in its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
}

impl Painter {
    pub fn new(s: f32, window: (f32, f32)) -> Painter {
        Painter { s, quads: Vec::new(), texts: Vec::new(), window: [0.0, 0.0, window.0 * s, window.1 * s], clip: None }
    }

    /// The clip in physical `[left, top, right, bottom]`.
    fn clip_px(&self) -> [f32; 4] {
        match self.clip {
            Some([x, y, w, h]) => {
                let s = self.s;
                [(x * s).max(self.window[0]), (y * s).max(self.window[1]), ((x + w) * s).min(self.window[2]), ((y + h) * s).min(self.window[3])]
            }
            None => self.window,
        }
    }

    /// Clip everything painted from now to `r` (inside any clip already set); returns the clip to restore.
    pub fn push_clip(&mut self, r: [f32; 4]) -> Option<[f32; 4]> {
        let old = self.clip;
        self.clip = Some(match old {
            Some(o) => {
                let (l, t) = (r[0].max(o[0]), r[1].max(o[1]));
                let (rr, b) = ((r[0] + r[2]).min(o[0] + o[2]), (r[1] + r[3]).min(o[1] + o[3]));
                [l, t, (rr - l).max(0.0), (b - t).max(0.0)]
            }
            None => r,
        });
        old
    }

    pub fn pop_clip(&mut self, old: Option<[f32; 4]>) {
        self.clip = old;
    }

    /// Run `f` with everything it paints clipped to `r`.
    pub fn clipped<T>(&mut self, r: [f32; 4], f: impl FnOnce(&mut Painter) -> T) -> T {
        let old = self.push_clip(r);
        let out = f(self);
        self.pop_clip(old);
        out
    }

    pub fn quad(&mut self, mut q: Quad) {
        let s = self.s;
        q.rect = q.rect.map(|v| v * s);
        q.shape[0] *= s;
        q.shape[1] *= s;
        q.shape[2] *= s;
        q.tex[2] *= s;
        if self.clip.is_some() {
            q = q.clipped(self.clip_px());
        }
        self.quads.push(q);
    }

    pub fn style(&self, size: f32, weight: u16, icons: bool) -> TextStyle {
        TextStyle { size: size * self.s, weight, icons }
    }

    /// Width of `text`, CSS px.
    pub fn measure(&self, m: &mut dyn Measure, text: &str, size: f32, weight: u16, icons: bool) -> f32 {
        m.measure(text, self.style(size, weight, icons))[0] / self.s
    }

    /// `text` vertically centred on `cy`; `x` is its start edge, or its end edge when `from_end`. Returns its width.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, m: &mut dyn Measure, text: &str, size: f32, weight: u16, icons: bool, x: f32, cy: f32, from_end: bool, color: Rgba) -> f32 {
        let style = self.style(size, weight, icons);
        let [w, h] = m.measure(text, style);
        let left = if from_end { x * self.s - w } else { x * self.s };
        let clip = self.clip_px();
        self.texts.push(TextDraw { text: text.to_string(), style, x: left.round(), y: (cy * self.s - h / 2.0).round(), color, clip });
        w / self.s
    }

    /// `text` in the box `[x, w]` centred on `cy`, aligned, shortened with « … » when it does not fit. Returns its width.
    #[allow(clippy::too_many_arguments)]
    pub fn label(&mut self, m: &mut dyn Measure, text: &str, size: f32, weight: u16, x: f32, w: f32, cy: f32, align: Align, color: Rgba) -> f32 {
        if w <= 1.0 || text.is_empty() {
            return 0.0;
        }
        let style = self.style(size, weight, false);
        let fitted = ellipsize(text, w, |t| m.measure(t, style)[0] / self.s);
        let tw = m.measure(&fitted, style)[0] / self.s;
        let left = match align {
            Align::Start => x,
            Align::Center => x + (w - tw) / 2.0,
            Align::End => x + w - tw,
        };
        self.text(m, &fitted, size, weight, false, left, cy, false, color)
    }

    /// One icon-font glyph centred in the square `[cx, cy]` of `size`.
    pub fn glyph(&mut self, m: &mut dyn Measure, glyph: char, size: f32, cx: f32, cy: f32, color: Rgba) {
        let g = glyph.to_string();
        let w = self.measure(m, &g, size, 400, true);
        self.text(m, &g, size, 400, true, cx - w / 2.0, cy, false, color);
    }
}

/// `text` cut to fit `max` px (measured by `width`), with « … » when shortened.
pub fn ellipsize(text: &str, max: f32, mut width: impl FnMut(&str) -> f32) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    // Binary search on the kept prefix length.
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if width(&s) <= max {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return String::new();
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ellipsis_keeps_what_fits() {
        let w = |t: &str| t.chars().count() as f32 * 10.0;
        assert_eq!(ellipsize("abc", 30.0, w), "abc");
        assert_eq!(ellipsize("abcdef", 40.0, w), "abc…");
        assert_eq!(ellipsize("abcdef", 5.0, w), "");
    }

    #[test]
    fn clips_nest_and_reach_quads() {
        let mut p = Painter::new(2.0, (100.0, 50.0));
        p.clipped([10.0, 10.0, 50.0, 20.0], |p| {
            p.clipped([0.0, 0.0, 30.0, 100.0], |p| p.quad(Quad::new(0.0, 0.0, 5.0, 5.0, [1.0; 4])));
        });
        p.quad(Quad::new(0.0, 0.0, 5.0, 5.0, [1.0; 4]));
        assert_eq!(p.quads[0].clip, [20.0, 20.0, 60.0, 60.0]);
        assert_eq!(p.quads[1].clip, lucent_render::NO_CLIP);
        assert_eq!(p.quads[0].rect, [0.0, 0.0, 10.0, 10.0]);
    }
}
