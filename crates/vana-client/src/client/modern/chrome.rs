//! Controls and bars by the pack's names, drawn as the theme says: the pack's sprites, or the neon chrome.
//! A sprite a mod or the theme replaced is always drawn as that sprite.

use super::theme::Chrome;
use super::{Modern, neon, paint};
use egui::{Color32, Painter, Rect};

/// How a nine-slice's insets scale: a fixed points-per-pixel, fitted to a height (at most 1), or stretched to the rect.
#[derive(Clone, Copy)]
pub enum Scale {
    Fixed(f32),
    Fit(f32),
    Stretch,
}

/// The control `name` ("controls/button_normal" ...) over `r`; a tint other than white dims it.
pub fn nine(p: &Painter, m: &Modern, name: &str, r: Rect, scale: Scale, tint: Color32) {
    if m.theme.look.controls == Chrome::Neon && !m.art.overridden(name) {
        let mut q = p.clone();
        if tint != Color32::WHITE {
            q.multiply_opacity(0.55);
        }
        if neon::control(&q, m, name, r) {
            return;
        }
    }
    if m.theme.look.controls == Chrome::Retail && !m.art.overridden(name) {
        let mut q = p.clone();
        if tint != Color32::WHITE {
            q.multiply_opacity(0.55);
        }
        if super::retail::control(&q, m, name, r) {
            return;
        }
    }
    let Some(s) = m.art.sprite(name) else { return };
    let k = match scale {
        Scale::Fixed(k) => k,
        Scale::Fit(h) => (h / s.size.y).min(1.0),
        Scale::Stretch => r.height() / s.size.y,
    };
    p.add(paint::nine_slice(&s, r, k, tint));
}

/// A gauge of `kind` (hp, mp, tp, cast, experience, recast ...) at `f` over `r`; `tint` recolours the neon fill.
pub fn gauge(p: &Painter, m: &Modern, kind: &str, r: Rect, f: f32, tint: Option<Color32>) {
    let (e, full) = (format!("gauges/{kind}_empty"), format!("gauges/{kind}_full"));
    if m.theme.look.gauges == Chrome::Neon && !m.art.overridden(&full) {
        neon::gauge(p, m, kind, r, f, tint);
        return;
    }
    let (Some(e), Some(full)) = (m.art.sprite(&e), m.art.sprite(&full)) else { return };
    match tint {
        None => paint::gauge(p, &e, &full, r, f),
        Some(t) => {
            let k = r.height() / e.size.y;
            p.add(paint::nine_slice(&e, r, k, Color32::WHITE));
            let f = f.clamp(0.0, 1.0);
            if f > 0.0 {
                let clip = Rect::from_min_max(r.min, egui::pos2(r.min.x + r.width() * f, r.max.y));
                p.with_clip_rect(clip.intersect(p.clip_rect())).add(paint::nine_slice(&full, r, k, t));
            }
        }
    }
}
