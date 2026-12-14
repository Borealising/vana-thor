//! The layout editor (ours; /uiedit, Settings' Edit Layout): every panel shows, open or not, over a dimmed screen.
//! A drag moves a panel; let go by another's edge it is held there (an anchor), on another's title band it becomes a
//! tab. Alt+drag moves a group, a right click parts it. More in docs/modern-ui.md, "The rework".

use super::modes::{MODES, Mode};
use super::{Anchor, BOTTOM, Modern, Panels, Show, Title, kit};
use crate::config::ModernModes;
use egui::{Align2, Color32, FontId, Id, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// The panels the editor shows when they are not open: id, name, size in points.
pub const PANELS: [(&str, &str, [f32; 2]); 26] = [
    ("titlewin", "Menu Title", [200.0, 46.0]),
    ("helpwind", "Help Bar", [900.0, 46.0]),
    ("netstat", "Network", [168.0, 46.0]),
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
    ("macro palette", "Macro Palette", [1104.0, 120.0]),
];

/// How near (pixels, whatever the interface size) an edge must come to another panel's to join it; the gap left
/// between joined panels and the grid's step, in points.
const SNAP_PX: f32 = 18.0;
const GAP: f32 = 4.0;
const GRID: f32 = 8.0;

/// The editor's window, a panel by this id.
pub(super) const EDITOR: &str = "uiedit";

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
    /// Show: only what this mode shows (None: everything).
    pub(super) only: Option<Mode>,
    /// The Show list is open.
    only_open: bool,
    /// Where the editor's window was dragged to (None: under the top bar).
    pub(super) at: Option<Pos2>,
    /// The editor was on last frame.
    was_on: bool,
}

impl State {
    /// The closed panels outlined this frame.
    pub(super) fn outlines(&self) -> &std::collections::HashSet<String> {
        &self.ghosts
    }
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
    if let Some(p) = super::modes::PANELS.iter().find(|p| p.0 == id) {
        return p.1.to_string();
    }
    if id == "widescan" {
        return "Wide Scan".to_string();
    }
    match id.strip_prefix("mod:").or_else(|| id.strip_prefix("hud:")) {
        Some(rest) => rest.replace(':', " / "),
        None => id.to_string(),
    }
}

/// What a built-in element is, for its outline and its hover.
fn about(id: &str) -> Option<&'static str> {
    Some(match id {
        "chat" => "The chat log, and the line you type in.",
        "titlewin" => "The name of the menu or window open now.",
        "helpwind" => "What the menu row or the window under the cursor does.",
        "netstat" => "Your connection to the server, and PlayOnline mail waiting.",
        "status" => "Your status effects and the time left on each.",
        "where" => "The zone, the time and day, your map grid, a compass and the weather.",
        "party" => "Your party: each member's HP, MP and TP.",
        "alliance1" | "alliance2" => "One of your alliance's other parties.",
        "target" => "What you have targeted: its name and HP.",
        "cast" => "The spell or ability you are using, as it charges.",
        "pending" => "The action you just sent, until the server takes or refuses it.",
        "countdown" => "An event's or a battlefield's time left.",
        "objective" => "An event's objectives and their progress.",
        "combat" => "The battle commands, while you are engaged.",
        "favourites" => "Your starred spells, abilities and items; a click uses one.",
        "iteminfo" => "The item picked in a list: its description and details.",
        "loot" => "The treasure pool: what dropped, to lot on or pass.",
        "command" => "The main menu.",
        "window" => "Where the main menu's pages open.",
        "cats" => "The categories of your magic and abilities.",
        "list" => "The spells or abilities of a category.",
        "check" => "What /check finds out about a player or a monster.",
        "palette" => "Find and run any command (Ctrl+Space in the chat line).",
        "blklist" => "The players you have blocked.",
        "macro palette" => "Your macros: shows while Ctrl or Alt is held.",
        "minimap" => "A map of the area around you.",
        "widescan" => "Wide Scan's list of what is around you.",
        "regime" => "Your training regime and how far along it is.",
        "timers" | "timers_recasts" => "The recast times of your spells and abilities.",
        "timers_buffs" => "The effects on you, with their time left.",
        "timers_debuffs" => "The effects you put on others, with their time left.",
        "skillchains" => "The skillchain open now, and what can close it.",
        _ => return None,
    })
}

/// What element `id` is: a built-in's line, else its mod's description (`abouts`: mod id, description).
fn describe<'a>(id: &str, abouts: &'a [(String, String)]) -> Option<&'a str> {
    if let Some(t) = about(id) {
        return Some(t);
    }
    let rest = id.strip_prefix("mod:").or_else(|| id.strip_prefix("hud:"))?;
    let m = rest.split(':').next()?;
    abouts.iter().find(|a| a.0 == m).map(|a| a.1.as_str()).filter(|t| !t.is_empty())
}

/// `text` wrapped to `width`, in a dark box with its top left at `at`, over everything.
fn about_box(ctx: &egui::Context, m: &Modern, at: Pos2, width: f32, text: &str) {
    let painter = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("modern edit about")));
    let (font, c) = (FontId::proportional(m.theme.small), m.theme.color("text"));
    let g = painter.layout(text.to_string(), font, c, width - 14.0);
    let r = Rect::from_min_size(at, g.size() + vec2(14.0, 8.0));
    painter.rect_filled(r, 4.0, Color32::from_black_alpha(225));
    painter.rect_stroke(r, 4.0, Stroke::new(1.0, m.theme.color("accent").gamma_multiply(0.5)), StrokeKind::Inside);
    painter.galley(r.min + vec2(7.0, 4.0), g, c);
}

/// An element's label: a built-in panel's name (a mod's window may stand in for it), else a mod's window by the name
/// /uimodes gives it, else `name`.
fn label_of(mods: &[(String, String)], id: &str) -> String {
    let built_in = PANELS.iter().map(|p| p.0).chain(super::modes::PANELS.iter().map(|p| p.0)).any(|k| k == id);
    match mods.iter().find(|m| m.0 == id) {
        Some(m) if !built_in => m.1.clone(),
        _ => name(id),
    }
}

/// Whether `id` is held by a screen edge this frame (extras.rs edge_window): its drag slides it along the edge.
fn edge(p: &Panels, id: &str) -> bool {
    p.edges.contains(id)
}

/// The mode buttons' labels and what each says, the last the pin.
const MODE_BUTTONS: [(&str, &str); 4] = [
    ("Explore", "Shown in Exploration: out of battle, no menu open."),
    ("Combat", "Shown in Combat: engaged, and a few seconds after."),
    ("Manage", "Shown in Management: a menu or a window it opens has the keys."),
    ("Pin", "Pinned: shown in every mode."),
];
const MODE_H: f32 = 20.0;

fn mode_font(m: &Modern) -> FontId {
    FontId::proportional((m.theme.small - 1.5).max(10.0))
}

/// The mode buttons' widths, laid out from the left.
fn mode_widths(ui: &Ui, m: &Modern) -> [f32; 4] {
    let font = mode_font(m);
    MODE_BUTTONS.map(|(l, _)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), Color32::WHITE).size().x + 14.0)
}

/// The mode buttons' whole width.
fn modes_width(ui: &Ui, m: &Modern) -> f32 {
    mode_widths(ui, m).iter().sum::<f32>() + 3.0 * 3.0
}

/// Element `id`'s mode buttons from `min`: one per mode, lit where it shows, and Pin (/uimodes' toggles). True when one
/// was pressed.
fn mode_buttons(ui: &Ui, m: &Modern, id: &str, min: Pos2, cfg: &mut ModernModes) -> bool {
    let font = mode_font(m);
    let pinned = cfg.pinned.iter().any(|p| p == id);
    let mut x = min.x;
    let mut changed = false;
    for (k, w) in mode_widths(ui, m).into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, min.y), vec2(w, MODE_H));
        x += w + 3.0;
        let resp = ui.interact(r, Id::unique(("modern edit mode", id, k)), Sense::click());
        let (label, tip) = MODE_BUTTONS[k];
        let st = if k < 3 {
            let on = !cfg.hidden[k].iter().any(|p| p == id);
            kit::Btn { lit: on && !pinned, cursor: false, off: pinned }
        } else {
            kit::Btn { lit: pinned, cursor: false, off: false }
        };
        kit::paint_button(ui.painter(), m, r, label, &font, st, resp.hovered());
        m.tip(ui, r, label, tip);
        if !resp.clicked() {
            continue;
        }
        changed = true;
        let list = if k < 3 { &mut cfg.hidden[k] } else { &mut cfg.pinned };
        let had = list.iter().any(|p| p == id);
        // A mode's list holds what it hides, the pin's what it pins.
        if had {
            list.retain(|p| p != id);
        } else {
            list.push(id.to_string());
        }
    }
    changed
}

/// An element's label in a chip over its top left (under it at the screen's top). Returns the chip.
fn label_chip(ui: &Ui, m: &Modern, r: Rect, label: &str, edge: Color32) -> Rect {
    let (font, text) = (FontId::proportional(m.theme.small), m.theme.color("text"));
    let g = ui.painter().layout_no_wrap(label.to_string(), font, text);
    let chip = Rect::from_min_size(r.min + vec2(6.0, -g.size().y - 8.0), g.size() + vec2(14.0, 6.0));
    let chip = chip.translate(vec2(0.0, if chip.min.y < 0.0 { g.size().y + 14.0 } else { 0.0 }));
    ui.painter().rect_filled(chip, 4.0, Color32::from_black_alpha(200));
    ui.painter().rect_stroke(chip, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().galley(chip.min + vec2(7.0, 3.0), g, text);
    chip
}

/// The mode buttons beside an element's label chip: right-aligned on it, never over the chip.
fn modes_by(ui: &Ui, m: &Modern, id: &str, r: Rect, chip: Rect, cfg: &mut ModernModes) -> bool {
    let w = modes_width(ui, m);
    let x = (r.max.x - w).max(chip.max.x + 6.0);
    mode_buttons(ui, m, id, pos2(x, chip.center().y - MODE_H / 2.0), cfg)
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
        // A tab group's member stands under its host's id too: the host is the one to hold to.
        if to == id || member(p, to) || p.fixed.contains(to) || p.rests_on(to, id) {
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
                // The nearest; at one distance, by id (the panels come in no set order).
                let nearer = |b: &(f32, Anchor, Vec2)| dist < b.0 - 0.01 || (dist <= b.0 + 0.01 && *to < b.1.to);
                if dist < reach && best.as_ref().is_none_or(nearer) {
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
    // Of panels overlapping there, the one on top: a group by the member it shows, an edge window by its edge area.
    let depth = |to: &str| {
        let shown = p.m.tabs_drawn.borrow().get(to).cloned().unwrap_or_else(|| to.to_string());
        let layers = [("modern panel", shown.as_str()), ("modern edge", to)]
            .map(|k| egui::LayerId::new(Order::Middle, Id::unique(k)));
        p.ctx.memory(|m| m.layer_ids().enumerate().filter(|(_, l)| layers.contains(l)).map(|(i, _)| i).max())
    };
    let mut hits: Vec<(&String, &Rect)> = p.this.iter().collect();
    hits.sort_by_key(|(to, _)| std::cmp::Reverse(depth(to)));
    hits.into_iter().find_map(|(to, t)| {
        let band = Rect::from_min_max(t.min, pos2(t.max.x, t.min.y + band_h.min(t.height())));
        let host = p.host(to).unwrap_or_else(|| to.clone());
        let ok = to != id
            && !member(p, to)
            && !p.fixed.contains(to)
            && host != id
            && !p.rests_on(to, id)
            && band.contains(at);
        ok.then_some((host, band))
    })
}

/// The place that puts panel `id` (`size` big) with its top left at `min`, held to nothing (nor by a screen edge), on
/// its side of the screen.
fn place_at(p: &Panels, id: &str, min: Pos2, size: Vec2) -> super::Place {
    let s = p.ctx.content_rect();
    let (sw, sh) = (s.width().max(1.0), s.height().max(1.0));
    let mut pl = p.place(id);
    // Free of any edge: only an edge window has one to be free of.
    (pl.anchor, pl.float, pl.edge) = (None, p.m.drawers.borrow().contains(id), 0);
    let right = pl.x < 0.0;
    pl.x = if right { ((min.x + size.x) / sw - 1.0).clamp(-1.0, -0.0001) } else { (min.x / sw).clamp(0.0, 0.99) };
    if BOTTOM.contains(&id) {
        pl.b = ((min.y + size.y) / sh).clamp(0.05, 1.0);
    } else {
        pl.y = (min.y / sh).clamp(0.0, 0.99);
    }
    pl
}

/// Panel `id` merged into `host`'s tabs, its members with it: the places that change.
fn merge_into(p: &Panels, id: &str, host: &str) -> Vec<(String, super::Place)> {
    let mut out = Vec::new();
    // A host held by a screen edge stays there while the group is all edge windows; else it stands free first.
    let all_edge = p.edge_capable(host) && p.members(id).iter().all(|k| p.m.drawers.borrow().contains(k));
    if p.edges.contains(host)
        && !all_edge
        && let Some(t) = p.this.get(host)
    {
        let mut hp = place_at(p, host, t.min, t.size());
        hp.tab = None;
        out.push((host.to_string(), hp));
    }
    for k in p.members(id) {
        let mut kp = p.place(&k);
        (kp.tab, kp.anchor) = (Some(host.to_string()), None);
        out.push((k, kp));
    }
    out
}

/// The panels not open, the mods' windows (`shut`: id, title, width) too, as labelled outlines at their places (so
/// they can be moved and joined like the rest).
fn closed(p: &mut Panels, shut: &[(String, String, f32)], abouts: &[(String, String)]) {
    if p.m.edit.borrow().hide_closed {
        return;
    }
    let m = p.m;
    let built_in = PANELS.iter().map(|(id, label, size)| (id.to_string(), label.to_string(), vec2(size[0], size[1])));
    let mods = shut.iter().map(|(id, label, w)| (id.clone(), label.clone(), vec2(*w, 120.0)));
    for (id, label, size) in built_in.chain(mods).collect::<Vec<_>>() {
        let id = id.as_str();
        if p.this.contains_key(id) || p.hidden.contains(&id) || p.vis(id) <= 0.01 {
            continue;
        }
        let size = m.edit.borrow().seen.get(id).copied().unwrap_or(size);
        let title = Title { icon: None, text: &label, note: Some("not open"), name: false };
        let show = Show {
            title: Some(title),
            size: vec2(size.x, 0.0),
            frame: "window_inactive",
            alpha: 0.8,
            ..Default::default()
        };
        p.show(id, show, |ui, room| {
            // The title row and the margins take about 74 points of it; what it is in the rest.
            let w = room.x - 44.0;
            let (font, c) = (FontId::proportional(m.theme.small), m.theme.color("muted"));
            let g = describe(id, abouts).map(|t| ui.painter().layout(t.to_string(), font, c, w));
            let h = (size.y - 74.0).max(g.as_ref().map_or(8.0, |g| g.size().y));
            let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            if let Some(g) = g {
                ui.painter().galley(r.min, g, c);
            }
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

/// The windows that only open in one mode (modes.rs current: the menus put the game in Management, the battle commands
/// show while engaged): the Show list keeps them to it.
pub(super) const OPENS_IN: [(&str, Mode); 9] = [
    ("command", Mode::Management),
    ("command sub", Mode::Management),
    ("window", Mode::Management),
    ("cats", Mode::Management),
    ("list", Mode::Management),
    ("check", Mode::Management),
    ("iteminfo", Mode::Management),
    ("blklist", Mode::Management),
    ("combat", Mode::Combat),
];

/// The Show list's choices: every element, or what one mode shows.
const ONLY: [(Option<Mode>, &str); 4] = [
    (None, "All modes"),
    (Some(Mode::Exploration), "Exploration"),
    (Some(Mode::Combat), "Combat"),
    (Some(Mode::Management), "Management"),
];

/// The editor's bar at the screen's top: what to do, the Show list, the grid, closed panels, the modes' fades, Reset
/// Layout, Reset Modes and Done; under them the elements the modes may hide that are not on the screen, with their
/// mode buttons. The second value is true when a mode changed; the third is the Show field.
fn toolbar(
    p: &mut Panels,
    open: &mut bool,
    cfg: &mut ModernModes,
    mode: Mode,
    away: &[(String, String)],
    abouts: &[(String, String)],
) -> (bool, bool, Rect) {
    let m = p.m;
    let s = p.ctx.content_rect();
    let width = 900.0;
    // Under the top bar (always shown in the editor) until dragged.
    let under = m.top_bar.get().map_or(s.min.y + 54.0, |(bar, _)| bar.max.y + 8.0);
    let at = m.edit.borrow().at.unwrap_or(pos2(s.center().x - width / 2.0, under));
    let h = m.rects.borrow().get(EDITOR).map_or(0.0, |r| r.height());
    let at = pos2(at.x.clamp(s.min.x, (s.max.x - width).max(s.min.x)), at.y.clamp(s.min.y, (s.max.y - h).max(s.min.y)));
    let (grid, hide, only) = {
        let e = m.edit.borrow();
        (e.grid, e.hide_closed, e.only)
    };
    let mut act = None;
    let mut field = Rect::NOTHING;
    let mut modes_changed = false;
    let note = format!("mode now: {}", MODES[mode as usize].1);
    let title = Title { icon: None, text: "Edit Layout", note: Some(&note), name: false };
    p.panel_at(EDITOR, Some(title), width, at, |ui| {
        // A drag on its text moves the window, never selects the text.
        ui.style_mut().interaction.selectable_labels = false;
        ui.label(
            egui::RichText::new(
                "Drag a window to move it. Drop its edge by another window's edge to join them; joined windows move \
                 as one. Drop it on another window's title to add it as a tab. Alt+drag moves a group; right click \
                 parts a window, or takes a tab out. The buttons by a window's name pick the modes it shows in; a \
                 pinned one shows in all of them. Show narrows the screen to what one mode shows.",
            )
            .size(m.theme.small)
            .color(m.theme.color("muted")),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let font = FontId::proportional(m.theme.small);
            ui.label(egui::RichText::new("Show").size(m.theme.small).color(m.theme.color("gold")));
            let now = ONLY.iter().find(|o| o.0 == only).map_or("", |o| o.1);
            field = kit::field(ui, m, now, None, 150.0, font.clone(), None);
            kit::combo_arrow(
                ui.painter(),
                m,
                Rect::from_min_max(pos2(field.max.x - 28.0, field.min.y), field.max),
                m.theme.small,
            );
            if ui.interact(field, Id::unique("modern edit only"), Sense::click()).clicked() {
                act = Some(6);
            }
            m.tip(ui, field, "Show", "Only the windows shown in one mode, or all of them.");
            let buttons = [
                (0, if grid { "Grid: On" } else { "Grid: Off" }, grid),
                (1, if hide { "Closed Windows: Hidden" } else { "Closed Windows: Shown" }, !hide),
                (4, if cfg.fades { "Mode Fades: On" } else { "Mode Fades: Off" }, cfg.fades),
                (2, "Reset Layout", false),
                (5, "Reset Modes", false),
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
        if away.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Not on the screen now:").size(m.theme.small).color(m.theme.color("gold")));
        ui.add_space(2.0);
        let font = FontId::proportional(m.theme.small);
        let bw = modes_width(ui, m);
        let col = (width - 60.0) / 2.0;
        egui::Grid::new(Id::unique("modern edit away")).spacing(vec2(16.0, 4.0)).show(ui, |ui| {
            for (k, (id, label)) in away.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(col, MODE_H + 2.0), Sense::hover());
                let name_w = (col - bw - 8.0).max(40.0);
                let g = super::one_line(ui.painter(), label, font.clone(), m.theme.color("text"), name_w);
                let name = Rect::from_min_size(pos2(r.min.x, r.center().y - g.size().y / 2.0), g.size());
                ui.painter().galley(name.min, g, Color32::WHITE);
                m.tip(ui, name, label, describe(id, abouts).unwrap_or(""));
                modes_changed |= mode_buttons(ui, m, id, pos2(r.max.x - bw, r.min.y + 1.0), cfg);
                if k % 2 == 1 {
                    ui.end_row();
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
        Some(4) => {
            cfg.fades = !cfg.fades;
            modes_changed = true;
        }
        Some(5) => {
            *cfg = ModernModes::default();
            modes_changed = true;
        }
        Some(6) => {
            let mut e = m.edit.borrow_mut();
            e.only_open = !e.only_open;
        }
        _ => {}
    }
    (act.is_some(), modes_changed, field)
}

/// The Show list, open under its field over everything: a pick sets what the editor shows.
fn only_list(p: &Panels, field: Rect) {
    let m = p.m;
    if !m.edit.borrow().only_open || field == Rect::NOTHING {
        return;
    }
    let items: Vec<String> = ONLY.iter().map(|o| o.1.to_string()).collect();
    let at = ONLY.iter().position(|o| o.0 == m.edit.borrow().only).unwrap_or(0);
    let id = Id::unique("modern edit only list");
    let out = kit::combo_list(p.ctx, m, id, field, &items, at, false, FontId::proportional(m.theme.small));
    let mut e = m.edit.borrow_mut();
    if let Some(k) = out.picked {
        (e.only, e.only_open) = (ONLY[k].0, false);
    } else if out.away {
        e.only_open = false;
    }
}

/// Each panel's outline, label, mode buttons and anchor link, and the drags that move and join them; then the mods'
/// HUD groups, outlined. True when a mode changed.
fn overlay(
    p: &mut Panels,
    cfg: &mut ModernModes,
    mods: &[(String, String)],
    moded: &[String],
    abouts: &[(String, String)],
) -> bool {
    let m = p.m;
    let ctx = p.ctx;
    let (accent, accent2, text) = (m.theme.color("accent"), m.theme.color("accent2"), m.theme.color("text"));
    let mut modes_changed = false;
    let mut ids: Vec<(String, Rect)> = p
        .this
        .iter()
        .filter(|(id, _)| !p.fixed.contains(*id) && !member(p, id))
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
                // The label, in a chip at the top left, and the mode buttons beside it.
                let chip = label_chip(ui, m, rr, &label_of(mods, id), edge);
                if moded.iter().any(|k| k == id) {
                    modes_changed |= modes_by(ui, m, id, rr, chip, cfg);
                }
                // An outline says what it is inside it; a drawn one when hovered, by its label.
                let ghost = m.edit.borrow().ghosts.contains(id.as_str());
                if resp.hovered()
                    && dragging.is_none()
                    && !ghost
                    && let Some(t) = describe(id, abouts)
                {
                    let below = chip.min.y > rr.min.y;
                    let at = if below { chip.left_bottom() + vec2(0.0, 4.0) } else { rr.min + vec2(6.0, 6.0) };
                    about_box(ctx, m, at, rr.width().clamp(220.0, 340.0), t);
                }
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
        // A right click on a tab takes that window out of the group (on the host's tab, the group parts); else it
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
            // The buffs and debuffs stand under the recasts until moved: moving the recasts leaves them where they are.
            if id == "timers_recasts" {
                for k in ["timers_buffs", "timers_debuffs"] {
                    if !p.layout.contains_key(k) {
                        let pl = p.place(k);
                        p.layout.insert(k.to_string(), pl);
                        *p.changed = true;
                    }
                }
            }
            // Held where it was pressed (egui starts the drag a few points later).
            let (group, from) = ctx.input(|i| (i.modifiers.alt, i.pointer.press_origin().unwrap_or(at)));
            m.edit.borrow_mut().drag = Some(Drag { id: id.clone(), grab: from - r.min, group });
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
        // An edge window: along its edge or to another, as its drag moves it; or joined to a window.
        if edge(p, id) {
            let s = ctx.content_rect();
            let (sw, sh) = (s.width().max(1.0), s.height().max(1.0));
            let free = |p: &Panels, min: Pos2| super::Place {
                float: true,
                edge: 0,
                x: (min.x / sw).clamp(0.0, 0.99),
                y: (min.y / sh).clamp(0.0, 0.99),
                anchor: None,
                ..p.place(id)
            };
            let moved = Rect::from_min_size(at - grab, r.size());
            let join = if group { None } else { snap(p, id, moved) };
            if let Some((a, d)) = &join
                && let Some(t) = p.this.get(&a.to)
            {
                preview = Some((moved.translate(*d), *t));
            }
            // Or a tab of the window whose title it is over.
            let merge = if group { None } else { merge_target(p, id, at) };
            if let Some((_, band)) = &merge {
                (merging, preview) = (Some(*band), None);
            }
            if join.is_none() && merge.is_none() && (resp.dragged() || resp.drag_stopped()) {
                super::extras::edge_drag(p, id, *r, 7, super::extras::EdgeDrag::new(at, resp.drag_stopped()));
            }
            if resp.drag_stopped() {
                m.edit.borrow_mut().drag = None;
                *m.edge_ghost.borrow_mut() = None;
                if let Some((host, _)) = merge {
                    moves.extend(merge_into(p, id, &host));
                } else if let Some((a, d)) = join {
                    let pl = super::Place { anchor: Some(a), ..free(p, moved.translate(d).min) };
                    p.layout.insert(id.clone(), pl);
                    *p.changed = true;
                }
            }
            continue;
        }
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
            if let Some((host, _)) = &merge {
                moves.retain(|(k, _)| k != id);
                moves.extend(merge_into(p, id, host));
            } else if let Some((a, _)) = join {
                let mut pl = place_at(p, id, shown_at.min, r.size());
                pl.anchor = Some(a);
                moves.push((id.clone(), pl));
            } else if p.edge_capable(id)
                && let Some(pl) = super::extras::edge_hold(m, &p.place(id), shown_at, s)
            {
                // A window that may be held by a screen edge, let go by one, is held there.
                moves.retain(|(k, _)| k != id);
                moves.push((id.clone(), pl));
            }
        }
    }
    // A drag whose panel went away before its release (never told drag_stopped) ends with the button.
    if !ctx.input(|i| i.pointer.any_down()) && m.edit.borrow().drag.is_some() {
        m.edit.borrow_mut().drag = None;
        *m.edge_ghost.borrow_mut() = None;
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
    // The mods' HUD groups: outlined with their mode buttons; their mods place them.
    let groups: Vec<(String, Rect)> = m.hud_groups.borrow().iter().map(|(k, r)| (k.clone(), *r)).collect();
    for (id, r) in groups {
        egui::Area::new(Id::unique(("modern edit hud", id.as_str()))).order(Order::Foreground).fixed_pos(r.min).show(
            ctx,
            |ui| {
                let (rr, resp) = ui.allocate_exact_size(r.size(), Sense::hover());
                let edge = if resp.hovered() { accent } else { accent.gamma_multiply(0.35) };
                ui.painter().rect_stroke(rr.expand(2.0), 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
                let label = format!("{} (placed by its mod)", label_of(mods, &id));
                let chip = label_chip(ui, m, rr.expand(2.0), &label, edge);
                if resp.hovered()
                    && let Some(t) = describe(&id, abouts)
                {
                    about_box(ctx, m, chip.left_bottom() + vec2(0.0, 4.0), 300.0, t);
                }
                if moded.contains(&id) {
                    modes_changed |= modes_by(ui, m, &id, rr, chip, cfg);
                }
            },
        );
    }
    modes_changed
}

/// The editor over the frame's panels (after every panel is drawn); `open` goes false on Done. `cfg`, `mode` and `mods`
/// are the UI modes' (modes.rs: the config, the mode now, the mods' windows they list); `abouts` each mod's id and
/// description; `shut` the mods' windows not open (id, title, width). True when one of its buttons was pressed, and
/// when a mode changed.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    p: &mut Panels,
    open: &mut bool,
    cfg: &mut ModernModes,
    mode: Mode,
    mods: &[(String, String)],
    abouts: &[(String, String)],
    shut: &[(String, String, f32)],
) -> (bool, bool) {
    {
        let mut e = p.m.edit.borrow_mut();
        e.ghosts.clear();
        // Only a new size takes a key (this runs every frame, the editor open or not).
        for (id, r) in &p.this {
            if e.seen.get(id) != Some(&r.size()) {
                e.seen.insert(id.clone(), r.size());
            }
        }
        // Opened or closed mid-drag: no drag of either kind goes on across it (its release is never seen).
        if std::mem::replace(&mut e.was_on, p.editing) != p.editing {
            e.drag = None;
            *p.m.edge_ghost.borrow_mut() = None;
            *p.m.dragging.borrow_mut() = None;
        }
    }
    if !p.editing {
        let mut e = p.m.edit.borrow_mut();
        (e.drag, e.only_open) = (None, false);
        return (false, false);
    }
    // The chat window stays at its full room (what rides on it would slide as it folds).
    p.m.arranging.set(true);
    closed(p, shut, abouts);
    let grid = p.m.edit.borrow().grid;
    backdrop(p, grid);
    // What the modes may hide, and of it what is not on the screen (listed in the toolbar).
    let rows = super::modes::rows(mods);
    let moded: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    let away: Vec<(String, String)> = rows
        .into_iter()
        .filter(|(id, _)| {
            // A tab of a group is on the screen in its group.
            let drawn = (p.this.contains_key(id) || member(p, id)) && !p.fixed.contains(id);
            !drawn && !p.m.hud_groups.borrow().contains_key(id) && p.vis(id) > 0.01
        })
        .collect();
    let (pressed, mut changed, field) = toolbar(p, open, cfg, mode, &away, abouts);
    changed |= overlay(p, cfg, mods, &moded, abouts);
    // The editor's window over the outlines and the links.
    p.ctx.move_to_top(egui::LayerId::new(Order::Foreground, Id::unique(("modern panel", EDITOR))));
    only_list(p, field);
    (pressed, changed)
}
