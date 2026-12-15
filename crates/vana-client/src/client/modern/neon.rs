//! The neon chrome (themes with `style.* = "neon"`): glass panels with a vertical gradient, glowing accent edges,
//! gradient rows, buttons, fields, item slots and bars, all drawn from the theme's palette.

use super::Modern;
use egui::{
    Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, epaint::RectShape, pos2, vec2,
};

fn col(m: &Modern, name: &str) -> Color32 {
    m.theme.color(name)
}

/// `r`'s rounded outline, clockwise from the top left corner's start, `seg` points per corner.
fn outline(r: Rect, rad: f32, seg: usize) -> Vec<Pos2> {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let centres = [
        (pos2(r.min.x + rad, r.min.y + rad), std::f32::consts::PI),
        (pos2(r.max.x - rad, r.min.y + rad), 1.5 * std::f32::consts::PI),
        (pos2(r.max.x - rad, r.max.y - rad), 0.0),
        (pos2(r.min.x + rad, r.max.y - rad), 0.5 * std::f32::consts::PI),
    ];
    let mut v = Vec::with_capacity(4 * (seg + 1));
    for (c, a0) in centres {
        for i in 0..=seg {
            let a = a0 + std::f32::consts::FRAC_PI_2 * i as f32 / seg as f32;
            v.push(c + vec2(a.cos(), a.sin()) * rad);
        }
    }
    v
}

/// A rounded rect filled top to bottom from `top` to `bottom` (a fan from its centre: the outline is convex).
pub fn vgradient(r: Rect, rad: f32, top: Color32, bottom: Color32) -> Shape {
    if r.width() < 0.5 || r.height() < 0.5 {
        return Shape::Noop;
    }
    let at = |y: f32| top.lerp_to_gamma(bottom, ((y - r.min.y) / r.height()).clamp(0.0, 1.0));
    let mut m = Mesh::default();
    m.colored_vertex(r.center(), at(r.center().y));
    let pts = outline(r, rad, 6);
    for p in &pts {
        m.colored_vertex(*p, at(p.y));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    Shape::mesh(m)
}

/// A rounded rect coloured by its corners (top left, top right, bottom right, bottom left), blended across.
pub fn wash(r: Rect, rad: f32, c: [Color32; 4]) -> Shape {
    if r.width() < 0.5 || r.height() < 0.5 {
        return Shape::Noop;
    }
    let at = |p: Pos2| {
        let (u, v) = (((p.x - r.min.x) / r.width()).clamp(0.0, 1.0), ((p.y - r.min.y) / r.height()).clamp(0.0, 1.0));
        let top = c[0].lerp_to_gamma(c[1], u);
        let bottom = c[3].lerp_to_gamma(c[2], u);
        top.lerp_to_gamma(bottom, v)
    };
    let mut m = Mesh::default();
    m.colored_vertex(r.center(), at(r.center()));
    let pts = outline(r, rad, 6);
    for p in &pts {
        m.colored_vertex(*p, at(*p));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    Shape::mesh(m)
}

/// A light running along a horizontal line from `a` to `b` at `y`: one pass every `period` seconds.
fn sweep(a: f32, b: f32, y: f32, t: f64, period: f64, c: Color32) -> Shape {
    let k = ((t % period) / period) as f32 * 1.6 - 0.3;
    let w = (b - a) * 0.18;
    let x = a + (b - a) * k;
    if x + w <= a || x - w >= b {
        return Shape::Noop;
    }
    let mut m = Mesh::default();
    for (px, col) in [(x - w, Color32::TRANSPARENT), (x, c), (x + w, Color32::TRANSPARENT)] {
        // Cut at the line's ends, the colour where the cut falls.
        let cx = px.clamp(a, b);
        let col = if cx != px { col.gamma_multiply(1.0 - ((cx - px).abs() / w).min(1.0)) } else { col };
        m.colored_vertex(pos2(cx, y - 1.0), col);
        m.colored_vertex(pos2(cx, y + 1.0), col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 3, 2);
    m.add_triangle(2, 3, 4);
    m.add_triangle(3, 5, 4);
    Shape::mesh(m)
}

/// `r` filled left to right from `a` to `b` (square corners).
pub fn hgradient(r: Rect, a: Color32, b: Color32) -> Shape {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), b);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), a);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    Shape::mesh(m)
}

/// A horizontal line `w` thick from `a` to `b` at `y`, coloured `ca` to `cb` and clear at both ends.
fn beam(a: f32, b: f32, y: f32, w: f32, ca: Color32, cb: Color32) -> Shape {
    let mut m = Mesh::default();
    let xs = [a, a + (b - a) * 0.12, b - (b - a) * 0.12, b];
    let cs = [Color32::TRANSPARENT, ca, cb, Color32::TRANSPARENT];
    for (x, c) in xs.iter().zip(cs) {
        m.colored_vertex(pos2(*x, y - w / 2.0), c);
        m.colored_vertex(pos2(*x, y + w / 2.0), c);
    }
    for i in 0..3u32 {
        let k = 2 * i;
        m.add_triangle(k, k + 1, k + 2);
        m.add_triangle(k + 1, k + 3, k + 2);
    }
    Shape::mesh(m)
}

/// A soft coloured halo around `r` (`blur` points), under what draws next.
fn halo(r: Rect, round: CornerRadius, blur: f32, c: Color32) -> Shape {
    if blur < 0.5 || c.a() == 0 {
        return Shape::Noop;
    }
    let s = egui::epaint::Shadow { offset: [0, 0], blur: blur.min(255.0) as u8, spread: 0, color: c };
    Shape::Rect(s.as_shape(r, round))
}

fn round(rad: f32) -> CornerRadius {
    CornerRadius::same(rad.clamp(0.0, 255.0) as u8)
}

/// Short bright brackets at the top left and bottom right corners, on the frame's outline (round with it, inside its
/// edge). A square corner of a frame with round ones (the side an edge window is held by) has none.
fn brackets(v: &mut Vec<Shape>, r: Rect, rc: CornerRadius, c: Color32) {
    let w = 1.5;
    let r = r.shrink(w / 2.0);
    let all_square = rc.nw == 0 && rc.ne == 0 && rc.sw == 0 && rc.se == 0;
    // A corner at `p` with its edges running along `a` and `b` (unit vectors into the frame), radius `rad`.
    let corner = |p: Pos2, a: egui::Vec2, b: egui::Vec2, rad: f32| {
        let rad = (rad - w / 2.0).max(0.0);
        let l = 14.0 + rad;
        let mut pts = vec![p + b * l];
        // The quarter circle from the edge along `b` round to the edge along `a`.
        let centre = p + (a + b) * rad;
        for k in 0..=8 {
            let t = k as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
            pts.push(centre - a * rad * t.cos() - b * rad * t.sin());
        }
        pts.push(p + a * l);
        Shape::line(pts, Stroke::new(w, c))
    };
    if rc.nw > 0 || all_square {
        v.push(corner(r.min, vec2(1.0, 0.0), vec2(0.0, 1.0), rc.nw as f32));
    }
    if rc.se > 0 || all_square {
        v.push(corner(r.max, vec2(-1.0, 0.0), vec2(0.0, -1.0), rc.se as f32));
    }
}

/// The frame's edge colour and how strongly it glows, by the pack's frame name.
fn edge_of(m: &Modern, frame: &str) -> (Color32, f32) {
    match frame {
        "window_focused" => (col(m, "focus"), 1.0),
        "window_alert" => (col(m, "alert"), 1.0),
        "window_inactive" => (col(m, "bronze").gamma_multiply(0.5), 0.0),
        "window_tooltip" => (col(m, "accent").gamma_multiply(0.7), 0.35),
        _ => (col(m, "bronze"), 0.7),
    }
}

/// A window over `body` in the neon style; `round` its corners (an edge window leaves its anchored side square).
pub fn window(m: &Modern, frame: &str, body: Rect, rc: CornerRadius) -> Shape {
    if body.width() < 1.0 || body.height() < 1.0 {
        return Shape::Noop;
    }
    let look = m.theme.look;
    let rad = rc.nw.max(rc.ne).max(rc.sw).max(rc.se) as f32;
    let t = m.now.get();
    let (edge, glow) = edge_of(m, frame);
    // The window with the keys breathes.
    let pulse = if frame == "window_focused" && look.anim > 0.0 { 0.85 + 0.15 * (t * 2.4).sin() as f32 } else { 1.0 };
    let glow = glow * look.glow * pulse;
    let mut v = Vec::new();
    // Depth under it, then the coloured halo.
    v.push(Shape::Rect(
        egui::epaint::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(150) }
            .as_shape(body, rc),
    ));
    let halo_c = if frame == "window_normal" { col(m, "glow") } else { edge };
    v.push(halo(body, rc, 22.0 * glow, halo_c.gamma_multiply(0.3 * glow.min(1.5))));
    // The glass: the gradient at the panels' opacity, a wash of the accents from two corners, a sheen over its top.
    let (top, bottom) = (m.bg(col(m, "panel_top")), m.bg(col(m, "panel_bottom")));
    v.push(vgradient(body, rad, top, bottom));
    let (wa, wb) = (col(m, "accent").gamma_multiply(0.07), col(m, "accent2").gamma_multiply(0.09));
    v.push(wash(body, rad, [wa, Color32::TRANSPARENT, wb, Color32::TRANSPARENT]));
    let sheen = Rect::from_min_max(body.min, pos2(body.max.x, body.min.y + (body.height() * 0.35).min(48.0)));
    v.push(vgradient(sheen.shrink2(vec2(1.0, 0.0)), rad, Color32::from_white_alpha(16), Color32::TRANSPARENT));
    // The edge, then the accent beams along the top and bottom.
    let w = look.border.max(0.5);
    v.push(Shape::Rect(RectShape::stroke(body, rc, Stroke::new(w, edge.gamma_multiply(0.85)), StrokeKind::Inside)));
    let lit = if frame == "window_inactive" { 0.35 } else { 1.0 };
    let (a, b) = (col(m, "accent").gamma_multiply(lit), col(m, "accent2").gamma_multiply(lit));
    let (fa, fb) = if matches!(frame, "window_focused" | "window_alert") { (edge, edge) } else { (a, b) };
    v.push(beam(body.min.x + rad, body.max.x - rad, body.min.y + 0.75, 1.5, fa, fb));
    if look.anim > 0.0 && frame != "window_inactive" && body.width() > 60.0 {
        // Each window's light starts at a different point of the cycle.
        let phase = (body.min.x * 0.013 + body.min.y * 0.007) as f64;
        let (a, b, y) = (body.min.x + rad, body.max.x - rad, body.min.y + 0.75);
        v.push(sweep(a, b, y, t * look.anim as f64 + phase, 7.0, Color32::from_white_alpha(170)));
    }
    v.push(beam(
        body.min.x + rad * 2.0,
        body.max.x - rad * 2.0,
        body.max.y - 0.75,
        1.0,
        fb.gamma_multiply(0.5),
        fa.gamma_multiply(0.5),
    ));
    if frame != "window_tooltip" {
        brackets(&mut v, body, rc, fa.gamma_multiply(0.9));
    }
    Shape::Vec(v)
}

/// A menu row's background in the neon style.
pub fn row(p: &Painter, m: &Modern, r: Rect, on: bool, hover: bool, off: bool) {
    let (a, b) = (col(m, "accent"), col(m, "accent2"));
    if on {
        p.add(hgradient(r, a.gamma_multiply(0.30), b.gamma_multiply(0.04)));
        p.add(beam(r.min.x, r.max.x, r.min.y + 0.5, 1.0, a.gamma_multiply(0.55), b.gamma_multiply(0.3)));
        p.add(beam(r.min.x, r.max.x, r.max.y - 0.5, 1.0, a.gamma_multiply(0.55), b.gamma_multiply(0.3)));
        let bar = Rect::from_min_max(pos2(r.min.x, r.min.y + 3.0), pos2(r.min.x + 3.0, r.max.y - 3.0));
        p.add(halo(bar, CornerRadius::same(2), 8.0 * m.theme.look.glow, a.gamma_multiply(0.7)));
        p.rect_filled(bar, 1.5, a);
    } else if hover && !off {
        p.add(hgradient(r, Color32::from_white_alpha(16), Color32::from_white_alpha(2)));
        let bar = Rect::from_min_max(pos2(r.min.x, r.min.y + 5.0), pos2(r.min.x + 2.0, r.max.y - 5.0));
        p.rect_filled(bar, 1.0, a.gamma_multiply(0.55));
    }
}

/// A rounded box: `fill` top to `fill2` bottom, an edge, and a halo when `glow` > 0.
fn boxed(p: &Painter, r: Rect, rad: f32, fill: Color32, fill2: Color32, edge: Color32, glow: f32, gc: Color32) {
    let rc = round(rad);
    p.add(halo(r, rc, 12.0 * glow, gc.gamma_multiply(0.45 * glow.min(1.0))));
    p.add(vgradient(r, rad, fill, fill2));
    p.add(Shape::Rect(RectShape::stroke(r, rc, Stroke::new(1.0, edge), StrokeKind::Inside)));
}

/// A pack control drawn in the neon style instead of its sprite; false for a sprite it has no look for (icons).
pub fn control(p: &Painter, m: &Modern, name: &str, r: Rect) -> bool {
    let Some(kind) = name.strip_prefix("controls/") else { return false };
    let g = m.theme.look.glow;
    let rad = (m.theme.look.radius * 0.6).min(r.height() / 2.0);
    let (a, b, bronze, surface, charcoal) =
        (col(m, "accent"), col(m, "accent2"), col(m, "bronze"), col(m, "surface"), col(m, "charcoal"));
    let lift = |c: Color32, k: f32| c.lerp_to_gamma(Color32::WHITE, k);
    match kind {
        "button_normal" => boxed(p, r, rad, lift(surface, 0.08), surface, bronze, 0.0, a),
        "button_hover" => boxed(p, r, rad, lift(surface, 0.16), lift(surface, 0.04), a.gamma_multiply(0.8), g * 0.5, a),
        "button_selected" => {
            boxed(p, r, rad, a.gamma_multiply(0.55), b.gamma_multiply(0.45), lift(a, 0.3), g, a);
            p.add(beam(
                r.min.x,
                r.max.x,
                r.min.y + 1.0,
                1.0,
                Color32::from_white_alpha(120),
                Color32::from_white_alpha(60),
            ));
        }
        "button_disabled" => boxed(
            p,
            r,
            rad,
            surface.gamma_multiply(0.5),
            charcoal.gamma_multiply(0.5),
            bronze.gamma_multiply(0.35),
            0.0,
            a,
        ),
        "input_normal" => {
            boxed(p, r, rad, charcoal.gamma_multiply(0.9), lift(charcoal, 0.04), bronze.gamma_multiply(0.8), 0.0, a)
        }
        "input_focused" => boxed(p, r, rad, charcoal.gamma_multiply(0.95), lift(charcoal, 0.06), a, g * 0.6, a),
        "item_slot_normal" => boxed(p, r, rad, lift(charcoal, 0.05), charcoal, bronze.gamma_multiply(0.6), 0.0, a),
        "item_slot_hover" => boxed(p, r, rad, lift(charcoal, 0.10), charcoal, a.gamma_multiply(0.7), g * 0.3, a),
        "item_slot_selected" => boxed(p, r, rad, a.gamma_multiply(0.22), charcoal, a, g, a),
        "item_slot_locked" => boxed(
            p,
            r,
            rad,
            charcoal.gamma_multiply(0.6),
            charcoal.gamma_multiply(0.6),
            col(m, "muted").gamma_multiply(0.35),
            0.0,
            a,
        ),
        "item_slot_invalid" | "item_slot_drop_invalid" | "drag_outline_drop_invalid" => {
            let c = col(m, "invalid");
            boxed(p, r, rad, c.gamma_multiply(0.12), charcoal.gamma_multiply(0.6), c, g, c)
        }
        "item_slot_drop_valid" | "drag_outline_drop_valid" => {
            let c = col(m, "valid");
            boxed(p, r, rad, c.gamma_multiply(0.14), charcoal.gamma_multiply(0.6), c, g, c)
        }
        "tab_active" => {
            p.add(vgradient(r, rad, a.gamma_multiply(0.28), a.gamma_multiply(0.04)));
            p.add(halo(
                Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + 2.0)),
                CornerRadius::ZERO,
                8.0 * g,
                a.gamma_multiply(0.6),
            ));
            p.add(beam(r.min.x, r.max.x, r.min.y + 1.0, 2.0, a, b));
        }
        _ => return false,
    }
    true
}

/// The colour token of a gauge kind (the pack's gauges/<kind>_full).
fn gauge_colour(m: &Modern, kind: &str) -> Color32 {
    match kind {
        "hp" | "mp" | "tp" | "cast" | "experience" => col(m, kind),
        _ => col(m, "focus"),
    }
}

/// A bar at `f` of the way across `r`: a dark rounded track, a glossy gradient fill with a glow and a bright tip.
pub fn gauge(p: &Painter, m: &Modern, kind: &str, r: Rect, f: f32, tint: Option<Color32>) {
    let c = tint.unwrap_or_else(|| gauge_colour(m, kind));
    let rad = r.height() / 2.0;
    let rc = round(rad);
    p.add(vgradient(r, rad, col(m, "charcoal").gamma_multiply(0.95), col(m, "surface").gamma_multiply(0.9)));
    let f = f.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = Rect::from_min_max(r.min, pos2(r.min.x + (r.width() * f).max(r.height()), r.max.y));
        p.add(halo(fill, rc, 10.0 * m.theme.look.glow, c.gamma_multiply(0.5)));
        p.add(vgradient(fill, rad, c.lerp_to_gamma(Color32::WHITE, 0.35), c.lerp_to_gamma(Color32::BLACK, 0.25)));
        let gloss = Rect::from_min_max(
            pos2(fill.min.x + rad * 0.5, fill.min.y + 1.0),
            pos2(fill.max.x - rad * 0.5, fill.center().y),
        );
        p.add(vgradient(gloss, rad * 0.5, Color32::from_white_alpha(70), Color32::TRANSPARENT));
        if f < 1.0 {
            let x = fill.max.x - 1.5;
            p.line_segment(
                [pos2(x, fill.min.y + 1.5), pos2(x, fill.max.y - 1.5)],
                Stroke::new(1.5, c.lerp_to_gamma(Color32::WHITE, 0.7)),
            );
        }
    }
    p.add(Shape::Rect(RectShape::stroke(
        r,
        rc,
        Stroke::new(1.0, col(m, "bronze").gamma_multiply(0.7)),
        StrokeKind::Inside,
    )));
}

/// The neon underline under a panel title: the accent fading out to the right.
pub fn title_rule(p: &Painter, m: &Modern, r: Rect) {
    let y = r.max.y + 2.0;
    let (a, b) = (col(m, "accent"), col(m, "accent2"));
    p.add(hgradient(
        Rect::from_min_max(pos2(r.min.x, y), pos2(r.min.x + r.width() * 0.45, y + 1.0)),
        a.gamma_multiply(0.9),
        b.gamma_multiply(0.5),
    ));
    p.add(hgradient(
        Rect::from_min_max(pos2(r.min.x + r.width() * 0.45, y), pos2(r.max.x, y + 1.0)),
        b.gamma_multiply(0.5),
        Color32::TRANSPARENT,
    ));
}

/// A tab in the neon style: the open one lit with the accent over its top, the others quiet.
pub fn tab(p: &Painter, m: &Modern, t: Rect, open: bool, hover: bool, alpha: f32) {
    let (a, b) = (col(m, "accent"), col(m, "accent2"));
    let rad = m.theme.look.radius * 0.5;
    let rc = CornerRadius { nw: rad as u8, ne: rad as u8, sw: 0, se: 0 };
    if open {
        p.add(Shape::Rect(RectShape::filled(t, rc, col(m, "surface").gamma_multiply(alpha))));
        p.add(vgradient(t, 0.0, a.gamma_multiply(0.22 * alpha), Color32::TRANSPARENT));
        p.add(halo(
            Rect::from_min_max(t.min, pos2(t.max.x, t.min.y + 2.0)),
            CornerRadius::ZERO,
            8.0 * m.theme.look.glow,
            a.gamma_multiply(0.5 * alpha),
        ));
        p.add(beam(t.min.x, t.max.x, t.min.y + 1.0, 2.0, a.gamma_multiply(alpha), b.gamma_multiply(alpha)));
    } else if hover {
        p.add(vgradient(t, 0.0, Color32::from_white_alpha((14.0 * alpha) as u8), Color32::TRANSPARENT));
        p.add(beam(t.min.x, t.max.x, t.min.y + 0.5, 1.0, a.gamma_multiply(0.5 * alpha), b.gamma_multiply(0.3 * alpha)));
    }
}
