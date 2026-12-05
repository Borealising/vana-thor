//! The layout editor (ours; /uiedit, Settings' Edit Layout): every panel shows, open or not (those not open as
//! labelled outlines), over a dimmed screen. A drag moves a panel alone, and what is held to it follows; let go with
//! an edge by another panel's opposite edge, it is held there (an anchor); let go with the pointer on another panel's
//! title band, it becomes a tab of that panel. Alt+drag moves the whole group, a right click parts a panel from the one
//! it is held to (on a tab: takes it out of the tabs). Outside the editor a group only ever moves as one.

use super::{Anchor, BOTTOM, EDGE, Panels, Show, Title, kit};
use egui::{Align2, Color32, FontId, Id, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

/// The panels the editor shows when they are not open: id, name, size in points.
pub const PANELS: [(&str, &str, [f32; 2]); 22] = [
    ("chat", "Chat", [700.0, 220.0]),
    ("status", "Status Icons", [320.0, 60.0]),
    ("where", "Location", [300.0, 110.0]),
    ("party", "Party", [300.0, 280.0]),
    ("alliance1", "Alliance 1", [300.0, 200.0]),
    ("alliance2", "Alliance 2", [300.0, 200.0]),
    ("target", "Target", [300.0, 110.0]),
    ("cast", "Cast Bar", [260.0, 70.0]),
    ("pending", "Pending Action", [260.0, 60.0]),
    ("countdown", "Countdown", [220.0, 60.0]),
    ("objective", "Objective", [300.0, 100.0]),
    ("combat", "Action Menu", [220.0, 230.0]),
    ("favourites", "Favourites", [420.0, 64.0]),
    ("iteminfo", "Item Info", [420.0, 200.0]),
    ("loot", "Treasure Pool", [360.0, 200.0]),
    ("command", "Main Menu", [240.0, 420.0]),
    ("window", "Command Window", [520.0, 480.0]),
    ("cats", "Magic Categories", [240.0, 260.0]),
    ("list", "Spell List", [360.0, 400.0]),
    ("check", "Check", [400.0, 300.0]),
    ("palette", "Command Palette", [480.0, 300.0]),
    ("blklist", "Block List", [320.0, 300.0]),
];

/// How near (pixels, whatever the interface size) an edge must come to another panel's to join it; the gap left
/// between joined panels and the grid's step, in points.
const SNAP_PX: f32 = 18.0;
const GAP: f32 = 4.0;
const GRID: f32 = 8.0;

/// The editor's state between frames: the drag going on, the grid, whether closed panels show.
#[derive(Default)]
pub struct State {
    drag: Option<Drag>,
    grid: bool,
    pub(super) hide_closed: bool,
    /// Each panel's size when last really drawn (never an outline's, which would grow on itself).
    seen: std::collections::HashMap<String, Vec2>,
    /// The panels drawn as outlines this frame.
    ghosts: std::collections::HashSet<String>,
}

struct Drag {
    id: String,
    /// The pointer's offset from the panel's top left when the drag began.
    grab: Vec2,
    /// Alt held: the whole group moves.
    group: bool,
}

/// A panel's name for its label.
pub(super) fn name(id: &str) -> String {
    if let Some(p) = PANELS.iter().find(|p| p.0 == id) {
        return p.1.to_string();
    }
    match id.strip_prefix("mod:") {
        Some(rest) => rest.replace(':', " / "),
        None => id.to_string(),
    }
}

/// A point of `r` by fractions of its size.
fn point(r: Rect, f: [f32; 2]) -> Pos2 {
    pos2(r.min.x + f[0] * r.width(), r.min.y + f[1] * r.height())
}

/// The best join for a panel at `r`: the other panel, the anchor, and how far `r` moves to sit exactly there. Its
/// edges meet another's opposite edge, aligned at their starts, middles or ends.
fn snap(p: &Panels, id: &str, r: Rect) -> Option<(Anchor, Vec2)> {
    let reach = SNAP_PX / p.ctx.pixels_per_point();
    let mut best: Option<(f32, Anchor, Vec2)> = None;
    for (to, t) in &p.this {
        if to == id || p.fixed.contains(to) || EDGE.contains(&to.as_str()) || to == "uiedit" || p.rests_on(to, id) {
            continue;
        }
        for k in [0.0, 0.5, 1.0] {
            // Over, under, left of, right of the other: (own point, its point, the gap's direction).
            for (from, at, dir) in [
                ([k, 1.0], [k, 0.0], vec2(0.0, -GAP)),
                ([k, 0.0], [k, 1.0], vec2(0.0, GAP)),
                ([1.0, k], [0.0, k], vec2(-GAP, 0.0)),
                ([0.0, k], [1.0, k], vec2(GAP, 0.0)),
            ] {
                let want = point(*t, at) + dir;
                let d = want - point(r, from);
                let dist = d.length();
                if dist < reach && best.as_ref().is_none_or(|b| dist < b.0) {
                    let a = Anchor { to: to.clone(), from, at, off: [dir.x, dir.y] };
                    best = Some((dist, a, d));
                }
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

/// Whether `id` is tabbed into another panel (its group then shows under the host's id).
fn member(p: &Panels, id: &str) -> bool {
    p.place(id).tab.is_some_and(|h| h != id)
}

/// The tab group the pointer at `at` would merge panel `id` into: over another panel's title band, the host of that
/// panel's group (or the panel itself), and the band.
fn merge_target(p: &Panels, id: &str, at: Pos2) -> Option<(String, Rect)> {
    let band_h: f32 = 40.0;
    p.this.iter().find_map(|(to, t)| {
        let band = Rect::from_min_max(t.min, pos2(t.max.x, t.min.y + band_h.min(t.height())));
        let host = p.host(to).unwrap_or_else(|| to.clone());
        let ok = to != id
            && !member(p, to)
            && !p.fixed.contains(to)
            && !EDGE.contains(&to.as_str())
            && to != "uiedit"
            && host != id
            && !p.rests_on(to, id)
            && band.contains(at);
        ok.then_some((host, band))
    })
}

/// The place that puts panel `id` (`size` big) with its top left at `min`, held to nothing, on its side of the screen.
fn place_at(p: &Panels, id: &str, min: Pos2, size: Vec2) -> super::Place {
    let s = p.ctx.content_rect();
    let (sw, sh) = (s.width().max(1.0), s.height().max(1.0));
    let mut pl = p.place(id);
    pl.anchor = None;
    let right = pl.x < 0.0;
    pl.x = if right { ((min.x + size.x) / sw - 1.0).clamp(-1.0, -0.0001) } else { (min.x / sw).clamp(0.0, 0.99) };
    if BOTTOM.contains(&id) {
        pl.b = ((min.y + size.y) / sh).clamp(0.05, 1.0);
    } else {
        pl.y = (min.y / sh).clamp(0.0, 0.99);
    }
    pl
}

/// The panels not open, as labelled outlines at their places (so they can be moved and joined like the rest).
fn closed(p: &mut Panels) {
    if p.m.edit.borrow().hide_closed {
        return;
    }
    let m = p.m;
    for (id, label, size) in PANELS {
        if p.this.contains_key(id) || p.hidden.contains(&id) {
            continue;
        }
        let size = m.edit.borrow().seen.get(id).copied().unwrap_or(vec2(size[0], size[1]));
        let title = Title { icon: None, text: label, note: Some("not open"), name: false };
        let show = Show {
            title: Some(title),
            size: vec2(size.x, 0.0),
            frame: "window_inactive",
            alpha: 0.8,
            ..Default::default()
        };
        p.show(id, show, |ui, room| {
            // The title row and the margins take about 74 points of it.
            let h = (size.y - 74.0).max(8.0);
            ui.allocate_exact_size(vec2(room.x - 44.0, h), Sense::hover());
        });
        m.edit.borrow_mut().ghosts.insert(id.to_string());
    }
}

/// The dim screen and the grid under the panels.
fn backdrop(p: &Panels, grid: bool) {
    let s = p.ctx.content_rect();
    let painter = p.ctx.layer_painter(egui::LayerId::new(Order::Background, Id::unique("modern edit backdrop")));
    painter.rect_filled(s, 0.0, Color32::from_black_alpha(110));
    let step = if grid { GRID * 4.0 } else { 64.0 };
    let c = p.m.theme.color("accent").gamma_multiply(if grid { 0.10 } else { 0.05 });
    let mut x = s.min.x;
    while x < s.max.x {
        painter.line_segment([pos2(x, s.min.y), pos2(x, s.max.y)], Stroke::new(1.0, c));
        x += step;
    }
    let mut y = s.min.y;
    while y < s.max.y {
        painter.line_segment([pos2(s.min.x, y), pos2(s.max.x, y)], Stroke::new(1.0, c));
        y += step;
    }
}

/// The editor's bar at the screen's top: what to do, the grid, closed panels, Reset and Done.
fn toolbar(p: &mut Panels, open: &mut bool) -> bool {
    let m = p.m;
    let s = p.ctx.content_rect();
    let width = 760.0;
    let at = pos2(s.center().x - width / 2.0, s.min.y + 54.0);
    let (grid, hide) = {
        let e = m.edit.borrow();
        (e.grid, e.hide_closed)
    };
    let mut act = None;
    p.panel_at("uiedit", Some(Title { icon: None, text: "Edit Layout", note: None, name: false }), width, at, |ui| {
        ui.label(
            egui::RichText::new(
                "Drag a window to move it. Drop its edge by another window's edge to join them; joined windows move \
                 as one. Drop it on another window's title to add it as a tab. Alt+drag moves a group; right click \
                 parts a window, or takes a tab out.",
            )
            .size(m.theme.small)
            .color(m.theme.color("muted")),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let font = FontId::proportional(m.theme.small);
            let buttons = [
                (0, if grid { "Grid: On" } else { "Grid: Off" }, grid),
                (1, if hide { "Closed Windows: Hidden" } else { "Closed Windows: Shown" }, !hide),
                (2, "Reset Layout", false),
                (3, "Done", true),
            ];
            for (k, label, lit) in buttons {
                let wdt = super::tabs::width(ui, label, &font, 90.0) + 12.0;
                let (r, resp) = ui.allocate_exact_size(vec2(wdt, 30.0), Sense::click());
                let st = kit::Btn { lit, cursor: false, off: false };
                kit::paint_button(ui.painter(), m, r, label, &font, st, resp.hovered());
                if resp.clicked() {
                    act = Some(k);
                }
            }
        });
    });
    match act {
        Some(0) => m.edit.borrow_mut().grid = !grid,
        Some(1) => m.edit.borrow_mut().hide_closed = !hide,
        Some(2) => {
            p.layout.clear();
            *p.changed = true;
        }
        Some(3) => *open = false,
        _ => {}
    }
    act.is_some()
}

/// Each panel's outline, label and anchor link, and the drags that move and join them.
fn overlay(p: &mut Panels) {
    let m = p.m;
    let ctx = p.ctx;
    let (accent, accent2, text) = (m.theme.color("accent"), m.theme.color("accent2"), m.theme.color("text"));
    let mut ids: Vec<(String, Rect)> = p
        .this
        .iter()
        .filter(|(id, _)| {
            !p.fixed.contains(*id) && !EDGE.contains(&id.as_str()) && id.as_str() != "uiedit" && !member(p, id)
        })
        .map(|(k, r)| (k.clone(), *r))
        .collect();
    ids.sort_by(|a, b| a.0.cmp(&b.0));
    let dragging = m.edit.borrow().drag.as_ref().map(|d| d.id.clone());
    let links = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("modern edit links")));
    let font = FontId::proportional(m.theme.small);
    let mut moves: Vec<(String, super::Place)> = Vec::new();
    let mut translate: Option<(String, Vec2)> = None;
    let mut preview: Option<(Rect, Rect)> = None;
    let mut merging: Option<Rect> = None;
    let tab_rects = m.tab_rects.borrow().clone();
    for (id, r) in &ids {
        let shown = egui::Area::new(Id::unique(("modern edit", id.as_str())))
            .order(Order::Foreground)
            .fixed_pos(r.min)
            .show(ctx, |ui| {
                let (rr, resp) = ui.allocate_exact_size(r.size(), Sense::click_and_drag());
                let hot = resp.hovered() || dragging.as_deref() == Some(id.as_str());
                let held = p.place(id).anchor.is_some();
                let edge = if hot {
                    accent
                } else if held {
                    accent2.gamma_multiply(0.8)
                } else {
                    accent.gamma_multiply(0.45)
                };
                ui.painter().rect_stroke(
                    rr.shrink(0.5),
                    6.0,
                    Stroke::new(if hot { 2.0 } else { 1.0 }, edge),
                    StrokeKind::Inside,
                );
                if hot {
                    ui.painter().rect_filled(rr, 6.0, accent.gamma_multiply(0.06));
                    for f in [0.0, 0.5, 1.0] {
                        for g in [0.0, 0.5, 1.0] {
                            if f == 0.5 && g == 0.5 {
                                continue;
                            }
                            ui.painter().circle_filled(point(rr, [f, g]), 3.0, accent);
                        }
                    }
                }
                // The label, in a chip at the top left.
                let label = name(id);
                let g = ui.painter().layout_no_wrap(label, font.clone(), text);
                let chip = Rect::from_min_size(rr.min + vec2(6.0, -g.size().y - 8.0), g.size() + vec2(14.0, 6.0));
                let chip = chip.translate(vec2(0.0, if chip.min.y < 0.0 { g.size().y + 14.0 } else { 0.0 }));
                ui.painter().rect_filled(chip, 4.0, Color32::from_black_alpha(200));
                ui.painter().rect_stroke(chip, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
                ui.painter().galley(chip.min + vec2(7.0, 3.0), g, text);
                if hot {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                resp
            });
        let ghost = m.edit.borrow().ghosts.contains(id.as_str());
        if !ghost || dragging.as_deref() == Some(id.as_str()) {
            ctx.move_to_top(shown.response.layer_id);
        }
        let resp = shown.inner;
        let ptr = ctx.input(|i| i.pointer.interact_pos());
        // A right click on a tab takes that window out of the group (on the host's own tab, the group parts); else it
        // parts the window from the one it is held to.
        let tab = ptr.and_then(|at| tab_rects.iter().find(|(h, _, r)| h == id && r.contains(at)));
        if resp.secondary_clicked()
            && let Some((h, t, _)) = tab
        {
            let out: Vec<String> =
                if t == h { p.members(h).into_iter().filter(|k| k != h).collect() } else { vec![t.clone()] };
            for (k, out) in out.iter().enumerate() {
                let mut pl = place_at(p, out, r.min + vec2(24.0, 24.0) * (k as f32 + 1.0), r.size());
                pl.tab = None;
                moves.push((out.clone(), pl));
            }
        } else if resp.secondary_clicked() && p.place(id).anchor.is_some() {
            moves.push((id.clone(), place_at(p, id, r.min, r.size())));
        }
        if resp.drag_started()
            && let Some(at) = ptr
        {
            let group = ctx.input(|i| i.modifiers.alt);
            m.edit.borrow_mut().drag = Some(Drag { id: id.clone(), grab: at - r.min, group });
        }
        let mine = m.edit.borrow().drag.as_ref().is_some_and(|d| &d.id == id);
        if !mine {
            continue;
        }
        let (grab, group) = {
            let e = m.edit.borrow();
            let d = e.drag.as_ref().unwrap();
            (d.grab, d.group)
        };
        let Some(at) = ptr else { continue };
        let mut min = at - grab;
        let grid = m.edit.borrow().grid;
        if grid {
            min = pos2((min.x / GRID).round() * GRID, (min.y / GRID).round() * GRID);
        }
        let s = ctx.content_rect();
        // The screen's edges hold a panel near them.
        let reach = SNAP_PX / ctx.pixels_per_point();
        min.x = if (min.x - s.min.x).abs() < reach { s.min.x } else { min.x };
        min.y = if (min.y - s.min.y).abs() < reach { s.min.y } else { min.y };
        min.x = if (s.max.x - (min.x + r.width())).abs() < reach { s.max.x - r.width() } else { min.x };
        min.y = if (s.max.y - (min.y + r.height())).abs() < reach { s.max.y - r.height() } else { min.y };
        let moved = Rect::from_min_size(min, r.size());
        let merge = if group { None } else { merge_target(p, id, at) };
        if let Some((_, band)) = &merge {
            merging = Some(*band);
        }
        let join = if group || merge.is_some() { None } else { snap(p, id, moved) };
        let shown_at = join.as_ref().map_or(moved, |(_, d)| moved.translate(*d));
        if let Some((a, _)) = &join
            && let Some(t) = p.this.get(&a.to)
        {
            preview = Some((shown_at, *t));
        }
        if group {
            let root = p.root(id);
            translate = Some((root, shown_at.min - r.min));
        } else {
            moves.push((id.clone(), place_at(p, id, shown_at.min, r.size())));
        }
        if resp.drag_stopped() {
            m.edit.borrow_mut().drag = None;
            // Merged: into the group's tabs, its own members with it.
            if let Some((host, _)) = &merge {
                let mut pl = p.place(id);
                (pl.tab, pl.anchor) = (Some(host.clone()), None);
                for k in p.members(id).into_iter().filter(|k| k != id) {
                    let mut kp = p.place(&k);
                    kp.tab = Some(host.clone());
                    moves.push((k, kp));
                }
                moves.retain(|(k, _)| k != id);
                moves.push((id.clone(), pl));
            }
            if let Some((a, _)) = join {
                let mut pl = place_at(p, id, shown_at.min, r.size());
                pl.anchor = Some(a);
                moves.push((id.clone(), pl));
            }
        }
    }
    // The links: a line from each held panel's point to the point it is held at.
    for (id, r) in &ids {
        let Some(a) = p.place(id).anchor else { continue };
        let Some(t) = p.this.get(&a.to) else { continue };
        let (from, to) = (point(*r, a.from), point(*t, a.at));
        links.line_segment([from, to], Stroke::new(2.0, accent2));
        links.circle_filled(from, 4.0, accent2);
        links.circle_stroke(to, 5.0, Stroke::new(1.5, accent2));
    }
    if let Some(b) = merging {
        links.rect_filled(b, 6.0, accent.gamma_multiply(0.25));
        links.rect_stroke(b, 6.0, Stroke::new(2.0, accent), StrokeKind::Outside);
        links.text(b.center(), Align2::CENTER_CENTER, "add as a tab", font.clone(), text);
    }
    if let Some((a, t)) = preview {
        links.rect_stroke(a, 6.0, Stroke::new(2.0, accent), StrokeKind::Outside);
        links.rect_stroke(t, 6.0, Stroke::new(2.0, accent.gamma_multiply(0.6)), StrokeKind::Outside);
        links.text(a.center_top() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, "join", font.clone(), accent);
    }
    for (id, pl) in moves {
        p.layout.insert(id, pl);
        *p.changed = true;
    }
    if let Some((root, d)) = translate
        && d.length() > 0.0
    {
        p.translate(&root, d);
    }
}

/// The editor over the frame's panels (after every panel is drawn); `open` goes false on Done. True when one of its
/// buttons was pressed.
pub fn draw(p: &mut Panels, open: &mut bool) -> bool {
    {
        let mut e = p.m.edit.borrow_mut();
        e.ghosts.clear();
        for (id, r) in &p.this {
            e.seen.insert(id.clone(), r.size());
        }
    }
    if !p.editing {
        p.m.edit.borrow_mut().drag = None;
        return false;
    }
    // The chat window stays at its full room (what rides on it would slide as it folds).
    p.m.arranging.set(true);
    closed(p);
    let grid = p.m.edit.borrow().grid;
    backdrop(p, grid);
    let pressed = toolbar(p, open);
    overlay(p);
    pressed
}
