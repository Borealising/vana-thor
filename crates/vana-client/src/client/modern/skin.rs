//! The frame the game-drawn windows wear while Modern is on (GameUi::modern_skin), by the theme: the pack's frame, the
//! game's own in the theme's window style (Retro), or the theme's drawn style painted into the nine-slice image the
//! game UI pass stretches.

use super::borders::Style;
use super::theme::{FrameImage, Theme, frame_image};
use egui::Color32;

/// How the game-drawn windows are framed under a theme.
pub enum Skin {
    /// The game's own frames in this window style (the theme's, never the classic UI's Config choice).
    Game(usize),
    /// This nine-slice image round the interior's gradient.
    Frame(FrameImage),
}

/// The image's side and its corner slice, in pixels.
const S: usize = 64;
const C: f32 = 24.0;

/// The skin of theme `name`.
pub fn of(name: &str) -> Option<Skin> {
    let t = Theme::named(name);
    match t.look.frame {
        Style::Retail => Some(Skin::Game(t.look.window)),
        Style::Pack => frame_image("window_normal").map(Skin::Frame),
        style => Some(Skin::Frame(drawn(&t, style))),
    }
}

/// `c` with its alpha scaled by `k`, as straight RGBA floats.
fn rgba(c: Color32, k: f32) -> [f32; 4] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0 * k.clamp(0.0, 1.0)]
}

/// `top` over `under` (straight alpha).
fn over(under: [f32; 4], top: [f32; 4]) -> [f32; 4] {
    let a = top[3] + under[3] * (1.0 - top[3]);
    if a <= 0.0 {
        return [0.0; 4];
    }
    let ch = |i: usize| (top[i] * top[3] + under[i] * under[3] * (1.0 - top[3])) / a;
    [ch(0), ch(1), ch(2), a]
}

/// A drawn style's frame: its line, its marks and glow round a clear middle.
fn drawn(t: &Theme, style: Style) -> FrameImage {
    let col = |k: &str| t.color(k);
    let look = t.look;
    // Room outside the line for a glow or a shadow.
    let pad = if matches!(style, Style::Neon | Style::Shadow) { 10.0 } else { 2.0 };
    let rad = look.radius.min(4.0);
    let (lo, hi) = (pad, S as f32 - pad);
    let mut px = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Signed distance to the rounded rect (negative inside).
            let qx = (lo + rad - fx).max(fx - (hi - rad)).max(0.0);
            let qy = (lo + rad - fy).max(fy - (hi - rad)).max(0.0);
            let inner = (lo + rad - fx).max(fx - (hi - rad)).max((lo + rad - fy).max(fy - (hi - rad))).min(0.0);
            let d = (qx * qx + qy * qy).sqrt() + inner - rad;
            // Coverage of a line `w` wide just inside the edge, from `at` (distance inward).
            let line = |at: f32, w: f32| (1.0 - ((-d) - at - w / 2.0).abs() / (w / 2.0 + 0.5)).clamp(0.0, 1.0);
            let mut p = [0.0f32; 4];
            let (top_edge, near_corner) = (fy < lo + 3.0, (fx < lo + 12.0 || fx > hi - 12.0));
            match style {
                Style::Hairline => {
                    p = over(p, rgba(Color32::WHITE, line(1.0, 1.0) * 0.05));
                    p = over(p, rgba(col("bronze"), line(0.0, 1.0) * 0.85));
                }
                Style::Gilt => {
                    p = over(p, rgba(col("bronze"), line(0.0, 1.0) * 0.35));
                    // The rules along the top and bottom, faded in from the corners.
                    let fade = ((fx.min(S as f32 - fx) - lo) / C).clamp(0.0, 1.0);
                    if fy < lo + 2.0 || fy > hi - 2.0 {
                        p = over(p, rgba(col("gold"), line(0.0, 1.0) * 0.9 * fade));
                    }
                }
                Style::Corners => {
                    p = over(p, rgba(col("bronze"), line(0.0, 1.0) * 0.45));
                    let near = |v: f32| v < lo + 11.0 || v > hi - 11.0;
                    if near(fx) && near(fy) {
                        p = over(p, rgba(col("gold"), line(0.0, 1.5)));
                    }
                }
                Style::Shadow => {
                    if d > 0.0 {
                        let k = (1.0 - d / pad).clamp(0.0, 1.0);
                        p = over(p, rgba(Color32::BLACK, k * k * 0.55));
                    }
                    p = over(p, rgba(Color32::BLACK, line(0.0, 1.0) * 0.47));
                    if top_edge && !near_corner {
                        p = over(p, rgba(Color32::WHITE, line(1.0, 1.0) * 0.1));
                    }
                }
                _ => {
                    // Neon: a soft halo outside, the edge, the accent beam along the top.
                    if d > 0.0 {
                        let k = (1.0 - d / pad).clamp(0.0, 1.0);
                        p = over(p, rgba(col("glow"), k * k * 0.3 * look.glow.min(1.5)));
                    }
                    p = over(p, rgba(col("bronze"), line(0.0, look.border.max(0.5)) * 0.85));
                    if top_edge {
                        let mix = (fx / S as f32).clamp(0.0, 1.0);
                        let c = col("accent").lerp_to_gamma(col("accent2"), mix);
                        p = over(p, rgba(c, line(0.0, 1.5)));
                    }
                }
            }
            let k = (y * S + x) * 4;
            for i in 0..4 {
                px[k + i] = (p[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    let solid = |c: Color32| {
        let [r, g, b, _] = rgba(c, 1.0);
        [r, g, b, 1.0]
    };
    let (top, bottom) = if style == Style::Neon {
        (solid(col("panel_top")), solid(col("panel_bottom")))
    } else {
        (solid(col("surface")), solid(col("charcoal")))
    };
    FrameImage { size: [S, S], rgba: px, corner_uv: C / S as f32, top, bottom, inset: (pad + 0.5) / S as f32 }
}
