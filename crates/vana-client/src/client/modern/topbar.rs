//! The modern top bar: retail's titlewin, helpwind and netstat, run by their rules (client/hudtop.rs steps them and
//! fills a TopView), each a panel as any other (placed, joined, shown per mode, in the layout editor) but taking no
//! input outside the editor: side by side along the screen's top in retail's places until moved, the help line joined
//! to the title and the network to it.

use super::super::hudtop::TopView;
use super::{Modern, Panels, STRONG};
use egui::{Align2, Color32, Context, FontFamily, FontId, Order, Painter, Pos2, Rect, Sense, Ui, pos2, vec2};

/// Edge margin, bar height, the side boxes' width and the gaps, in points (retail: 16, 30, 112, 2 px).
const PAD: f32 = 16.0;
const H: f32 = 46.0;
const SIDE: f32 = 200.0;
const NET: f32 = 168.0;
const GAP: f32 = 4.0;
/// The legends' and the network numbers' size: small, but readable at any Interface Size.
const SMALL: f32 = 14.0;

/// The help line's marquee (FUN_10217640): the text, ticks left before it moves, its offset, the last frame's time.
#[derive(Default)]
pub struct Marquee {
    text: String,
    wait: f32,
    off: f32,
    last: Option<f64>,
}

pub(super) fn draw(p: &mut Panels, v: &TopView) {
    let (m, ctx) = (p.m, p.ctx);
    // The layout editor shows them whatever the menus do.
    let editing = p.editing;
    if !v.visible && !editing {
        m.top_bar.set(None);
        return;
    }
    let screen = ctx.content_rect();
    let (sw, sh) = (screen.width().max(1.0), screen.height().max(1.0));
    p.retail.insert("titlewin".into(), super::Place { x: PAD / sw, y: PAD / sh, ..Default::default() });
    let alpha = if editing { 1.0 } else { v.alpha };
    let (title_up, net_up) = (v.title_up || editing, v.net_up || editing);
    // A box not up is not where it stood last frame: what is held to it (the help line) goes by its place at once.
    for (up, k) in [(title_up, "titlewin"), (net_up, "netstat")] {
        if !up {
            m.rects.borrow_mut().remove(k);
        }
    }
    let mut drawn = Vec::new();
    // titlewin: the title, clipped to the box; the content is drawn whatever the fade.
    if title_up {
        drawn.extend(boxed(p, "titlewin", SIDE, alpha, |ui, r| {
            let font = FontId::new(m.theme.ui, FontFamily::Name(STRONG.into()));
            ui.painter().with_clip_rect(r.shrink2(vec2(10.0, 0.0))).text(
                pos2(r.min.x + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                &v.title,
                font,
                m.theme.color("gold"),
            );
        }));
    }
    // helpwind across the room between the two (retail's), its "Help" legend only while fully shown.
    let left = PAD + if title_up { SIDE } else { 0.0 } + GAP;
    let right = sw - PAD - if net_up { NET + GAP } else { 0.0 };
    drawn.extend(boxed(p, "helpwind", (right - left).max(SIDE), alpha, |ui, r| {
        if v.shown {
            legend(ui.painter(), m, r, "Help", true);
        }
        help(m, ctx, ui.painter(), r, v);
    }));
    if net_up {
        drawn.extend(boxed(p, "netstat", NET, alpha, |ui, r| {
            if alpha > 0.0 {
                legend(ui.painter(), m, r, "Network", false);
            }
            network(ui.painter(), m, r, v);
            let body = format!(
                "Connection {}%: it falls while the server sends nothing.\nS {} / R {}: bytes sent and received a second.",
                v.pct, v.sent, v.recv
            );
            // Inert outside the editor: no window above it is the hover test there (layer_id_at skips it).
            let free = |at: Pos2| ctx.layer_id_at(at).is_none_or(|l| l.order == Order::Background);
            match ctx.input(|i| i.pointer.hover_pos()) {
                _ if editing => m.tip(ui, r, "Network", &body),
                Some(at) if r.contains(at) && free(at) => m.tip_at(ctx, at, "Network", &body),
                _ => {}
            }
        }));
    }
    // What the boxes at the screen's top (within a box's height of it) cover, for the windows on the top edge.
    let span = drawn.into_iter().filter(|r| r.min.y <= screen.min.y + H).reduce(|a, b| a.union(b));
    m.top_bar
        .set(span.filter(|_| alpha > 0.0).map(|r| (Rect::from_min_max(pos2(r.min.x, screen.min.y), r.max), alpha)));
    // The pinned quest sits under the help line. The game already redraws this bar; the text is cached.
    super::super::thor_quests::with_line(|line| {
        if line.is_empty() {
            return;
        }
        let painter =
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("thor_quest_pin")));
        painter.text(
            pos2(PAD, PAD + H + 12.0),
            Align2::LEFT_CENTER,
            line,
            FontId::proportional(SMALL),
            Color32::from_rgb(0xe0, 0xc8, 0x60),
        );
    });
}

/// One box `width` wide, H tall: its frame faded by `alpha`, `paint` given the frame's rect.
fn boxed(p: &mut Panels, id: &str, width: f32, alpha: f32, paint: impl FnOnce(&Ui, Rect)) -> Option<Rect> {
    let show = super::Show { size: vec2(width, 0.0), alpha, inert: true, ..Default::default() };
    p.show(id, show, |ui, room| {
        let mg = super::MARGIN;
        let (r, _) = ui.allocate_exact_size(vec2(room.x - mg.sum().x, H - mg.sum().y), Sense::hover());
        let frame = Rect::from_min_max(
            r.min - vec2(mg.left as f32, mg.top as f32),
            r.max + vec2(mg.right as f32, mg.bottom as f32),
        );
        paint(ui, frame);
    })
}

/// A small caption on a box's top border, at its right or left end (retail's "Help" and "Network" sprites).
fn legend(p: &Painter, m: &Modern, r: Rect, text: &str, right: bool) {
    let font = FontId::proportional(SMALL);
    let w = p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x;
    let at = pos2(if right { r.max.x - 28.0 - w } else { r.min.x + 28.0 }, r.min.y + 1.0);
    p.rect_filled(Rect::from_min_size(at - vec2(6.0, 9.0), vec2(w + 12.0, 18.0)), 4.0, m.theme.color("charcoal"));
    p.text(at, Align2::LEFT_CENTER, text, font, m.theme.color("muted"));
}

/// The help line: the busy strip in place of the text while a request is pending, else the text, which waits 60 ticks
/// and then scrolls a point a tick when wider than its box.
fn help(m: &Modern, ctx: &Context, p: &Painter, r: Rect, v: &TopView) {
    let mut q = m.marquee.borrow_mut();
    let now = ctx.input(|i| i.time);
    let ticks = q.last.map_or(0.0, |t| ((now - t) as f32 * 60.0).min(30.0));
    q.last = Some(now);
    let shown = if v.busy.is_some() { q.text.clone() } else { v.help.clone() };
    if shown != q.text {
        (q.text, q.wait, q.off) = (shown, 60.0, 0.0);
    }
    let cy = r.center().y;
    if let Some(f) = v.busy {
        // keytops3 165..169's five steps as five dots, the lit one walking.
        for k in 0..5 {
            let c = if k == f { m.theme.color("gold") } else { m.theme.color("bronze").gamma_multiply(0.4) };
            p.circle_filled(pos2(r.center().x + (k as f32 - 2.0) * 12.0, cy), 3.5, c);
        }
        return;
    }
    if q.text.is_empty() {
        return;
    }
    let bx = r.shrink2(vec2(12.0, 0.0));
    let font = FontId::proportional(m.theme.ui);
    let col = m.theme.color("text");
    let clip = p.with_clip_rect(bx);
    let width = p.layout_no_wrap(q.text.clone(), font.clone(), col).size().x;
    if width <= bx.width() {
        clip.text(pos2(bx.min.x, cy), Align2::LEFT_CENTER, &q.text, font, col);
        return;
    }
    let looped = format!("{}    ", q.text);
    let cycle = p.layout_no_wrap(looped.clone(), font.clone(), col).size().x.max(1.0);
    if q.wait > 0.0 {
        q.wait -= ticks;
    } else {
        q.off = (q.off + ticks) % cycle;
    }
    clip.text(pos2(bx.min.x - q.off, cy), Align2::LEFT_CENTER, &looped, font.clone(), col);
    clip.text(pos2(bx.min.x - q.off + cycle, cy), Align2::LEFT_CENTER, &looped, font, col);
}

/// netstat: the meter (four bars by level, the lit step walking as retail's frames do), the percentage, S / R.
fn network(p: &Painter, m: &Modern, r: Rect, v: &TopView) {
    // Retail's state 2 on the mail page: a Help Desk reply is waiting (/helpdesk shows it).
    if v.gm_reply {
        if let Some(s) = m.art.sprite("icons/help") {
            p.add(super::paint::image(&s, pos2(r.min.x + 18.0, r.center().y - 10.0), 20.0, Color32::WHITE));
        }
        p.text(
            pos2(r.min.x + 44.0, r.center().y + 2.0),
            Align2::LEFT_CENTER,
            "Help Desk reply",
            FontId::proportional(SMALL),
            m.theme.color("gold"),
        );
        if let Some(s) = m.art.sprite("icons/notification") {
            p.add(super::paint::image(&s, pos2(r.max.x - 32.0, r.center().y - 9.0), 18.0, Color32::WHITE));
        }
        return;
    }
    // Retail's mail page (netstat page 0): an envelope (red with a system message) and the unread count.
    if let Some((n, sys)) = v.mail {
        let c = if sys { m.theme.color("hp") } else { m.theme.color("gold") };
        let e = Rect::from_center_size(pos2(r.min.x + 30.0, r.center().y + 1.0), vec2(22.0, 15.0));
        p.rect_stroke(e, 2.0, egui::Stroke::new(1.5, c), egui::StrokeKind::Inside);
        p.line_segment(
            [e.left_top() + vec2(2.0, 2.0), pos2(e.center().x, e.center().y + 2.0)],
            egui::Stroke::new(1.5, c),
        );
        p.line_segment(
            [e.right_top() + vec2(-2.0, 2.0), pos2(e.center().x, e.center().y + 2.0)],
            egui::Stroke::new(1.5, c),
        );
        p.text(
            pos2(r.min.x + 50.0, r.center().y + 2.0),
            Align2::LEFT_CENTER,
            "PlayOnline",
            FontId::proportional(SMALL),
            m.theme.color("muted"),
        );
        if n > 0 {
            p.text(
                pos2(r.max.x - 14.0, r.center().y + 2.0),
                Align2::RIGHT_CENTER,
                n.to_string(),
                FontId::proportional(m.theme.ui + 2.0),
                m.theme.color("text"),
            );
        }
        return;
    }
    let (step, level) = v.meter;
    // Good green, fair yellow, poor red.
    let lit = match level {
        3 => m.theme.color("net_good"),
        2 => m.theme.color("net_fair"),
        1 => m.theme.color("hp"),
        _ => m.theme.color("muted"),
    };
    let x0 = r.min.x + 14.0;
    for k in 0..4 {
        let h = 7.0 + k as f32 * 5.0;
        let bar = Rect::from_min_size(pos2(x0 + k as f32 * 7.0, r.center().y + 11.0 - h), vec2(5.0, h));
        let on = level > 0 && (k as u8) < level + 1;
        let c = if !on {
            m.theme.color("bronze").gamma_multiply(0.3)
        } else if k == step {
            lit
        } else {
            lit.gamma_multiply(0.6)
        };
        p.rect_filled(bar, 1.0, c);
    }
    let small = FontId::proportional(SMALL);
    p.text(
        pos2(x0 + 36.0, r.center().y + 2.0),
        Align2::LEFT_CENTER,
        format!("{}%", v.pct),
        FontId::proportional(m.theme.ui + 2.0),
        m.theme.color("text"),
    );
    // S and R in a column, their numbers right-aligned beside them.
    let (lx, nx) = (r.max.x - 66.0, r.max.x - 14.0);
    for (k, (label, n)) in [("S", v.sent), ("R", v.recv)].into_iter().enumerate() {
        let y = r.center().y - 6.0 + 16.0 * k as f32;
        p.text(pos2(lx, y), Align2::LEFT_CENTER, label, small.clone(), m.theme.color("muted"));
        p.text(pos2(nx, y), Align2::RIGHT_CENTER, n.to_string(), small.clone(), m.theme.color("muted"));
    }
}
