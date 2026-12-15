//! Pure layout and catalog helpers for the companion. No GPU, no Android.

/// Game-font cap height we lay text out for, in millimetres. The glyph is about 13 layout units.
const TEXT_MM: f32 = 2.6;
/// Smallest control, in millimetres. 7 mm is about 48 dp.
const MIN_MM: f32 = 7.0;
pub const TAB_COUNT: u32 = 17;
/// Chat sits on the bottom edge, next to Keyboard.
pub const CHAT_TAB: u8 = 7;
/// GM commands, in the bottom row's old "GM" slot.
pub const GM_TAB: u8 = 6;
/// Camp spots, on the bottom row. A dev-tools tab.
pub const CAMPS_TAB: u8 = 8;
/// Vana'diel clock, weather and the fixed departure and guild hours.
pub const TIME_TAB: u8 = 9;
/// Survival guides, and the checklists. On the bottom row after Time.
pub const PROGRESS_TAB: u8 = 10;
/// The treasure pool. On the bottom row after Progress.
pub const TREASURE_TAB: u8 = 11;
/// Seen and defeated monsters. On the bottom row after Treasure.
pub const BESTIARY_TAB: u8 = 12;
/// Hotbars' gamepad crossbar. On the bottom row after Bestiary. Always shown.
pub const CROSSBAR_TAB: u8 = 13;
/// Pet, commands and the job list. Shown on SMN, BST and PUP when the setting is on.
pub const PETS_TAB: u8 = 14;
/// Blue magic. Registered now; the page is not drawn yet, so the tab stays hidden.
pub const BLUE_TAB: u8 = 15;
/// Fishing. Registered now; the page is not drawn yet, so the tab stays hidden.
pub const FISHING_TAB: u8 = 16;

pub const WIKI_HOME: &str = "https://www.bg-wiki.com";

/// Device pixels for `mm` millimetres at Android density (`dpi / 160`).
pub fn mm_to_px(mm: f32, density: f32) -> f32 {
    let d = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    mm / 25.4 * (d * 160.0)
}

/// How far a finger may wander and still count as a still tap. 8 dp at the panel density,
/// the slide rule: a resting finger's 1–3 px of jitter stays inside it.
pub fn chip_slop_px(density: f32) -> f32 {
    let d = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    8.0 * d
}

/// Top edge: Map, Gear, Party, Items. Bottom edge: Keyboard, Chat, Wiki, GM, Camps, Time, Progress,
/// Treasure, Bestiary, Crossbar, then the job tabs (Pets, Blue Magic, Fishing).
pub const TOP_TABS: [u8; 4] = [0, 1, 2, 3];
pub const BOTTOM_TABS: [u8; 13] = [
    4,
    CHAT_TAB,
    5,
    GM_TAB,
    CAMPS_TAB,
    TIME_TAB,
    PROGRESS_TAB,
    TREASURE_TAB,
    BESTIARY_TAB,
    CROSSBAR_TAB,
    PETS_TAB,
    BLUE_TAB,
    FISHING_TAB,
];

/// Which optional tabs are in the row. Time, Progress and Treasure are on unless a setting hides them.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub gm: bool,
    pub time: bool,
    pub progress: bool,
    pub treasure: bool,
    pub bestiary: bool,
    /// Pets is on only for a pet job, and only when the caller sets this. [`Self::with_gm`] leaves it off
    /// so L1/R1 and the bottom row stay as they were for every other job.
    pub pets: bool,
    /// Saved for a later build. The tab stays hidden until that page is drawn.
    pub blue: bool,
    /// Saved for a later build. The tab stays hidden until that page is drawn.
    pub fishing: bool,
}

impl Shown {
    /// Every optional flag on. Blue and Fishing are still hidden: their pages are not drawn yet.
    pub fn all() -> Self {
        Self {
            gm: true,
            time: true,
            progress: true,
            treasure: true,
            bestiary: true,
            pets: true,
            blue: true,
            fishing: true,
        }
    }

    pub fn with_gm(gm: bool) -> Self {
        Self {
            gm,
            time: true,
            progress: true,
            treasure: true,
            bestiary: true,
            pets: false,
            blue: false,
            fishing: false,
        }
    }
}

fn tab_shown(id: u8, shown: Shown) -> bool {
    if id == GM_TAB && !shown.gm {
        return false;
    }
    if id == TIME_TAB && !shown.time {
        return false;
    }
    if id == PROGRESS_TAB && !shown.progress {
        return false;
    }
    if id == TREASURE_TAB && !shown.treasure {
        return false;
    }
    if id == BESTIARY_TAB && !shown.bestiary {
        return false;
    }
    if id == PETS_TAB {
        return shown.pets;
    }
    // Blue and Fishing are registered. This stage does not draw them, so they stay out of the row
    // even when the setting that will show them later is on.
    if id == BLUE_TAB || id == FISHING_TAB {
        // The flags are saved for the later pages. This stage does not draw them.
        let _saved = (shown.blue, shown.fishing);
        return false;
    }
    #[cfg(not(feature = "dev-tools"))]
    if id == CAMPS_TAB {
        return false;
    }
    true
}

/// Bottom-row tabs. The GM tab is absent while its setting is off. Camps is a dev-tools tab.
/// Time is on unless [`Shown::time`] says otherwise. `bottom_tabs` keeps Time on.
pub fn bottom_tabs(gm: bool) -> Vec<u8> {
    bottom_shown(Shown::with_gm(gm))
}

pub fn bottom_shown(shown: Shown) -> Vec<u8> {
    BOTTOM_TABS.iter().copied().filter(|&id| tab_shown(id, shown)).collect()
}

/// Menu order is the tab index order, without a hidden tab.
pub fn menu_ids(gm: bool) -> Vec<u8> {
    menu_shown(Shown::with_gm(gm))
}

pub fn menu_shown(shown: Shown) -> Vec<u8> {
    (0..TAB_COUNT as u8).filter(|&id| tab_shown(id, shown)).collect()
}

/// L1/R1 steps along the bars: top row left to right, then the bottom row. A tab that is not in the
/// row (the GM tab while it is off) steps to Map. Time stays in the row.
pub fn step_frame(tab: u8, delta: i8, gm: bool) -> u8 {
    step_shown(tab, delta, Shown::with_gm(gm))
}

pub fn step_shown(tab: u8, delta: i8, shown: Shown) -> u8 {
    let mut order = Vec::with_capacity(TOP_TABS.len() + BOTTOM_TABS.len());
    order.extend_from_slice(&TOP_TABS);
    order.extend(bottom_shown(shown));
    let Some(i) = order.iter().position(|&t| t == tab) else {
        return order[0];
    };
    let n = order.len() as i32;
    let j = (i as i32 + delta as i32).rem_euclid(n) as usize;
    order[j]
}

/// One key on the companion keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyId {
    Char(char),
    Shift,
    Caps,
    Sym,
    Space,
    Back,
    Enter,
}

/// Layout for one second-display size. Coordinates are layout units; `scale` is device pixels per unit.
/// The page is the whole panel. Navigation is a floating bar drawn over it.
/// A side rail is allowed only on a wide landscape panel.
#[derive(Clone, Copy, Debug)]
pub struct ScreenLayout {
    /// Device pixels per layout unit. The layout test checks `scale * target` against 7 mm.
    #[allow(dead_code)]
    pub scale: f32,
    pub size: [u32; 2],
    /// Minimum control, in layout units. `scale * target` is at least 7 mm.
    pub target: f32,
    /// Gap between keys, about 5 device pixels (inside 4–6).
    pub gap: f32,
    /// Preferred key width, about 8 mm, still at least `target` when the row has room.
    pub key: f32,
    /// Unused. The old top tab row. Height 0: the page is the whole panel.
    #[allow(dead_code)]
    pub top: [f32; 4],
    /// Unused. The old bottom tab row. Height 0.
    #[allow(dead_code)]
    pub bottom: [f32; 4],
    /// The whole panel. Pages fill this. The floating bar is drawn over the bottom edge.
    pub body: [f32; 4],
    /// Height of the top bar.
    #[allow(dead_code)]
    pub tab_h: f32,
    #[allow(dead_code)]
    pub portrait: bool,
    /// A side rail fits: landscape, not the menu fallback, and wide enough for a rail plus content.
    pub rails: bool,
    /// Always false. The old menu fallback is the More sheet on the floating bar.
    pub menu: bool,
}

/// Layout for a panel of `px` device pixels at `density`. Any second display: the scale comes from
/// the density and a readable text size, and controls stay at least 7 mm.
/// Every optional tab is treated as showing. Callers that know the settings use [`screen_for`].
pub fn screen_layout(px: [u32; 2], density: f32) -> ScreenLayout {
    screen_for(px, density, Shown::all())
}

/// [`screen_layout`] for one panel. `shown` no longer changes the page rectangle: every tab lives
/// in the More sheet, and the page is always the whole panel.
pub fn screen_for(px: [u32; 2], density: f32, _shown: Shown) -> ScreenLayout {
    let density = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    let (pw, ph) = (px[0].max(1) as f32, px[1].max(1) as f32);
    let text_px = mm_to_px(TEXT_MM, density).max(12.0);
    let touch_px = mm_to_px(MIN_MM, density);
    let scale = (text_px / 13.0).max(1.0);
    let target = (touch_px / scale).ceil().max(16.0);
    let size = [(pw / scale).round().max(1.0) as u32, (ph / scale).round().max(1.0) as u32];
    let (lw, lh) = (size[0] as f32, size[1] as f32);
    let portrait = ph > pw + 1.0;
    let menu = false;
    let top = [0.0, 0.0, lw, 0.0];
    let bottom = [0.0, lh, lw, 0.0];
    let body = [0.0, 0.0, lw, lh.max(1.0)];
    let gap = (5.0 / scale).clamp(4.0 / scale, 6.0 / scale);
    let key = (mm_to_px(8.0, density) / scale).max(target);
    let rails = !portrait && lw >= target * 10.0;
    ScreenLayout { scale, size, target, gap, key, top, bottom, body, tab_h: target, portrait, rails, menu }
}

/// The shared search-keyboard height. The wiki page and the drawn keys both use this, so the page
/// is not left with an empty band under the WebView. When the region can hold it, the band is at
/// least the preview line plus one key row (`2 * target`); a shorter band draws keys under 7 mm.
pub fn search_keyboard_h(area_h: f32, target: f32) -> f32 {
    let room = area_h.max(1.0);
    let min_h = (target * 2.0).min(room);
    let h = (target * 5.0).min(room * 0.55).max(min_h).min(room);
    // Leave the page a sliver so the WebView and the keyboard only meet, they do not cover each other.
    // Do not shave that sliver off a band that is exactly the preview and one key row.
    if room > h + 1.0 { h } else { h.max(min_h).min(room) }
}

fn grid_flow(n: usize, origin: [f32; 2], width: f32, cell: f32, gap: f32) -> (Vec<[f32; 4]>, f32) {
    if n == 0 || width < 1.0 {
        return (Vec::new(), 0.0);
    }
    let cols = ((width + gap) / (cell + gap)).floor().max(1.0) as usize;
    let cols = cols.min(n).max(1);
    let mut rects = Vec::with_capacity(n);
    for i in 0..n {
        let (col, row) = (i % cols, i / cols);
        rects.push([origin[0] + col as f32 * (cell + gap), origin[1] + row as f32 * (cell + gap), cell, cell]);
    }
    let rows = n.div_ceil(cols);
    let h = rows as f32 * cell + rows.saturating_sub(1) as f32 * gap;
    (rects, h)
}

fn fully_inside(r: [f32; 4], clip: [f32; 4]) -> bool {
    r[1] >= clip[1] - 0.4
        && r[1] + r[3] <= clip[1] + clip[3] + 0.4
        && r[0] >= clip[0] - 0.4
        && r[0] + r[2] <= clip[0] + clip[2] + 0.4
}

/// Top legend strip: one label chip, the height the column letters are drawn at.
pub const LEGEND_ROW_H: f32 = crate::client::thor_map::CHIP_H;
/// The scan warning and the map notice. They share one line just above the nav pill.
pub const MAP_NOTE_H: f32 = 20.0;
/// Left legend strip: the widest row number ("16") plus the chip's side padding.
pub const LEGEND_COL_W: f32 = 2.0 * GLYPH + 4.0;

/// The letter row across the top of `map` and the number column down its left edge.
/// The picture still fills `map`. The tools button sits below the row; the zoom readout sits clear of the column
/// and above the note strip.
pub fn legend_gutters(map: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let top_h = LEGEND_ROW_H.min(map[3].max(0.0));
    let left_w = LEGEND_COL_W.min(map[2].max(0.0));
    ([map[0], map[1], map[2], top_h], [map[0], map[1], left_w, map[3]])
}

/// The plate drawn in the tools-button spot while freehand drawing is on.
pub const DRAW_DONE: &str = "Drawing - Done";

/// The map picture, the tools button, and the zoom readout. The other controls live on [`map_tools`].
#[derive(Clone, Copy, Debug)]
pub struct MapLayout {
    /// Tools button. Top-right of the picture, below the letter row and clear of the number column.
    pub tools: [f32; 4],
    /// [`DRAW_DONE`], same corner, wider so the words fit. Drawn instead of `tools` while drawing.
    pub done: [f32; 4],
    /// Zoom factor. Bottom-left, above the note strip, clear of the number column and the nav pill. Not a button.
    pub level: [f32; 4],
    pub map: [f32; 4],
}

/// Top of the floating bar, from the same metrics [`nav_geom`] uses.
fn bar_top(layout: &ScreenLayout) -> f32 {
    let (margin, mut bar_h) = nav_metrics(layout);
    let lh = layout.size[1] as f32;
    if bar_h + margin > lh {
        bar_h = (lh - margin).max(8.0);
    }
    (lh - margin - bar_h).max(layout.body[1] + 8.0)
}

pub fn map_layout(layout: &ScreenLayout) -> MapLayout {
    let t = layout.target.max(8.0);
    let g = layout.gap.max(2.0);
    let map = layout.body;
    let m = g.max(4.0);
    let top_edge = map[1] + LEGEND_ROW_H;
    let pill = bar_top(layout);
    let room_w = (map[2] - LEGEND_COL_W - m * 2.0).max(8.0);
    let room_h = (pill - 2.0 - top_edge - m).max(8.0);
    let cell = t.min(room_w).min(room_h).max(8.0);
    let tools_x = (map[0] + map[2] - m - cell).max(map[0] + LEGEND_COL_W + m);
    let tools_y = top_edge + m.min((pill - 2.0 - top_edge - cell).max(0.0));
    let tools_w = cell.min((map[0] + map[2] - tools_x).max(8.0));
    let tools = [tools_x, tools_y, tools_w, cell];
    // Anchored to the tools button's right edge, growing left, still clear of the number column.
    let done_w = (label_width(DRAW_DONE) + 16.0).min(room_w).max(tools_w);
    let done_x = (tools_x + tools_w - done_w).max(map[0] + LEGEND_COL_W + m);
    let done_w = (tools_x + tools_w - done_x).max(8.0);
    let done = [done_x, tools_y, done_w, cell];
    // "×4.0" is the widest factor the client shows.
    // The note rect starts 2 px above its baseline (one `MAP_NOTE_H` line above the pill) and is that tall.
    // The readout sits one gap above that strip, so a warning does not cover the factor.
    let level_h = 16.0_f32.min(cell).max(12.0);
    let level_w = (label_width("×4.0") + 12.0).min(room_w).max(28.0);
    let level_x = map[0] + m + LEGEND_COL_W;
    let note_top = pill - 2.0 - MAP_NOTE_H;
    let level_y = (note_top - 2.0 - level_h).max(top_edge + m);
    let level = [level_x, level_y, level_w.min((map[0] + map[2] - level_x - m).max(8.0)), level_h];
    MapLayout { tools, done, level, map }
}

/// The corner readout. `None` at ×1.0, where the picture already fits the panel.
pub fn zoom_caption(span: f32) -> Option<String> {
    let factor = 512.0 / span.max(1.0);
    let shown = (factor * 10.0).round() / 10.0;
    if (shown - 1.0).abs() < 0.001 { None } else { Some(format!("×{shown:.1}")) }
}

/// Zoom, filters, Scan, Names, Pins, Draw and Clear, on one card over the map.
#[derive(Clone, Copy, Debug)]
pub struct MapTools {
    pub card: [f32; 4],
    pub close: [f32; 4],
    pub zoom: [[f32; 4]; 2],
    pub filters: [[f32; 4]; 4],
    pub scan: [f32; 4],
    pub names: [f32; 4],
    pub pins: [f32; 4],
    pub draw: [f32; 4],
    pub clear: [f32; 4],
}

/// Five rows (title, zoom, filters, Scan, Names) centred above the nav pill, so the map stays visible around the card.
pub fn map_tools(layout: &ScreenLayout) -> MapTools {
    let t = layout.target.max(8.0);
    let g = layout.gap.max(2.0);
    let (margin, _) = nav_metrics(layout);
    let lw = layout.size[0] as f32;
    let pill = bar_top(layout);
    let left = margin;
    let top = margin.max(layout.body[1]);
    let avail_w = (lw - margin * 2.0).max(8.0);
    let avail_h = (pill - top).max(8.0);
    // Title, zoom, filters, Scan, Names. A gap between each, plus padding above and below.
    let n_rows = 5.0;
    let n_gaps = 6.0;
    let mut cell = ((avail_h - n_gaps * g) / n_rows).clamp(8.0, t);
    if n_rows * cell + n_gaps * g > avail_h + 0.5 {
        cell = ((avail_h - n_gaps * g) / n_rows).max(4.0);
    }
    let pad = g;
    let inner_max = (avail_w - pad * 2.0).max(8.0);
    let mut chip_w = ((inner_max - 3.0 * g) / 4.0).clamp(4.0, (cell * 1.8).max(8.0));
    let card_w = (4.0 * chip_w + 3.0 * g + pad * 2.0).min(avail_w).max(8.0);
    chip_w = ((card_w - pad * 2.0 - 3.0 * g) / 4.0).max(4.0);
    let card_h = (n_rows * cell + n_gaps * g).min(avail_h);
    cell = ((card_h - n_gaps * g) / n_rows).max(4.0);
    let card_x = left + ((avail_w - card_w) * 0.5).max(0.0);
    let card_y = top + ((avail_h - card_h) * 0.5).max(0.0);
    let card = [card_x, card_y, card_w, card_h];
    let close_w = cell.min((card_w * 0.42).max(8.0));
    let close = [(card_x + card_w - pad - close_w).max(card_x), card_y + g, close_w.min(card_w), cell];
    let x0 = card_x + pad;
    let mut y = card_y + g + cell + g;
    let zw = cell.min(chip_w);
    let zoom = [[x0, y, zw, cell], [x0 + zw + g, y, zw, cell]];
    y += cell + g;
    let mut filters = [[0.0; 4]; 4];
    for i in 0..4 {
        filters[i] = [x0 + i as f32 * (chip_w + g), y, chip_w, cell];
    }
    y += cell + g;
    let inner = (4.0 * chip_w + 3.0 * g).max(chip_w);
    let scan_w = (chip_w * 2.6 + g).min(inner).max(chip_w);
    let scan = [x0, y, scan_w, cell];
    y += cell + g;
    let names = [x0, y, chip_w, cell];
    let pins = [x0 + chip_w + g, y, chip_w, cell];
    let draw = [x0 + 2.0 * (chip_w + g), y, chip_w, cell];
    let clear = [x0 + 3.0 * (chip_w + g), y, chip_w, cell];
    MapTools { card, close, zoom, filters, scan, names, pins, draw, clear }
}

/// How many tabs the floating bar holds. A sixth visible pin is refused.
pub const NAV_PIN_MAX: usize = 5;
/// Saved pins. The bar still draws five. The extra slots keep a hidden job pin beside a full bar,
/// so it can come back on that job without being evicted when the fifth visible pin is added.
pub const NAV_PIN_SAVED: usize = NAV_PIN_MAX + 3;
/// Companion glyph width in layout units. The chat measure uses the same figure.
pub const GLYPH: f32 = 8.0;
/// Extra width around a bar label, so the glyphs sit inside the slot.
pub const LABEL_PAD: f32 = 12.0;
/// `key_face` will not shrink a label past this.
pub const LABEL_SCALE_FLOOR: f32 = 0.5;
/// The More sheet's top corners. Small, so the title and Close sit inside the shell.
pub const SHEET_RADIUS: f32 = 8.0;

/// Width of a label at scale 1, in layout units.
pub fn label_width(label: &str) -> f32 {
    label.chars().count() as f32 * GLYPH
}

/// A tab this build draws. Camps is absent outside a dev build.
pub fn tab_visible(id: u8, shown: Shown) -> bool {
    tab_shown(id, shown)
}

/// Keyboard, wiki, gear, chat, treasure, bestiary, GM and Camps keep a fixed bottom edge above the bar.
/// Party, items, time, progress and the crossbar use the full panel and pad their scroll instead.
/// GM and Camps are in this list because their status line is that edge: the list is the region
/// above it, so the list cannot also run under the pill without covering the status.
pub fn reserves_bar(tab: u8) -> bool {
    matches!(tab, 1 | 4 | 5 | CHAT_TAB | GM_TAB | CAMPS_TAB | TREASURE_TAB | BESTIARY_TAB)
}

/// The rectangle a page lays out in. Map and the scrolling lists keep the full panel.
/// A page with a fixed bottom control loses `pad` at the bottom, so the control stays above the bar.
pub fn page_body(layout: &ScreenLayout, tab: u8, pad: f32) -> ScreenLayout {
    let mut page = *layout;
    if tab != 0 && reserves_bar(tab) && pad > 0.0 {
        let floor = layout.target.min(page.body[3]).max(1.0);
        page.body[3] = (page.body[3] - pad).max(floor).min(page.body[3]);
    }
    page
}

/// The rectangle `draw` lays a page out in. `occlude` is the bar's top to the panel bottom,
/// shrunk or expanded, so the margin under a shrunk button counts.
pub fn page_for(layout: &ScreenLayout, tab: u8, occlude: f32) -> ScreenLayout {
    let pad = if tab == 0 { 0.0 } else { occlude.max(0.0) };
    page_body(layout, tab, pad)
}

/// The help card's page: the panel, stopped at the top of the bar.
pub fn help_page(layout: &ScreenLayout, occlude: f32) -> ScreenLayout {
    let mut page = *layout;
    let floor = layout.target.min(page.body[3]).max(1.0);
    page.body[3] = (page.body[3] - occlude.max(0.0)).max(floor).min(page.body[3]);
    page
}

/// `body` with `pad` taken off the bottom, so a fixed footer sits on the bar's top edge.
pub fn above_bar(body: [f32; 4], pad: f32) -> [f32; 4] {
    [body[0], body[1], body[2], (body[3] - pad.max(0.0)).max(1.0)]
}

/// Scroll padding so the last row can sit clear of the bar, including the margin above a shrunk
/// button. Zero on the map and on a page that already reserved the bar (`page_body`).
pub fn scroll_pad(tab: u8, occlude: f32) -> f32 {
    if tab == 0 || reserves_bar(tab) { 0.0 } else { occlude.max(0.0) }
}

/// Why the floating Lot / Pass card is drawn, or hidden. Each flag is one cover from the companion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootGate {
    /// Companion setting "Loot buttons on every tab".
    pub enabled: bool,
    /// At least one item this character can still lot or pass.
    pub waiting: bool,
    /// The Treasure tab is the open page.
    pub treasure: bool,
    pub map_tools: bool,
    /// The More sheet, or the pins list.
    pub sheet: bool,
    pub rules: bool,
    /// Help, or an item card.
    pub item_card: bool,
    pub chip: bool,
    /// The collapsed tab menu.
    pub collapsed: bool,
    pub popup: bool,
    /// A server menu, or the crossbar slot list.
    pub menu: bool,
    /// The crossbar overlay (LT/RT held on a tab other than Crossbar).
    pub cross: bool,
    /// The Keyboard tab, or the software keyboard.
    pub keyboard: bool,
    /// A text field has focus.
    pub text: bool,
    /// A finger is down. The card stays off so it does not flash before Treasure opens.
    pub finger: bool,
    /// A press is in progress. Same as [`Self::finger`].
    pub press: bool,
}

impl LootGate {
    /// Waiting loot, the setting on, and nothing covering the page.
    pub const fn ready() -> Self {
        Self {
            enabled: true,
            waiting: true,
            treasure: false,
            map_tools: false,
            sheet: false,
            rules: false,
            item_card: false,
            chip: false,
            collapsed: false,
            popup: false,
            menu: false,
            cross: false,
            keyboard: false,
            text: false,
            finger: false,
            press: false,
        }
    }

    pub fn shows(self) -> bool {
        self.enabled
            && self.waiting
            && !self.treasure
            && !self.map_tools
            && !self.sheet
            && !self.rules
            && !self.item_card
            && !self.chip
            && !self.collapsed
            && !self.popup
            && !self.menu
            && !self.cross
            && !self.keyboard
            && !self.text
            && !self.finger
            && !self.press
    }

    /// The place the card holds. A finger or a press hides the drawing and keeps this, so the
    /// target strip does not drop into the gap for that touch.
    pub fn reserves(self) -> bool {
        Self { finger: false, press: false, ..self }.shows()
    }
}

/// The zoom readout and the note above the pill. Off while the loot card is up: both use that
/// strip, and a narrow panel cannot keep them clear of the card.
pub fn map_foot_shown(card_up: bool) -> bool {
    !card_up
}

/// The floating card: icon, name, and two wide Lot and Pass bars, sitting above `pill`.
#[derive(Clone, Copy, Debug)]
pub struct LootCard {
    pub card: [f32; 4],
    pub icon: [f32; 4],
    pub name: [f32; 4],
    pub lot: [f32; 4],
    pub pass: [f32; 4],
    /// Added to the list's bottom inset while the card shows. From the card's top to the pill's top,
    /// so the last row can sit clear of the card the same way it already sits clear of the pill.
    pub inset: f32,
}

/// What a point on the card does. A bubble is chosen before the card body, and either before `page`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootHit {
    Lot,
    Pass,
    Open,
    Page,
}

fn rect_has(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

/// Lot, Pass, or the card body, ahead of a page control that contains the same point.
pub fn loot_hit(p: [f32; 2], card: &LootCard, page: [f32; 4]) -> Option<LootHit> {
    if rect_has(p, card.lot) {
        Some(LootHit::Lot)
    } else if rect_has(p, card.pass) {
        Some(LootHit::Pass)
    } else if rect_has(p, card.card) {
        Some(LootHit::Open)
    } else if rect_has(p, page) {
        Some(LootHit::Page)
    } else {
        None
    }
}

/// Bevel of the menu frame (`UiBatch::push_frame` edge pieces). Card contents stay inside it.
const FRAME_EDGE: f32 = 5.0;
/// Two 24-unit frame corners. A card this tall does not stack them.
const FRAME_SPAN: f32 = 48.0;

/// Width over height for a Lot or Pass bar. Wide enough that the two command-bar caps leave a middle.
const MENU_BAR_ASPECT: f32 = 2.2;

/// A command-menu bar of about `height`, no wider than `max_w`. The width stays above the height so
/// the stretched middle draws. A tight `max_w` shortens the bar instead of making it square.
pub fn menu_bar_size(height: f32, max_w: f32) -> (f32, f32) {
    let height = if height.is_finite() { height.max(1.0) } else { 1.0 };
    let max_w = if max_w.is_finite() { max_w.max(1.0) } else { 1.0 };
    // Two caps are 16/15 of the height. One extra texel keeps the middle above zero.
    let min_w = height * 16.0 / 15.0 + 1.0;
    if max_w >= min_w {
        let bw = (height * MENU_BAR_ASPECT).clamp(min_w, max_w);
        return (bw, height);
    }
    let bw = max_w;
    let bh = ((bw - 1.0) * 15.0 / 16.0).clamp(1.0, height).min((bw - 0.5).max(1.0));
    (bw, bh)
}

/// A compact card centred above the nav pill. The pill rect is only read: the bar stays where it is.
/// The drop shadow under the shell is kept off the pill. Lot and Pass are wide bars of the touch
/// height until the panel cannot hold them, then they shrink together so nothing is clipped. The card
/// is at least the frame's two corners when the room allows, and the icon, name and bars sit inside
/// the bevel.
pub fn loot_card(layout: &ScreenLayout, pill: [f32; 4]) -> LootCard {
    let lw = layout.size[0] as f32;
    let margin = (14.0 * nav_factor(layout)).max(4.0);
    let gap = layout.gap.max(4.0);
    // A band under the card, so the window does not sit on the pill.
    let shadow = 4.0;
    let avail_w = (lw - margin * 2.0).max(16.0);
    let room_h = (pill[1] - shadow - gap).max(4.0);
    let min_name = GLYPH * 3.0;
    // The outer pad clears the bevel. The gaps between icon, name, Lot and Pass stay the usual gap.
    let outer = FRAME_EDGE.max(gap);
    let gaps = outer * 2.0 + gap * 3.0;
    let inner_h = (room_h - FRAME_EDGE * 2.0).max(4.0);
    let budget = (avail_w - gaps - min_name).max(12.0);
    // The icon is square. Each button is a wide bar of that same height.
    let fit = budget / (1.0 + MENU_BAR_ASPECT * 2.0);
    let side = layout.target.max(8.0).min(inner_h).min(fit.max(4.0));
    let (bar_w, bar_h) = menu_bar_size(side, ((budget - side) / 2.0).max(1.0));
    let name_w = (avail_w - side - bar_w * 2.0 - gaps).clamp(4.0, GLYPH * 18.0);
    let card_w = (side + name_w + bar_w * 2.0 + gaps).min(avail_w);
    let card_h = (side.max(bar_h) + FRAME_EDGE * 2.0)
        .max(if room_h >= FRAME_SPAN { FRAME_SPAN } else { 0.0 })
        .min(room_h)
        .max(4.0);
    let piece = side.min(bar_h).min((card_h - FRAME_EDGE * 2.0).max(1.0));
    let (bar_w, bar_h) = menu_bar_size(piece, bar_w.max(piece + 1.0));
    let card_x = (margin + (avail_w - card_w) * 0.5).max(0.0);
    let card_y = (pill[1] - shadow - gap - card_h).max(0.0);
    let mut x = card_x + outer;
    let y = card_y + (card_h - piece) * 0.5;
    let icon = [x, y, piece, piece];
    x += piece + gap;
    let name = [x, y, name_w, piece];
    x += name_w + gap;
    let lot = [x, y, bar_w, bar_h];
    x += bar_w + gap;
    let pass = [x, y, bar_w, bar_h];
    let inset = (pill[1] - card_y).max(card_h);
    LootCard { card: [card_x, card_y, card_w, card_h], icon, name, lot, pass, inset }
}

/// Map, Chat, Party, Gear, Items. Progress and Crossbar stay in the More sheet.
pub const DEFAULT_NAV_PINS: [u8; 5] = [0, CHAT_TAB, 2, 1, 3];

/// `ids` in a saved-pin row. Unused slots stay 0; `n` says how many count.
pub const fn pin_slots(ids: &[u8]) -> [u8; NAV_PIN_SAVED] {
    let mut out = [0u8; NAV_PIN_SAVED];
    let mut i = 0;
    while i < ids.len() && i < NAV_PIN_SAVED {
        out[i] = ids[i];
        i += 1;
    }
    out
}

/// Shown when a sixth pin is refused.
pub const NAV_PIN_FULL: &str = "Five tabs are pinned";

/// The companion's name for a tab. Camps is blank outside a dev build, and that tab is not listed.
pub fn tab_name(id: u8) -> &'static str {
    match id {
        0 => "Map",
        1 => "Gear",
        2 => "Party",
        3 => "Items",
        4 => "Keyboard",
        5 => "Wiki",
        GM_TAB => "GM",
        CHAT_TAB => "Chat",
        CAMPS_TAB => {
            #[cfg(feature = "dev-tools")]
            {
                "Camps"
            }
            #[cfg(not(feature = "dev-tools"))]
            {
                ""
            }
        }
        TIME_TAB => "Time",
        PROGRESS_TAB => "Progress",
        TREASURE_TAB => "Treasure",
        BESTIARY_TAB => "Bestiary",
        CROSSBAR_TAB => "Crossbar",
        PETS_TAB => "Pets",
        BLUE_TAB => "Blue Magic",
        FISHING_TAB => "Fishing",
        _ => "",
    }
}

/// A tab whose place on a full bar is the last slots, so a returning job tab does not push Map aside.
pub fn job_tab(id: u8) -> bool {
    matches!(id, PETS_TAB | BLUE_TAB | FISHING_TAB)
}

/// `14 px` at 1240×1080, in layout units, scaled with the panel. The same factor scales the 48 px floor.
pub fn nav_factor(layout: &ScreenLayout) -> f32 {
    let lw = layout.size[0] as f32;
    let lh = layout.size[1] as f32;
    (lw / 1240.0).min(lh / 1080.0).clamp(0.2, 4.0)
}

fn nav_metrics(layout: &ScreenLayout) -> (f32, f32) {
    let f = nav_factor(layout);
    let margin = 14.0 * f;
    let h = layout.target.max(48.0 * f);
    (margin, h)
}

/// How tall a swipe from the bottom edge has to be before a shrunk bar opens. Layout units.
pub fn nav_edge(layout_h: f32) -> f32 {
    (layout_h * (48.0 + 14.0) / 1080.0).max(16.0)
}

/// The floating bar. `pins` is the saved row; only the first `pin_n` count. `active` is the tab the shrunk button names.
#[derive(Clone, Copy, Debug)]
pub struct NavGeom {
    pub pill: [f32; 4],
    pub pins: [(u8, [f32; 4]); 5],
    pub pin_n: u8,
    pub more: [f32; 4],
    pub divider: [f32; 4],
    pub shrink: [f32; 4],
    pub shrunk: bool,
    /// From the top of the control to the bottom of the panel. An expanded list pads its scroll by this.
    pub occlude: f32,
    /// Label scale. 1 when the labels fit; down to [`LABEL_SCALE_FLOOR`] when the panel is narrow.
    /// It does not go below that floor. A slot that is still too narrow clips the label.
    pub label_scale: f32,
}

fn pin_slot_w(label: &str, scale: f32) -> f32 {
    (label_width(label) * scale + LABEL_PAD).max(24.0)
}

pub fn nav_geom(layout: &ScreenLayout, pins: &[u8], pin_n: u8, shrunk: bool, active: u8) -> NavGeom {
    let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
    let (margin, mut h) = nav_metrics(layout);
    if h + margin > lh {
        h = (lh - margin).max(8.0);
    }
    let y = (lh - margin - h).max(0.0);
    let occlude = (lh - y).max(0.0);
    let max_w = (lw - margin * 2.0).max(h);
    if shrunk {
        let text = label_width(tab_name(active)).max(GLYPH * 3.0);
        let icon = h * 0.85;
        let mut scale = 1.0;
        let mut w = icon + text + LABEL_PAD;
        if w > max_w {
            let room = (max_w - icon - LABEL_PAD).max(GLYPH);
            scale = (room / text).clamp(LABEL_SCALE_FLOOR, 1.0);
            w = (icon + text * scale + LABEL_PAD).min(max_w);
        }
        let x = (lw - margin - w).max(0.0);
        let pill = [x, y, w.min((lw - x).max(1.0)), h];
        return NavGeom {
            pill,
            pins: [(0, [0.0; 4]); 5],
            pin_n: 0,
            more: [0.0; 4],
            divider: [0.0; 4],
            shrink: pill,
            shrunk: true,
            occlude,
            label_scale: scale,
        };
    }
    let n = (pin_n as usize).min(NAV_PIN_MAX).min(pins.len());
    let gap = layout.gap.max(2.0);
    let div_w = (h * 0.08).max(2.0);
    let inset = (h * 0.12).max(2.0);
    let icon = h;
    let between = if n == 0 { 0.0 } else { n as f32 * gap } + gap * 0.7;
    let fixed = inset * 2.0 + icon * 2.0 + div_w + between;
    let mut scale = 1.0;
    let mut slots = [0.0f32; 5];
    for i in 0..n {
        slots[i] = pin_slot_w(tab_name(pins[i]), 1.0);
    }
    let pins_sum: f32 = slots.iter().take(n).sum();
    let natural = fixed + pins_sum;
    if natural > max_w && pins_sum > 1.0 {
        let room = (max_w - fixed).max(n as f32 * 8.0);
        scale = (room / pins_sum).clamp(LABEL_SCALE_FLOOR, 1.0);
        for i in 0..n {
            slots[i] = pin_slot_w(tab_name(pins[i]), scale);
        }
    }
    let pins_sum: f32 = slots.iter().take(n).sum();
    let natural = fixed + pins_sum;
    if natural > max_w && pins_sum > 1.0 {
        let room = (max_w - fixed).max(n as f32 * 8.0);
        let k = (room / pins_sum).min(1.0);
        // The glyphs stay at the floor. A slot that is still too narrow clips them.
        for i in 0..n {
            slots[i] *= k;
        }
    }
    let pins_sum: f32 = slots.iter().take(n).sum();
    let w = (fixed + pins_sum).min(max_w.max(1.0));
    let x = ((lw - w) * 0.5).max(0.0);
    let pill = [x, y, w.min((lw - x).max(1.0)), h];
    let mut out = [(0u8, [0.0f32; 4]); 5];
    let mut cx = x + inset;
    for i in 0..n {
        out[i] = (pins[i], [cx, y, slots[i], h]);
        cx += slots[i] + gap;
    }
    let more = [cx, y, icon, h];
    cx += icon + gap * 0.35;
    let divider = [cx, y + h * 0.22, div_w, h * 0.56];
    cx += div_w + gap * 0.35;
    let shrink = [cx, y, icon, h];
    NavGeom { pill, pins: out, pin_n: n as u8, more, divider, shrink, shrunk: false, occlude, label_scale: scale }
}

/// The More sheet: a title, a close button, and a 4-column grid.
#[derive(Clone, Copy, Debug)]
pub struct SheetGeom {
    pub panel: [f32; 4],
    pub close: [f32; 4],
    pub cells: [(u8, [f32; 4]); 17],
    pub n: u8,
}

/// Every tab this build shows, then any pinned tab it is hiding, so that pin can be removed.
/// No allocation. The hidden ones are drawn grey.
pub fn sheet_ids(shown: Shown, pins: &[u8], pin_n: u8) -> ([u8; 17], u8) {
    let mut out = [0u8; 17];
    let mut n = 0u8;
    for id in 0..TAB_COUNT as u8 {
        if tab_shown(id, shown) && (n as usize) < out.len() {
            out[n as usize] = id;
            n += 1;
        }
    }
    for id in pins.iter().copied().take((pin_n as usize).min(pins.len())) {
        if (n as usize) >= out.len() {
            break;
        }
        if id < TAB_COUNT as u8 && !tab_shown(id, shown) && !out[..n as usize].contains(&id) {
            out[n as usize] = id;
            n += 1;
        }
    }
    (out, n)
}

pub fn nav_sheet(layout: &ScreenLayout, ids: &[u8], n: u8) -> SheetGeom {
    let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
    let (margin, h) = nav_metrics(layout);
    let cols = 4u32;
    let n = (n as usize).min(TAB_COUNT as usize).min(ids.len());
    let rows = (n as u32).div_ceil(cols).max(1);
    let gap = layout.gap.max(2.0);
    let panel_w = (lw - margin * 2.0).max(1.0);
    let cell_w = ((panel_w - gap * (cols as f32 + 1.0)) / cols as f32).max(8.0);
    let title_h = h;
    let room = (lh - margin).max(title_h + h);
    let rows_room = (room - title_h - gap - margin).max(h);
    let cell_fit = (rows_room - rows.saturating_sub(1) as f32 * gap) / rows as f32;
    // A fifth row on a short panel used to clamp back up to 8 and spill out of the card.
    let cell_h = cell_fit.clamp(8.0, h).min(cell_fit.max(1.0));
    let panel_h = (title_h + gap + rows as f32 * cell_h + rows.saturating_sub(1) as f32 * gap + margin).min(lh);
    let x = ((lw - panel_w) * 0.5).max(0.0);
    let y = (lh - panel_h).max(0.0);
    let panel = [x, y, panel_w.min(lw - x), panel_h];
    let close_s = (title_h - gap).min(h).max(8.0);
    // Inside the top corner radius, so Close is on the shell rather than on the page.
    let close_x = (x + panel_w - SHEET_RADIUS - close_s).max(x + SHEET_RADIUS);
    let close = [
        close_x,
        y + gap * 0.5,
        close_s.min((x + panel_w - SHEET_RADIUS - close_x).max(8.0)),
        (title_h - gap).max(8.0),
    ];
    let mut cells = [(0u8, [0.0f32; 4]); 17];
    let grid_y = y + title_h + gap * 0.5;
    for i in 0..n {
        let col = (i as u32 % cols) as f32;
        let row = (i as u32 / cols) as f32;
        let cx = x + gap + col * (cell_w + gap);
        let cy = grid_y + row * (cell_h + gap);
        cells[i] = (ids[i], [cx, cy, cell_w, cell_h]);
    }
    SheetGeom { panel, close, cells, n: n as u8 }
}

/// The square X drawn in a sheet's close plate. Right-aligned in the plate and kept inside the card,
/// so the mark is not clipped and a title on the left stays clear of it.
pub fn sheet_x(card: [f32; 4], plate: [f32; 4]) -> [f32; 4] {
    let side = plate[2].min(plate[3]).min(card[2]).min(card[3]).max(1.0);
    let x = plate[0] + (plate[2] - side).max(0.0);
    let y = plate[1] + ((plate[3] - side) * 0.5).max(0.0);
    let x = x.clamp(card[0], (card[0] + card[2] - side).max(card[0]));
    let y = y.clamp(card[1], (card[1] + card[3] - side).max(card[1]));
    let x = x.clamp(plate[0], (plate[0] + plate[2] - side).max(plate[0]));
    let y = y.clamp(plate[1], (plate[1] + plate[3] - side).max(plate[1]));
    [x, y, side, side]
}

/// What a point on the bar or the sheet is. `None` is the page underneath.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavHit {
    Tab(u8),
    More,
    Shrink,
    Cell(u8),
    Close,
    /// Pill padding, the sheet's empty panel, or the dimmed page. Not the page under it.
    Grab,
}

fn pt_in(p: [f32; 2], r: [f32; 4]) -> bool {
    r[2] > 1.0 && r[3] > 1.0 && p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

pub fn nav_hit(bar: &NavGeom, sheet: Option<&SheetGeom>, p: [f32; 2]) -> Option<NavHit> {
    if let Some(s) = sheet {
        for (id, r) in s.cells.iter().take(s.n as usize) {
            if pt_in(p, *r) {
                return Some(NavHit::Cell(*id));
            }
        }
        if pt_in(p, s.close) {
            return Some(NavHit::Close);
        }
        if pt_in(p, s.panel) {
            return Some(NavHit::Grab);
        }
        return Some(NavHit::Close);
    }
    if bar.shrunk {
        return pt_in(p, bar.pill).then_some(NavHit::Shrink);
    }
    for (id, r) in bar.pins.iter().take(bar.pin_n as usize) {
        if pt_in(p, *r) {
            return Some(NavHit::Tab(*id));
        }
    }
    if pt_in(p, bar.more) {
        return Some(NavHit::More);
    }
    if pt_in(p, bar.shrink) {
        return Some(NavHit::Shrink);
    }
    if pt_in(p, bar.pill) {
        return Some(NavHit::Grab);
    }
    None
}

/// Drop unknown ids, duplicates, and a tab this build can never show. Keep at most [`NAV_PIN_SAVED`].
/// Order is the saved order. Camps is dropped in a release build, where the sheet cannot unpin it.
/// The bar draws five; the extra slots are a hidden job pin sitting beside those five.
pub fn sanitize_pins(saved: &[u8]) -> ([u8; NAV_PIN_SAVED], u8) {
    let mut out = [0u8; NAV_PIN_SAVED];
    let mut n = 0u8;
    for id in saved {
        if *id >= TAB_COUNT as u8 {
            continue;
        }
        #[cfg(not(feature = "dev-tools"))]
        if *id == CAMPS_TAB {
            continue;
        }
        if out[..n as usize].contains(id) {
            continue;
        }
        if n as usize >= NAV_PIN_SAVED {
            break;
        }
        out[n as usize] = *id;
        n += 1;
    }
    (out, n)
}

/// Pins that are actually drawn. A hidden tab stays in the saved row and comes back when it is shown.
/// Fewer than five visible pins keep the saved order. A full bar that includes a job tab, or a bar
/// that would pass five because a hidden job pin came back, puts those job tabs in the last slots.
/// A pet job coming back does not shove Map out of the first place.
pub fn visible_pins(pins: &[u8], n: u8, shown: Shown) -> ([u8; 5], u8) {
    let mut shown_ids = [0u8; NAV_PIN_SAVED];
    let mut sn = 0usize;
    for id in pins.iter().copied().take((n as usize).min(pins.len())) {
        if tab_shown(id, shown) && sn < shown_ids.len() {
            shown_ids[sn] = id;
            sn += 1;
        }
    }
    let full = sn >= NAV_PIN_MAX && shown_ids[..sn].iter().any(|id| job_tab(*id));
    if !full {
        let k = sn.min(NAV_PIN_MAX);
        let mut out = [0u8; 5];
        out[..k].copy_from_slice(&shown_ids[..k]);
        return (out, k as u8);
    }
    let mut plain = [0u8; NAV_PIN_SAVED];
    let mut jobs = [0u8; NAV_PIN_SAVED];
    let (mut pn, mut jn) = (0usize, 0usize);
    for id in shown_ids[..sn].iter().copied() {
        if job_tab(id) {
            jobs[jn] = id;
            jn += 1;
        } else {
            plain[pn] = id;
            pn += 1;
        }
    }
    let job_n = jn.min(NAV_PIN_MAX);
    let plain_n = NAV_PIN_MAX - job_n;
    let mut out = [0u8; 5];
    let mut i = 0usize;
    for id in plain.into_iter().take(plain_n) {
        out[i] = id;
        i += 1;
    }
    for id in jobs.into_iter().take(job_n) {
        out[i] = id;
        i += 1;
    }
    (out, i as u8)
}

fn drop_pin_at(cur: &mut [u8; NAV_PIN_SAVED], n: u8, i: usize) -> u8 {
    let n = n as usize;
    for j in i..n.saturating_sub(1) {
        cur[j] = cur[j + 1];
    }
    if n > 0 {
        cur[n - 1] = 0;
    }
    n.saturating_sub(1) as u8
}

/// Pin or unpin `id`. A hidden pin does not count toward five. `Err` is a sixth visible pin:
/// the row is unchanged. A hidden pin that is not a job tab still gives up its place when the
/// five drawn slots are full. A hidden job pin stays, so Pets pinned on SMN is there again on SMN.
pub fn toggle_pin(pins: &[u8], n: u8, id: u8, shown: Shown) -> Result<([u8; NAV_PIN_SAVED], u8), ()> {
    if id >= TAB_COUNT as u8 {
        return Err(());
    }
    #[cfg(not(feature = "dev-tools"))]
    if id == CAMPS_TAB {
        return Err(());
    }
    let (mut cur, mut n) = sanitize_pins(&pins[..(n as usize).min(pins.len())]);
    if let Some(i) = cur[..n as usize].iter().position(|p| *p == id) {
        n = drop_pin_at(&mut cur, n, i);
        return Ok((cur, n));
    }
    if !tab_shown(id, shown) {
        return Err(());
    }
    let visible = cur[..n as usize].iter().filter(|p| tab_shown(**p, shown)).count();
    if visible >= NAV_PIN_MAX {
        return Err(());
    }
    while (n as usize) >= NAV_PIN_SAVED {
        let Some(i) = cur[..n as usize].iter().position(|p| !tab_shown(*p, shown) && !job_tab(*p)) else {
            return Err(());
        };
        n = drop_pin_at(&mut cur, n, i);
    }
    // The drawn bar is full of a mix. A hidden non-job pin gives up its slot. A job pin stays
    // in the saved row, past the five that are drawn.
    if (n as usize) >= NAV_PIN_MAX
        && let Some(i) = cur[..n as usize].iter().position(|p| !tab_shown(*p, shown) && !job_tab(*p))
    {
        n = drop_pin_at(&mut cur, n, i);
    }
    if (n as usize) >= NAV_PIN_SAVED {
        return Err(());
    }
    cur[n as usize] = id;
    Ok((cur, n + 1))
}

/// Never an auto Wide Scan more often than this (seconds), whatever the setting says.
pub const AUTO_SCAN_FLOOR: u16 = 15;

/// Never an auto Wide Scan less often than this (seconds): the results' life (`SCAN_TTL_SECS`), so the map is
/// not left blank between scans.
pub const AUTO_SCAN_CEIL: u16 = SCAN_TTL_SECS as u16;

/// A stored `thor_auto_scan` as it runs: 0 Off, else within `AUTO_SCAN_FLOOR..=AUTO_SCAN_CEIL`. A config saved
/// with the old 30 s step (or a hand-edited longer one) becomes 20 s.
pub fn auto_scan_setting(secs: u16) -> u16 {
    if secs == 0 { 0 } else { secs.clamp(AUTO_SCAN_FLOOR, AUTO_SCAN_CEIL) }
}

/// The Auto Wide Scan button's next setting (config `thor_auto_scan`, seconds): 15 s, 20 s, Off, 15 s...
pub fn auto_scan_next(secs: u16) -> u16 {
    match auto_scan_setting(secs) {
        0 => 15,
        s if s < AUTO_SCAN_CEIL => AUTO_SCAN_CEIL,
        _ => 0,
    }
}

/// The interval a setting runs at (seconds), None when Off. Within `AUTO_SCAN_FLOOR..=AUTO_SCAN_CEIL`.
pub fn auto_scan_every(secs: u16) -> Option<u16> {
    (secs != 0).then(|| auto_scan_setting(secs))
}

/// Shown for a few seconds when the player turns Auto Wide Scan on (it is Off for a fresh config).
pub const AUTO_SCAN_WARNING: &str = "Auto scan sends Wide Scan by itself; some servers treat that as botting.";

/// How long `AUTO_SCAN_WARNING` stays on the map after Auto Wide Scan is turned on.
pub const AUTO_SCAN_WARNING_MS: u64 = 5_000;

/// The Auto Wide Scan button's face.
pub fn auto_scan_label(secs: u16) -> String {
    match auto_scan_every(secs) {
        Some(s) => format!("Scan {s}s"),
        None => "Scan Off".into(),
    }
}

/// What the auto Wide Scan looks at each companion frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct AutoScanIn {
    /// The companion's Map tab is showing.
    pub map_tab: bool,
    /// The app is in front (the main surface is up).
    pub foreground: bool,
    /// In the game world, standing in the zone (not loading).
    pub in_world: bool,
    /// An event or cutscene runs or waits (the server refuses c2s 0x0F4 InEvent).
    pub event: bool,
    pub zoning: bool,
    /// The top screen's map window is open: its scanlist owns the results.
    pub top_map: bool,
    /// The server's last list is still open (start would send c2s 0x0F6, which ends tracking).
    pub list_open: bool,
    /// A track is asked for or running: a new list would clear it, so no auto scan while tracking.
    pub tracking: bool,
    /// Seconds since the last Wide Scan from anywhere (its ask or its last result); None: none since zoning in.
    pub since_scan: Option<f32>,
    /// Seconds since our own last auto scan.
    pub since_auto: Option<f32>,
}

/// An auto Wide Scan is due now: the setting is on, every condition holds and the interval has passed since any
/// scan (so the first one goes at once when the tab opens on an old list), never sooner than `AUTO_SCAN_FLOOR`.
pub fn auto_scan_due(secs: u16, i: &AutoScanIn) -> bool {
    let Some(every) = auto_scan_every(secs) else { return false };
    if !(i.map_tab && i.foreground && i.in_world) || i.event || i.zoning || i.top_map || i.list_open || i.tracking {
        return false;
    }
    i.since_scan.is_none_or(|s| s >= every as f32) && i.since_auto.is_none_or(|s| s >= AUTO_SCAN_FLOOR as f32)
}

/// Retail font cell. Status lines step by this so one glyph does not sit on the next.
pub const STATUS_LINE: f32 = 16.0;

/// How many status rows `cols` attribute columns need: name, job, HP, MP, TP, the attributes,
/// attack and defence, then the eight elements. The HP and MP gauges share those rows.
pub fn status_rows(cols: u32) -> usize {
    let cols = cols.max(1);
    let stat_rows = if cols >= 2 { 4 } else { 7 };
    let atk_rows = if cols >= 2 { 1 } else { 2 };
    let elem_rows = 8usize.div_ceil(cols as usize);
    5 + stat_rows + atk_rows + elem_rows
}

/// Height of every status row stacked at `STATUS_LINE`, with no padding above the name.
pub fn status_content_h(cols: u32) -> f32 {
    status_rows(cols) as f32 * STATUS_LINE
}

/// One status row per entry of `lines`, in unscrolled coordinates. `visible` is each row brought
/// fully inside `clip` by a scroll in `0..=max_scroll`.
pub struct StatusLayout {
    pub clip: [f32; 4],
    pub max_scroll: f32,
    pub lines: Vec<[f32; 4]>,
}

pub fn status_layout(area: [f32; 4], cols: u32) -> StatusLayout {
    let n = status_rows(cols);
    let mut lines = Vec::with_capacity(n);
    for i in 0..n {
        lines.push([area[0], area[1] + i as f32 * STATUS_LINE, area[2].max(1.0), STATUS_LINE]);
    }
    let max_scroll = (status_content_h(cols) - area[3]).max(0.0);
    StatusLayout { clip: area, max_scroll, lines }
}

/// Gear: the set name on its own row, a 4×4 of thumb-sized cells, stats beside or below.
/// A stacked page gives the stats the height the lines need and scrolls the grid. The status
/// block scrolls when the lines still do not fit, including beside the grid.
/// Job and craft levels use the space under the grid when that band is at least one line tall.
/// Otherwise, and when the grid fills the width, they sit under the stats. That band scrolls
/// on its own and does not move the grid.
pub struct GearLayout {
    pub name: [f32; 4],
    /// Slot rects at scroll 0. A short page scrolls; every cell stays `target` on a side.
    pub cells: [[f32; 4]; 16],
    pub clip: [f32; 4],
    pub max_scroll: f32,
    pub status: [f32; 4],
    /// 2 when the status panel is wide enough for two attribute columns.
    pub stat_cols: u32,
    /// Job levels and crafts. Empty height when the page has no room left for them.
    pub levels: [f32; 4],
    /// True when `levels` is the column under the grid. False when it is under the stats.
    pub levels_under_grid: bool,
}

impl GearLayout {
    pub fn visible(&self, scroll: f32) -> Vec<(usize, [f32; 4])> {
        let s = scroll.clamp(0.0, self.max_scroll);
        self.cells
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let rect = [r[0], r[1] - s, r[2], r[3]];
                fully_inside(rect, self.clip).then_some((i, rect))
            })
            .collect()
    }
}

pub fn gear_layout(layout: &ScreenLayout) -> GearLayout {
    let t = layout.target;
    let body = layout.body;
    let line = STATUS_LINE;
    let name = [body[0], body[1], body[2], line.min(body[3])];
    let rest_y = name[1] + name[3];
    let rest_h = (body[1] + body[3] - rest_y).max(1.0);
    let cell = t;
    let grid_w = cell * 4.0;
    let grid_h = cell * 4.0;
    let (clip, status) = if body[2] >= grid_w + t * 3.0 + 6.0 {
        let clip = [body[0], rest_y, grid_w, rest_h];
        let status = [body[0] + grid_w + 6.0, rest_y, (body[2] - grid_w - 6.0).max(1.0), rest_h];
        (clip, status)
    } else {
        // The grid scrolls. Status takes the lines it needs, and at least one gear row stays on screen.
        let cols = if body[2] >= t * 5.0 { 2 } else { 1 };
        let want = status_content_h(cols);
        let gh = if rest_h >= want + grid_h {
            grid_h
        } else if rest_h > cell + STATUS_LINE {
            let status_h = want.min(rest_h - cell);
            (rest_h - status_h).max(cell).min(grid_h)
        } else {
            (rest_h * 0.45).max(1.0)
        };
        let gh = gh.min(rest_h).max(1.0);
        let clip = [body[0], rest_y, grid_w.min(body[2]), gh];
        let y = clip[1] + gh;
        let status = [body[0], y, body[2], (body[1] + body[3] - y).max(1.0)];
        (clip, status)
    };
    let mut cells = [[0.0; 4]; 16];
    for slot in 0..16 {
        let (col, row) = crate::client::thor::grid_cell(slot);
        cells[slot] = [clip[0] + col as f32 * cell, clip[1] + row as f32 * cell, cell, cell];
    }
    let max_scroll = (grid_h - clip[3]).max(0.0);
    let (status, levels, levels_under_grid) = gear_levels_area(clip, grid_h, status);
    let stat_cols = if status[2] >= t * 5.0 { 2 } else { 1 };
    GearLayout { name, cells, clip, max_scroll, status, stat_cols, levels, levels_under_grid }
}

/// Under the grid when that spare band is at least one line tall. Otherwise the levels take a
/// slice under the stats. The grid's cells and the stats' top edge stay where they were.
/// Anything shorter than one line is an empty band, so focus never stops on a blank strip.
fn gear_levels_area(clip: [f32; 4], grid_h: f32, mut status: [f32; 4]) -> ([f32; 4], [f32; 4], bool) {
    let beside = status[0] > clip[0] + 1.0;
    if beside {
        let top = clip[1] + grid_h;
        let bottom = clip[1] + clip[3];
        let h = (bottom - top).max(0.0);
        if h >= STATUS_LINE {
            let levels = [clip[0], top.min(bottom), clip[2], h];
            return (status, levels, true);
        }
    }
    let line = STATUS_LINE;
    let min_status = line * 4.0;
    let min_levels = line * 2.0;
    let take = if status[3] >= min_status + min_levels {
        (status[3] * 0.4).max(line * 4.0).min(status[3] - min_status)
    } else {
        let keep = (line * 2.0).min(status[3]);
        let spare = (status[3] - keep).max(0.0);
        // Two lines at most, and about 40% of the column, so HP/MP/TP stay on screen.
        spare.min(min_levels).min(status[3] * 0.4)
    };
    // A sliver is not a list. Leave the stats pane as it was.
    if take < line {
        let levels = [status[0], status[1] + status[3], status[2], 0.0];
        return (status, levels, false);
    }
    status[3] -= take;
    let levels = [status[0], status[1] + status[3], status[2], take];
    (status, levels, false)
}

/// How the job menu marks the current jobs. Main is the highlight, sub the second colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobMark {
    Main,
    Sub,
    Plain,
}

/// One unlocked job. `level` is "-" when the job is unlocked at 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobCell {
    pub abbr: &'static str,
    pub level: String,
    pub mark: JobMark,
}

/// One craft or fishing skill. `whole` is None until s2c 0x062 has a real slot.
/// `tenth` is Some only when a source actually carries a tenth. The skills packet does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftCell {
    pub name: &'static str,
    pub whole: Option<u16>,
    pub tenth: Option<u8>,
    pub rank: Option<&'static str>,
}

/// Jobs from s2c 0x01B, with the live main level from s2c 0x061 when the caller has it.
#[derive(Clone, Copy, Debug)]
pub struct JobSnap {
    pub flags: u32,
    pub levels: [u8; 24],
    pub main: u8,
    pub main_level: u8,
    pub sub: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GearLevels {
    pub jobs: Vec<JobCell>,
    pub crafts: Vec<CraftCell>,
}

/// One row of the levels band. Jobs share a row when two abbreviations fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelRow {
    Head(&'static str),
    Dash,
    Jobs(JobCell, Option<JobCell>),
    Craft(CraftCell),
}

/// Retail craft ranks, keytops3 193 + rank (Amateur at 0).
const CRAFT_RANKS: [&str; 11] = [
    "Amateur",
    "Recruit",
    "Initiate",
    "Novice",
    "Apprentice",
    "Journeyman",
    "Craftsman",
    "Artisan",
    "Adept",
    "Veteran",
    "Expert",
];

/// Fishing through Synergy. A name the client does not have is left out.
fn craft_names() -> Vec<(usize, &'static str)> {
    (48..=57usize)
        .filter_map(|id| {
            let name = super::thor_lists::skill_label(id);
            (name != "Skill").then_some((id, name))
        })
        .collect()
}

/// "12", "12.4" when a tenth was supplied, or "-" when the slot is unknown.
pub fn skill_level_text(whole: Option<u16>, tenth: Option<u8>) -> String {
    let Some(whole) = whole else { return "-".into() };
    match tenth {
        Some(t) => format!("{whole}.{}", t.min(9)),
        None => whole.to_string(),
    }
}

/// An unlocked job at level 0 is "-", the same as an unknown level.
pub fn job_level_text(level: u8) -> String {
    if level == 0 { "-".into() } else { level.to_string() }
}

fn job_unlocked(flags: u32, job: u8) -> bool {
    (1..23).contains(&job) && flags >> job & 1 != 0
}

/// Unlocked jobs in job-id order. The current main's level is `snap.main_level` (s2c 0x061, as the
/// job menu draws it). Every other job uses the level stored in s2c 0x01B.
pub fn gear_levels(jobs: Option<JobSnap>, skills: Option<&[u16]>) -> GearLevels {
    let mut out = Vec::new();
    if let Some(snap) = jobs {
        for n in 1..=22u8 {
            if !job_unlocked(snap.flags, n) {
                continue;
            }
            let abbr = super::items::JOBS.get(n as usize).copied().filter(|s| !s.is_empty()).unwrap_or("-");
            let stored = snap.levels.get(n as usize).copied().unwrap_or(0);
            let level = if n == snap.main { snap.main_level } else { stored };
            let mark = if n == snap.main {
                JobMark::Main
            } else if n == snap.sub && snap.sub != snap.main {
                JobMark::Sub
            } else {
                JobMark::Plain
            };
            out.push(JobCell { abbr, level: job_level_text(level), mark });
        }
    }
    let crafts = craft_names()
        .into_iter()
        .map(|(id, name)| {
            let raw = skills.and_then(|s| s.get(id).copied()).filter(|v| *v != 0xffff);
            let Some(raw) = raw else {
                return CraftCell { name, whole: None, tenth: None, rank: None };
            };
            // s2c 0x062: rank in bits 0..4, the whole level in bits 5..14, cap in bit 15.
            // The level is the number the craft menu prints. A tenth does not fit in those
            // bits once a craft reaches its cap, so this packet never carries one.
            let whole = (raw >> 5) & 0x3ff;
            let rank = CRAFT_RANKS.get((raw & 0x1f) as usize).copied();
            CraftCell { name, whole: Some(whole), tenth: None, rank }
        })
        .collect();
    GearLevels { jobs: out, crafts }
}

fn job_columns(width: f32) -> usize {
    let cell = label_width("RUN 99") + 8.0;
    if width + 0.5 >= cell * 2.0 { 2 } else { 1 }
}

/// The two blocks, top to bottom. A short band scrolls them; this is the unscrolled list.
pub fn level_rows(view: &GearLevels, width: f32) -> Vec<LevelRow> {
    let mut rows = Vec::new();
    rows.push(LevelRow::Head("Jobs"));
    if view.jobs.is_empty() {
        rows.push(LevelRow::Dash);
    } else {
        let cols = job_columns(width);
        let mut i = 0;
        while i < view.jobs.len() {
            let left = view.jobs[i].clone();
            let right = (cols >= 2).then(|| view.jobs.get(i + 1).cloned()).flatten();
            i += if right.is_some() { 2 } else { 1 };
            rows.push(LevelRow::Jobs(left, right));
        }
    }
    rows.push(LevelRow::Head("Crafts"));
    if view.crafts.is_empty() {
        rows.push(LevelRow::Dash);
    } else {
        for cell in &view.crafts {
            rows.push(LevelRow::Craft(cell.clone()));
        }
    }
    rows
}

/// Rank name only when the whole line fits in `max_w`. The caller still runs fit_label on the result.
pub fn craft_label(cell: &CraftCell, max_w: f32, width: impl Fn(&str) -> f32) -> String {
    let level = skill_level_text(cell.whole, cell.tenth);
    if let Some(rank) = cell.rank {
        let full = format!("{} {rank} {level}", cell.name);
        if width(&full) <= max_w + 0.1 {
            return full;
        }
    }
    format!("{} {level}", cell.name)
}

/// How far the levels band scrolls so the last row can sit on the bottom edge.
pub fn levels_max_scroll(rows: usize, area_h: f32) -> f32 {
    (rows as f32 * STATUS_LINE - area_h.max(0.0)).max(0.0)
}

/// True when row `index` is fully inside a band of height `area_h` at `scroll`.
pub fn level_row_inside(index: usize, scroll: f32, area_h: f32) -> bool {
    let y = index as f32 * STATUS_LINE - scroll;
    y >= -0.4 && y + STATUS_LINE <= area_h + 0.4
}

/// True when row `index` overlaps the band. The clip cuts a row that is only partly inside,
/// so a short band still draws while it scrolls.
pub fn level_row_overlaps(index: usize, scroll: f32, area_h: f32) -> bool {
    let y = index as f32 * STATUS_LINE - scroll;
    y + STATUS_LINE > 0.0 && y < area_h
}

/// Main and sub the levels list highlights. Live stats (s2c 0x061) win once they name a main
/// job. Until then the jobs packet (s2c 0x01B) supplies both, so the highlight can update first.
pub fn gear_job_marks(
    job_main: u8,
    job_sub: u8,
    levels: &[u8],
    stats_main: Option<(u8, u8)>,
    stats_sub: Option<(u8, u8)>,
) -> ((u8, u8), (u8, u8)) {
    match (stats_main, stats_sub) {
        (Some(main), Some(sub)) if main.0 != 0 => (main, sub),
        _ => {
            let lv = levels.get(job_main as usize).copied().unwrap_or(0);
            let sub_lv = levels.get(job_sub as usize).copied().unwrap_or(0);
            ((job_main, lv), (job_sub, sub_lv))
        }
    }
}

/// Mixed into the Gear frame hash. A job level, the main or sub, or a craft slot changes it.
pub fn gear_levels_stamp(
    jobs: Option<(u32, [u8; 24])>,
    main_sub: Option<((u8, u8), (u8, u8))>,
    skills: Option<&[u16]>,
) -> u64 {
    let mut h = 0x6c65_7665u64;
    let mix = |h: u64, v: u64| h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v);
    match jobs {
        Some((flags, levels)) => {
            h = mix(h, flags as u64);
            for (i, lv) in levels.iter().enumerate() {
                h = mix(h, (*lv as u64) << 8 ^ i as u64);
            }
        }
        None => h = mix(h, 1),
    }
    match main_sub {
        Some((main, sub)) => {
            h = mix(h, main.0 as u64 ^ (main.1 as u64) << 8);
            h = mix(h, 0x100 ^ sub.0 as u64 ^ (sub.1 as u64) << 8);
        }
        None => h = mix(h, 2),
    }
    match skills {
        Some(skills) => {
            for i in 48..58 {
                h = mix(h, skills.get(i).copied().unwrap_or(0xffff) as u64 ^ (i as u64) << 16);
            }
        }
        None => h = mix(h, 3),
    }
    h
}

pub struct ItemsLayout {
    pub count: [f32; 4],
    pub gil: [f32; 4],
    pub sort: [f32; 4],
    /// The game's own sort of the open bag (c2s 0x03A), beside the view-order toggle.
    pub pack: [f32; 4],
    pub bags: Vec<[f32; 4]>,
    pub bag_clip: [f32; 4],
    pub bag_max: f32,
    pub list: [f32; 4],
    pub rail: bool,
}

impl ItemsLayout {
    pub fn visible_bags(&self, scroll: f32) -> Vec<(usize, [f32; 4])> {
        let s = scroll.clamp(0.0, self.bag_max);
        self.bags
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let rect = if self.rail { [r[0], r[1] - s, r[2], r[3]] } else { [r[0] - s, r[1], r[2], r[3]] };
                fully_inside(rect, self.bag_clip).then_some((i, rect))
            })
            .collect()
    }
}

pub fn items_layout(layout: &ScreenLayout, bags: usize) -> ItemsLayout {
    let t = layout.target;
    let g = layout.gap;
    let body = layout.body;
    let rail_w = t * 3.2;
    let rail = layout.rails && body[2] >= rail_w + t * 4.0;
    let sort_w = t * 2.4;
    if rail {
        let header_h = t * 2.0 + g;
        let count = [body[0], body[1], rail_w, t];
        let gil = [body[0], body[1] + t, rail_w, t];
        let clip = [body[0], body[1] + header_h, rail_w, (body[3] - header_h).max(1.0)];
        let mut bag_rects = Vec::with_capacity(bags);
        for i in 0..bags {
            bag_rects.push([clip[0], clip[1] + i as f32 * t, rail_w, t]);
        }
        let bag_max = (bags as f32 * t - clip[3]).max(0.0);
        let list = [body[0] + rail_w, body[1], (body[2] - rail_w).max(1.0), body[3]];
        // Sort sits in the content's top-left so the rail stays a bag list. It is target-tall.
        let sort = [list[0], list[1], sort_w.min(list[2]), t];
        let pack = pack_beside(sort, list, g, sort_w);
        let list = [list[0], list[1] + t, list[2], (list[3] - t).max(1.0)];
        return ItemsLayout { count, gil, sort, pack, bags: bag_rects, bag_clip: clip, bag_max, list, rail: true };
    }
    // Three rows (count, sort, bags) only when the list still has room under them.
    // A short page puts count, gil and sort on one row, then the bags, then the list.
    let stacked = body[3] >= t * 3.0 + g;
    let (count, gil, sort, pack, clip) = if stacked {
        let sort = [body[0], body[1] + t, sort_w.min(body[2]), t];
        (
            [body[0], body[1], (body[2] * 0.45).max(t), t],
            [body[0] + body[2] * 0.55, body[1], (body[2] * 0.45).max(1.0), t],
            sort,
            pack_beside(sort, body, g, sort_w),
            [body[0], body[1] + t * 2.0, body[2], t],
        )
    } else {
        // One row: count and gil share the first half, then the two sort buttons.
        let w4 = body[2] / 4.0;
        (
            [body[0], body[1], w4, t],
            [body[0] + w4, body[1], w4, t],
            [body[0] + w4 * 2.0, body[1], w4, t],
            [body[0] + w4 * 3.0, body[1], (body[2] - w4 * 3.0).max(1.0), t],
            [body[0], body[1] + t, body[2], t.min((body[3] - t).max(0.0))],
        )
    };
    let cell = (t * 2.4).max(t);
    let mut bag_rects = Vec::with_capacity(bags);
    for i in 0..bags {
        bag_rects.push([clip[0] + i as f32 * (cell + g), clip[1], cell, t]);
    }
    let bag_max = (bags as f32 * (cell + g) - g - clip[2]).max(0.0);
    let list_y = clip[1] + clip[3];
    let list_h = (body[1] + body[3] - list_y).max(0.0);
    let list = [body[0], list_y.min(body[1] + body[3]), body[2], list_h];
    ItemsLayout { count, gil, sort, pack, bags: bag_rects, bag_clip: clip, bag_max, list, rail: false }
}

/// The Sort button right of the view-order toggle, inside `row`.
fn pack_beside(sort: [f32; 4], row: [f32; 4], g: f32, sort_w: f32) -> [f32; 4] {
    let x = sort[0] + sort[2] + g;
    let room = (row[0] + row[2] - x).max(1.0);
    [x.min(row[0] + row[2] - 1.0), sort[1], sort_w.min(room), sort[3]]
}

pub struct WikiLayout {
    pub search: [f32; 4],
    pub back: [f32; 4],
    pub forward: [f32; 4],
    pub home: [f32; 4],
    pub go: [f32; 4],
    pub links: Vec<[f32; 4]>,
    pub web: [f32; 4],
    pub keys: Option<[f32; 4]>,
    /// "External site", outside `web`, so the native WebView cannot cover it.
    pub banner: Option<[f32; 4]>,
}

pub fn wiki_layout(layout: &ScreenLayout, links: usize, search_on: bool, external: bool) -> WikiLayout {
    let t = layout.target;
    let g = layout.gap;
    let body = layout.body;
    let rail_w = t * 2.0;
    let rail = layout.rails && body[2] >= rail_w * 3.0 + t * 4.0 && body[3] >= t * 5.0;
    // The search keyboard needs the preview line and one key row. Drop the link row, then the
    // nav row, then the search field, until that band fits. The WebView keeps whatever is left.
    let min_kb = (t * 2.0).min(body[3].max(1.0));
    let mut show_nav = true;
    let mut show_search = true;
    let mut show_links = false;
    if search_on {
        let used = |nav: bool, search_row: bool, link_row: bool| -> f32 {
            let links_h = if link_row { t } else { 0.0 };
            if rail {
                (if search_row || nav { t } else { 0.0 }) + links_h
            } else {
                (if search_row { t } else { 0.0 }) + (if nav { t } else { 0.0 }) + links_h
            }
        };
        show_links = links > 0 && body[3] - used(true, true, true) + 0.4 >= min_kb;
        if body[3] - used(show_nav, show_search, show_links) + 0.4 < min_kb {
            show_nav = false;
            show_links = links > 0 && body[3] - used(false, true, true) + 0.4 >= min_kb;
        }
        if body[3] - used(show_nav, show_search, show_links) + 0.4 < min_kb {
            show_search = false;
            show_links = false;
        }
    }
    let (back, forward, home, go, search, content) = if rail {
        // Wide panel: one top row, the four buttons then the search field, so the page keeps the full width
        // (owner: the navigation belongs on top, not in a side column).
        let _ = g;
        let row_h = if show_nav || show_search { t } else { 0.0 };
        let bw = if show_nav { rail_w * 0.75 } else { 0.0 };
        let y = body[1];
        let back = [body[0], y, bw, row_h];
        let forward = [body[0] + bw, y, bw, row_h];
        let home = [body[0] + bw * 2.0, y, bw, row_h];
        let go = [body[0] + bw * 3.0, y, bw, row_h];
        let sx = body[0] + bw * 4.0;
        let search = [sx, y, (body[0] + body[2] - sx).max(1.0), if show_search { t } else { 0.0 }];
        let content = [body[0], body[1] + row_h, body[2], (body[3] - row_h).max(0.0)];
        (back, forward, home, go, search, content)
    } else {
        // Search on its own row, then four thumb-sized buttons. Narrow panels cannot share one row.
        // While searching, a short page hides the nav row (and the search field) so the keys fit.
        let search_h = if show_search { t } else { 0.0 };
        let nav_h = if show_nav { t } else { 0.0 };
        let search = [body[0], body[1], body[2], search_h];
        let y = body[1] + search_h;
        let bw = if show_nav { body[2] / 4.0 } else { 0.0 };
        let back = [body[0], y, bw, nav_h];
        let forward = [body[0] + bw, y, bw, nav_h];
        let home = [body[0] + bw * 2.0, y, bw, nav_h];
        let go = [body[0] + bw * 3.0, y, bw, nav_h];
        let top = search_h + nav_h;
        (back, forward, home, go, search, [body[0], body[1] + top, body[2], (body[3] - top).max(0.0)])
    };
    let link_row =
        if search_on { show_links && content[3] + 0.4 >= t + min_kb } else { links > 0 && content[3] >= t * 4.0 };
    let (links, after) = if link_row {
        let clip = [content[0], content[1], content[2], t];
        let cell = (t * 3.0).max(t);
        let mut rects = Vec::new();
        let mut x = clip[0];
        for _ in 0..links {
            let room = clip[0] + clip[2] - x;
            if room + 0.4 < t {
                break;
            }
            rects.push([x, clip[1], cell.min(room), t]);
            x += cell + g;
        }
        let y = clip[1] + t;
        (rects, [content[0], y, content[2], (content[1] + content[3] - y).max(0.0)])
    } else {
        (Vec::new(), content)
    };
    let keys = if search_on {
        let mut h = search_keyboard_h(after[3], t);
        if after[3] + 0.4 >= min_kb {
            h = h.max(min_kb).min(after[3]);
        }
        let h = h.min(after[3]).max(0.0);
        Some([after[0], after[1] + after[3] - h, after[2], h])
    } else {
        None
    };
    let mut web = match keys {
        Some(k) => [after[0], after[1], after[2], (k[1] - after[1]).max(0.0)],
        None => after,
    };
    let banner = if external { external_banner(search, &mut web, keys) } else { None };
    WikiLayout { search, back, forward, home, go, links, web, keys, banner }
}

/// The warning sits in the search row when that row is on screen. Otherwise it takes a line off
/// the top of the WebView, or the top of the key band, and never the rectangle the WebView covers.
fn external_banner(search: [f32; 4], web: &mut [f32; 4], keys: Option<[f32; 4]>) -> Option<[f32; 4]> {
    if search[3] >= 16.0 && search[2] >= 32.0 {
        let w = (search[2] * 0.48).clamp(16.0, search[2]);
        return Some([search[0] + search[2] - w, search[1], w, search[3]]);
    }
    let line = 16.0;
    if web[3] > line + 8.0 {
        let banner = [web[0], web[1], web[2], line];
        *web = [web[0], web[1] + line, web[2], (web[3] - line).max(0.0)];
        return Some(banner);
    }
    // No free line: the keys band holds the typed query and the rows above hold the controls. Skip the banner
    // rather than paint over either; the nav row still shows the page.
    let _ = keys;
    None
}

/// Preview, channel chips, keys and shortcut chips for one keyboard page.
pub struct KeysLayout {
    pub preview: [f32; 4],
    pub channels: Vec<[f32; 4]>,
    /// False: channel rects scroll with the keys (y is in the key coordinate).
    pub channels_pinned: bool,
    /// Unscrolled key rects. `visible` drops any key that is not fully inside the clip.
    pub keys: Vec<(KeyId, [f32; 4])>,
    pub clip: [f32; 4],
    pub max_scroll: f32,
    /// Chip rects. Pinned ones are on screen. Otherwise they scroll with the keys.
    pub chips: Vec<[f32; 4]>,
    pub chips_pinned: bool,
    /// Letter page uses the QWERTY stagger. The layout test reads this.
    #[allow(dead_code)]
    pub stagger: bool,
    /// Key width actually used (8 mm when a row fits, otherwise `target`).
    #[allow(dead_code)]
    pub key: f32,
}

impl KeysLayout {
    pub fn visible(&self, scroll: f32) -> Vec<(KeyId, [f32; 4])> {
        let s = scroll.clamp(0.0, self.max_scroll);
        self.keys
            .iter()
            .filter_map(|(id, r)| {
                let rect = [r[0], r[1] - s, r[2], r[3]];
                fully_inside(rect, self.clip).then_some((*id, rect))
            })
            .collect()
    }

    pub fn visible_channels(&self, scroll: f32) -> Vec<(usize, [f32; 4])> {
        if self.channels_pinned {
            return self.channels.iter().copied().enumerate().collect();
        }
        let s = scroll.clamp(0.0, self.max_scroll);
        self.channels
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let rect = [r[0], r[1] - s, r[2], r[3]];
                fully_inside(rect, self.clip).then_some((i, rect))
            })
            .collect()
    }

    pub fn visible_chips(&self, scroll: f32) -> Vec<(usize, [f32; 4])> {
        if self.chips_pinned {
            return self.chips.iter().copied().enumerate().collect();
        }
        let s = scroll.clamp(0.0, self.max_scroll);
        self.chips
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let rect = [r[0], r[1] - s, r[2], r[3]];
                fully_inside(rect, self.clip).then_some((i, rect))
            })
            .collect()
    }
}

const ROW_NUM: &str = "1234567890";
const ROW_Q: &str = "qwertyuiop";
const ROW_A: &str = "asdfghjkl";
const ROW_Z: &str = "zxcvbnm";

fn letter_ids(sym: bool) -> Vec<KeyId> {
    if !sym {
        let mut ids: Vec<KeyId> =
            ROW_NUM.chars().chain(ROW_Q.chars()).chain(ROW_A.chars()).chain(ROW_Z.chars()).map(KeyId::Char).collect();
        ids.extend([KeyId::Shift, KeyId::Caps, KeyId::Sym, KeyId::Space, KeyId::Back, KeyId::Enter]);
        return ids;
    }
    let symbols = [
        '!', '@', '#', '$', '%', '^', '&', '*', '(', ')', '-', '=', '[', ']', '\\', ';', '\'', ',', '.', '/', '<', '>',
        '?', '{', '}', '|', '_', '+', '~', '`',
    ];
    let mut ids: Vec<KeyId> = symbols.into_iter().map(KeyId::Char).collect();
    ids.extend([KeyId::Sym, KeyId::Space, KeyId::Back, KeyId::Enter]);
    ids
}

fn place_row(ids: &[KeyId], widths: &[f32], x: f32, y: f32, h: f32, gap: f32) -> Vec<(KeyId, [f32; 4])> {
    let mut out = Vec::with_capacity(ids.len());
    let mut x = x;
    for (id, w) in ids.iter().zip(widths) {
        out.push((*id, [x, y, *w, h]));
        x += *w + gap;
    }
    out
}

/// Three suggestion chips, on the right of the preview line, so they do not take a key row.
pub fn swipe_chip_rects(preview: [f32; 4], n: usize) -> Vec<[f32; 4]> {
    let n = n.min(3);
    if n == 0 || preview[2] < 48.0 || preview[3] < 8.0 {
        return Vec::new();
    }
    let gap = 4.0;
    let h = (preview[3] - 4.0).max(1.0);
    let y = preview[1] + (preview[3] - h) / 2.0;
    // The line keeps at least a third of the preview. The rest is split across the chips.
    let room = (preview[2] * 0.62).min(preview[2] - 36.0).max(1.0);
    let w = ((room - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
    let total = n as f32 * w + (n.saturating_sub(1) as f32) * gap;
    let mut x = preview[0] + preview[2] - total - 2.0;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push([x, y, w.min(preview[2]), h]);
        x += w + gap;
    }
    out
}

const CHANNEL_LABELS: [&str; 6] = ["Say", "Party", "LS", "LS2", "Shout", "Tell"];

fn channel_natural(label: &str) -> f32 {
    12.0 + label.chars().count() as f32 * 7.0
}

/// The main keyboard. Every key row sits inside the page: rows shrink, and on a wide panel the
/// shortcut chips move beside the keys, instead of scrolling the space bar off the bottom.
fn keys_fit(layout: &ScreenLayout, area: [f32; 4], sym: bool, chips: usize) -> KeysLayout {
    let t = layout.target.max(1.0);
    let g = layout.gap.max(0.5);
    let nat: Vec<f32> = CHANNEL_LABELS.iter().copied().map(channel_natural).collect();
    let sum_nat: f32 = nat.iter().sum();
    let min_gap = g.max(4.0);
    let row_need = sum_nat + min_gap * 5.0;
    let side_w = nat.iter().copied().fold(0.0_f32, f32::max).max(36.0);
    let channels_side = row_need > area[2] + 0.4 && area[2] - side_w - g >= 140.0;
    let ch_rows = if channels_side {
        0
    } else if row_need <= area[2] + 0.4 {
        1
    } else {
        2
    };
    let key_rows = 5usize;
    let ch_pad = if channels_side { side_w + g } else { 0.0 };
    let inner_w = (area[2] - ch_pad).max(1.0);
    let chip_col = if chips == 0 { 0.0 } else { (t * 2.2).min(inner_w * 0.34).max(28.0) };
    let kw_if_col = ((inner_w - chip_col - g - 9.0 * g) / 10.0).max(1.0);
    let kh_if_row = packed_key_h(area[3], t, g, ch_rows, key_rows, chips > 0);
    let chips_side = chips > 0 && kh_if_row + 0.4 < t && kw_if_col >= 16.0;
    let chip_row = chips > 0 && !chips_side;
    let right_pad = if chips_side { chip_col + g } else { 0.0 };
    let clip_w = (inner_w - right_pad).max(1.0);
    let kw = ((clip_w - 9.0 * g) / 10.0).max(1.0);
    let (preview_h, ch_h, kh, chip_h) = pack_heights(area[3], t, g, ch_rows, key_rows, chip_row, t);

    let mut y = area[1];
    let preview = [area[0], y, area[2], preview_h];
    y += preview_h;
    let mut channels = Vec::new();
    if channels_side {
        let col_top = y + g;
        let col_h = (area[1] + area[3] - col_top).max(1.0);
        channels = place_channel_col(area[0], col_top, side_w, col_h, g);
    } else if ch_rows == 1 {
        y += g;
        channels = place_channel_row(area[0], y, area[2], ch_h, &nat, g);
        y += ch_h;
    } else if ch_rows == 2 {
        y += g;
        let top: Vec<f32> = nat[..3].to_vec();
        let bot: Vec<f32> = nat[3..].to_vec();
        channels.extend(place_channel_row(area[0], y, area[2], ch_h, &top, g));
        y += ch_h + g;
        channels.extend(place_channel_row(area[0], y, area[2], ch_h, &bot, g));
        y += ch_h;
    }
    y += g;
    let keys_h = key_rows as f32 * kh + (key_rows.saturating_sub(1) as f32) * g;
    let clip = [area[0] + ch_pad, y, clip_w, keys_h];
    let keys = if sym { place_symbol_keys(clip, kw, kh, g) } else { place_letter_keys(clip, kw, kh, g) };
    let mut chip_list = Vec::new();
    if chips_side {
        chip_list = place_chip_col(clip[0] + clip[2] + g, clip[1], chip_col, clip[3], chips, g);
    } else if chip_row {
        chip_list = place_chip_row(clip[0], clip[1] + clip[3] + g, clip[2], chip_h, chips, g);
    }
    KeysLayout {
        preview,
        channels,
        channels_pinned: true,
        keys,
        clip,
        max_scroll: 0.0,
        chips: chip_list,
        chips_pinned: true,
        stagger: !sym,
        key: kw,
    }
}

fn packed_key_h(area_h: f32, t: f32, g: f32, ch_rows: usize, key_rows: usize, chip_row: bool) -> f32 {
    pack_heights(area_h, t, g, ch_rows, key_rows, chip_row, t).2
}

fn stack_used(
    preview: f32,
    ch_h: f32,
    ch_rows: usize,
    kh: f32,
    key_rows: usize,
    chip_h: f32,
    chip_row: bool,
    g: f32,
) -> f32 {
    let mut h = preview;
    if ch_rows > 0 {
        h += g + ch_rows as f32 * ch_h + ch_rows.saturating_sub(1) as f32 * g;
    }
    h += g + key_rows as f32 * kh + key_rows.saturating_sub(1) as f32 * g;
    if chip_row {
        h += g + chip_h;
    }
    h
}

fn pack_heights(
    area_h: f32,
    t: f32,
    g: f32,
    ch_rows: usize,
    key_rows: usize,
    chip_row: bool,
    kh_cap: f32,
) -> (f32, f32, f32, f32) {
    let mut preview = t.min(area_h).max(1.0);
    let mut ch_h = if ch_rows > 0 { t } else { 0.0 };
    let mut chip_h = if chip_row { t } else { 0.0 };
    let mut kh = kh_cap.min(t).max(1.0);
    let fits = |preview, ch_h, kh, chip_h| {
        stack_used(preview, ch_h, ch_rows, kh, key_rows, chip_h, chip_row, g) <= area_h + 0.4
    };
    let mut guard = 0;
    // 16, then 8, is what a normal page keeps. A page shorter than that still has to show every row,
    // so the floors fall to 4 rather than crushing the keys down to a line the focus graph drops.
    while !fits(preview, ch_h, kh, chip_h) && preview > 4.0 && guard < 80 {
        preview = (preview - 1.0).max(4.0);
        guard += 1;
    }
    while !fits(preview, ch_h, kh, chip_h) && ch_h > 4.0 && guard < 160 {
        ch_h = (ch_h - 1.0).max(4.0);
        guard += 1;
    }
    while !fits(preview, ch_h, kh, chip_h) && chip_h > 4.0 && guard < 240 {
        chip_h = (chip_h - 1.0).max(4.0);
        guard += 1;
    }
    while !fits(preview, ch_h, kh, chip_h) && kh > 4.0 && guard < 800 {
        kh = (kh - 0.5).max(4.0);
        guard += 1;
    }
    if !fits(preview, ch_h, kh, chip_h) {
        let gaps = stack_used(0.0, 0.0, ch_rows, 0.0, key_rows, 0.0, chip_row, g);
        let parts = 1.0 + ch_rows as f32 + key_rows as f32 + if chip_row { 1.0 } else { 0.0 };
        let each = ((area_h - gaps) / parts).max(2.0);
        preview = each;
        if ch_rows > 0 {
            ch_h = each;
        }
        if chip_row {
            chip_h = each;
        }
        kh = each;
    }
    (preview, ch_h, kh, chip_h)
}

fn place_channel_row(x: f32, y: f32, w: f32, h: f32, nat: &[f32], g: f32) -> Vec<[f32; 4]> {
    let n = nat.len();
    if n == 0 || w < 1.0 {
        return Vec::new();
    }
    let min_gap = g.max(4.0);
    let gaps = n.saturating_sub(1) as f32;
    let mut widths = nat.to_vec();
    let sum: f32 = widths.iter().sum();
    let mut free = w - sum - min_gap * gaps;
    if free > 0.0 {
        let mut guard = 0;
        while free > 0.4 && guard < 8 {
            guard += 1;
            let narrow: Vec<usize> =
                widths.iter().enumerate().filter(|(_, wd)| **wd + 0.4 < h).map(|(i, _)| i).collect();
            if narrow.is_empty() {
                break;
            }
            let share = free / narrow.len() as f32;
            let mut used_free = 0.0;
            for i in narrow {
                let add = share.min((h - widths[i]).max(0.0));
                widths[i] += add;
                used_free += add;
            }
            if used_free < 0.1 {
                break;
            }
            free -= used_free;
        }
    }
    let sum: f32 = widths.iter().sum();
    let mut gap = if gaps > 0.0 { (w - sum) / gaps } else { 0.0 };
    if gaps > 0.0 && gap + 0.01 < min_gap && sum > 1.0 {
        let room = (w - min_gap * gaps).max(n as f32);
        let scale = room / sum;
        for wd in &mut widths {
            *wd = (*wd * scale).max(1.0);
        }
        let sum: f32 = widths.iter().sum();
        gap = if gaps > 0.0 { (w - sum) / gaps } else { 0.0 };
        gap = gap.max(0.0);
    }
    gap = gap.max(0.0);
    let used = widths.iter().sum::<f32>() + gap * gaps;
    let mut cx = x + (w - used).max(0.0) / 2.0;
    let mut out = Vec::with_capacity(n);
    for wd in widths {
        out.push([cx, y, wd.max(1.0), h.max(1.0)]);
        cx += wd + gap;
    }
    out
}

/// A name the Android keyboard's Tell line may start with: 1 to 15 ASCII letters (FFXI character names).
pub fn tell_name_ok(name: &str) -> bool {
    (1..=15).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphabetic())
}

/// Android keyboard, Tell with no name yet: the name and the message in a line. `typed` is a name already
/// typed on the companion's keys; the whole line is then the message. Otherwise the first word is the name and
/// the rest (maybe empty) the message. None for a blank line. The message is never cut.
pub fn ime_tell_split(typed: Option<&str>, line: &str) -> Option<(String, String)> {
    if let Some(n) = typed {
        return Some((n.to_string(), line.trim().to_string()));
    }
    let t = line.trim();
    let (n, m) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
    if n.is_empty() { None } else { Some((n.to_string(), m.trim_start().to_string())) }
}

/// Android keyboard: the chat command put in front of each line for the selected channel (the companion's
/// channel buttons). None for Say, and for Tell with no name.
pub fn ime_line_prefix(channel: u8, tell_to: Option<&str>) -> Option<String> {
    match channel {
        1 => Some("/party ".into()),
        2 => Some("/linkshell ".into()),
        3 => Some("/linkshell2 ".into()),
        4 => Some("/shout ".into()),
        5 => tell_to.map(|n| format!("/tell {n} ")),
        _ => None,
    }
}

/// The Keyboard tab with Config Keyboard → Android: the preview line, the channel buttons (one row, or two
/// when one does not fit), then the box Java covers with an `EditText`, then a note line when there is room.
pub struct ImePage {
    pub preview: [f32; 4],
    pub channels: Vec<[f32; 4]>,
    pub field: [f32; 4],
    /// Top of the note lines. Below the area when there is no room.
    pub note_y: f32,
}

pub fn ime_page(layout: &ScreenLayout, area: [f32; 4]) -> ImePage {
    let t = layout.target.max(1.0);
    let g = layout.gap.max(0.5);
    let bottom = area[1] + area[3];
    let nat: Vec<f32> = CHANNEL_LABELS.iter().copied().map(channel_natural).collect();
    let row_need = nat.iter().sum::<f32>() + g.max(4.0) * 5.0;
    let one_row = row_need <= area[2] + 0.4;
    let rows = if one_row { 1.0 } else { 2.0 };
    // The box comes first when Android's keyboard squeezes the page: it keeps 1.2 targets, then the channel
    // rows, and the preview line takes what is left (at most one target; dropped under half a target, the
    // lit channel button still shows where lines go).
    let field_h = t * 1.2;
    let left = area[3] - field_h - rows * (t + g) - g;
    let preview_h = if left >= t * 0.5 { left.min(t) } else { 0.0 };
    let mut y = area[1];
    let preview = [area[0], y, area[2], preview_h];
    if preview_h > 0.0 {
        y += preview_h + g;
    }
    let mut channels = Vec::new();
    if one_row {
        channels = place_channel_row(area[0], y, area[2], t, &nat, g);
        y += t + g;
    } else {
        channels.extend(place_channel_row(area[0], y, area[2], t, &nat[..3], g));
        y += t + g;
        channels.extend(place_channel_row(area[0], y, area[2], t, &nat[3..], g));
        y += t + g;
    }
    let field = [area[0], y, area[2], field_h.min((bottom - y).max(0.0))];
    ImePage { preview, channels, field, note_y: field[1] + field[3] + g }
}

fn place_channel_col(x: f32, y: f32, w: f32, h: f32, g: f32) -> Vec<[f32; 4]> {
    let n = CHANNEL_LABELS.len();
    let gap = g.max(2.0);
    let ch = ((h - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
    let mut out = Vec::with_capacity(n);
    let mut cy = y;
    for _ in 0..n {
        out.push([x, cy, w.max(1.0), ch]);
        cy += ch + gap;
    }
    out
}

fn place_chip_row(x: f32, y: f32, w: f32, h: f32, n: usize, g: f32) -> Vec<[f32; 4]> {
    if n == 0 || w < 1.0 {
        return Vec::new();
    }
    let gap = g.max(4.0);
    let gaps = n.saturating_sub(1) as f32;
    let cw = ((w - gap * gaps) / n as f32).max(1.0);
    let used = n as f32 * cw + gap * gaps;
    let mut cx = x + (w - used).max(0.0) / 2.0;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push([cx, y, cw.min(w), h.max(1.0)]);
        cx += cw + gap;
    }
    out
}

fn place_chip_col(x: f32, y: f32, w: f32, h: f32, n: usize, g: f32) -> Vec<[f32; 4]> {
    if n == 0 {
        return Vec::new();
    }
    let gap = g.max(4.0);
    let ch = ((h - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
    let mut out = Vec::with_capacity(n);
    let mut cy = y;
    for _ in 0..n {
        out.push([x, cy, w.max(1.0), ch]);
        cy += ch + gap;
    }
    out
}

fn symbol_chars() -> Vec<char> {
    vec![
        '!', '@', '#', '$', '%', '^', '&', '*', '(', ')', '-', '=', '[', ']', '\\', ';', '\'', ',', '.', '/', '<', '>',
        '?', '{', '}', '|', '_', '+', '~', '`',
    ]
}

fn place_letter_keys(clip: [f32; 4], kw: f32, kh: f32, g: f32) -> Vec<(KeyId, [f32; 4])> {
    let row_w = 10.0 * kw + 9.0 * g;
    let x0 = clip[0] + (clip[2] - row_w).max(0.0) / 2.0;
    let mut y = clip[1];
    let mut keys = Vec::new();
    let nums: Vec<KeyId> = ROW_NUM.chars().map(KeyId::Char).collect();
    let qs: Vec<KeyId> = ROW_Q.chars().map(KeyId::Char).collect();
    let a_s: Vec<KeyId> = ROW_A.chars().map(KeyId::Char).collect();
    let zs: Vec<KeyId> = ROW_Z.chars().map(KeyId::Char).collect();
    keys.extend(place_row(&nums, &vec![kw; 10], x0, y, kh, g));
    y += kh + g;
    keys.extend(place_row(&qs, &vec![kw; 10], x0, y, kh, g));
    y += kh + g;
    keys.extend(place_row(&a_s, &vec![kw; 9], x0 + kw * 0.5, y, kh, g));
    y += kh + g;
    let z_ids = std::iter::once(KeyId::Shift).chain(zs).chain(std::iter::once(KeyId::Back)).collect::<Vec<_>>();
    let mut z_w = vec![kw; z_ids.len()];
    z_w[0] = kw * 1.5 + g * 0.5;
    *z_w.last_mut().unwrap() = kw * 1.5 + g * 0.5;
    keys.extend(place_row(&z_ids, &z_w, x0, y, kh, g));
    y += kh + g;
    let bot = [KeyId::Sym, KeyId::Caps, KeyId::Space, KeyId::Enter];
    let space = 5.0 * kw + 6.0 * g;
    let bot_w = [kw * 1.5, kw * 1.5, space, kw * 2.0];
    keys.extend(place_row(&bot, &bot_w, x0, y, kh, g));
    keys
}

fn place_symbol_keys(clip: [f32; 4], kw: f32, kh: f32, g: f32) -> Vec<(KeyId, [f32; 4])> {
    let row_w = 10.0 * kw + 9.0 * g;
    let x0 = clip[0] + (clip[2] - row_w).max(0.0) / 2.0;
    let mut y = clip[1];
    let mut keys = Vec::new();
    let chars = symbol_chars();
    // Four symbol rows and the wide bottom row. A short page already shrunk `kh` for five rows.
    let rows = chars.len().div_ceil(10).min(4);
    let per = chars.len().div_ceil(rows.max(1));
    for chunk in chars.chunks(per.max(1)) {
        let ids: Vec<KeyId> = chunk.iter().copied().map(KeyId::Char).collect();
        keys.extend(place_row(&ids, &vec![kw; ids.len()], x0, y, kh, g));
        y += kh + g;
    }
    let bot = [KeyId::Sym, KeyId::Space, KeyId::Back, KeyId::Enter];
    let space = 5.0 * kw + 6.0 * g;
    let bot_w = [kw * 1.5, space, kw * 1.5, kw * 2.0];
    keys.extend(place_row(&bot, &bot_w, x0, y, kh, g));
    keys
}

pub fn keys_layout(layout: &ScreenLayout, area: [f32; 4], search: bool, sym: bool, chips: usize) -> KeysLayout {
    if search { keys_scroll(layout, area, true, sym, 0) } else { keys_fit(layout, area, sym, chips) }
}

fn keys_scroll(layout: &ScreenLayout, area: [f32; 4], search: bool, sym: bool, chips: usize) -> KeysLayout {
    let t = layout.target;
    let g = layout.gap;
    let preview_h = t.min(area[3]);
    let preview = [area[0], area[1], area[2], preview_h];
    let below = [area[0], preview[1] + preview[3], area[2], (area[3] - preview_h).max(1.0)];
    let channel_w = t * 2.2;
    let chip_w = t * 3.2;
    let stagger_w = t * 10.0 + g * 9.0;
    let channel_rail = !search && layout.rails && below[2] >= channel_w + stagger_w + g && below[3] >= t * 6.0;
    let (mut channels, channels_pinned, content) = if search {
        (Vec::new(), true, below)
    } else if channel_rail {
        let mut channels = Vec::with_capacity(6);
        for i in 0..6 {
            channels.push([below[0], below[1] + i as f32 * t, channel_w, t]);
        }
        let content = [below[0] + channel_w, below[1], (below[2] - channel_w).max(1.0), below[3]];
        (channels, true, content)
    } else {
        (Vec::new(), false, below)
    };
    let chip_rail =
        !search && chips > 0 && layout.rails && content[2] >= chip_w + stagger_w + g && content[3] >= chips as f32 * t;
    // A pinned chip row only when a key row still fits under it.
    let chip_row = !search && chips > 0 && !chip_rail && content[3] >= t * 2.0;
    let (clip, mut chip_list, chips_pinned) = if chip_rail {
        let clip = [content[0], content[1], (content[2] - chip_w).max(1.0), content[3]];
        let mut list = Vec::with_capacity(chips);
        for i in 0..chips {
            list.push([clip[0] + clip[2], content[1] + i as f32 * t, chip_w, t]);
        }
        (clip, list, true)
    } else if chip_row {
        let clip = [content[0], content[1], content[2], (content[3] - t).max(t)];
        let cell = t.max(chip_w.min(content[2]));
        let mut list = Vec::with_capacity(chips);
        let y = content[1] + content[3] - t;
        for i in 0..chips {
            list.push([content[0] + i as f32 * (cell + g), y, cell.min(content[2]), t]);
        }
        // Wider than the row: stack them into the key scroll instead of hanging off the side.
        let fits = list.last().is_none_or(|r| r[0] + r[2] <= content[0] + content[2] + 0.4);
        if fits { (clip, list, true) } else { (content, Vec::new(), false) }
    } else {
        (content, Vec::new(), false)
    };
    let fit = (clip[2] - 9.0 * g) / 10.0;
    let stagger = !sym && fit + 0.05 >= t;
    let kw = if stagger { fit.min(layout.key.max(t)).max(t) } else { t };
    // Square when the page is tall enough. A short page keeps the width and uses a shorter key that
    // is still at least a target, so a row can sit fully inside the clip.
    let kh = if clip[3] + 0.4 >= t { kw.min(clip[3]) } else { t.min(clip[3]).max(1.0) };
    let mut keys = Vec::new();
    if stagger {
        let row_w = 10.0 * kw + 9.0 * g;
        let x0 = clip[0] + (clip[2] - row_w).max(0.0) / 2.0;
        let mut y = clip[1];
        let nums: Vec<KeyId> = ROW_NUM.chars().map(KeyId::Char).collect();
        let qs: Vec<KeyId> = ROW_Q.chars().map(KeyId::Char).collect();
        let a_s: Vec<KeyId> = ROW_A.chars().map(KeyId::Char).collect();
        let zs: Vec<KeyId> = ROW_Z.chars().map(KeyId::Char).collect();
        keys.extend(place_row(&nums, &vec![kw; 10], x0, y, kh, g));
        y += kh + g;
        keys.extend(place_row(&qs, &vec![kw; 10], x0, y, kh, g));
        y += kh + g;
        keys.extend(place_row(&a_s, &vec![kw; 9], x0 + kw * 0.5, y, kh, g));
        y += kh + g;
        let z_ids = std::iter::once(KeyId::Shift).chain(zs).chain(std::iter::once(KeyId::Back)).collect::<Vec<_>>();
        let mut z_w = vec![kw; z_ids.len()];
        // Nine keys and eight gaps, widened so the row matches the ten-key row.
        z_w[0] = kw * 1.5 + g * 0.5;
        *z_w.last_mut().unwrap() = kw * 1.5 + g * 0.5;
        keys.extend(place_row(&z_ids, &z_w, x0, y, kh, g));
        y += kh + g;
        let bot = [KeyId::Sym, KeyId::Caps, KeyId::Space, KeyId::Enter];
        let space = 5.0 * kw + 6.0 * g;
        let bot_w = [kw * 1.5, kw * 1.5, space, kw * 2.0];
        keys.extend(place_row(&bot, &bot_w, x0, y, kh, g));
    } else {
        let ids = letter_ids(sym);
        let per = ((clip[2] + g) / (t + g)).floor().max(1.0) as usize;
        let per = per.max(1);
        let mut y = clip[1];
        for chunk in ids.chunks(per) {
            let widths = vec![t; chunk.len()];
            keys.extend(place_row(chunk, &widths, clip[0], y, kh, g));
            y += kh + g;
        }
    }
    if !channels_pinned && !search {
        let (rects, h) = grid_flow(6, [clip[0], clip[1]], clip[2], t, g);
        channels = rects;
        if h > 0.0 {
            for (_, r) in &mut keys {
                r[1] += h + g;
            }
        }
    }
    if !chips_pinned && chips > 0 {
        let y = keys.iter().map(|(_, r)| r[1] + r[3]).fold(clip[1], f32::max) + g;
        let cell_w = t.max(chip_w.min(clip[2]));
        for i in 0..chips {
            chip_list.push([clip[0], y + i as f32 * (t + g), cell_w, t]);
        }
    }
    let block_bottom = keys
        .iter()
        .map(|(_, r)| r[1] + r[3])
        .chain(channels.iter().filter(|_| !channels_pinned).map(|r| r[1] + r[3]))
        .chain(chip_list.iter().filter(|_| !chips_pinned).map(|r| r[1] + r[3]))
        .fold(clip[1], f32::max);
    let max_scroll = (block_bottom - (clip[1] + clip[3])).max(0.0);
    KeysLayout {
        preview,
        channels,
        channels_pinned,
        keys,
        clip,
        max_scroll,
        chips: chip_list,
        chips_pinned,
        stagger,
        key: if stagger { kw } else { t },
    }
}

/// One party row is a single line on a wide page, and two lines when the page is too narrow for HP and MP.
pub fn party_step(width: f32) -> f32 {
    if width >= 280.0 { 20.0 } else { 36.0 }
}

/// How far the member list scrolls. `pad` is empty space after the last member, so that row can
/// scroll clear of the bar. The target line stays put; members move under it.
pub fn party_max_scroll_pad(body: [f32; 4], members: usize, pad: f32) -> f32 {
    let content = 18.0 + members as f32 * party_step(body[2]);
    (content + pad - body[3]).max(0.0)
}

/// Y of member `i` before the page clip. `scroll` is already clamped to `party_max_scroll_pad`.
pub fn party_member_y(body: [f32; 4], index: usize, scroll: f32) -> f32 {
    body[1] + 18.0 + index as f32 * party_step(body[2]) - scroll.max(0.0)
}

/// Member rows, under the pinned target line. The clip starts 18 units below the page top and
/// ends at the page bottom, so a scrolled name cannot draw over "Target".
pub fn party_rows_clip(body: [f32; 4]) -> [f32; 4] {
    [body[0], body[1] + 18.0, body[2], (body[3] - 18.0).max(0.0)]
}

/// The item card, kept inside the page so it cannot cover a tab bar.
pub fn help_frame(body: [f32; 4], target: f32, rows: usize) -> [f32; 4] {
    let natural = 8.0 + 16.0 * rows as f32 + target;
    let cap = (target * 12.0).max(target);
    let fw = (body[2] - 8.0).max(1.0).min(cap).min(body[2].max(1.0));
    let fh = natural.min(body[3]).max(1.0);
    let x = body[0] + (body[2] - fw).max(0.0) / 2.0;
    let y = body[1] + (body[3] - fh).max(0.0) / 2.0;
    [x, y, fw, fh]
}

/// The item card's close plate. Square, the 7 mm target, limited by the card, so the X and the
/// pad hand share one box. The pad focuses this rectangle, and a tap on it closes the card.
pub fn help_close(card: [f32; 4], target: f32) -> [f32; 4] {
    let bh = target.min(card[3]).max(1.0);
    let side = bh.min((card[3] - 4.0).max(1.0)).min(card[2]).max(1.0);
    [(card[0] + card[2] - side - 2.0).max(card[0]), card[1] + 2.0, side, side]
}

pub fn to_layout(px: [f32; 2], screen: [u32; 2], layout: [u32; 2]) -> [f32; 2] {
    [px[0] * layout[0] as f32 / screen[0].max(1) as f32, px[1] * layout[1] as f32 / screen[1].max(1) as f32]
}

pub fn to_px(layout_xywh: [f32; 4], screen: [u32; 2], layout: [u32; 2]) -> [i32; 4] {
    let sx = screen[0] as f32 / layout[0].max(1) as f32;
    let sy = screen[1] as f32 / layout[1].max(1) as f32;
    [
        (layout_xywh[0] * sx).round() as i32,
        (layout_xywh[1] * sy).round() as i32,
        (layout_xywh[2] * sx).round() as i32,
        (layout_xywh[3] * sy).round() as i32,
    ]
}

#[derive(Clone, Copy)]
pub struct Bag {
    pub container: u8,
    pub name: &'static str,
}

const BAGS: &[Bag] = &[
    Bag { container: 0, name: "Inventory" },
    Bag { container: 1, name: "Mog Safe" },
    Bag { container: 9, name: "Mog Safe 2" },
    Bag { container: 2, name: "Storage" },
    Bag { container: 4, name: "Locker" },
    Bag { container: 5, name: "Satchel" },
    Bag { container: 6, name: "Sack" },
    Bag { container: 7, name: "Case" },
    Bag { container: 8, name: "Wardrobe 1" },
    Bag { container: 10, name: "Wardrobe 2" },
    Bag { container: 11, name: "Wardrobe 3" },
    Bag { container: 12, name: "Wardrobe 4" },
    Bag { container: 13, name: "Wardrobe 5" },
    Bag { container: 14, name: "Wardrobe 6" },
    Bag { container: 15, name: "Wardrobe 7" },
    Bag { container: 16, name: "Wardrobe 8" },
];

/// Containers the player can open. Same unlock rules as `items::usable`, without that menu's
/// "standing at the moogle" checks. Sack and wardrobes 2–8 are locked at size 0. Case (7) and
/// wardrobe 1 (8) are not locked by size, and neither is container 3 (temporary items; not listed).
/// Satchel needs at least 30 slots, Mog Safe 2 needs the mog-house floors, and the locker needs its
/// lease (`sizes2`).
pub fn open_bags(sizes: &[u8], locker_leased: bool, mh_floors: bool) -> Vec<Bag> {
    BAGS.iter()
        .copied()
        .filter(|b| {
            let n = sizes.get(b.container as usize).copied().unwrap_or(0);
            match b.container {
                4 => locker_leased,
                5 => n >= 0x1e,
                6 | 10..=16 => n != 0,
                9 => mh_floors,
                _ => true,
            }
        })
        .collect()
}

/// How long a still finger must hold a chip before the action row opens.
/// The hold itself does not fill the line, drop ink, or change a pin.
pub const CHIP_HOLD_MS: u64 = 500;
/// How long Undo stays after an unpin. A default asks for no extra confirm.
pub const CHIP_UNDO_MS: u64 = 5_000;

/// What a chip press is. A short lift sends. A still hold opens the action row.
/// A finger that moved, or a scroll of an overflowing keyboard, does neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipGesture {
    /// Lifted before [`CHIP_HOLD_MS`]. The caller has already kept it inside the slide slop.
    Send,
    /// Still within slop at [`CHIP_HOLD_MS`], and the keyboard is not scrolling: open the row.
    Menu,
    /// The finger moved during the hold, or the overflowing keyboard is scrolling.
    Ignore,
}

/// `drifted` is travel from the press origin past the 8 dp hold slop. `overflow_scrolling` is a
/// drag on a keyboard that scrolls. Either one means the hold is not the action row.
pub fn chip_gesture(held_ms: u64, drifted: bool, overflow_scrolling: bool) -> ChipGesture {
    if held_ms < CHIP_HOLD_MS {
        return ChipGesture::Send;
    }
    if drifted || overflow_scrolling { ChipGesture::Ignore } else { ChipGesture::Menu }
}

/// After a touch closes a companion overlay, Android Back stays on the companion for this long.
/// The same gesture can arrive again as a key on the top display; that copy must not open the chat keyboard.
pub const BACK_AFTER_TOUCH_MS: u64 = 250;

/// A companion layer Android Back can close. Earlier variants are drawn on top of later ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackLayer {
    /// A server menu, including one a camps page opened. Back is that menu's Escape.
    Menu,
    /// The More sheet.
    Sheet,
    /// Help, or an item card.
    Card,
    /// The Bestiary detail card.
    Beast,
    /// A GM picker, including the zone list inside a monster picker.
    Picker,
    /// The map pins list.
    Pins,
    /// The map tools sheet, over the map.
    MapTools,
    /// Loot Rules, over the treasure pool.
    Rules,
    /// A map dot or pin card.
    Popup,
    /// The action row under a quick-command chip.
    Chip,
    /// The collapsed tab Menu.
    Collapsed,
    /// Crossbar categories, or the slot list under them.
    Cross,
}

/// Which of those layers are open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackLayers {
    pub menu: bool,
    pub sheet: bool,
    pub card: bool,
    pub beast: bool,
    pub picker: bool,
    pub pins: bool,
    pub maptools: bool,
    pub rules: bool,
    pub popup: bool,
    pub chip: bool,
    pub collapsed: bool,
    pub cross: bool,
}

impl BackLayers {
    pub const fn none() -> Self {
        Self {
            menu: false,
            sheet: false,
            card: false,
            beast: false,
            picker: false,
            pins: false,
            maptools: false,
            rules: false,
            popup: false,
            chip: false,
            collapsed: false,
            cross: false,
        }
    }

    /// The layer a Back press closes. None when the companion has nothing over the page.
    pub fn top(self) -> Option<BackLayer> {
        if self.menu {
            Some(BackLayer::Menu)
        } else if self.sheet {
            Some(BackLayer::Sheet)
        } else if self.card {
            Some(BackLayer::Card)
        } else if self.beast {
            Some(BackLayer::Beast)
        } else if self.picker {
            Some(BackLayer::Picker)
        } else if self.pins {
            Some(BackLayer::Pins)
        } else if self.maptools {
            Some(BackLayer::MapTools)
        } else if self.rules {
            Some(BackLayer::Rules)
        } else if self.popup {
            Some(BackLayer::Popup)
        } else if self.chip {
            Some(BackLayer::Chip)
        } else if self.collapsed {
            Some(BackLayer::Collapsed)
        } else if self.cross {
            Some(BackLayer::Cross)
        } else {
            None
        }
    }

    /// That layer, dismissed. A menu over the sheet leaves the sheet.
    pub fn close(self, layer: BackLayer) -> Self {
        let mut next = self;
        match layer {
            BackLayer::Menu => next.menu = false,
            BackLayer::Sheet => next.sheet = false,
            BackLayer::Card => next.card = false,
            BackLayer::Beast => next.beast = false,
            BackLayer::Picker => next.picker = false,
            BackLayer::Pins => next.pins = false,
            BackLayer::MapTools => next.maptools = false,
            BackLayer::Rules => next.rules = false,
            BackLayer::Popup => next.popup = false,
            BackLayer::Chip => next.chip = false,
            BackLayer::Collapsed => next.collapsed = false,
            BackLayer::Cross => next.cross = false,
        }
        next
    }
}

/// Where one Android Back press goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackRoute {
    /// Close this layer. The game does not see the press.
    Close(BackLayer),
    /// A touch closed a layer less than [`BACK_AFTER_TOUCH_MS`] ago. Swallow the press.
    Swallow,
    /// Nothing is open. The game takes the press.
    Game,
}

/// `since_touch_ms` is how long ago a touch closed a layer. None means a touch did not.
pub fn route_back(open: BackLayers, since_touch_ms: Option<u64>) -> BackRoute {
    if let Some(layer) = open.top() {
        return BackRoute::Close(layer);
    }
    if since_touch_ms.is_some_and(|ms| ms < BACK_AFTER_TOUCH_MS) { BackRoute::Swallow } else { BackRoute::Game }
}

/// Button rects for a chip, left to right. `n` is 3 (Edit, Pin or Unpin, Cancel) or 2 (Undo, Cancel).
/// The row sits under the chip when it fits in `bounds`, otherwise above it, and it is shifted so
/// every button stays inside the companion. A chip on the right or the bottom is still tappable.
pub fn chip_action_rects(anchor: [f32; 4], n: usize, bounds: [f32; 4]) -> Vec<[f32; 4]> {
    let n = n.max(1);
    let gap = 4.0;
    let h = 32.0;
    let min_w = 52.0;
    let room_w = bounds[2].max(1.0);
    let want = anchor[2].max(n as f32 * min_w + gap * (n as f32 - 1.0));
    let span = want.min(room_w);
    let gaps = gap * (n as f32 - 1.0);
    let width = ((span - gaps).max(n as f32) / n as f32).max(1.0);
    let span = n as f32 * width + gaps;
    let right = bounds[0] + bounds[2];
    let x0 = (anchor[0].min(right - span)).max(bounds[0]);
    let below = anchor[1] + anchor[3] + 4.0;
    let above = anchor[1] - 4.0 - h;
    let bottom = bounds[1] + bounds[3];
    let y = if below + h <= bottom {
        below
    } else if above >= bounds[1] {
        above
    } else {
        (bottom - h).max(bounds[1])
    };
    (0..n)
        .map(|i| {
            let x = x0 + i as f32 * (width + gap);
            [x, y, width, h]
        })
        .collect()
}

/// Built-in quick commands, shown as pins until the owner unpins one. Each line is a complete
/// retail command a tap can send. `/shutdown` is retail and is left off on purpose. `/jobchange`
/// is not a retail command. Loot pass is `/pass`, not a `/pcmd` subcommand.
pub const QUICK_DEFAULTS: &[&str] = &[
    "/sea all",
    "/pcmd leave",
    "/pcmd breakup",
    "/pass",
    "/sit",
    "/heal",
    "/lockon",
    "/follow",
    "/assist",
    "/check",
    "/blockaid",
    "/anon",
    "/logout",
];

/// First launch, and an empty row that is not marked ready, takes [`QUICK_DEFAULTS`].
/// `row_existed` is the load flag for a file that already had the keys. It does not keep an
/// empty, not-ready row empty: that row never received the defaults.
/// Saved pins stay in front. Missing defaults are appended once, and a saved pin is never dropped.
/// After [`ready`], the row is whatever the owner left. At most 16.
pub fn seed_pins(saved: &[String], ready: bool, _row_existed: bool) -> (Vec<String>, bool) {
    let saved: Vec<String> = saved.iter().take(16).cloned().collect();
    if ready {
        return (saved, true);
    }
    // Not ready: never seeded, even when the file already had the keys written as [].
    if saved.is_empty() {
        return (default_pins(), true);
    }
    (merge_defaults(&saved), true)
}

fn default_pins() -> Vec<String> {
    QUICK_DEFAULTS.iter().map(|s| (*s).to_string()).collect()
}

/// Saved pins first, then each default that is not already one of them. A saved pin is never
/// dropped to make room: defaults fill only the slots left under the cap of 16.
fn merge_defaults(saved: &[String]) -> Vec<String> {
    let mut out: Vec<String> = saved.iter().take(16).cloned().collect();
    for d in QUICK_DEFAULTS {
        if out.len() >= 16 {
            break;
        }
        if !out.iter().any(|s| s == d) {
            out.push((*d).to_string());
        }
    }
    out
}

/// Saved recents that are not a short command are dropped. Order is kept, duplicates go, at most 8.
pub fn load_recents(saved: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for line in saved {
        let Some(c) = command_chip(line) else { continue };
        if out.iter().any(|r| r == &c) {
            continue;
        }
        out.push(c);
        if out.len() == 8 {
            break;
        }
    }
    out
}

/// A sent line worth a shortcut chip: `/command`, plus at most one short argument, plus an optional
/// macro target (`<t>`, `<me>`, `<st>`). Chat, tells, `/echo` with text, and anything over 24
/// characters are not chips.
pub fn command_chip(line: &str) -> Option<String> {
    const CHANNELS: &[&str] = &[
        "/s",
        "/say",
        "/sh",
        "/shout",
        "/p",
        "/party",
        "/l",
        "/linkshell",
        "/l2",
        "/linkshell2",
        "/t",
        "/tell",
        "/yell",
        "/u",
        "/unity",
        "/aj",
        "/assistj",
        "/ae",
        "/assiste",
        "/em",
        "/emote",
    ];
    const MAX_CHARS: usize = 24;
    const MAX_ARG: usize = 16;
    let t = line.trim();
    if t.chars().count() > MAX_CHARS {
        return None;
    }
    let parts: Vec<&str> = t.split_whitespace().collect();
    let cmd = parts.first().copied().unwrap_or("");
    if cmd.len() < 2 || !cmd.starts_with('/') || !cmd.chars().skip(1).all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let low = cmd.to_ascii_lowercase();
    if CHANNELS.contains(&low.as_str()) {
        return None;
    }
    // `/echo` alone is a command. `/echo` with text is a chat line.
    if low == "/echo" && parts.len() > 1 {
        return None;
    }
    let arg = |w: &str| {
        !w.is_empty()
            && !is_macro_target(w)
            && !w.starts_with('/')
            && !w.contains(['<', '>'])
            && w.chars().count() <= MAX_ARG
            && w.chars().all(|c| !c.is_control())
    };
    let ok = match parts.as_slice() {
        [_] => true,
        [_, a] => is_macro_target(a) || arg(a),
        [_, a, b] => arg(a) && is_macro_target(b),
        _ => false,
    };
    ok.then(|| t.to_string())
}

/// `<t>`, `<me>`, `<stpc>`, `<p0>`, `<a10>`: a single macro target token.
fn is_macro_target(tok: &str) -> bool {
    let Some(inner) = tok.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else { return false };
    (1..=12).contains(&inner.len()) && inner.chars().all(|c| c.is_ascii_alphanumeric())
}

/// BG-Wiki page for a quest or mission title. A title that is only letters, digits and a little
/// punctuation becomes `/ffxi/Title_With_Underscores`. Anything else uses the site search.
pub fn wiki_url(title: &str) -> String {
    let t = title.trim().trim_start_matches('+').trim_matches('_').trim();
    let clean =
        !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '\'' | '-' | ':' | '.'));
    if clean {
        let slug: String = t.chars().map(|c| if c == ' ' { '_' } else { c }).collect();
        format!("{WIKI_HOME}/ffxi/{}", percent(&slug))
    } else {
        format!("{WIKI_HOME}/index.php?search={}", percent(t))
    }
}

pub fn search_url(query: &str) -> String {
    format!("{WIKI_HOME}/index.php?search={}", percent(query.trim()))
}

fn percent(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

fn rect_inside(r: [f32; 4], bounds: [f32; 4]) -> bool {
    r[0] >= bounds[0]
        && r[1] >= bounds[1]
        && r[0] + r[2] <= bounds[0] + bounds[2]
        && r[1] + r[3] <= bounds[1] + bounds[3]
}

/// Label origins for `(x, y, distance, text width)`. Nearest first. A label that cannot sit
/// beside, under, or left of its dot without crossing one already placed is skipped (`None`).
pub fn place_labels(dots: &[(f32, f32, f32, f32)], line_h: f32) -> Vec<Option<(f32, f32)>> {
    // No map clip: callers that only separate dots still accept a spot left of the origin.
    seat_labels(dots, line_h, &mut Vec::new(), None, None)
}

/// Where a kind chip sat before placement: 8px to the right of the dot and 14px up. Tried first,
/// so a lone name stays. The other spots are the 12px arrow-clearance list.
pub const KIND_LABEL_HOME: (f32, f32) = (8.0, -14.0);

/// Same spots as [`place_labels`]. Each box that fits is appended to `occupied`, so the next call
/// sees it. Put the controls and the bar in `occupied`, seat notable names, then kind names: a
/// notable name keeps the spot. `home` is an extra first offset (kinds use [`KIND_LABEL_HOME`]);
/// notable names pass `None`. A candidate outside `bounds` is skipped. `None` means no chip;
/// the dot stays.
pub fn place_labels_into(
    dots: &[(f32, f32, f32, f32)],
    line_h: f32,
    occupied: &mut Vec<[f32; 4]>,
    bounds: [f32; 4],
    home: Option<(f32, f32)>,
) -> Vec<Option<(f32, f32)>> {
    seat_labels(dots, line_h, occupied, Some(bounds), home)
}

fn seat_labels(
    dots: &[(f32, f32, f32, f32)],
    line_h: f32,
    occupied: &mut Vec<[f32; 4]>,
    bounds: Option<[f32; 4]>,
    home: Option<(f32, f32)>,
) -> Vec<Option<(f32, f32)>> {
    let mut order: Vec<usize> = (0..dots.len()).collect();
    order.sort_by(|a, b| dots[*a].2.partial_cmp(&dots[*b].2).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = vec![None; dots.len()];
    for i in order {
        let (x, y, _, w) = dots[i];
        let w = w.max(8.0);
        let h = line_h;
        // 12px clears the player arrow (it reaches about 10px from the dot). A label at +5 starts under it.
        // The left spot is the same 12px clear of the arrow. At -4 the text crosses it.
        let standard = [(x + 12.0, y - h), (x + 12.0, y + 2.0), (x - w - 12.0, y - h), (x + 12.0, y - h * 2.0)];
        let mut spots = [(0.0, 0.0); 5];
        let mut n = 0;
        if let Some((dx, dy)) = home {
            spots[0] = (x + dx, y + dy);
            n = 1;
        }
        for s in standard {
            spots[n] = s;
            n += 1;
        }
        for (lx, ly) in spots.into_iter().take(n) {
            let r = [lx, ly, w, h];
            if let Some(b) = bounds
                && !rect_inside(r, b)
            {
                continue;
            }
            if occupied.iter().any(|p| rects_overlap(*p, r)) {
                continue;
            }
            occupied.push(r);
            out[i] = Some((lx, ly));
            break;
        }
    }
    out
}

/// Legend strips, the tools button, the zoom readout, and the floating bar. A label treats these as
/// already taken, so a name does not sit on a letter, a number, the tools plate, the factor, or the bar.
/// The old control stack is not reserved: those buttons live on the tools sheet.
pub fn map_label_blocks(map: &MapLayout, bar: [f32; 4]) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(5);
    let (top, left) = legend_gutters(map.map);
    out.push(top);
    out.push(left);
    out.push(map.tools);
    out.push(map.level);
    out.push(bar);
    out
}

/// Momentum scrolling: velocity from the last [`FLING_WINDOW_MS`] of drag samples, then friction per 60 Hz frame.
pub const FLING_WINDOW_MS: u64 = 80;
/// Speed kept per 1/60 s while flinging (an Android list's feel).
pub const FLING_FRICTION: f32 = 0.95;
/// A lift slower than this (layout px/s) is a plain drag release, not a fling.
pub const FLING_MIN: f32 = 60.0;
/// A fling under this speed has stopped.
pub const FLING_STOP: f32 = 15.0;
pub const FLING_MAX: f32 = 6000.0;

/// Finger-equivalent motion after a lift. `step` returns the drag (layout px, same sign as the finger's) to
/// apply this frame; the caller stops it at the list's ends and on any touch.
pub struct Fling {
    /// Drag samples: when, and the finger's travel since the sample before.
    samples: Vec<(std::time::Instant, f32)>,
    /// Layout px per second, finger direction.
    v: f32,
    /// Last step while flinging. None when still.
    at: Option<std::time::Instant>,
}

impl Fling {
    pub const fn new() -> Self {
        Self { samples: Vec::new(), v: 0.0, at: None }
    }

    pub fn active(&self) -> bool {
        self.at.is_some()
    }

    #[cfg(test)]
    pub fn velocity(&self) -> f32 {
        self.v
    }

    /// A touch, a tab change, or an end stop.
    pub fn stop(&mut self) {
        self.samples.clear();
        self.v = 0.0;
        self.at = None;
    }

    /// One drag sample (the finger moved `dy` since the last one). A drag in progress is not a fling.
    pub fn track(&mut self, t: std::time::Instant, dy: f32) {
        (self.v, self.at) = (0.0, None);
        if !dy.is_finite() {
            return;
        }
        self.samples.push((t, dy));
        let keep = std::time::Duration::from_millis(FLING_WINDOW_MS * 2);
        self.samples.retain(|(at, _)| t.saturating_duration_since(*at) <= keep);
        if self.samples.len() > 32 {
            let cut = self.samples.len() - 32;
            self.samples.drain(..cut);
        }
    }

    /// The finger lifted at `t`: the speed over the samples in the window that ends there. True when it flings.
    pub fn release(&mut self, t: std::time::Instant) -> bool {
        let window = std::time::Duration::from_millis(FLING_WINDOW_MS);
        let recent: Vec<(std::time::Instant, f32)> =
            self.samples.iter().copied().filter(|(at, _)| t.saturating_duration_since(*at) <= window).collect();
        self.samples.clear();
        self.v = 0.0;
        self.at = None;
        let (Some(first), Some(last)) = (recent.first(), recent.last()) else { return false };
        let span = last.0.saturating_duration_since(first.0).as_secs_f32();
        // One sample, or a batch that arrived at once: no time to measure a speed over.
        if recent.len() < 2 || span < 0.008 {
            return false;
        }
        // The first sample's travel happened before the window opened.
        let travel: f32 = recent[1..].iter().map(|(_, d)| d).sum();
        let v = (travel / span).clamp(-FLING_MAX, FLING_MAX);
        if v.abs() < FLING_MIN {
            return false;
        }
        (self.v, self.at) = (v, Some(t));
        true
    }

    /// Travel from the last step to `now`, with friction applied continuously (frame-rate independent).
    pub fn step(&mut self, now: std::time::Instant) -> f32 {
        let Some(at) = self.at else { return 0.0 };
        let dt = now.saturating_duration_since(at).as_secs_f32().min(0.25);
        let n = dt * 60.0;
        let k = FLING_FRICTION.powf(n);
        let d = self.v * (k - 1.0) / (FLING_FRICTION.ln() * 60.0);
        self.v *= k;
        self.at = Some(now);
        if self.v.abs() < FLING_STOP {
            self.stop();
        }
        d
    }
}

/// Why the Items tab's Sort (c2s 0x03A, the client's own Auto sort) is off, or Ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortGate {
    Ready,
    /// A sort of this bag was just sent or is waiting on the 0x03A spacing.
    Pending,
    /// An event (cutscene, NPC talk) runs: retail closes the menus then.
    Event,
    /// Mog Safe, Safe 2, Storage and Locker are read-only away from the moogle.
    Moogle,
    Empty,
}

impl SortGate {
    pub fn hint(self) -> &'static str {
        match self {
            SortGate::Ready => "",
            SortGate::Pending => "Sorting...",
            SortGate::Event => "Not during an event",
            SortGate::Moogle => "At the moogle only",
            SortGate::Empty => "Nothing to sort",
        }
    }
}

pub fn sort_gate(container: u8, used: usize, in_event: bool, pending: bool, at_moogle: bool) -> SortGate {
    if in_event {
        SortGate::Event
    } else if matches!(container, 1 | 2 | 4 | 9) && !at_moogle {
        SortGate::Moogle
    } else if pending {
        SortGate::Pending
    } else if used == 0 {
        SortGate::Empty
    } else {
        SortGate::Ready
    }
}

/// The Items Sort hint's strip when there is no room beside the button: the foot of the list, one text line high
/// (drawn after the rows, over a backing).
pub fn pack_hint_foot(list: [f32; 4]) -> [f32; 4] {
    let h = 20.0_f32.min(list[3].max(0.0));
    [list[0], list[1] + list[3] - h, list[2], h]
}

/// The net thread's gate on c2s 0x03A (FUN_100fc3c0, `net::gate_open`): one a second over every container, opened
/// past 1000 ms and checked once a pass of the net loop (up to ~20 ms apart). A model of it, a little slow on purpose.
pub const SORT_GATE_GAP: f32 = 1.05;

/// When each container's last queued 0x03A leaves the net gate, in seconds from now (<= 0: already gone). `queued_ago`
/// is the seconds since each was queued (`World::sort_sent`, stamped by items::send_sort when it is queued, not when
/// it goes): the held ones go in the order they came, one per [`SORT_GATE_GAP`].
pub fn sort_releases(queued_ago: &[Option<f32>]) -> Vec<Option<f32>> {
    let mut order: Vec<(usize, f32)> = queued_ago.iter().enumerate().filter_map(|(i, a)| a.map(|a| (i, -a))).collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut out = vec![None; queued_ago.len()];
    let mut prev: Option<f32> = None;
    for (i, q) in order {
        let r = prev.map_or(q, |p| q.max(p + SORT_GATE_GAP));
        out[i] = Some(r);
        prev = Some(r);
    }
    out
}

/// The Sort button's Pending: while any 0x03A is still held by the net gate, and until `spacing` has passed since
/// this container's last one really left (so two real sends of one bag never land under the server's 1 s).
pub fn sort_pending(container: u8, queued_ago: &[Option<f32>], spacing: f32) -> bool {
    let rel = sort_releases(queued_ago);
    let held = rel.iter().flatten().any(|&r| r > 0.0);
    held || rel.get(container as usize).copied().flatten().is_some_and(|r| r + spacing > 0.0)
}

/// A zone actor's server id from its ActIndex (target index), the way the map server numbers them:
/// 0x01000000 | zone << 12 | index. Wide Scan entries carry only the index.
pub fn npc_id(zone: u16, index: u16) -> u32 {
    0x0100_0000 | ((zone as u32) & 0xfff) << 12 | (index as u32 & 0xfff)
}

/// An NM label with Wide Scan's distance, in whole yalms: "Leaping Lizzy 132y".
pub fn nm_label(name: &str, dist: f32) -> String {
    let y = if dist.is_finite() { dist.max(0.0).round() as u32 } else { 0 };
    format!("{name} {y}y")
}

/// How long a Wide Scan position stays on the map once the list came in (20 s). Monsters roam; the client keeps
/// the results until the next scan or the zone changes, but a spot older than this is already a guess. The auto
/// scan's longest step (`AUTO_SCAN_CEIL`) is this, so the map is not blank between auto scans.
pub const SCAN_TTL_SECS: u64 = 20;

/// Wide Scan results last arrived `age` ago: are they still drawn?
pub fn scan_fresh(age: std::time::Duration) -> bool {
    // A 20 s auto scan fires exactly when the list turns 20 s old: a short grace covers the server's round trip so the
    // map does not blink empty before the new list arrives.
    age <= std::time::Duration::from_secs(SCAN_TTL_SECS + SCAN_GRACE_SECS)
}

/// Extra seconds a list stays drawn past [`SCAN_TTL_SECS`] (the next scan's round trip).
pub const SCAN_GRACE_SECS: u64 = 6; // Covers a slow mobile round trip plus a late IDLE frame

/// The GM picker's list, its footer, and the search keyboard under them.
#[derive(Debug)]
pub struct PickerSplit {
    /// Height 0 when the monster list is not showing a zone button.
    pub zone: [f32; 4],
    pub list: [f32; 4],
    pub back: [f32; 4],
    pub fallback: [f32; 4],
    pub keys: [f32; 4],
}

pub fn picker_split(body: [f32; 4], target: f32, gap: f32, zone_button: bool) -> PickerSplit {
    let t = target.max(1.0);
    let gap = gap.max(0.0);
    // Zone (optional), one list row, the Back / fallback row, and the keyboard. A short page
    // shrinks that stack together so the footer never sits on the keys or the zone button.
    let gaps = if zone_button { 3.0 } else { 2.0 };
    let rows = if zone_button { 4.0 } else { 3.0 };
    let stack = t * rows + gap * gaps;
    let fit = if body[3] + 0.01 >= stack || stack <= 0.0 { 1.0 } else { (body[3] / stack).max(0.0) };
    let row = t * fit;
    let g = gap * fit;
    let zone_h = if zone_button { row } else { 0.0 };
    let zone_gap = if zone_button { g } else { 0.0 };
    let fixed = zone_h + zone_gap + row + g + row + g;
    let leftover = (body[3] - fixed).max(0.0);
    let keys_h = (body[3] * 0.46).clamp(0.0, leftover);
    let keys = [body[0], body[1] + body[3] - keys_h, body[2], keys_h];
    let zone = [body[0], body[1], body[2], zone_h];
    let foot_y = keys[1] - g - row;
    let list_y = body[1] + zone_h + zone_gap;
    let list_h = (foot_y - g - list_y).max(0.0);
    let half = ((body[2] - gap) / 2.0).max(1.0);
    PickerSplit {
        zone,
        list: [body[0], list_y, body[2], list_h],
        back: [body[0], foot_y, half, row.max(1.0).min(body[3].max(1.0))],
        fallback: [body[0] + half + gap, foot_y, half, row.max(1.0).min(body[3].max(1.0))],
        keys,
    }
}

/// A server custom menu on the companion: a title, one row per option, and Back.
///
/// `rows` is every option, in content coordinates (not scrolled). A short page scrolls `list`; it does not drop
/// a choice. A GM prompt carries up to eight answers.
pub struct MenuSplit {
    pub title: [f32; 4],
    pub list: [f32; 4],
    pub rows: Vec<[f32; 4]>,
    pub back: [f32; 4],
}

pub fn menu_split(body: [f32; 4], target: f32, gap: f32, options: usize) -> MenuSplit {
    let t = target.max(1.0);
    let back = [body[0], (body[1] + body[3] - t).max(body[1]), body[2], t.min(body[3]).max(1.0)];
    let title = [body[0], body[1], body[2], t.min(body[3]).max(1.0)];
    let list_y = title[1] + title[3] + gap;
    let list_h = (back[1] - gap - list_y).max(0.0);
    let list = [body[0], list_y, body[2], list_h];
    let mut rows = Vec::new();
    let mut y = list_y;
    for _ in 0..options {
        rows.push([body[0], y, body[2], (t - 1.0).max(1.0)]);
        y += t + gap;
    }
    MenuSplit { title, list, rows, back }
}

/// One drop in the pool. A `(slot, item, start)` that was not there last time is an item entering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolDrop {
    pub slot: u8,
    pub item: u16,
    pub start: u32,
}

/// Remembers which tab to restore, and which drops have already been seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootWatch {
    back: Option<u8>,
    /// An arrival happened while typing or a picker was open. Applied once that closes, if drops remain.
    held: bool,
    shown: Option<u8>,
    prev: [Option<PoolDrop>; 10],
}

impl LootWatch {
    pub const fn new() -> Self {
        Self { back: None, held: false, shown: None, prev: [None; 10] }
    }

    fn seen(&self, drop: &PoolDrop) -> bool {
        self.prev.iter().flatten().any(|p| p == drop)
    }

    fn remember(&mut self, pool: &[PoolDrop]) {
        self.prev = [None; 10];
        for (i, drop) in pool.iter().take(self.prev.len()).enumerate() {
            self.prev[i] = Some(*drop);
        }
    }
}

/// What to do with the companion's tab after one look at the pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootStep {
    pub tab: u8,
    /// A new drop was acted on. The rules sheet should close so the pool is what is showing.
    pub show_pool: bool,
}

/// `tab` is the page showing now. `blocked` is a chat line, the IME, or a picker or popup on another page.
/// A tab that is not the one this returned last time was picked by the player: an empty pool does not send them back.
/// The Treasure tab being off, or Open Treasure on new loot being off, changes nothing.
/// `waiting` is how many of `pool` this character can still lot or pass. `open_at` is the setting,
/// clamped to 1..=10. Treasure opens when a new drop arrives and at least that many are still waiting.
/// Fewer leaves the current tab alone. An empty pool still returns.
pub fn watch_loot(
    w: &mut LootWatch,
    tab: u8,
    treasure_on: bool,
    open_on_loot: bool,
    blocked: bool,
    pool: &[PoolDrop],
    waiting: usize,
    open_at: u8,
) -> LootStep {
    if w.shown.is_some_and(|shown| shown != tab) {
        w.back = None;
    }
    let entered = pool.iter().any(|drop| !w.seen(drop));
    w.remember(pool);
    let stay = LootStep { tab, show_pool: false };
    if !treasure_on || !open_on_loot {
        w.held = false;
        w.back = None;
        w.shown = Some(tab);
        return stay;
    }
    let open_at = usize::from(open_at.clamp(1, 10));
    if entered && waiting >= open_at {
        w.held = true;
    } else if waiting < open_at {
        w.held = false;
    }
    if pool.is_empty() {
        w.held = false;
        // Typing or a picker holds every switch, including the return. An empty pool while that is
        // still up does not open Treasure; it goes back once the line or the list closes.
        if blocked {
            w.shown = Some(tab);
            return stay;
        }
        if tab == TREASURE_TAB
            && let Some(back) = w.back.take().filter(|back| *back != TREASURE_TAB)
        {
            w.shown = Some(back);
            return LootStep { tab: back, show_pool: false };
        }
        w.shown = Some(tab);
        return stay;
    }
    if w.held && !blocked {
        w.held = false;
        if tab != TREASURE_TAB {
            w.back = Some(tab);
            w.shown = Some(TREASURE_TAB);
            return LootStep { tab: TREASURE_TAB, show_pool: true };
        }
        w.shown = Some(tab);
        return LootStep { tab, show_pool: true };
    }
    w.shown = Some(tab);
    stay
}

/// What a point on the compact target card does. The card is not a scrim: a point outside it is the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetHit {
    Open,
    Page,
}

/// Why the compact target card is hidden. The same covers as the loot card, plus the Party tab,
/// which already shows the target. A finger on the page does not hide it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetCover {
    pub beast: bool,
    pub help: bool,
    pub gear: bool,
    pub map_tools: bool,
    pub pins: bool,
    pub popup: bool,
    pub rules: bool,
    /// The More sheet.
    pub sheet: bool,
    pub chip: bool,
    /// The collapsed tab menu.
    pub collapsed: bool,
    pub server_menu: bool,
    /// The crossbar slot list, or the held-trigger overlay.
    pub cross: bool,
    /// The Keyboard tab, or the software keyboard.
    pub keyboard: bool,
    /// A text field, including Find.
    pub text: bool,
    /// The Party tab already draws the target.
    pub party: bool,
}

impl TargetCover {
    pub const fn clear() -> Self {
        Self {
            beast: false,
            help: false,
            gear: false,
            map_tools: false,
            pins: false,
            popup: false,
            rules: false,
            sheet: false,
            chip: false,
            collapsed: false,
            server_menu: false,
            cross: false,
            keyboard: false,
            text: false,
            party: false,
        }
    }

    pub fn hides(self) -> bool {
        self.beast
            || self.help
            || self.gear
            || self.map_tools
            || self.pins
            || self.popup
            || self.rules
            || self.sheet
            || self.chip
            || self.collapsed
            || self.server_menu
            || self.cross
            || self.keyboard
            || self.text
            || self.party
    }
}

/// One text row on the compact card. The health percent uses a row this tall.
pub const TARGET_ROW: f32 = 14.0;

/// The compact card. A strip across the body, just above the nav pill and above the loot card
/// when that is showing. On Chat and Treasure it sits directly above Find, Reply, and the lot
/// row: the list ends at the strip's top and that footer is drawn below the strip. A short page
/// uses one line so one row of the page still fits; if that row still will not fit, the strip
/// is hidden. On the map it also sits above the note band and clear of the zoom readout.
#[derive(Clone, Copy, Debug)]
pub struct TargetGeom {
    pub card: [f32; 4],
    pub title: [f32; 4],
    pub bar: [f32; 4],
    pub hp: [f32; 4],
    pub stats: [f32; 4],
    pub drops: [f32; 4],
    pub drop_h: f32,
    /// Drop lines that fit in `drops`. At least one, unless `one_line` or `hidden`.
    pub drop_n: u8,
    pub one_line: bool,
    /// No room for the strip and one row of the page. Nothing is drawn.
    pub hidden: bool,
}

pub fn target_card(
    layout: &ScreenLayout,
    pill: [f32; 4],
    loot: Option<[f32; 4]>,
    footer: Option<[f32; 4]>,
    head: Option<[f32; 4]>,
    map_page: bool,
) -> TargetGeom {
    let margin = (10.0 * nav_factor(layout)).max(4.0);
    let gap = layout.gap.max(4.0);
    let body = layout.body;
    let map = map_layout(layout);
    let (letters, numbers) = legend_gutters(map.map);
    let row = TARGET_ROW;
    let row_gap = 2.0_f32;
    let pad = 4.0_f32;
    // Title, health, stats, then one row per drop. A gap between every row.
    let full_h = |drops: u8| pad * 2.0 + row * (3.0 + f32::from(drops)) + row_gap * (2.0 + f32::from(drops));
    let one_h = pad * 2.0 + row;
    let mut floor = pill[1] - gap;
    if let Some(card) = loot {
        floor = floor.min(card[1] - gap);
    }
    let foot = footer.filter(|r| r[3] > 1.0 && r[2] > 1.0);
    if let Some(f) = foot {
        floor = floor.min(f[1] - gap);
    }
    // The note is a full-width band just above the pill. The strip sits on top of it.
    if map_page {
        let note_top = pill[1] - 2.0 - MAP_NOTE_H;
        floor = floor.min(note_top - gap);
    }
    let mut ceiling = (letters[1] + letters[3] + gap).max(body[1] + margin);
    if let Some(h) = head.filter(|r| r[3] > 1.0) {
        ceiling = ceiling.max(h[1] + h[3] + gap);
    }
    let avail = (floor - ceiling).max(0.0);
    // One row of the page stays above a footer. A pool row is a little taller than the touch
    // target; Chat's lines are shorter, so the same reserve still leaves several of them.
    // Pets has no footer. It passes the header, the chips and two rows as `head`, and the strip
    // drops to one line when the full card would cover that band. It is not drawn when one line
    // would leave fewer than those two rows.
    let keep = (layout.target * 1.15).max(28.0);
    let room = (avail - keep).max(0.0);
    let pets_band = head.filter(|r| r[3] > 1.0).is_some() && foot.is_none();
    if (foot.is_some() && room + 0.5 < one_h) || (pets_band && avail + 0.5 < one_h) {
        let empty = [0.0; 4];
        return TargetGeom {
            card: empty,
            title: empty,
            bar: empty,
            hp: empty,
            stats: empty,
            drops: empty,
            drop_h: row,
            drop_n: 0,
            one_line: false,
            hidden: true,
        };
    }
    // The full strip when one row still fits above the footer, or when the Pets band still holds
    // the full card. Otherwise one line.
    let one_line = (foot.is_some() && room + 0.5 < full_h(1)) || (pets_band && avail + 0.5 < full_h(1));
    let cap = if foot.is_some() { room } else { avail };
    let (want_drops, height) = if one_line {
        (0u8, one_h.min(cap.max(row)))
    } else {
        let mut n = 1u8;
        let mut h = full_h(1);
        while n < 4 && full_h(n + 1) <= cap {
            n += 1;
            h = full_h(n);
        }
        (n, h.min(cap.max(row)))
    };
    let mut top = floor - height;
    if top < ceiling {
        top = ceiling;
    }
    let height = (floor - top).max(2.0).min(height.max(2.0));
    let mut left = (body[0] + margin).max(numbers[0] + numbers[2]);
    let mut right = body[0] + body[2] - margin;
    let meets = |y: f32, h: f32, r: [f32; 4]| h > 0.0 && r[3] > 1.0 && r[2] > 1.0 && y < r[1] + r[3] && y + h > r[1];
    for obstacle in [map.tools, map.done] {
        if meets(top, height, obstacle) {
            right = right.min(obstacle[0] - gap);
        }
    }
    // The zoom readout is the bottom-left plate. Tools already take the right.
    if map_page && meets(top, height, map.level) {
        left = left.max(map.level[0] + map.level[2] + gap);
    }
    if right - left < GLYPH * 8.0 {
        right = (left + GLYPH * 8.0).min(body[0] + body[2] - margin);
    }
    let card = [left, top, (right - left).max(2.0), height.max(2.0)];
    let inner_x = card[0] + pad;
    let inner_w = (card[2] - pad * 2.0).max(2.0);
    let title_h = row.min((card[3] - pad).max(2.0));
    let title = [inner_x, card[1] + pad.min(card[3] * 0.25), inner_w, title_h];
    if one_line {
        let empty = [inner_x, title[1], inner_w, 2.0];
        return TargetGeom {
            card,
            title,
            bar: empty,
            hp: empty,
            stats: empty,
            drops: empty,
            drop_h: row,
            drop_n: 0,
            one_line: true,
            hidden: false,
        };
    }
    let mut y = title[1] + title[3] + row_gap;
    let pct_w = (inner_w * 0.28).clamp(36.0, 56.0);
    let bar_w = (inner_w - pct_w - 4.0).max(2.0);
    let bar_h = 6.0_f32;
    let bar = [inner_x, y + (row - bar_h) * 0.5, bar_w, bar_h];
    let hp = [inner_x + bar_w + 4.0, y, (inner_w - bar_w - 4.0).max(2.0), row];
    y += row + row_gap;
    let stats = [inner_x, y, inner_w, row];
    y += row + row_gap;
    let room = (card[1] + card[3] - pad - y).max(0.0);
    let mut drop_n = 0u8;
    let mut used = 0.0_f32;
    while drop_n < want_drops {
        let next = if drop_n == 0 { row } else { used + row_gap + row };
        if next <= room + 0.5 {
            drop_n += 1;
            used = next;
        } else {
            break;
        }
    }
    let drops = [inner_x, y, inner_w, used.max(2.0)];
    TargetGeom { card, title, bar, hp, stats, drops, drop_h: row, drop_n, one_line: false, hidden: false }
}

pub fn target_hit(p: [f32; 2], card: [f32; 4], page: [f32; 4]) -> Option<TargetHit> {
    if rect_has(p, card) {
        Some(TargetHit::Open)
    } else if rect_has(p, page) {
        Some(TargetHit::Page)
    } else {
        None
    }
}

/// Frame-stamp bits. Hidden is 0, so an idle hidden card does not repaint. Health is included.
pub fn target_bits(show: bool, id: u32, index: u16, hpp: u8, generation: u64) -> u64 {
    if !show {
        return 0;
    }
    let mut h = u64::from(id);
    h = h.wrapping_mul(0x100000001b3).wrapping_add(u64::from(index));
    h = h.wrapping_mul(0x100000001b3).wrapping_add(u64::from(hpp));
    h.wrapping_mul(0x100000001b3).wrapping_add(generation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_routing_closes_an_open_overlay_and_keeps_a_recent_touch_close() {
        let layers = [
            (BackLayers { menu: true, ..BackLayers::none() }, BackLayer::Menu),
            (BackLayers { sheet: true, ..BackLayers::none() }, BackLayer::Sheet),
            (BackLayers { card: true, ..BackLayers::none() }, BackLayer::Card),
            (BackLayers { beast: true, ..BackLayers::none() }, BackLayer::Beast),
            (BackLayers { picker: true, ..BackLayers::none() }, BackLayer::Picker),
            (BackLayers { pins: true, ..BackLayers::none() }, BackLayer::Pins),
            (BackLayers { maptools: true, ..BackLayers::none() }, BackLayer::MapTools),
            (BackLayers { rules: true, ..BackLayers::none() }, BackLayer::Rules),
            (BackLayers { popup: true, ..BackLayers::none() }, BackLayer::Popup),
            (BackLayers { chip: true, ..BackLayers::none() }, BackLayer::Chip),
            (BackLayers { collapsed: true, ..BackLayers::none() }, BackLayer::Collapsed),
            (BackLayers { cross: true, ..BackLayers::none() }, BackLayer::Cross),
        ];
        for (open, layer) in layers {
            assert_eq!(route_back(open, None), BackRoute::Close(layer), "{layer:?} consumes Back");
            assert_eq!(route_back(open, Some(0)), BackRoute::Close(layer), "an open layer wins over a recent close");
            let closed = open.close(layer);
            assert!(closed.top().is_none(), "{layer:?} is gone after the press");
        }
        let over = BackLayers { menu: true, sheet: true, ..BackLayers::none() };
        assert_eq!(route_back(over, None), BackRoute::Close(BackLayer::Menu));
        assert_eq!(over.close(BackLayer::Menu).top(), Some(BackLayer::Sheet), "the sheet waits under the menu");
        let rules = BackLayers { sheet: true, rules: true, ..BackLayers::none() };
        assert_eq!(rules.top(), Some(BackLayer::Sheet), "the More sheet is drawn over Loot Rules");
        let card = BackLayers { pins: true, popup: true, ..BackLayers::none() };
        assert_eq!(card.top(), Some(BackLayer::Pins), "the pins list is drawn over a map card");

        let clear = BackLayers::none();
        assert_eq!(route_back(clear, Some(0)), BackRoute::Swallow);
        assert_eq!(route_back(clear, Some(BACK_AFTER_TOUCH_MS - 1)), BackRoute::Swallow);
        assert_eq!(route_back(clear, Some(BACK_AFTER_TOUCH_MS)), BackRoute::Game);
        assert_eq!(route_back(clear, None), BackRoute::Game);
    }

    /// Thor landscape, a tall panel, and a short wide panel.
    fn screen_shapes() -> [([u32; 2], f32); 3] {
        [([1240, 1080], 2.0), ([1080, 1920], 2.0), ([800, 480], 2.0)]
    }

    fn holds(outer: [f32; 4], inner: [f32; 4]) -> bool {
        inner[0] >= outer[0] - 0.4
            && inner[1] >= outer[1] - 0.4
            && inner[0] + inner[2] <= outer[0] + outer[2] + 0.4
            && inner[1] + inner[3] <= outer[1] + outer[3] + 0.4
    }

    fn title_box(card: [f32; 4], plate: [f32; 4], label: &str, drop: f32) -> [f32; 4] {
        let x = card[0] + SHEET_RADIUS + 4.0;
        let y = plate[1] + (plate[3] - 16.0).max(0.0) * 0.5 + drop;
        [x, y, label_width(label), 16.0]
    }

    #[test]
    fn the_x_sits_inside_the_card_and_clear_of_the_title() {
        for (px, density) in screen_shapes() {
            let l = screen_layout(px, density);
            let tools = map_tools(&l);
            let x = sheet_x(tools.card, tools.close);
            assert!((x[2] - x[3]).abs() < 0.01, "square {x:?} {px:?}");
            assert!(holds(tools.card, x), "X inside the tools card {x:?} {px:?}");
            assert!(holds(tools.close, x), "X inside the close plate {x:?} {px:?}");
            assert!(x[2] + 0.4 >= tools.close[2].min(tools.close[3]), "X fills the plate {x:?}");
            assert!(!overlaps(x, title_box(tools.card, tools.close, "Map", 0.0)), "X covers Map {px:?}");

            let shown = Shown::all();
            let (ids, n) = sheet_ids(shown, &[], 0);
            let sheet = nav_sheet(&l, &ids, n);
            let sx = sheet_x(sheet.panel, sheet.close);
            assert!((sx[2] - sx[3]).abs() < 0.01, "square {sx:?}");
            assert!(holds(sheet.panel, sx) && holds(sheet.close, sx), "More X {sx:?} {px:?}");
            assert!(!overlaps(sx, title_box(sheet.panel, sheet.close, "All tabs", 4.0)), "X covers All tabs {px:?}");

            let card = help_frame(l.body, l.target, 8);
            let plate = help_close(card, l.target);
            let bh = l.target.min(card[3]).max(1.0);
            let side = bh.min((card[3] - 4.0).max(1.0)).min(card[2]).max(1.0);
            assert!((plate[2] - plate[3]).abs() < 0.01, "item close is square {plate:?}");
            assert!((plate[2] - side).abs() < 0.01, "item close is the 7 mm target {plate:?}");
            assert!(plate[2] + 0.01 >= bh * 0.85, "item close is at least the old plate {plate:?}");
            let hx = sheet_x(card, plate);
            assert!(holds(card, hx) && holds(plate, hx), "item X {hx:?} {px:?}");
            assert!((hx[0] - plate[0]).abs() < 0.4 && (hx[2] - plate[2]).abs() < 0.4, "X fills the plate {hx:?}");
            let name = [card[0] + 51.0, card[1] + 4.0, label_width("Bronze Sword"), 16.0];
            assert!(!overlaps(hx, name), "X covers the item name {hx:?} {name:?} {px:?}");
        }
    }

    fn inside_panel(r: [f32; 4], l: &ScreenLayout) -> bool {
        let (w, h) = (l.size[0] as f32, l.size[1] as f32);
        r[2] > 0.0 && r[3] > 0.0 && r[0] >= -0.6 && r[1] >= -0.6 && r[0] + r[2] <= w + 0.6 && r[1] + r[3] <= h + 0.6
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] - 0.4 && b[0] < a[0] + a[2] - 0.4 && a[1] < b[1] + b[3] - 0.4 && b[1] < a[1] + a[3] - 0.4
    }

    fn rect_meet(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
        let x0 = a[0].max(b[0]);
        let y0 = a[1].max(b[1]);
        let x1 = (a[0] + a[2]).min(b[0] + b[2]);
        let y1 = (a[1] + a[3]).min(b[1] + b[3]);
        (x1 - x0 > 0.5 && y1 - y0 > 0.5).then_some([x0, y0, x1 - x0, y1 - y0])
    }

    fn no_overlap(rects: &[[f32; 4]]) {
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                assert!(!overlaps(rects[i], rects[j]), "{:?} overlaps {:?}", rects[i], rects[j]);
            }
        }
    }

    fn big(r: [f32; 4], target: f32) -> bool {
        r[2] + 0.6 >= target && r[3] + 0.6 >= target
    }

    /// Scroll samples that bring every unscrolled rect fully into `clip` when the rect fits.
    fn scrolls(max: f32, step: f32) -> Vec<f32> {
        let mut out = vec![0.0];
        let step = step.max(1.0);
        let mut s = step;
        while s < max {
            out.push(s);
            s += step;
        }
        out.push(max);
        out
    }

    #[test]
    fn the_gm_tab_leaves_the_row_and_the_menu_when_it_is_off() {
        assert!(!bottom_tabs(false).contains(&GM_TAB));
        assert!(bottom_tabs(true).contains(&GM_TAB));
        assert_eq!(step_frame(CHAT_TAB, 1, false), 5);
        assert_eq!(step_frame(CHAT_TAB, -1, false), 4);
        assert_eq!(step_frame(GM_TAB, 1, false), 0);
        #[cfg(feature = "dev-tools")]
        assert_eq!(step_frame(GM_TAB, 1, true), CAMPS_TAB);
        assert!(bottom_tabs(false).contains(&TIME_TAB));
        #[cfg(not(feature = "dev-tools"))]
        {
            assert_eq!(step_frame(GM_TAB, 1, true), TIME_TAB);
            assert!(!bottom_tabs(true).contains(&CAMPS_TAB));
            assert!(!menu_ids(true).contains(&CAMPS_TAB));
            assert_eq!(
                step_shown(
                    GM_TAB,
                    1,
                    Shown {
                        gm: true,
                        time: false,
                        progress: false,
                        treasure: false,
                        bestiary: false,
                        pets: false,
                        blue: false,
                        fishing: false,
                    }
                ),
                CROSSBAR_TAB,
                "Crossbar stays in the row when the other bottom tabs are hidden"
            );
        }
        let off = Shown::with_gm(false);
        let (ids, n) = sheet_ids(off, &[], 0);
        assert!(ids[..n as usize].iter().all(|id| *id != GM_TAB));
        let (on, on_n) = sheet_ids(Shown::with_gm(true), &[], 0);
        assert!(on[..on_n as usize].contains(&GM_TAB));
        // GM is on. with_gm leaves Pets off, and Blue and Fishing are not drawn yet. A release build
        // also hides Camps.
        let hidden = usize::from(!cfg!(feature = "dev-tools")) + 3;
        assert_eq!(on_n as usize, TAB_COUNT as usize - hidden);
    }

    #[test]
    fn a_custom_menu_is_a_row_per_option_and_back() {
        let menu = menu_split([0.0, 0.0, 400.0, 600.0], 40.0, 4.0, 3);
        assert_eq!(menu.rows.len(), 3);
        assert!(menu.back[3] >= 40.0);
        assert!(menu.rows[0][1] >= menu.title[1] + menu.title[3]);
        // Eight answers on a short page: every row is still there, and the last one sits past the clip.
        let short = menu_split([0.0, 0.0, 400.0, 160.0], 40.0, 4.0, 8);
        assert_eq!(short.rows.len(), 8, "a short page scrolls the menu instead of dropping choices");
        let last = short.rows[7];
        assert!(last[1] + last[3] > short.list[1] + short.list[3]);
        let split = picker_split([0.0, 0.0, 400.0, 800.0], 40.0, 4.0, true);
        assert!(split.zone[3] >= 40.0);
        assert!(split.list[3] > 40.0);
        assert!(split.keys[3] > 40.0);
        assert!(split.fallback[0] > split.back[0]);
    }

    #[test]
    fn layouts_keep_a_7mm_target_and_fill_the_page() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                let touch = l.scale * l.target;
                let need = mm_to_px(7.0, density);
                assert!(touch + 0.6 >= need, "{px:?} d={density} touch={touch} need={need} {l:?}");
                assert!(l.body[2] + 0.6 >= l.size[0] as f32, "page fills the width {l:?}");
                assert!(l.body[0].abs() < 0.6 && l.body[1].abs() < 0.6, "page starts at the corner {l:?}");
                assert!((l.body[3] - l.size[1] as f32).abs() < 0.6, "page is the full height {l:?}");
                assert!(!l.menu, "no reserved tab row {l:?}");
                assert_eq!(l.portrait, px[1] > px[0]);
                if l.portrait {
                    assert!(!l.rails, "portrait has no side rail {px:?}");
                }
            }
        }
        let wide = screen_layout([1920, 1080], 2.5);
        assert!(!wide.menu && !wide.portrait && wide.rails, "{wide:?}");
        let tall = screen_layout([1080, 1920], 2.5);
        assert!(tall.portrait && !tall.rails && !tall.menu, "{tall:?}");
        let phone = screen_layout([800, 480], 3.0);
        assert!(!phone.menu, "a short panel still uses the floating bar {phone:?}");
        let full = Shown::all();
        let bare = Shown {
            gm: false,
            time: false,
            progress: false,
            treasure: false,
            bestiary: false,
            pets: false,
            blue: false,
            fishing: false,
        };
        let wide_page = screen_for([900, 1200], 2.0, full);
        let slim_page = screen_for([900, 1200], 2.0, bare);
        assert_eq!(wide_page.body, slim_page.body, "hiding tabs does not shrink the page");
        let (full_ids, full_n) = sheet_ids(full, &[], 0);
        let (bare_ids, bare_n) = sheet_ids(bare, &[], 0);
        assert!(full_n > bare_n);
        assert!(full_ids[..full_n as usize].contains(&GM_TAB));
        assert!(!bare_ids[..bare_n as usize].contains(&GM_TAB));
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                for zone in [false, true] {
                    let split = picker_split(l.body, l.target, l.gap, zone);
                    let mut parts = vec![split.list, split.back, split.fallback];
                    if split.zone[3] > 1.0 {
                        parts.push(split.zone);
                    }
                    if split.keys[3] > 1.0 {
                        parts.push(split.keys);
                    }
                    for r in &parts {
                        assert!(
                            r[0] >= l.body[0] - 0.6
                                && r[1] >= l.body[1] - 0.6
                                && r[0] + r[2] <= l.body[0] + l.body[2] + 0.6
                                && r[1] + r[3] <= l.body[1] + l.body[3] + 0.6,
                            "picker part {r:?} outside body {:?} {px:?} d={density} zone={zone}",
                            l.body
                        );
                    }
                    no_overlap(&parts);
                    let rows = if zone { 4.0 } else { 3.0 };
                    let gaps = if zone { 3.0 } else { 2.0 };
                    let need = l.target * rows + l.gap * gaps;
                    if l.body[3] + 0.5 >= need {
                        assert!(split.list[3] + 0.6 >= l.target, "list keeps a row {split:?} {px:?} d={density}");
                        assert!(split.keys[3] > 1.0, "keys stay on the page {split:?}");
                        assert!(split.back[3] + 0.6 >= l.target, "footer {split:?}");
                        assert!(split.back[1] + split.back[3] <= split.keys[1] + 0.6, "footer over keys");
                    }
                }
            }
        }
    }

    #[test]
    fn every_tab_stays_inside_and_targets_are_thumb_sized() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                let t = l.target;
                let bar = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0);
                assert!(inside_panel(bar.pill, &l), "bar {bar:?} {l:?}");
                let mut chrome = Vec::new();
                for (_, r) in bar.pins.iter().take(bar.pin_n as usize) {
                    assert!(inside_panel(*r, &l) && r[3] + 0.6 >= bar.pill[3], "pin {r:?}");
                    chrome.push(*r);
                }
                assert!(inside_panel(bar.more, &l) && inside_panel(bar.shrink, &l));
                chrome.push(bar.more);
                chrome.push(bar.shrink);
                no_overlap(&chrome);
                let shown = Shown::all();
                let (ids, n) = sheet_ids(shown, &[], 0);
                let sheet = nav_sheet(&l, &ids, n);
                let mut cells = Vec::new();
                for (_, r) in sheet.cells.iter().take(sheet.n as usize) {
                    assert!(inside_panel(*r, &l), "sheet cell {r:?}");
                    cells.push(*r);
                }
                cells.push(sheet.close);
                no_overlap(&cells);

                for tab in 0..TAB_COUNT {
                    let mut rects = Vec::new();
                    let mut web = None;
                    match tab {
                        0 => {
                            let m = map_layout(&l);
                            assert!((m.map[2] - l.body[2]).abs() < 0.6, "the map is the full width {m:?}");
                            // The tools button is a thumb target. The readout is text, so it stays short.
                            assert!(inside_panel(m.tools, &l), "tools {m:?}");
                            assert!(m.tools[1] + m.tools[3] <= bar.pill[1] + 0.6, "tools meets the bar");
                            if l.size[1] as f32 >= t * 6.0 {
                                assert!(m.tools[2] + 0.6 >= t && m.tools[3] + 0.6 >= t, "tools {m:?}");
                            }
                            rects.push(m.tools);
                            assert!(inside_panel(m.level, &l) && m.level[1] + m.level[3] <= bar.pill[1] + 0.6);
                            assert!(inside_panel(m.map, &l), "map picture outside {px:?}");
                            let sheet = map_tools(&l);
                            assert!(inside_panel(sheet.card, &l), "tools sheet {sheet:?}");
                            assert!(sheet.card[1] + sheet.card[3] <= bar.pill[1] + 0.6, "sheet meets the bar");
                        }
                        2 => {
                            let n = 6;
                            let max = party_max_scroll_pad(l.body, n, 0.0);
                            let step = party_step(l.body[2]);
                            for i in 0..n {
                                let align = (party_member_y(l.body, i, 0.0) - (l.body[1] + 18.0)).clamp(0.0, max);
                                let y = party_member_y(l.body, i, align);
                                let room = (l.body[1] + l.body[3] - y).min(step);
                                assert!(room > 8.0 || l.body[3] < 28.0, "party member {i} off the page {px:?}");
                                let shown = [l.body[0], y.max(l.body[1]), l.body[2], room.max(0.0)];
                                if shown[3] > 0.5 {
                                    assert!(inside_panel(shown, &l), "party row {shown:?}");
                                }
                            }
                        }
                        1 => {
                            let g = gear_layout(&l);
                            assert!(inside_panel(g.name, &l) && inside_panel(g.status, &l));
                            rects.push(g.name);
                            rects.push(g.status);
                            let mut seen = [false; 16];
                            for s in scrolls(g.max_scroll, t * 0.5) {
                                for (i, r) in g.visible(s) {
                                    assert!(big(r, t) && inside_panel(r, &l), "gear {r:?}");
                                    rects.push(r);
                                    seen[i] = true;
                                }
                                no_overlap(&rects);
                                // Keep the name and the status. The next scroll's slots must not be
                                // checked against the ones that have already left the page.
                                rects.truncate(2);
                            }
                            assert!(seen.iter().all(|on| *on), "gear slots reachable {px:?} d={density}");
                            continue;
                        }
                        3 => {
                            let items = items_layout(&l, 6);
                            for r in [items.count, items.gil, items.sort, items.pack] {
                                assert!(big(r, t) && inside_panel(r, &l), "items chrome {r:?}");
                                rects.push(r);
                            }
                            let mut seen = 0;
                            for s in scrolls(items.bag_max, t * 0.5) {
                                for (_, r) in items.visible_bags(s) {
                                    assert!(r[2] + 0.6 >= t && r[3] + 0.6 >= t && inside_panel(r, &l));
                                    seen += 1;
                                }
                            }
                            assert!(seen >= 6, "bags reachable {px:?}");
                            assert!(inside_panel(items.list, &l));
                            rects.push(items.list);
                        }
                        4 => {
                            let k = keys_layout(&l, l.body, false, false, 2);
                            assert!(inside_panel(k.preview, &l), "preview");
                            rects.push(k.preview);
                            // Preview, channel row, five key rows and a chip row, plus the gaps between them.
                            // A portrait panel can be tall enough and still too narrow for ten target-wide keys.
                            let fits_h = l.body[3] + 0.6 >= t * 8.0 + l.gap * 7.0;
                            let fits_w = l.body[2] + 0.6 >= t * 10.0 + l.gap * 9.0;
                            if fits_w {
                                assert!(k.key + 0.6 >= t, "key size {}", k.key);
                            }
                            assert!(k.max_scroll < 0.6, "keyboard scrolls {px:?} d={density}");
                            let shown = k.visible(0.0);
                            assert_eq!(shown.len(), k.keys.len(), "every key on screen {px:?} d={density}");
                            let mut at = rects.clone();
                            for (_, hit) in &shown {
                                if fits_h && fits_w {
                                    assert!(big(*hit, t), "key {hit:?} clip {:?}", k.clip);
                                } else if fits_h {
                                    assert!(hit[3] + 0.6 >= t, "key height {hit:?}");
                                }
                                assert!(inside_panel(*hit, &l), "key {hit:?}");
                                at.push(*hit);
                            }
                            for (_, r) in k.visible_channels(0.0) {
                                if fits_h && fits_w {
                                    assert!(big(r, t), "channel {r:?}");
                                }
                                assert!(inside_panel(r, &l), "channel {r:?}");
                                at.push(r);
                            }
                            for (_, r) in k.visible_chips(0.0) {
                                if fits_h && fits_w {
                                    assert!(r[2] + 0.6 >= t && r[3] + 0.6 >= t, "chip {r:?}");
                                }
                                assert!(inside_panel(r, &l), "chip {r:?}");
                                at.push(r);
                            }
                            no_overlap(&at);
                            if px == [1240, 1080] && density <= 2.5 {
                                assert!(k.stagger, "Thor panel should stagger keys at density {density}");
                            }
                            continue;
                        }
                        5 => {
                            let w = wiki_layout(&l, 3, false, false);
                            for r in [w.search, w.back, w.forward, w.home, w.go] {
                                assert!(big(r, t) && inside_panel(r, &l), "wiki {r:?}");
                                rects.push(r);
                            }
                            assert!(inside_panel(w.web, &l), "web");
                            web = Some(w.web);
                            let typing = wiki_layout(&l, 3, true, false);
                            let band = typing.keys.expect("search keyboard");
                            let region = typing.web[3] + band[3];
                            assert!(
                                (band[3] - search_keyboard_h(region, t)).abs() < 0.6,
                                "keyboard height band {} region {region}",
                                band[3]
                            );
                            assert!(inside_panel(band, &l), "keys {band:?}");
                            if typing.web[3] > 0.5 {
                                assert!(inside_panel(typing.web, &l), "web {:?}", typing.web);
                            }
                            assert!(!overlaps(typing.web, band), "web covers keys");
                            for bar in [l.top, l.bottom] {
                                if bar[3] > 1.0 {
                                    assert!(!overlaps(w.web, bar), "web covers a bar");
                                    assert!(!overlaps(typing.web, bar), "web covers a bar while searching");
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some(web) = web {
                        for r in &rects {
                            assert!(!overlaps(web, *r), "web covers {r:?}");
                        }
                    }
                    no_overlap(&rects);
                }
                let card = help_frame(l.body, t, 12);
                assert!(inside_panel(card, &l), "item card {card:?} body {:?}", l.body);
                assert!(!overlaps(card, l.top), "item card covers the top bar");
                if l.bottom[3] > 1.0 {
                    assert!(!overlaps(card, l.bottom), "item card covers the bottom bar");
                }
                let close = help_close(card, t);
                assert!(inside_panel(close, &l), "close {close:?}");
                let bh = t.min(card[3]).max(1.0);
                let bw = bh.min(card[2]);
                let page = [card[0] + 4.0, (card[1] + card[3] - bh).max(card[1]), bw, close[3]];
                assert!(inside_panel(page, &l), "page button {page:?}");
            }
        }
    }

    /// The decoder's Z is 1.5 keys right of Q because Shift is a key and a half. A drawn Z that maps
    /// somewhere else is read as X.
    #[test]
    fn drawn_letters_match_the_swipe_centres() {
        let l = screen_layout([1240, 1080], 2.0);
        for search in [false, true] {
            let k = keys_layout(&l, l.body, search, false, 0);
            let center = |ch: char| {
                k.keys
                    .iter()
                    .find(|(id, _)| *id == KeyId::Char(ch))
                    .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5])
                    .unwrap_or_else(|| panic!("missing {ch} search {search}"))
            };
            let q = center('q');
            let p = center('p');
            let a = center('a');
            for ch in ['q', 'a', 'p', 'z', 'n', 'm'] {
                let got = crate::client::swipe::from_layout(&[center(ch)], q, p, a)[0];
                let ideal = crate::client::swipe::letter_center(ch).unwrap();
                assert!((got[0] - ideal[0]).abs() < 0.08, "{ch} x {} vs {} search {search}", got[0], ideal[0]);
                assert!((got[1] - ideal[1]).abs() < 0.08, "{ch} y {} vs {} search {search}", got[1], ideal[1]);
            }
        }
    }

    /// Space and Enter stay on the page. A panel that cannot hold five target-tall rows shrinks them
    /// and is named in the assertion rather than scrolling the bottom row away.
    #[test]
    fn space_and_enter_are_on_screen() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                let t = l.target;
                for sym in [false, true] {
                    let k = keys_layout(&l, l.body, false, sym, 2);
                    let find = |id: KeyId| k.keys.iter().find(|(k, _)| *k == id).map(|(_, r)| *r);
                    let space = find(KeyId::Space).unwrap_or_else(|| panic!("no space {px:?} d={density} sym {sym}"));
                    let enter = find(KeyId::Enter).unwrap_or_else(|| panic!("no enter {px:?} d={density} sym {sym}"));
                    let letter = k
                        .keys
                        .iter()
                        .find(|(id, _)| matches!(id, KeyId::Char('a') | KeyId::Char('!')))
                        .map(|(_, r)| *r)
                        .unwrap_or(space);
                    assert!(
                        inside_panel(space, &l) && fully_inside(space, k.clip),
                        "space {space:?} {px:?} d={density}"
                    );
                    assert!(
                        inside_panel(enter, &l) && fully_inside(enter, k.clip),
                        "enter {enter:?} {px:?} d={density}"
                    );
                    assert!(space[2] + 0.4 >= letter[2] * 4.0, "space width {space:?} letter {letter:?}");
                    assert!(enter[2] + 0.4 >= letter[2] * 1.8, "enter width {enter:?} letter {letter:?}");
                    if !sym {
                        let shift = find(KeyId::Shift).expect("shift");
                        let back = find(KeyId::Back).expect("back");
                        assert!(shift[2] > letter[2] + 0.4 && back[2] > letter[2] + 0.4, "shift/back");
                    }
                    // Five key rows at the touch target, under a preview, a channel row and a chip row.
                    let holds_h = l.body[3] + 0.6 >= t * 8.0 + l.gap * 7.0;
                    let holds_w = l.body[2] + 0.6 >= t * 10.0 + l.gap * 9.0;
                    if holds_h {
                        assert!(space[3] + 0.6 >= t, "space under 7 mm tall {space:?} {px:?} d={density}");
                        assert!(enter[3] + 0.6 >= t, "enter under 7 mm tall {enter:?} {px:?} d={density}");
                    }
                    if holds_w {
                        assert!(
                            space[2] + 0.6 >= t && enter[2] + 0.6 >= t,
                            "space/enter under 7 mm wide {px:?} d={density}"
                        );
                    }
                    let mut rects: Vec<[f32; 4]> = k.visible(0.0).into_iter().map(|(_, r)| r).collect();
                    rects.extend(k.visible_channels(0.0).into_iter().map(|(_, r)| r));
                    rects.extend(k.visible_chips(0.0).into_iter().map(|(_, r)| r));
                    no_overlap(&rects);
                    // Chips in one row share one gap.
                    let mut rows: Vec<(i32, [f32; 4])> =
                        k.channels.iter().copied().map(|r| ((r[1] * 2.0).round() as i32, r)).collect();
                    rows.sort_by(|a, b| {
                        a.0.cmp(&b.0).then(a.1[0].partial_cmp(&b.1[0]).unwrap_or(std::cmp::Ordering::Equal))
                    });
                    let mut i = 0;
                    while i < rows.len() {
                        let y = rows[i].0;
                        let mut j = i;
                        while j < rows.len() && rows[j].0 == y {
                            j += 1;
                        }
                        if j - i >= 3 {
                            let gap = |a: [f32; 4], b: [f32; 4]| b[0] - (a[0] + a[2]);
                            let g0 = gap(rows[i].1, rows[i + 1].1);
                            for n in i + 1..j - 1 {
                                let g1 = gap(rows[n].1, rows[n + 1].1);
                                assert!((g0 - g1).abs() < 0.6, "channel gaps {g0} {g1} {px:?} d={density}");
                                assert!(g0 > 1.0, "channel chips meet {px:?}");
                            }
                        }
                        i = j;
                    }
                }
            }
        }
    }

    #[test]
    fn bags_match_usable_size_rules() {
        let mut sizes = [0u8; 18];
        let ids =
            |s: &[u8], lease, floors| -> Vec<u8> { open_bags(s, lease, floors).iter().map(|b| b.container).collect() };
        let base = ids(&sizes, false, false);
        // Inventory, safe, storage, case and wardrobe 1 are not locked by size. Container 3 is not listed.
        for c in [0, 1, 2, 7, 8] {
            assert!(base.contains(&c), "{c} in {base:?}");
        }
        assert!(!base.contains(&3));
        assert!(!base.contains(&4));
        assert!(!base.contains(&5));
        assert!(!base.contains(&6));
        assert!(!base.contains(&9));
        assert!(base.iter().all(|c| !(10..=16).contains(c)));
        sizes[6] = 1;
        assert!(ids(&sizes, false, false).contains(&6));
        sizes[10] = 1;
        assert!(ids(&sizes, false, false).contains(&10));
        sizes[8] = 0;
        assert!(ids(&sizes, false, false).contains(&8));
        sizes[7] = 0;
        assert!(ids(&sizes, false, false).contains(&7));
        sizes[5] = 10;
        assert!(!ids(&sizes, true, true).contains(&5));
        sizes[5] = 0x1e;
        assert!(ids(&sizes, true, true).contains(&5));
        assert!(ids(&sizes, true, false).contains(&4));
        assert!(!ids(&sizes, false, false).contains(&4));
        assert!(!ids(&sizes, true, false).contains(&9));
        assert!(ids(&sizes, true, true).contains(&9));
    }

    #[test]
    fn chips_are_slash_commands_not_chat() {
        assert_eq!(command_chip("  /ma Cure <t>  ").as_deref(), Some("/ma Cure <t>"));
        assert_eq!(command_chip("/check").as_deref(), Some("/check"));
        assert!(command_chip("/say hello").is_none());
        assert!(command_chip("/tell Maat hi").is_none());
        assert!(command_chip("hello").is_none());
        // A command, one short word, and one target token. Chat, tells, and /echo text are not.
        assert_eq!(command_chip("/sea all").as_deref(), Some("/sea all"));
        assert_eq!(command_chip("/pcmd leave").as_deref(), Some("/pcmd leave"));
        assert_eq!(command_chip("/ma Cure <t>").as_deref(), Some("/ma Cure <t>"));
        assert!(command_chip("/t Bob hello there").is_none());
        assert!(command_chip("/echo some long text").is_none());
        assert!(command_chip("/em laughs").is_none(), "emote chat is not a chip");
        assert!(command_chip("/emote hi").is_none(), "emote chat is not a chip");
        assert!(command_chip("/em").is_none());
        assert!(command_chip("hello there").is_none());
        assert!(command_chip("/ma Cure II <t>").is_none(), "two argument words");
        assert!(command_chip(&format!("/check {}", "x".repeat(30))).is_none(), "over 24 characters");
        for c in QUICK_DEFAULTS {
            assert_eq!(command_chip(c).as_deref(), Some(*c), "{c}");
        }
        assert!(!QUICK_DEFAULTS.contains(&"/shutdown"));
        assert!(QUICK_DEFAULTS.iter().all(|c| !c.contains("jobchange") && !c.contains("lootpass")));
    }

    #[test]
    fn a_chip_lift_sends_and_a_still_hold_opens_the_row() {
        assert_eq!(chip_gesture(0, false, false), ChipGesture::Send);
        assert_eq!(chip_gesture(CHIP_HOLD_MS - 1, false, false), ChipGesture::Send);
        assert_eq!(chip_gesture(CHIP_HOLD_MS, false, false), ChipGesture::Menu);
        assert_eq!(chip_gesture(CHIP_HOLD_MS + 200, false, false), ChipGesture::Menu);
        // A finger that moved at all during the hold never opens the row, and a scroll does not either.
        assert_eq!(chip_gesture(CHIP_HOLD_MS, true, false), ChipGesture::Ignore);
        assert_eq!(chip_gesture(900, false, true), ChipGesture::Ignore);
        let wide = [0.0, 0.0, 400.0, 400.0];
        let rects = chip_action_rects([0.0, 0.0, 80.0, 40.0], 3, wide);
        assert_eq!(rects.len(), 3);
        assert!(rects[0][1] >= 40.0, "the row sits under the chip");
        // A chip in the corner used to grow the buttons off the companion.
        let bounds = [0.0, 0.0, 200.0, 80.0];
        let corner = chip_action_rects([160.0, 40.0, 36.0, 36.0], 3, bounds);
        assert_eq!(corner.len(), 3);
        for r in &corner {
            assert!(r[0] >= bounds[0] - 0.1 && r[1] >= bounds[1] - 0.1, "inside {r:?}");
            assert!(r[0] + r[2] <= bounds[0] + bounds[2] + 0.1, "right edge {r:?}");
            assert!(r[1] + r[3] <= bounds[1] + bounds[3] + 0.1, "bottom edge {r:?}");
        }
    }

    #[test]
    fn saved_recents_that_are_not_commands_are_dropped() {
        let saved = [
            "/sea all",
            "/t Bob hello there",
            "hello",
            "/echo some long text",
            "/pcmd leave",
            "/ma Cure <t>",
            "/sea all",
        ]
        .map(str::to_string);
        assert_eq!(
            load_recents(&saved),
            vec!["/sea all".to_string(), "/pcmd leave".to_string(), "/ma Cure <t>".to_string()]
        );
    }

    #[test]
    fn default_pins_seed_once() {
        let defaults = QUICK_DEFAULTS.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        let (pins, ready) = seed_pins(&[], false, false);
        assert!(ready);
        assert_eq!(pins, defaults);
        let (again, ready) = seed_pins(&[], true, true);
        assert!(ready && again.is_empty(), "unpinning the last one does not bring the defaults back");
        // Empty and not ready, even when the file already had the keys written as [].
        let (empty, ready) = seed_pins(&[], false, true);
        assert!(ready && empty == defaults, "an empty row that was never marked ready gets the defaults");
        let custom = vec!["/wave".to_string(), "/check".to_string()];
        let (kept, ready) = seed_pins(&custom, false, true);
        assert!(ready);
        assert_eq!(&kept[..2], custom.as_slice(), "saved pins stay in front");
        assert_eq!(kept.iter().filter(|s| s.as_str() == "/check").count(), 1, "a saved default is not copied");
        assert!(kept.iter().any(|s| s == "/sea all") && kept.iter().any(|s| s == "/logout"));
        let (locked, ready) = seed_pins(&custom, true, true);
        assert!(ready && locked == custom, "once the owner has the new row, it is left alone");
        // A full saved row stays. Defaults fill only the slots the saved pins leave.
        let full: Vec<String> = (0..16).map(|i| format!("/c{i}")).collect();
        let (merged, ready) = seed_pins(&full, false, true);
        assert!(ready && merged == full, "a saved pin is not dropped to make room for a default");
        let four: Vec<String> = (0..4).map(|i| format!("/c{i}")).collect();
        let (merged, _) = seed_pins(&four, false, true);
        assert_eq!(merged.len(), 16);
        assert_eq!(&merged[..4], four.as_slice(), "saved pins stay in front of the defaults");
        assert_eq!(merged[4], "/sea all");
    }

    #[test]
    fn chip_hold_slop_is_eight_dp() {
        assert!((chip_slop_px(1.0) - 8.0).abs() < 0.01);
        assert!((chip_slop_px(2.5) - 20.0).abs() < 0.01);
        assert!((chip_slop_px(0.0) - 8.0).abs() < 0.01, "a bad density still has a real slop");
    }

    /// Narrow and short panels: the search keyboard, gear stats, the external-site line, and party rows.
    #[test]
    fn small_panel_layouts_hold() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                let t = l.target;

                for sym in [false, true] {
                    let typing = wiki_layout(&l, 3, true, false);
                    let band = typing.keys.expect("search keyboard");
                    assert!(band[3] + 0.6 >= (t * 2.0).min(l.body[3]), "search band {band:?} {px:?} d={density}");
                    assert!(inside_panel(band, &l), "search band outside {band:?}");
                    if typing.web[3] > 0.5 {
                        assert!(inside_panel(typing.web, &l) && !overlaps(typing.web, band), "web covers keys");
                    }
                    for bar in [l.top, l.bottom] {
                        if bar[3] > 1.0 {
                            assert!(!overlaps(band, bar), "keys cover a bar");
                        }
                    }
                    let k = keys_layout(&l, band, true, sym, 0);
                    assert!(k.preview[3] + 0.6 >= t.min(band[3]), "preview");
                    assert!(k.clip[3] + 0.6 >= t || band[3] + 0.6 < t * 2.0, "key clip {:?}", k.clip);
                    assert!(!k.keys.is_empty(), "no search keys {px:?} d={density} sym {sym}");
                    for (n, (_, home)) in k.keys.iter().enumerate() {
                        let top = (home[1] - k.clip[1]).clamp(0.0, k.max_scroll);
                        let bot = (home[1] + home[3] - (k.clip[1] + k.clip[3])).clamp(0.0, k.max_scroll);
                        let mut hit = None;
                        for s in [top, bot] {
                            if let Some((_, r)) = k
                                .visible(s)
                                .into_iter()
                                .find(|(_, r)| (r[0] - home[0]).abs() < 0.2 && (r[2] - home[2]).abs() < 0.2)
                            {
                                hit = Some(r);
                                break;
                            }
                        }
                        let Some(hit) = hit else {
                            panic!("search key {n} unreachable {home:?} clip {:?} {px:?} d={density}", k.clip);
                        };
                        assert!(big(hit, t), "search key {hit:?} under a target ({t}) {px:?} d={density}");
                        assert!(inside_panel(hit, &l));
                    }
                }

                let warned = wiki_layout(&l, 3, false, true);
                let banner = warned.banner.expect("external label");
                assert!(inside_panel(banner, &l), "banner {banner:?}");
                assert!(!overlaps(banner, warned.web), "banner sits in the WebView {banner:?} web {:?}", warned.web);
                if let Some(keys) = warned.keys {
                    assert!(!overlaps(banner, keys), "banner under the keys");
                }
                let warned_search = wiki_layout(&l, 0, true, true);
                if let Some(banner) = warned_search.banner {
                    assert!(inside_panel(banner, &l));
                    if warned_search.web[3] > 0.5 {
                        assert!(!overlaps(banner, warned_search.web), "search banner in the WebView");
                    }
                }

                let g = gear_layout(&l);
                let st = status_layout(g.status, g.stat_cols);
                assert_eq!(st.lines.len(), status_rows(g.stat_cols));
                assert!(st.lines.len() >= 14, "status rows");
                for (i, line) in st.lines.iter().enumerate() {
                    let scroll = (line[1] - st.clip[1]).clamp(0.0, st.max_scroll);
                    let shown = [line[0], line[1] - scroll, line[2], line[3]];
                    assert!(
                        super::fully_inside(shown, st.clip),
                        "stat row {i} unreachable {px:?} d={density} status {:?} line {line:?}",
                        g.status
                    );
                }
                // 1240x1080 at 2.0 and 2.5 holds every line at once (the Thor panel in the review).
                if px == [1240, 1080] && density <= 2.51 {
                    assert!(
                        st.max_scroll < 0.5,
                        "Thor clips stats d={density} status {:?} content {}",
                        g.status,
                        status_content_h(g.stat_cols)
                    );
                    for line in &st.lines {
                        assert!(super::fully_inside(*line, g.status), "Thor line {line:?} status {:?}", g.status);
                    }
                }
                let stacked = g.status[1] > g.clip[1] + 1.0;
                if stacked && l.body[3] > t + STATUS_LINE {
                    assert!(
                        g.status[3] > STATUS_LINE + 0.5,
                        "stacked status is only the name {:?} {px:?} d={density}",
                        g.status
                    );
                }

                let header = [l.body[0], l.body[1], l.body[2], 18.0];
                let rows = party_rows_clip(l.body);
                assert!((rows[1] - (l.body[1] + 18.0)).abs() < 0.1, "rows start under Target");
                assert!((rows[1] + rows[3] - (l.body[1] + l.body[3])).abs() < 0.6, "rows end at the page");
                assert!(!overlaps(header, rows), "member clip covers Target {header:?} {rows:?}");
                let step = party_step(l.body[2]);
                // A row whose top is still in the header used to be drawn: y+step was past the old skip.
                let crossing = [l.body[0], l.body[1] + 10.0, l.body[2], step];
                assert!(crossing[1] + crossing[3] >= l.body[1] + 17.0, "the old skip would have drawn this row");
                if let Some(vis) = rect_meet(crossing, rows) {
                    assert!(!overlaps(vis, header), "scrolled member covers Target {vis:?}");
                }
            }
        }
    }

    #[test]
    fn wiki_urls() {
        assert_eq!(wiki_url("The Usual"), "https://www.bg-wiki.com/ffxi/The_Usual");
        assert_eq!(wiki_url("+The Usual"), "https://www.bg-wiki.com/ffxi/The_Usual");
        assert!(wiki_url("What?").contains("search=What%3F"));
        assert!(search_url("mandy").ends_with("search=mandy"));
    }

    #[test]
    fn nearest_label_wins_a_collision() {
        // Two dots on top of each other. The nearer one (dist 1) takes the spot on the right;
        // the farther one still fits underneath.
        let dots = [(10.0, 10.0, 5.0, 40.0), (10.0, 10.0, 1.0, 40.0)];
        let at = place_labels(&dots, 12.0);
        assert_eq!(at[1], Some((22.0, -2.0)));
        assert!(at[0].is_some());
        assert_ne!(at[0], at[1]);
    }

    #[test]
    fn a_label_left_of_the_dot_clears_the_arrow() {
        // The two spots on the right are taken. The third sits left of the dot, clear of the arrow.
        let w = 40.0;
        let h = 12.0;
        let dots = [(0.0, 0.0, 1.0, w), (0.0, 0.0, 2.0, w), (0.0, 0.0, 3.0, w)];
        let at = place_labels(&dots, h);
        assert_eq!(at[0], Some((12.0, -h)));
        assert_eq!(at[1], Some((12.0, 2.0)));
        assert_eq!(at[2], Some((-w - 12.0, -h)));
        let (x, y) = at[2].unwrap();
        let label = [x, y, w, h];
        let arrow = [-10.0, -10.0, 20.0, 20.0];
        let overlap = label[0] < arrow[0] + arrow[2]
            && arrow[0] < label[0] + label[2]
            && label[1] < arrow[1] + arrow[3]
            && arrow[1] < label[1] + label[3];
        assert!(!overlap, "label {label:?} sits on the player arrow {arrow:?}");
    }

    #[test]
    fn chip_rows_do_not_cover_the_label_above() {
        let h = crate::client::thor_map::NM_ROW;
        let w = 40.0;
        let dots = [(0.0, 0.0, 1.0, w), (0.0, 0.0, 2.0, w), (0.0, 0.0, 3.0, w), (0.0, 0.0, 4.0, w)];
        let at = place_labels(&dots, h);
        let boxes: Vec<[f32; 4]> = at.iter().flatten().map(|(x, y)| [*x, *y, w, h]).collect();
        assert_eq!(boxes.len(), 4, "each name finds a row");
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                let hit = a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
                assert!(!hit, "{a:?} covers {b:?}");
            }
        }
    }

    fn label_boxes(dots: &[(f32, f32, f32, f32)], at: &[Option<(f32, f32)>], h: f32) -> Vec<[f32; 4]> {
        dots.iter().zip(at).filter_map(|(d, p)| p.map(|(x, y)| [x, y, d.3.max(8.0), h])).collect()
    }

    fn labels_clear(boxes: &[[f32; 4]]) {
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                assert!(!rects_overlap(boxes[i], boxes[j]), "{:?} covers {:?}", boxes[i], boxes[j]);
            }
        }
    }

    #[test]
    fn three_dots_four_px_apart_do_not_stack() {
        let h = crate::client::thor_map::NM_ROW;
        let w = 96.0;
        let y = 180.0;
        // The Jugner case: three kind names a few pixels apart, long enough to cover each other.
        let dots = [(200.0, y, 1.0, w), (204.0, y, 2.0, w), (208.0, y, 3.0, w)];
        let bounds = [0.0, 0.0, 800.0, 500.0];
        let mut occupied = Vec::new();
        let at = place_labels_into(&dots, h, &mut occupied, bounds, Some(KIND_LABEL_HOME));
        let boxes = label_boxes(&dots, &at, h);
        assert!(at[0].is_some(), "the nearest name has room");
        let (hx, hy) = KIND_LABEL_HOME;
        assert_eq!(at[0], Some((dots[0].0 + hx, dots[0].1 + hy)), "the nearest keeps the old offset");
        labels_clear(&boxes);
    }

    #[test]
    fn an_nm_label_beats_a_nearer_kind() {
        let h = crate::client::thor_map::NM_ROW;
        let w = 70.0;
        let nm = [(80.0, 80.0, 50.0, w)];
        let kind = [(80.0, 80.0, 1.0, w)];
        let bounds = [0.0, 0.0, 500.0, 400.0];
        let mut occupied = Vec::new();
        let nm_at = place_labels_into(&nm, h, &mut occupied, bounds, None);
        let kind_at = place_labels_into(&kind, h, &mut occupied, bounds, Some(KIND_LABEL_HOME));
        assert_eq!(nm_at[0], Some((92.0, 80.0 - h)));
        assert_ne!(kind_at[0], nm_at[0]);
        let mut boxes = label_boxes(&nm, &nm_at, h);
        boxes.extend(label_boxes(&kind, &kind_at, h));
        labels_clear(&boxes);
    }

    #[test]
    fn a_spot_on_a_control_is_not_used() {
        let h = crate::client::thor_map::NM_ROW;
        let w = 40.0;
        let (x, y) = (100.0, 80.0);
        let (hx, hy) = KIND_LABEL_HOME;
        let home = [x + hx, y + hy, w, h];
        let dots = [(x, y, 1.0, w)];
        let bounds = [0.0, 0.0, 500.0, 400.0];
        let mut occupied = vec![home];
        let at = place_labels_into(&dots, h, &mut occupied, bounds, Some(KIND_LABEL_HOME));
        assert_ne!(at[0], Some((home[0], home[1])), "the control's box is not a label spot");
        let Some((lx, ly)) = at[0] else { panic!("another spot is free") };
        let used = [lx, ly, w, h];
        assert!(!rects_overlap(used, home), "placed {used:?} still meets the control {home:?}");
        assert!(rect_inside(used, bounds));
    }

    #[test]
    fn a_lone_label_keeps_todays_spot() {
        let h = crate::client::thor_map::NM_ROW;
        let dots = [(120.0, 90.0, 4.0, 36.0)];
        let bounds = [-40.0, -40.0, 500.0, 400.0];
        // A control far from the dot must not push the label off its first spot.
        let mut occupied = vec![[0.0, 0.0, 16.0, 16.0]];
        let kind = place_labels_into(&dots, h, &mut occupied, bounds, Some(KIND_LABEL_HOME));
        let (hx, hy) = KIND_LABEL_HOME;
        assert_eq!(kind[0], Some((120.0 + hx, 90.0 + hy)));
        let nm = place_labels(&dots, h);
        let mut occ = Vec::new();
        let seated = place_labels_into(&dots, h, &mut occ, bounds, None);
        assert_eq!(seated[0], nm[0]);
        assert_eq!(nm[0], Some((132.0, 90.0 - h)));
    }

    #[test]
    fn a_label_outside_the_map_is_not_used() {
        let h = crate::client::thor_map::NM_ROW;
        let w = 40.0;
        // First spots run off the right. The left spot is on the map.
        let dots = [(100.0, 100.0, 1.0, w)];
        let bounds = [0.0, 0.0, 140.0, 250.0];
        let mut occupied = Vec::new();
        let at = place_labels_into(&dots, h, &mut occupied, bounds, None);
        assert_eq!(at[0], Some((100.0 - w - 12.0, 100.0 - h)));
        assert!(rect_inside([at[0].unwrap().0, at[0].unwrap().1, w, h], bounds));
        // Nothing fits: the label is dropped.
        let tight = [(2.0, 2.0, 1.0, 80.0)];
        let mut occupied = vec![[0.0, 0.0, 1.0, 1.0]];
        let dropped = place_labels_into(&tight, h, &mut occupied, [0.0, 0.0, 30.0, 30.0], None);
        assert_eq!(dropped[0], None);
        assert_eq!(occupied.len(), 1, "a drop does not take a box");
    }

    #[test]
    fn map_label_blocks_are_the_tools_button_the_readout_and_the_bar() {
        let layout = screen_layout([1240, 1080], 2.0);
        let map = map_layout(&layout);
        let bar = [10.0, 400.0, 200.0, 48.0];
        let blocks = map_label_blocks(&map, bar);
        let (top, left) = legend_gutters(map.map);
        assert!(blocks.contains(&top) && blocks.contains(&left));
        assert!(blocks.contains(&map.tools));
        assert!(blocks.contains(&map.level));
        assert!(blocks.contains(&bar));
        assert!(!blocks.contains(&map.map));
        assert!(!blocks.contains(&map.done), "the drawing plate is only reserved while it is drawn");
    }

    #[test]
    fn map_labels_no_longer_avoid_the_old_control_corner() {
        let l = screen_layout([1240, 1080], 2.0);
        let m = map_layout(&l);
        let bar = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0).pill;
        let blocks = map_label_blocks(&m, bar);
        let margin = l.gap.max(2.0).max(4.0);
        // Where − / + and the filters used to sit: just under the letter row, just right of the numbers.
        let old = [l.body[0] + margin + LEGEND_COL_W + 2.0, l.body[1] + margin + LEGEND_ROW_H + 2.0, 24.0, 12.0];
        assert!(blocks.iter().all(|b| !strict_overlap(*b, old)), "the old corner is still reserved {old:?}");
        let h = 12.0;
        let dot = (old[0] - 12.0, old[1] + h, 1.0, old[2]);
        let mut occupied = blocks;
        let at = place_labels_into(&[dot], h, &mut occupied, m.map, None);
        assert_eq!(at[0], Some((old[0], old[1])), "a name can sit where the controls were");
    }

    fn strict_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    fn map_plates(m: &MapLayout) -> [[f32; 4]; 3] {
        [m.tools, m.done, m.level]
    }

    fn sheet_controls(s: &MapTools) -> Vec<[f32; 4]> {
        let mut v = vec![s.close, s.zoom[0], s.zoom[1], s.scan, s.names, s.pins, s.draw, s.clear];
        v.extend_from_slice(&s.filters);
        v
    }

    #[test]
    fn tools_button_and_readout_stay_inside_the_map() {
        // Landscape, portrait, and a narrow panel.
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let l = screen_layout(px, density);
            let m = map_layout(&l);
            let pill = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0).pill;
            let (top, left) = legend_gutters(m.map);
            assert!((top[3] - LEGEND_ROW_H).abs() < 0.01, "letter row {top:?}");
            assert!((left[2] - LEGEND_COL_W).abs() < 0.01, "number column {left:?}");
            assert!(
                (m.map[2] - l.body[2]).abs() < 0.01 && (m.map[3] - l.body[3]).abs() < 0.01,
                "the picture is the page"
            );
            for r in map_plates(&m) {
                assert!(fully_inside(r, m.map), "plate {r:?} leaves the map on {px:?}");
                assert!(!strict_overlap(r, top), "plate {r:?} meets the letter row on {px:?}");
                assert!(!strict_overlap(r, left), "plate {r:?} meets the number column on {px:?}");
                assert!(!strict_overlap(r, pill), "plate {r:?} meets the nav pill on {px:?}");
            }
            assert!(m.tools[0] + m.tools[2] > m.map[0] + m.map[2] * 0.5, "tools stays in the right half");
            assert!(m.level[1] > m.map[1] + m.map[3] * 0.5, "the readout stays in the lower half");
            // The scan warning and the map notice share this strip. The readout sits above it.
            let note_top = pill[1] - 2.0 - MAP_NOTE_H;
            let note = [m.map[0], note_top, m.map[2], MAP_NOTE_H];
            assert!(!strict_overlap(m.level, note), "the readout shares the note strip on {px:?}");
        }
        let l = screen_layout([1240, 1080], 2.0);
        let m = map_layout(&l);
        assert!((m.tools[2] - l.target).abs() < 0.01, "tools width {}", m.tools[2]);
        assert!((m.tools[3] - l.target).abs() < 0.01, "tools height {}", m.tools[3]);
        assert!(m.level[3] + 1.0 < l.target, "the readout is not a button");
    }

    #[test]
    fn the_tools_sheet_fits_on_landscape_portrait_and_narrow() {
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let l = screen_layout(px, density);
            let pill = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0).pill;
            let s = map_tools(&l);
            assert!(fully_inside(s.card, [0.0, 0.0, l.size[0] as f32, l.size[1] as f32]), "card {s:?} on {px:?}");
            assert!(s.card[1] + s.card[3] <= pill[1] + 0.6, "card meets the pill on {px:?}");
            assert!(s.card[2] + 8.0 < l.size[0] as f32 || l.size[0] < 400, "the map shows beside the card on {px:?}");
            let controls = sheet_controls(&s);
            for r in &controls {
                assert!(fully_inside(*r, s.card), "control {r:?} leaves the card on {px:?}");
                assert!(r[2] > 4.0 && r[3] > 4.0, "control clipped {r:?}");
            }
            for i in 0..controls.len() {
                for j in (i + 1)..controls.len() {
                    assert!(
                        !strict_overlap(controls[i], controls[j]),
                        "{:?} covers {:?} on {px:?}",
                        controls[i],
                        controls[j]
                    );
                }
            }
        }
    }

    #[test]
    fn zoom_caption_hides_at_one() {
        assert_eq!(zoom_caption(512.0), None);
        assert_eq!(zoom_caption(256.0).as_deref(), Some("×2.0"));
        assert_eq!(zoom_caption(128.0).as_deref(), Some("×4.0"));
    }

    #[test]
    fn axis_labels_miss_the_controls_and_each_other() {
        for px in [[1240u32, 1080], [800u32, 480]] {
            let l = screen_layout(px, 2.0);
            let m = map_layout(&l);
            let area = m.map;
            let region = crate::client::map::Region {
                zone: 104,
                key: 0,
                num: 0,
                flags: 0,
                scale: 1,
                ki: 1,
                file: 5,
                ox: -264,
                oy: -256,
            };
            // x2, the zoom in the owner's photo. Cells are wider than a letter and taller than a number.
            let xf = crate::client::thor_map::xform(&region, area, 256.0, [0.0, 0.0], (0.0, 0.0));
            let mut labels = Vec::new();
            crate::client::thor_map::place_axes(&region, &xf, area, true, [0.0; 4], &mut labels);
            assert!(labels.iter().any(|lab| lab.column), "letters on {px:?}");
            assert!(labels.iter().any(|lab| !lab.column), "numbers on {px:?}");
            let chips: Vec<[f32; 4]> = labels.iter().map(crate::client::thor_map::axis_chip).collect();
            for i in 0..chips.len() {
                for j in (i + 1)..chips.len() {
                    assert!(!strict_overlap(chips[i], chips[j]), "{:?} covers {:?} on {px:?}", chips[i], chips[j]);
                }
                for c in map_plates(&m) {
                    assert!(!strict_overlap(chips[i], c), "label {:?} meets plate {c:?} on {px:?}", chips[i]);
                }
            }
            let mut letter_x = Vec::new();
            let mut number_y = Vec::new();
            for lab in &labels {
                if lab.column {
                    letter_x.push(lab.at[0]);
                } else {
                    number_y.push(lab.at[1]);
                }
            }
            for w in letter_x.windows(2) {
                assert!(w[0] < w[1], "letters left to right {letter_x:?}");
            }
            for w in number_y.windows(2) {
                assert!(w[0] < w[1], "numbers top to bottom {number_y:?}");
            }
        }
    }

    fn ms(t0: std::time::Instant, n: u64) -> std::time::Instant {
        t0 + std::time::Duration::from_millis(n)
    }

    #[test]
    fn fling_speed_is_the_last_80_ms_of_samples() {
        let t0 = std::time::Instant::now();
        let mut f = Fling::new();
        // A slow start (1 px per 16 ms), then fast: 40 px every 16 ms for the last 80 ms.
        for i in 0..6 {
            f.track(ms(t0, i * 16), 1.0);
        }
        for i in 6..12 {
            f.track(ms(t0, i * 16), 40.0);
        }
        assert!(!f.active(), "no fling while the finger is down");
        assert!(f.release(ms(t0, 11 * 16)));
        // 40 px / 16 ms = 2500 px/s; the slow samples are outside the window.
        let v = f.velocity();
        assert!((v - 2500.0).abs() < 1.0, "speed {v}");
        // The other way flings the other way.
        let mut g = Fling::new();
        for i in 0..6 {
            g.track(ms(t0, i * 16), -20.0);
        }
        assert!(g.release(ms(t0, 5 * 16)));
        assert!((g.velocity() + 1250.0).abs() < 1.0, "speed {}", g.velocity());
    }

    #[test]
    fn a_pause_before_the_lift_or_a_slow_drag_does_not_fling() {
        let t0 = std::time::Instant::now();
        let mut f = Fling::new();
        for i in 0..6 {
            f.track(ms(t0, i * 16), 40.0);
        }
        // Held still for 200 ms, then lifted: every fast sample is older than the window.
        f.track(ms(t0, 280), 0.0);
        assert!(!f.release(ms(t0, 280)));
        assert!(!f.active());
        // 0.5 px per 16 ms is ~31 px/s: under FLING_MIN.
        for i in 0..6 {
            f.track(ms(t0, 400 + i * 16), 0.5);
        }
        assert!(!f.release(ms(t0, 480)));
        // Samples that arrived together give no time to measure over.
        f.track(ms(t0, 600), 30.0);
        f.track(ms(t0, 600), 30.0);
        assert!(!f.release(ms(t0, 600)));
    }

    #[test]
    fn fling_friction_is_point_95_a_frame_and_frame_rate_independent() {
        let t0 = std::time::Instant::now();
        let start = |f: &mut Fling| {
            for i in 0..6 {
                f.track(ms(t0, i * 16), 32.0);
            }
            assert!(f.release(ms(t0, 80)));
        };
        let mut a = Fling::new();
        start(&mut a);
        let v0 = a.velocity();
        let one = std::time::Duration::from_secs_f64(1.0 / 60.0);
        let d1 = a.step(ms(t0, 80) + one);
        assert!((a.velocity() / v0 - FLING_FRICTION).abs() < 1e-3, "one frame keeps 0.95: {}", a.velocity() / v0);
        assert!(d1 > 0.0 && d1 < v0 / 60.0, "first frame travel {d1}");
        // 60 Hz steps and 30 Hz steps end in the same place.
        let (mut b, mut c) = (Fling::new(), Fling::new());
        start(&mut b);
        start(&mut c);
        let (mut db, mut dc) = (0.0, 0.0);
        for i in 1..=30u32 {
            db += b.step(ms(t0, 80) + one * i);
        }
        for i in 1..=15u32 {
            dc += c.step(ms(t0, 80) + one * (2 * i));
        }
        assert!((db - dc).abs() < 0.5, "60 Hz {db} vs 30 Hz {dc}");
        // It comes to rest by itself, near v0 / (60 ln(1/0.95)).
        let mut total = 0.0;
        let mut t = ms(t0, 80);
        for _ in 0..2000 {
            t += one;
            total += a.step(t);
            if !a.active() {
                break;
            }
        }
        assert!(!a.active(), "the fling stops");
        let ideal = v0 / (60.0 * (1.0 / FLING_FRICTION).ln());
        assert!((total + d1 - ideal).abs() < ideal * 0.05, "travel {} vs {ideal}", total + d1);
    }

    #[test]
    fn a_touch_stops_the_fling() {
        let t0 = std::time::Instant::now();
        let mut f = Fling::new();
        for i in 0..6 {
            f.track(ms(t0, i * 16), 32.0);
        }
        assert!(f.release(ms(t0, 80)));
        assert!(f.active());
        f.stop();
        assert!(!f.active());
        assert_eq!(f.step(ms(t0, 200)), 0.0);
        // A new drag sample also ends a fling still running.
        for i in 0..6 {
            f.track(ms(t0, 300 + i * 16), 32.0);
        }
        assert!(f.release(ms(t0, 380)));
        f.track(ms(t0, 390), 1.0);
        assert!(!f.active());
    }

    #[test]
    fn sort_is_gated_like_the_game() {
        use SortGate::*;
        assert_eq!(sort_gate(0, 10, false, false, false), Ready);
        assert_eq!(sort_gate(0, 10, true, false, false), Event, "no sort while an event runs");
        assert_eq!(sort_gate(0, 10, false, true, false), Pending, "one sort at a time (LSB 0x03A spacing)");
        assert_eq!(sort_gate(0, 0, false, false, false), Empty);
        for c in [1u8, 2, 4, 9] {
            assert_eq!(sort_gate(c, 10, false, false, false), Moogle, "container {c} away from the moogle");
            assert_eq!(sort_gate(c, 10, false, false, true), Ready, "container {c} at the moogle");
        }
        for c in [5u8, 6, 7, 8, 10, 16] {
            assert_eq!(sort_gate(c, 3, false, false, false), Ready, "container {c} anywhere");
        }
        assert_eq!(sort_gate(1, 10, true, false, true), Event, "the event wins");
        assert!(Ready.hint().is_empty());
        for g in [Pending, Event, Moogle, Empty] {
            assert!(!g.hint().is_empty());
        }
    }

    #[test]
    fn items_header_has_a_sort_button_beside_the_view_toggle() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = screen_layout(px, density);
                let it = items_layout(&l, 6);
                assert!(big(it.pack, l.target) && inside_panel(it.pack, &l), "pack {:?} {px:?} d={density}", it.pack);
                no_overlap(&[it.count, it.gil, it.sort, it.pack, it.list]);
            }
        }
    }

    #[test]
    fn wide_scan_index_maps_to_catalogued_nms() {
        use crate::client::nmcat::name;
        for (zone, index, id, nm) in [
            (107u16, 0x17Cu16, 17215868u32, "Leaping Lizzy"),
            (107, 0x190, 17215888, "Leaping Lizzy"),
            (218, 0x1A7, 17670567, "Amarok"),
            (100, 0x127, 17187111, "Jaggedy-Eared Jack"),
            (103, 0x14E, 17199438, "Valkurm Emperor"),
            (102, 0x136, 17195318, "Bloodtear Baldurf"),
        ] {
            assert_eq!(npc_id(zone, index), id, "{nm}");
            assert_eq!(name(npc_id(zone, index)), Some(nm));
        }
        // Another zone's index is a different mob.
        assert_eq!(name(npc_id(106, 0x17C)), None);
    }

    fn auto_ready() -> AutoScanIn {
        AutoScanIn { map_tab: true, foreground: true, in_world: true, ..Default::default() }
    }

    #[test]
    fn thor_auto_scan_fires_only_when_every_condition_holds() {
        assert!(auto_scan_due(15, &auto_ready()), "Map tab up, in front, in the world, no scan yet");
        let blocked: [(&str, fn(&mut AutoScanIn)); 9] = [
            ("another tab", |i| i.map_tab = false),
            ("backgrounded", |i| i.foreground = false),
            ("not in the world", |i| i.in_world = false),
            ("event", |i| i.event = true),
            ("zoning", |i| i.zoning = true),
            ("top map open", |i| i.top_map = true),
            ("list still open", |i| i.list_open = true),
            ("tracking", |i| i.tracking = true),
            ("our last one 1 s ago", |i| i.since_auto = Some(1.0)),
        ];
        for (why, f) in blocked {
            let mut i = auto_ready();
            f(&mut i);
            assert!(!auto_scan_due(15, &i) && !auto_scan_due(20, &i), "{why}");
        }
    }

    #[test]
    fn thor_auto_scan_honours_its_interval_and_the_15_s_floor() {
        let at = |scan: f32, ours: Option<f32>| AutoScanIn { since_scan: Some(scan), since_auto: ours, ..auto_ready() };
        assert!(!auto_scan_due(15, &at(14.9, Some(14.9))));
        assert!(auto_scan_due(15, &at(15.0, Some(15.0))));
        assert!(!auto_scan_due(20, &at(19.9, Some(19.9))));
        assert!(auto_scan_due(20, &at(20.0, Some(20.0))));
        // A stored 30 (the old step) runs at 20 s, not 30.
        assert_eq!(auto_scan_every(30), Some(20));
        assert!(auto_scan_due(30, &at(20.0, Some(20.0))));
        // Someone else's scan (the player's, the modern panel's) counts: no extra one on top of it.
        assert!(!auto_scan_due(15, &at(3.0, Some(60.0))));
        // A zone change empties the store, but ours never goes again within 15 s.
        assert!(!auto_scan_due(15, &AutoScanIn { since_auto: Some(14.0), ..auto_ready() }));
        assert!(auto_scan_due(15, &AutoScanIn { since_auto: Some(15.0), ..auto_ready() }));
        // A hand-edited setting under the floor still runs at 15 s.
        assert_eq!(auto_scan_every(5), Some(15));
        assert!(!auto_scan_due(5, &at(10.0, None)));
        assert!(auto_scan_due(5, &at(15.0, None)));
    }

    #[test]
    fn thor_auto_scan_goes_at_once_when_the_tab_opens_on_an_old_list() {
        // On another tab nothing goes, however old the list.
        let away = AutoScanIn { map_tab: false, since_scan: Some(300.0), since_auto: Some(300.0), ..auto_ready() };
        assert!(!auto_scan_due(15, &away));
        // The first companion frame with the tab up: at once.
        assert!(auto_scan_due(15, &AutoScanIn { map_tab: true, ..away }));
        // A list younger than the interval waits for it.
        assert!(!auto_scan_due(20, &AutoScanIn { map_tab: true, since_scan: Some(19.0), ..away }));
    }

    #[test]
    fn thor_auto_scan_off_never_fires() {
        for scan in [None, Some(0.0), Some(15.0), Some(1e6)] {
            let i = AutoScanIn { since_scan: scan, since_auto: scan, ..auto_ready() };
            assert!(!auto_scan_due(0, &i));
        }
        assert_eq!(auto_scan_every(0), None);
        assert_eq!(auto_scan_label(0), "Scan Off");
    }

    #[test]
    fn thor_auto_scan_button_cycles_15_20_off() {
        assert_eq!(auto_scan_next(15), 20);
        assert_eq!(auto_scan_next(20), 0);
        assert_eq!(auto_scan_next(0), 15);
        assert_eq!(auto_scan_next(16), 20);
        assert_eq!(auto_scan_next(5), 20, "a hand-edited 5 runs as 15, so 20 is next");
        assert_eq!(auto_scan_next(90), 0);
        assert_eq!(auto_scan_label(15), "Scan 15s");
        assert_eq!(auto_scan_label(20), "Scan 20s");
        // The auto scan's longest step never outlasts the results it draws.
        assert!(AUTO_SCAN_CEIL as u64 <= SCAN_TTL_SECS);
    }

    #[test]
    fn thor_auto_scan_stored_30_maps_to_20() {
        assert_eq!(auto_scan_setting(30), 20);
        assert_eq!(auto_scan_setting(90), 20);
        assert_eq!(auto_scan_setting(0), 0);
        assert_eq!(auto_scan_setting(15), 15);
        assert_eq!(auto_scan_setting(20), 20);
        assert_eq!(auto_scan_label(30), "Scan 20s");
        assert_eq!(auto_scan_every(30), Some(20));
        // The next tap from a stored 30 is the one after 20: Off.
        assert_eq!(auto_scan_next(30), 0);
    }

    #[test]
    fn nm_labels_carry_wide_scans_distance() {
        assert_eq!(nm_label("Leaping Lizzy", 132.0), "Leaping Lizzy 132y");
        assert_eq!(nm_label("Leaping Lizzy", 131.6), "Leaping Lizzy 132y");
        assert_eq!(nm_label("Amarok", 4.4), "Amarok 4y");
        assert_eq!(nm_label("Amarok", f32::NAN), "Amarok 0y");
        assert!(scan_fresh(std::time::Duration::from_secs(5)));
        assert!(!scan_fresh(std::time::Duration::from_secs(SCAN_TTL_SECS + SCAN_GRACE_SECS + 1)));
        // The TTL edge: 20 s, drawn through 20.000 s and gone just after; the old 60 s is long gone.
        assert_eq!(SCAN_TTL_SECS, 20);
        assert!(scan_fresh(std::time::Duration::from_secs(19)));
        assert!(scan_fresh(std::time::Duration::from_secs(20)));
        assert!(
            scan_fresh(std::time::Duration::from_millis(20_001))
                && !scan_fresh(std::time::Duration::from_millis(26_001))
        );
        assert!(!scan_fresh(std::time::Duration::from_secs(30)));
        assert!(!scan_fresh(std::time::Duration::from_secs(60)));
    }

    #[test]
    fn sort_hint_foot_is_a_strip_at_the_list_bottom() {
        for density in [2.0_f32, 2.5, 3.0] {
            for px in [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]] {
                let l = screen_layout(px, density);
                let list = items_layout(&l, 3).list;
                let r = pack_hint_foot(list);
                assert_eq!((r[0], r[2]), (list[0], list[2]));
                assert!((r[1] + r[3] - (list[1] + list[3])).abs() < 1e-3, "{r:?} {list:?}");
                assert!(r[1] >= list[1] - 1e-3 && r[3] <= 20.0 && r[3] >= 0.0);
            }
        }
        assert_eq!(pack_hint_foot([0.0, 10.0, 50.0, 8.0]), [0.0, 10.0, 50.0, 8.0], "a short list: all of it");
    }

    #[test]
    fn sort_pending_follows_the_real_release_not_the_queue() {
        let spacing = 1.5;
        let ages = |b: f32, a: f32| {
            let mut v = vec![None; 32];
            (v[5], v[6]) = (Some(b), Some(a));
            v
        };
        // Review scenario: bag 5 (B) sorted at t=0 and sent; bag 6 (A) at t=0.1 is held until ~t=1.05. At t=1.65
        // A's queue stamp is 1.55 s old, but it left only 0.6 s ago: still Pending.
        let at = ages(1.65, 1.55);
        let rel = sort_releases(&at);
        assert!((rel[6].unwrap() + 0.6).abs() < 1e-4, "{:?}", rel[6]);
        assert!(sort_pending(6, &at, spacing));
        assert!(!sort_pending(5, &at, spacing), "B left 1.65 s ago and nothing is held");
        // Ready once 1.5 s passed since the real release (t = 1.05 + 1.5).
        assert!(sort_pending(6, &ages(2.5, 2.4), spacing));
        assert!(!sort_pending(6, &ages(2.62, 2.52), spacing));
        // A lone bag: from its own send.
        let mut one = vec![None; 32];
        one[3] = Some(1.4);
        assert!(sort_pending(3, &one, spacing));
        one[3] = Some(1.6);
        assert!(!sort_pending(3, &one, spacing));
        assert!(!sort_pending(0, &[None; 32], spacing));
    }

    #[test]
    fn sort_pending_while_any_0x03a_is_held() {
        // Three bags sorted at once: the third goes 2.1 s after the first. Every bag waits, even one never sorted.
        let mut v = vec![None; 32];
        (v[0], v[1], v[2]) = (Some(0.3), Some(0.2), Some(0.1));
        let rel = sort_releases(&v);
        assert!((rel[2].unwrap() - 1.8).abs() < 1e-4, "{:?}", rel[2]);
        for c in [0u8, 1, 2, 7] {
            assert!(sort_pending(c, &v, 1.5), "bag {c}");
        }
        // Once the last left 1.5 s ago, all are Ready.
        (v[0], v[1], v[2]) = (Some(3.9), Some(3.8), Some(3.7));
        for c in [0u8, 1, 2, 7] {
            assert!(!sort_pending(c, &v, 1.5), "bag {c}");
        }
    }

    #[test]
    fn a_sixth_pin_is_refused_and_an_unpin_frees_the_slot() {
        let on = Shown::with_gm(true);
        let (mut pins, mut n) = sanitize_pins(&DEFAULT_NAV_PINS);
        assert!(toggle_pin(&pins, n, PROGRESS_TAB, on).is_err(), "five pins, Progress is a sixth");
        let (six, sn) = sanitize_pins(&[0, 7, 2, 1, 3, PROGRESS_TAB]);
        assert_eq!(sn, 6, "a saved sixth is kept so a hidden job pin can sit beside five");
        assert_eq!(visible_pins(&six, sn, on).1, 5, "the bar still draws five");
        assert_eq!(sanitize_pins(&(0..20).map(|i| i as u8).collect::<Vec<_>>()).1, NAV_PIN_SAVED as u8);
        (pins, n) = toggle_pin(&pins, n, CHAT_TAB, on).unwrap();
        assert_eq!(n, 4);
        assert!(!pins[..n as usize].contains(&CHAT_TAB));
        (pins, n) = toggle_pin(&pins, n, PROGRESS_TAB, on).unwrap();
        assert_eq!(n, 5);
        assert_eq!(pins[4], PROGRESS_TAB);
        assert!(toggle_pin(&pins, n, CROSSBAR_TAB, on).is_err());
        let off = Shown::with_gm(false);
        let saved = [0u8, GM_TAB, CHAT_TAB, 2, PROGRESS_TAB];
        let (next, nn) = toggle_pin(&saved, 5, CROSSBAR_TAB, off).unwrap();
        assert_eq!(nn, 5, "a hidden pin does not count toward five");
        assert!(!next[..nn as usize].contains(&GM_TAB), "the new pin takes the hidden slot");
        assert!(next[..nn as usize].contains(&CROSSBAR_TAB));
        assert!(toggle_pin(&next, nn, 1, off).is_err(), "a sixth visible pin is still refused");
        #[cfg(not(feature = "dev-tools"))]
        {
            let (clean, cn) = sanitize_pins(&[0, CAMPS_TAB, CHAT_TAB]);
            assert_eq!(&clean[..cn as usize], &[0, CHAT_TAB]);
        }
        let (clean, cn) = sanitize_pins(&[0, 99, 0, 7, 2]);
        assert_eq!(&clean[..cn as usize], &[0, 7, 2]);
    }

    #[test]
    fn a_job_pin_takes_the_last_slot_when_the_bar_is_full() {
        let mut on = Shown::with_gm(true);
        on.pets = true;
        let saved = [0u8, PETS_TAB, CHAT_TAB, 2, 1];
        let (vis, n) = visible_pins(&saved, 5, on);
        assert_eq!(n, 5);
        assert_eq!(&vis[..], &[0, CHAT_TAB, 2, 1, PETS_TAB]);
        on.pets = false;
        let (vis, n) = visible_pins(&saved, 5, on);
        assert_eq!(n, 4, "a hidden job pin does not count, and the rest keep their order");
        assert_eq!(&vis[..n as usize], &[0, CHAT_TAB, 2, 1]);
    }

    #[test]
    fn a_hidden_job_pin_stays_beside_five_visible_and_returns_last() {
        let mut on = Shown::with_gm(true);
        on.pets = true;
        let (pins, n) = toggle_pin(&DEFAULT_NAV_PINS, 5, 3, on).unwrap();
        assert_eq!(n, 4, "unpin Items");
        let (pins, n) = toggle_pin(&pins, n, PETS_TAB, on).unwrap();
        assert!(pins[..n as usize].contains(&PETS_TAB));
        assert_eq!(visible_pins(&pins, n, on).1, 5);
        on.pets = false;
        let (vis, vn) = visible_pins(&pins, n, on);
        assert_eq!(vn, 4);
        assert!(!vis[..vn as usize].contains(&PETS_TAB));
        let (pins, n) = toggle_pin(&pins, n, 3, on).unwrap();
        assert!(pins[..n as usize].contains(&PETS_TAB), "the hidden Pets pin is not evicted");
        assert!(pins[..n as usize].contains(&3));
        assert!(n > NAV_PIN_MAX as u8);
        let (vis, vn) = visible_pins(&pins, n, on);
        assert_eq!(vn, 5);
        assert_eq!(vis[4], 3, "Items fills the bar while Pets is hidden");
        assert!(!vis[..vn as usize].contains(&PETS_TAB));
        on.pets = true;
        let (vis, vn) = visible_pins(&pins, n, on);
        assert_eq!(vn, 5);
        assert_eq!(&vis[..], &[0, CHAT_TAB, 2, 1, PETS_TAB], "Pets takes the last slot");
        assert!(pins[..n as usize].contains(&3), "Items stays saved");
        on.pets = false;
        let (vis, vn) = visible_pins(&pins, n, on);
        assert_eq!(vis[4], 3, "Items is back in the last slot off the pet job");
        assert_eq!(vn, 5);
    }

    #[test]
    fn a_full_sheet_stays_inside_a_short_panel() {
        for density in [2.0_f32, 2.5, 3.0] {
            let l = screen_layout([800, 480], density);
            let ids: Vec<u8> = (0..TAB_COUNT as u8).collect();
            let sheet = nav_sheet(&l, &ids, TAB_COUNT as u8);
            assert_eq!(sheet.n, TAB_COUNT as u8);
            assert!(sheet.n.div_ceil(4) >= 5, "seventeen tabs are five rows");
            assert!(holds([0.0, 0.0, l.size[0] as f32, l.size[1] as f32], sheet.panel), "panel on screen");
            for (_, r) in sheet.cells.iter().take(sheet.n as usize) {
                assert!(holds(sheet.panel, *r), "cell inside the panel {r:?} d={density}");
            }
        }
    }

    #[test]
    fn default_bar_is_map_chat_party_gear_items() {
        assert_eq!(DEFAULT_NAV_PINS, [0, CHAT_TAB, 2, 1, 3]);
        assert_eq!(DEFAULT_NAV_PINS.map(tab_name), ["Map", "Chat", "Party", "Gear", "Items"]);
        assert!(!DEFAULT_NAV_PINS.contains(&PROGRESS_TAB));
        assert!(!DEFAULT_NAV_PINS.contains(&CROSSBAR_TAB));
        let shown = Shown::with_gm(false);
        let (ids, n) = sheet_ids(shown, &DEFAULT_NAV_PINS, 5);
        assert!(ids[..n as usize].contains(&PROGRESS_TAB), "Progress stays in the More sheet");
        assert!(ids[..n as usize].contains(&CROSSBAR_TAB), "Crossbar stays in the More sheet");
        // Gear and Items have no hide setting. A bar of the default still draws all five.
        let hidden = Shown {
            gm: false,
            time: false,
            progress: false,
            treasure: false,
            bestiary: false,
            pets: false,
            blue: false,
            fishing: false,
        };
        let (vis, vn) = visible_pins(&DEFAULT_NAV_PINS, 5, hidden);
        assert_eq!(vn, 5);
        assert_eq!(vis, DEFAULT_NAV_PINS);
        // The short panel. Glyphs stay inside the slot, including when the scale drops toward the floor.
        for density in [2.0_f32, 3.0] {
            let layout = screen_layout([800, 480], density);
            let bar = nav_geom(&layout, &DEFAULT_NAV_PINS, 5, false, 0);
            assert_eq!(bar.pin_n, 5);
            for (id, r) in bar.pins.iter().take(bar.pin_n as usize) {
                let need = label_width(tab_name(*id)) * bar.label_scale;
                assert!(need <= r[2] + 0.6, "{} is {need} wide in a {} slot at density {density}", tab_name(*id), r[2]);
            }
        }
    }

    #[test]
    fn nav_pins_round_trip_and_a_missing_row_is_the_default() {
        let (pins, n) = sanitize_pins(&DEFAULT_NAV_PINS);
        assert_eq!(n, 5);
        assert_eq!(&pins[..n as usize], &DEFAULT_NAV_PINS);
        let (empty, en) = sanitize_pins(&[]);
        assert_eq!(en, 0, "an explicit empty row stays empty");
        assert_eq!(empty[0], 0);
        let shown = Shown::with_gm(false);
        let saved = [0u8, GM_TAB, CHAT_TAB, 2, PROGRESS_TAB];
        let (vis, vn) = visible_pins(&saved, 5, shown);
        assert!(!vis[..vn as usize].contains(&GM_TAB));
        assert_eq!(vn, 4);
        let (back, bn) = visible_pins(&saved, 5, Shown::with_gm(true));
        assert_eq!(bn, 5);
        assert!(back[..bn as usize].contains(&GM_TAB));
    }

    #[test]
    fn a_tap_on_the_bar_does_not_reach_the_page() {
        let layout = screen_layout([1240, 1080], 2.0);
        let bar = nav_geom(&layout, &DEFAULT_NAV_PINS, 5, false, 0);
        let px_h = bar.pill[3] * layout.scale;
        assert!(px_h + 0.6 >= 48.0, "touch target {px_h} px at 1240x1080");
        let mut slots = Vec::new();
        for (id, r) in bar.pins.iter().take(bar.pin_n as usize) {
            let need = label_width(tab_name(*id)) * bar.label_scale;
            assert!(need <= r[2] + 0.6, "{} is {need} wide in a {} slot", tab_name(*id), r[2]);
            slots.push(*r);
        }
        slots.push(bar.more);
        slots.push(bar.shrink);
        no_overlap(&slots);
        assert!((bar.label_scale - 1.0).abs() < 0.01, "the Thor panel fits the default labels");
        let margin_px = (layout.size[1] as f32 - (bar.pill[1] + bar.pill[3])) * layout.scale;
        assert!((margin_px - 14.0).abs() < 1.5, "14 px margin, got {margin_px}");
        let on_pin = [bar.pins[0].1[0] + 2.0, bar.pins[0].1[1] + bar.pill[3] * 0.5];
        assert_eq!(nav_hit(&bar, None, on_pin), Some(NavHit::Tab(0)));
        let on_more = [bar.more[0] + 2.0, bar.more[1] + 4.0];
        assert_eq!(nav_hit(&bar, None, on_more), Some(NavHit::More));
        let page = [layout.size[0] as f32 * 0.5, layout.size[1] as f32 * 0.4];
        assert!(nav_hit(&bar, None, page).is_none(), "the page is not the bar");
        let shrunk = nav_geom(&layout, &DEFAULT_NAV_PINS, 5, true, CROSSBAR_TAB);
        let shrunk_need = label_width(tab_name(CROSSBAR_TAB)) * shrunk.label_scale;
        assert!(shrunk_need < shrunk.pill[2], "the shrunk name fits the button");
        let on_btn = [shrunk.pill[0] + 4.0, shrunk.pill[1] + 4.0];
        assert_eq!(nav_hit(&shrunk, None, on_btn), Some(NavHit::Shrink));
        assert!(nav_hit(&shrunk, None, page).is_none());
        let shown = Shown::all();
        let (ids, n) = sheet_ids(shown, &[], 0);
        let sheet = nav_sheet(&layout, &ids, n);
        assert_eq!(sheet.n, n);
        let cell = sheet.cells[0].1;
        assert_eq!(nav_hit(&bar, Some(&sheet), [cell[0] + 2.0, cell[1] + 2.0]), Some(NavHit::Cell(ids[0])));
        let dim = [8.0, 8.0];
        assert_eq!(nav_hit(&bar, Some(&sheet), dim), Some(NavHit::Close), "a tap on the dim closes the sheet");
        assert!(nav_hit(&bar, Some(&sheet), on_pin).is_some(), "the sheet covers the bar");
    }

    #[test]
    fn nav_scale_stops_at_the_label_floor() {
        let layout = screen_layout([320, 480], 3.0);
        let pins = [1u8, 4, 5, TREASURE_TAB, CROSSBAR_TAB];
        let bar = nav_geom(&layout, &pins, 5, false, 1);
        assert!(bar.label_scale + 1e-3 >= LABEL_SCALE_FLOOR, "scale {}", bar.label_scale);
        let shrunk = nav_geom(&layout, &pins, 5, true, CROSSBAR_TAB);
        assert!(shrunk.label_scale + 1e-3 >= LABEL_SCALE_FLOOR, "shrunk {}", shrunk.label_scale);
    }

    #[test]
    fn a_footer_does_not_meet_the_shrunk_button() {
        let layout = screen_layout([1240, 1080], 2.0);
        let bar = nav_geom(&layout, &DEFAULT_NAV_PINS, 5, true, 4);
        assert!(bar.occlude > bar.pill[3] + 1.0, "the occlude includes the margin under the button");
        let page = page_for(&layout, 4, bar.occlude);
        let keys = keys_layout(&page, page.body, false, false, 2);
        let enter = keys.keys.iter().find(|(id, _)| *id == KeyId::Enter).map(|(_, r)| *r).expect("enter");
        assert!(rect_meet(enter, bar.pill).is_none(), "enter {enter:?} meets the button {:?}", bar.pill);
        let help = help_page(&layout, bar.occlude);
        let card = help_frame(help.body, help.target, 8);
        assert!(rect_meet(card, bar.pill).is_none(), "help card {card:?}");
        let note_y = bar.pill[1] - 20.0;
        let strip = [0.0, note_y - 2.0, layout.size[0] as f32, 20.0];
        assert!(rect_meet(strip, bar.pill).is_none(), "map note {strip:?}");
        let pad = scroll_pad(2, bar.occlude);
        assert!((pad - bar.occlude).abs() < 0.01, "a shrunk list pads to the button's top, not its height");
        assert!(pad > bar.pill[3] + 1.0);
        let board = page_for(&layout, CROSSBAR_TAB, bar.occlude);
        assert!((board.body[3] - layout.body[3]).abs() < 0.01, "the crossbar uses the full panel");
        let foot = above_bar(board.body, bar.occlude);
        let (_, back) = crate::client::thor_cross::split_list(foot, layout.target, layout.gap);
        assert!(back[1] + back[3] <= bar.pill[1] + 0.6, "the picker Back stays above the button {back:?}");
        assert!(reserves_bar(GM_TAB) && reserves_bar(CAMPS_TAB));
    }

    fn drop(slot: u8, item: u16) -> PoolDrop {
        PoolDrop { slot, item, start: u32::from(item) }
    }

    /// Threshold 1, and every listed drop still waiting. That is the open-on-any-drop behaviour.
    fn watch(
        w: &mut LootWatch,
        tab: u8,
        treasure_on: bool,
        open_on_loot: bool,
        blocked: bool,
        pool: &[PoolDrop],
    ) -> LootStep {
        watch_loot(w, tab, treasure_on, open_on_loot, blocked, pool, pool.len(), 1)
    }

    /// With the open count at 1, an item entering opens Treasure and remembers the tab. An empty pool goes back there.
    #[test]
    fn loot_opens_treasure_and_returns_when_the_pool_empties() {
        let mut w = LootWatch::new();
        let a = [drop(0, 10)];
        assert_eq!(watch(&mut w, 0, true, true, false, &[]).tab, 0);
        let step = watch(&mut w, 0, true, true, false, &a);
        assert_eq!(step.tab, TREASURE_TAB);
        assert!(step.show_pool);
        assert_eq!(watch(&mut w, TREASURE_TAB, true, true, false, &a).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, TREASURE_TAB, true, true, false, &[]).tab, 0);
    }

    /// A tab the player picked is kept when the pool empties.
    #[test]
    fn a_manual_tab_is_not_restored_when_the_pool_empties() {
        let mut w = LootWatch::new();
        let a = [drop(0, 10)];
        assert_eq!(watch(&mut w, 2, true, true, false, &a).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, CHAT_TAB, true, true, false, &a).tab, CHAT_TAB);
        assert_eq!(watch(&mut w, CHAT_TAB, true, true, false, &[]).tab, CHAT_TAB);
    }

    /// Typing (or a picker) holds the switch. It happens once that closes, if the drop is still there.
    #[test]
    fn typing_defers_the_switch_until_the_line_closes() {
        let mut w = LootWatch::new();
        let a = [drop(1, 20)];
        assert_eq!(watch(&mut w, 0, true, true, true, &a).tab, 0);
        assert_eq!(watch(&mut w, 0, true, true, true, &a).tab, 0);
        assert_eq!(watch(&mut w, 0, true, true, false, &a).tab, TREASURE_TAB);
        let mut w = LootWatch::new();
        assert_eq!(watch(&mut w, 4, true, true, true, &a).tab, 4);
        assert_eq!(watch(&mut w, CHAT_TAB, true, true, true, &a).tab, CHAT_TAB);
        assert_eq!(watch(&mut w, CHAT_TAB, true, true, false, &a).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, TREASURE_TAB, true, true, false, &[]).tab, CHAT_TAB);
        let mut w = LootWatch::new();
        assert_eq!(watch(&mut w, 4, true, true, true, &a).tab, 4);
        assert_eq!(watch(&mut w, 4, true, true, false, &[]).tab, 4);
        let mut w = LootWatch::new();
        assert_eq!(watch(&mut w, 0, true, true, false, &a).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, TREASURE_TAB, true, true, true, &[]).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, TREASURE_TAB, true, true, false, &[]).tab, 0);
    }

    /// The Treasure tab off, or the setting off, does not move. Drops already seen are not new when it comes back on.
    #[test]
    fn treasure_off_or_the_setting_off_does_not_switch() {
        let mut w = LootWatch::new();
        let a = [drop(0, 10)];
        assert_eq!(watch(&mut w, 0, false, true, false, &a).tab, 0);
        assert_eq!(watch(&mut w, 0, true, true, false, &a).tab, 0);
        let mut w = LootWatch::new();
        assert_eq!(watch(&mut w, 3, true, false, false, &a).tab, 3);
        assert_eq!(watch(&mut w, 3, true, true, false, &a).tab, 3);
        let mut w = LootWatch::new();
        assert_eq!(watch(&mut w, 0, true, true, false, &a).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, TREASURE_TAB, true, false, false, &[]).tab, TREASURE_TAB);
    }

    /// A different slot at the same count, or one more drop, is an arrival.
    #[test]
    fn a_new_slot_or_a_higher_count_opens_treasure() {
        let mut w = LootWatch::new();
        let a = [drop(0, 10)];
        assert_eq!(watch(&mut w, 0, true, true, false, &a).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, 0, true, true, false, &a).tab, 0);
        let b = [drop(2, 11)];
        assert_eq!(watch(&mut w, 0, true, true, false, &b).tab, TREASURE_TAB);
        assert_eq!(watch(&mut w, 0, true, true, false, &b).tab, 0);
        let both = [drop(2, 11), drop(3, 12)];
        assert_eq!(watch(&mut w, 0, true, true, false, &both).tab, TREASURE_TAB);
    }

    /// Treasure opens at N items this character can still lot or pass, not at a shorter pool.
    #[test]
    fn auto_open_fires_at_n_waiting_not_below() {
        let mut w = LootWatch::new();
        let one = [drop(0, 10)];
        let two = [drop(0, 10), drop(1, 11)];
        let three = [drop(0, 10), drop(1, 11), drop(2, 12)];
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &one, 1, 3).tab, 0);
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &two, 2, 3).tab, 0);
        let step = watch_loot(&mut w, 0, true, true, false, &three, 3, 3);
        assert_eq!(step.tab, TREASURE_TAB);
        assert!(step.show_pool);
        // Three drops in the pool, two still waiting: the answered one does not count.
        let mut w = LootWatch::new();
        assert_eq!(watch_loot(&mut w, 4, true, true, false, &three, 2, 3).tab, 4);
        // The setting stops at 10. Nine waiting stays; the tenth opens. 0 and 99 clamp.
        let mut nine = Vec::new();
        for i in 0..9u8 {
            nine.push(drop(i, 20 + u16::from(i)));
        }
        let mut w = LootWatch::new();
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &nine, 9, 10).tab, 0);
        nine.push(drop(9, 40));
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &nine, 10, 10).tab, TREASURE_TAB);
        let mut w = LootWatch::new();
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &one, 1, 0).tab, TREASURE_TAB);
        let mut w = LootWatch::new();
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &nine, 9, 99).tab, 0);
        // A deferred open is dropped when the count falls before the line closes.
        let mut w = LootWatch::new();
        assert_eq!(watch_loot(&mut w, 0, true, true, true, &three, 3, 3).tab, 0);
        assert_eq!(watch_loot(&mut w, 0, true, true, true, &three, 2, 3).tab, 0);
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &three, 2, 3).tab, 0);
        let mut w = LootWatch::new();
        assert_eq!(watch_loot(&mut w, 0, true, true, true, &three, 3, 3).tab, 0);
        assert_eq!(watch_loot(&mut w, 0, true, true, false, &three, 3, 3).tab, TREASURE_TAB);
        // The empty-pool return still runs after an open at N.
        assert_eq!(watch_loot(&mut w, TREASURE_TAB, true, true, false, &[], 0, 3).tab, 0);
    }

    /// Below N the tab stays put, so the floating card (hidden on Treasure) is what shows.
    #[test]
    fn below_n_the_floating_card_shows_on_the_other_tab() {
        let mut w = LootWatch::new();
        let two = [drop(0, 10), drop(1, 11)];
        let step = watch_loot(&mut w, 0, true, true, false, &two, 2, 3);
        assert_eq!(step.tab, 0);
        assert!(!step.show_pool);
        let gate = LootGate { waiting: true, treasure: step.tab == TREASURE_TAB, ..LootGate::ready() };
        assert!(gate.shows(), "two waiting drops keep Lot and Pass on the card");
        let three = [drop(0, 10), drop(1, 11), drop(2, 12)];
        let step = watch_loot(&mut w, 0, true, true, false, &three, 3, 3);
        assert_eq!(step.tab, TREASURE_TAB);
        assert!(!LootGate { treasure: true, ..gate }.shows(), "the card hides once Treasure is the page");
    }

    #[test]
    fn the_loot_card_hides_for_each_cover() {
        let open = LootGate::ready();
        assert!(open.shows(), "waiting loot draws the card");
        assert!(!LootGate { enabled: false, ..open }.shows(), "the setting");
        assert!(!LootGate { waiting: false, ..open }.shows(), "nothing left to lot or pass");
        let covered = [
            LootGate { treasure: true, ..open },
            LootGate { map_tools: true, ..open },
            LootGate { sheet: true, ..open },
            LootGate { rules: true, ..open },
            LootGate { item_card: true, ..open },
            LootGate { chip: true, ..open },
            LootGate { collapsed: true, ..open },
            LootGate { popup: true, ..open },
            LootGate { menu: true, ..open },
            LootGate { cross: true, ..open },
            LootGate { keyboard: true, ..open },
            LootGate { text: true, ..open },
            LootGate { finger: true, ..open },
            LootGate { press: true, ..open },
        ];
        for gate in covered {
            assert!(!gate.shows(), "{gate:?}");
        }
        assert!(LootGate { finger: true, ..open }.reserves(), "a finger hides the drawing and keeps the slot");
        assert!(LootGate { press: true, ..open }.reserves(), "a press hides the drawing and keeps the slot");
        assert!(!LootGate { treasure: true, ..open }.reserves(), "Treasure does not keep the slot");
    }

    #[test]
    fn the_loot_card_fits_above_the_pill() {
        // Landscape, portrait, and a narrow panel. The pill is not moved.
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let l = screen_layout(px, density);
            let panel = [0.0, 0.0, l.size[0] as f32, l.size[1] as f32];
            for shrunk in [false, true] {
                let bar = nav_geom(&l, &DEFAULT_NAV_PINS, 5, shrunk, 0);
                let pill = bar.pill;
                let c = loot_card(&l, pill);
                assert_eq!(nav_geom(&l, &DEFAULT_NAV_PINS, 5, shrunk, 0).pill, pill, "the pill stays {px:?}");
                assert!(fully_inside(c.card, panel), "card {:?} on {px:?} shrunk={shrunk}", c.card);
                for r in [c.icon, c.name, c.lot, c.pass] {
                    assert!(fully_inside(r, c.card), "piece {r:?} leaves the card on {px:?}");
                    assert!(r[2] > 4.0 && r[3] > 4.0, "clipped {r:?}");
                }
                assert!(c.card[1] + c.card[3] + 3.0 <= pill[1] + 0.6, "shadow meets the pill {c:?} {pill:?}");
                assert!(!strict_overlap(c.lot, c.pass), "bars overlap on {px:?}");
                assert!(!strict_overlap(c.name, c.lot), "the name covers Lot on {px:?}");
                assert!(c.lot[2] > c.lot[3] + 0.5, "Lot is a wide bar {:?}", c.lot);
                assert!(c.pass[2] > c.pass[3] + 0.5, "Pass is a wide bar {:?}", c.pass);
                assert!(c.lot[3] + 0.6 >= l.target * 0.75, "Lot is tall enough {} vs {}", c.lot[3], l.target);
                assert!(c.inset + 0.6 >= c.card[3], "the list inset covers the card");
                assert!(c.card[3] + 0.6 >= FRAME_SPAN, "the frame corners have room {c:?}");
                let inner = [
                    c.card[0] + FRAME_EDGE,
                    c.card[1] + FRAME_EDGE,
                    (c.card[2] - FRAME_EDGE * 2.0).max(0.0),
                    (c.card[3] - FRAME_EDGE * 2.0).max(0.0),
                ];
                for r in [c.icon, c.name, c.lot, c.pass] {
                    assert!(fully_inside(r, inner), "piece {r:?} paints the frame on {px:?}");
                }
            }
        }
    }

    #[test]
    fn a_loot_card_bubble_wins_over_the_page_under_it() {
        let l = screen_layout([1240, 1080], 2.0);
        let pill = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0).pill;
        let c = loot_card(&l, pill);
        let page = [0.0, 0.0, l.size[0] as f32, l.size[1] as f32];
        let mid = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        assert_eq!(loot_hit(mid(c.lot), &c, page), Some(LootHit::Lot));
        assert_eq!(loot_hit(mid(c.pass), &c, page), Some(LootHit::Pass));
        assert_eq!(loot_hit(mid(c.name), &c, page), Some(LootHit::Open));
        assert_eq!(loot_hit([4.0, 4.0], &c, page), Some(LootHit::Page));
    }

    #[test]
    fn the_loot_card_covers_the_map_note_on_a_narrow_panel() {
        assert!(!map_foot_shown(true));
        assert!(map_foot_shown(false));
        let l = screen_layout([800, 480], 2.0);
        let pill = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0).pill;
        let card = loot_card(&l, pill);
        let map = map_layout(&l);
        let note = [map.map[0], pill[1] - 2.0 - MAP_NOTE_H, map.map[2], MAP_NOTE_H];
        assert!(strict_overlap(card.card, note), "the note runs through the card");
        assert!(strict_overlap(card.card, map.level), "the zoom readout runs through the card");
    }

    fn sample_jobs() -> JobSnap {
        let mut levels = [0u8; 24];
        levels[1] = 75;
        levels[2] = 1;
        levels[3] = 37;
        levels[5] = 0;
        // WAR, MNK, WHM, RDM. BLM (4) stays locked.
        let flags = (1 << 1) | (1 << 2) | (1 << 3) | (1 << 5);
        JobSnap { flags, levels, main: 1, main_level: 18, sub: 2 }
    }

    fn sample_skills() -> [u16; 64] {
        let mut skills = [0xffffu16; 64];
        // Whole level 12, rank Amateur. The field is not tenths: 12.4 is not stored here.
        skills[48] = 12 << 5;
        skills[49] = (8 << 5) | 3; // Woodworking, Novice, 8
        skills
    }

    #[test]
    fn gear_levels_format_order_marks_and_decimals() {
        let view = gear_levels(Some(sample_jobs()), Some(&sample_skills()));
        let abbrs: Vec<_> = view.jobs.iter().map(|c| c.abbr).collect();
        assert_eq!(abbrs, ["WAR", "MNK", "WHM", "RDM"]);
        assert_eq!(view.jobs[0].level, "18", "the live main level, not the stored 75");
        assert_eq!(view.jobs[0].mark, JobMark::Main);
        assert_eq!(view.jobs[1].level, "1");
        assert_eq!(view.jobs[1].mark, JobMark::Sub);
        assert_eq!(view.jobs[3].level, "-", "an unlocked job at 0");
        assert_eq!(view.jobs[3].mark, JobMark::Plain);
        let rows = level_rows(&view, 200.0);
        let paired: Vec<_> = rows
            .iter()
            .filter_map(|r| match r {
                LevelRow::Jobs(a, b) => Some((a.abbr, b.as_ref().map(|c| c.abbr))),
                _ => None,
            })
            .collect();
        assert_eq!(paired, [("WAR", Some("MNK")), ("WHM", Some("RDM"))]);
        let one = level_rows(&view, 40.0);
        let singles: Vec<_> = one
            .iter()
            .filter_map(|r| match r {
                LevelRow::Jobs(a, b) => Some((a.abbr, b.is_none())),
                _ => None,
            })
            .collect();
        assert_eq!(singles, [("WAR", true), ("MNK", true), ("WHM", true), ("RDM", true)]);

        let names: Vec<_> = view.crafts.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "Fishing",
                "Woodworking",
                "Smithing",
                "Goldsmithing",
                "Clothcraft",
                "Leathercraft",
                "Bonecraft",
                "Alchemy",
                "Cooking",
                "Synergy",
            ]
        );
        assert_eq!(view.crafts[0].whole, Some(12));
        assert_eq!(view.crafts[0].tenth, None, "s2c 0x062 stores the whole level");
        assert_eq!(view.crafts[0].rank, Some("Amateur"));
        assert_eq!(skill_level_text(Some(12), None), "12");
        assert_eq!(skill_level_text(Some(12), Some(4)), "12.4");
        assert_eq!(skill_level_text(None, None), "-");
        let fishing = CraftCell { name: "Fishing", whole: Some(12), tenth: Some(4), rank: Some("Amateur") };
        assert_eq!(craft_label(&fishing, 400.0, label_width), "Fishing Amateur 12.4");
        assert_eq!(craft_label(&fishing, label_width("Fishing 12.4") + 1.0, label_width), "Fishing 12.4");
        let wood = &view.crafts[1];
        assert_eq!(craft_label(wood, 400.0, label_width), "Woodworking Novice 8");
        assert_eq!(skill_level_text(view.crafts[2].whole, view.crafts[2].tenth), "-");

        let empty = gear_levels(None, None);
        assert!(empty.jobs.is_empty());
        assert!(empty.crafts.iter().all(|c| c.whole.is_none() && c.rank.is_none()));
        let dashes = level_rows(&empty, 200.0);
        assert_eq!(dashes.iter().filter(|r| matches!(r, LevelRow::Dash)).count(), 1);
        assert!(empty.crafts.iter().all(|c| skill_level_text(c.whole, c.tenth) == "-"));
        // A short skills slice and a rank this table does not name must not panic.
        let _ = gear_levels(None, Some(&[0u16; 4]));
        let odd = 12 << 5 | 31;
        let mut raw = [0xffffu16; 64];
        raw[48] = odd;
        let named = gear_levels(None, Some(&raw));
        assert_eq!(named.crafts[0].rank, None);
        assert_eq!(skill_level_text(named.crafts[0].whole, named.crafts[0].tenth), "12");
    }

    #[test]
    fn gear_levels_stamp_changes_when_a_level_changes() {
        let jobs = sample_jobs();
        let skills = sample_skills();
        let base = gear_levels_stamp(
            Some((jobs.flags, jobs.levels)),
            Some(((jobs.main, jobs.main_level), (jobs.sub, 1))),
            Some(&skills),
        );
        let again = gear_levels_stamp(
            Some((jobs.flags, jobs.levels)),
            Some(((jobs.main, jobs.main_level), (jobs.sub, 1))),
            Some(&skills),
        );
        assert_eq!(base, again);
        let mut levels = jobs.levels;
        levels[3] = 38;
        let moved = gear_levels_stamp(
            Some((jobs.flags, levels)),
            Some(((jobs.main, jobs.main_level), (jobs.sub, 1))),
            Some(&skills),
        );
        assert_ne!(base, moved, "a job level redraws");
        let synced =
            gear_levels_stamp(Some((jobs.flags, jobs.levels)), Some(((jobs.main, 19), (jobs.sub, 1))), Some(&skills));
        assert_ne!(base, synced, "the live main level redraws");
        let mut fish = skills;
        fish[48] = 13 << 5;
        let skilled = gear_levels_stamp(
            Some((jobs.flags, jobs.levels)),
            Some(((jobs.main, jobs.main_level), (jobs.sub, 1))),
            Some(&fish),
        );
        assert_ne!(base, skilled, "a craft level redraws");
        assert_ne!(gear_levels_stamp(None, None, None), base);
    }

    #[test]
    fn gear_levels_fit_landscape_portrait_and_narrow() {
        // Landscape and a wide portrait keep the levels under the grid. A narrow page, and a
        // landscape whose spare under the grid is shorter than one line, puts them under the stats.
        // Every screen here has room for a line. 800×480 at density 3 does not: the stacked page
        // cannot hold a gear row, two stat lines and a levels line, so that band stays empty.
        let shapes = [
            ([1240u32, 1080], 2.0_f32, true),
            ([1240, 1080], 2.5, true),
            ([1080, 1240], 2.0, true),
            ([1080, 1920], 3.0, true),
            ([720, 1280], 2.5, false),
            ([800, 480], 2.0, false),
            ([800, 480], 2.5, false),
        ];
        let view = gear_levels(Some(sample_jobs()), Some(&sample_skills()));
        for (px, density, under) in shapes {
            let layout = screen_layout(px, density);
            let bar = nav_geom(&layout, &DEFAULT_NAV_PINS, 5, false, 1);
            let page = page_for(&layout, 1, bar.occlude);
            let g = gear_layout(&page);
            assert_eq!(g.levels_under_grid, under, "{px:?} d={density}");
            assert!(g.levels[3] >= STATUS_LINE, "levels hold a line {:?} {px:?} d={density}", g.levels);
            assert!(super::fully_inside(g.name, page.body), "name {px:?}");
            assert!(super::fully_inside(g.status, page.body), "stats {px:?}");
            assert!(super::fully_inside(g.levels, page.body), "levels {:?} outside {:?} {px:?}", g.levels, page.body);
            assert!(g.levels[1] + g.levels[3] <= bar.pill[1] + 0.6, "levels meet the pill {px:?}");
            assert!(!overlaps(g.levels, g.status), "levels cover the stats {px:?}");
            if under {
                assert!((g.status[0] - (g.clip[0] + g.clip[2] + 6.0)).abs() < 0.6, "stats column stays put {px:?}");
                let grid_bottom = g.clip[1] + layout.target * 4.0;
                assert!((g.levels[1] - grid_bottom).abs() < 0.6, "levels start under the grid {px:?}");
            } else {
                assert!((g.levels[1] - (g.status[1] + g.status[3])).abs() < 0.6, "levels start under the stats {px:?}");
                assert!(g.status[3] + 0.6 >= STATUS_LINE * 2.0, "stats keep two lines {px:?}");
                assert!(g.levels[3] <= g.status[3] + 0.6, "levels do not swallow the stats {px:?}");
            }
            for (_, cell) in g.visible(0.0) {
                assert!(super::fully_inside(cell, g.clip), "cell leaves the grid {cell:?}");
                assert!(!overlaps(cell, g.levels), "cell covers levels {cell:?} {px:?}");
            }
            let rows = level_rows(&view, g.levels[2]);
            let max = levels_max_scroll(rows.len(), g.levels[3]);
            for index in 0..rows.len() {
                let on_top = level_row_inside(index, 0.0, g.levels[3]);
                let on_end = level_row_inside(index, max, g.levels[3]);
                if !on_top && !on_end {
                    continue;
                }
                let scroll = if on_top { 0.0 } else { max };
                let y = g.levels[1] + index as f32 * STATUS_LINE - scroll;
                let row = [g.levels[0], y, g.levels[2], STATUS_LINE];
                assert!(super::fully_inside(row, g.levels), "row {index} leaves the band {row:?} {px:?}");
            }
            if rows.len() as f32 * STATUS_LINE > g.levels[3] + 1.0 {
                assert!(max > 0.5, "a long list scrolls {px:?}");
                let last = rows.len() - 1;
                assert!(level_row_inside(last, max, g.levels[3]), "the last row clears the band {px:?}");
            }
        }
    }

    #[test]
    fn gear_levels_short_column_keeps_the_bars() {
        // Just under four stat lines plus two level lines, the old split gave the levels most of
        // the column. The stats keep the taller share, and the levels stay within two lines and
        // about 40% of the column.
        let clip = [0.0, 0.0, 80.0, 40.0];
        let (status, levels, under) = gear_levels_area(clip, 40.0, [0.0, 100.0, 200.0, 95.0]);
        assert!(!under);
        assert!(levels[3] <= STATUS_LINE * 2.0 + 0.01, "levels stay within two lines {}", levels[3]);
        assert!(levels[3] <= 95.0 * 0.4 + 0.01, "levels stay within about 40% {}", levels[3]);
        assert!(status[3] > levels[3], "the stats pane stays taller {} vs {}", status[3], levels[3]);
        assert!((status[3] + levels[3] - 95.0).abs() < 0.01, "the split uses the column");
        let (wide, band, _) = gear_levels_area(clip, 40.0, [0.0, 100.0, 200.0, 96.0]);
        assert!((wide[3] - STATUS_LINE * 4.0).abs() < 0.6, "four stat lines at the boundary {wide:?}");
        assert!((band[3] - STATUS_LINE * 2.0).abs() < 0.6, "two level lines at the boundary {band:?}");
        let (kept, none, _) = gear_levels_area(clip, 40.0, [0.0, 100.0, 200.0, 40.0]);
        assert_eq!(none[3], 0.0, "a sliver is not a band");
        assert!((kept[3] - 40.0).abs() < 0.01, "the stats pane is left whole");

        // Beside the grid, with nothing under it: the levels come out of the stats column.
        let beside_clip = [0.0, 16.0, 140.0, 137.2];
        let (stats, band, under_grid) = gear_levels_area(beside_clip, 140.0, [146.0, 16.0, 172.0, 137.2]);
        assert!(!under_grid, "no room under the grid");
        assert!(band[3] >= STATUS_LINE, "the stats column still yields a line {}", band[3]);
        assert!(stats[3] + 0.6 >= STATUS_LINE * 4.0, "four stat lines stay {stats:?}");
        assert!((band[1] - (stats[1] + stats[3])).abs() < 0.6, "levels sit under the stats");
        // A spare under the grid that is shorter than one line is not a focus stop.
        let sliver = [0.0, 16.0, 140.0, 146.0];
        let (_, thin, under_sliver) = gear_levels_area(sliver, 140.0, [146.0, 16.0, 172.0, 146.0]);
        assert!(!under_sliver);
        assert!(thin[3] >= STATUS_LINE, "the sliver is not the band {}", thin[3]);
    }

    #[test]
    fn gear_levels_short_band_draws_through_a_one_pixel_scroll() {
        for h in [STATUS_LINE, 20.2, 31.0] {
            assert!(level_row_overlaps(0, 0.0, h), "{h}");
            assert!((0..4).any(|i| level_row_overlaps(i, 1.0, h)), "scroll 1 still draws a row at {h}");
        }
        // Fully inside is empty here. Overlap is not, which is what the clip draws.
        assert!(!level_row_inside(0, 0.0, 12.2) && !level_row_inside(1, 0.0, 12.2));
        assert!(level_row_overlaps(0, 0.0, 12.2));
        assert!(!level_row_inside(0, 1.0, 20.2) && !level_row_inside(1, 1.0, 20.2));
        assert!(level_row_overlaps(0, 1.0, 20.2));
    }

    #[test]
    fn gear_levels_job_marks_follow_the_jobs_packet_before_stats() {
        let jobs = sample_jobs();
        let skills = sample_skills();
        let stored = gear_job_marks(jobs.main, jobs.sub, &jobs.levels, None, None);
        assert_eq!(stored, ((1, 75), (2, 1)), "the stored main level until 0x061");
        let base = gear_levels_stamp(Some((jobs.flags, jobs.levels)), Some(stored), Some(&skills));
        let other = gear_job_marks(3, 5, &jobs.levels, None, None);
        let moved = gear_levels_stamp(Some((jobs.flags, jobs.levels)), Some(other), Some(&skills));
        assert_ne!(base, moved, "main and sub from 0x01B redraw before 0x061");
        let unnamed = gear_job_marks(jobs.main, jobs.sub, &jobs.levels, Some((0, 9)), Some((5, 1)));
        assert_eq!(unnamed.0.0, jobs.main, "a zero main job is not live yet");
        let live = gear_job_marks(3, 5, &jobs.levels, Some((1, 18)), Some((2, 1)));
        assert_eq!(live, ((1, 18), (2, 1)), "s2c 0x061 wins once it names a main job");
    }

    #[test]
    fn the_target_card_sits_clear_of_the_nav_and_the_loot_card() {
        // Landscape Thor, a portrait panel, and a narrow one. The card is a strip above the pill.
        let level = label_width("Lv ~100-199 (est.)");
        for (px, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let l = screen_layout(px, density);
            let panel = [0.0, 0.0, l.size[0] as f32, l.size[1] as f32];
            let map = map_layout(&l);
            let (letters, numbers) = legend_gutters(map.map);
            for shrunk in [false, true] {
                let bar = nav_geom(&l, &DEFAULT_NAV_PINS, 5, shrunk, 0);
                let loot = loot_card(&l, bar.pill);
                let g = target_card(&l, bar.pill, Some(loot.card), None, None, false);
                assert!(fully_inside(g.card, panel), "card {:?} on {px:?} shrunk={shrunk}", g.card);
                assert!(!g.one_line, "the map keeps the lines {px:?}");
                assert!(g.drop_n >= 1, "at least one drop line on {px:?} {g:?}");
                assert!(g.title[2] + 0.5 >= level, "the level is not cut {px:?} title {:?}", g.title);
                assert!(g.hp[3] + 0.5 >= TARGET_ROW, "the percent has its own row {px:?}");
                for r in [g.title, g.bar, g.hp, g.stats, g.drops] {
                    assert!(fully_inside(r, g.card), "piece {r:?} leaves the card on {px:?}");
                    assert!(r[2] > 1.0 && r[3] > 1.0, "clipped {r:?}");
                }
                assert!(!overlaps(g.title, g.hp), "name over the percent {px:?}");
                assert!(!overlaps(g.bar, g.stats), "bar over the stats {px:?}");
                assert!(!overlaps(g.hp, g.stats), "percent over the stats {px:?}");
                assert!(!overlaps(g.stats, g.drops), "stats over the drops {px:?}");
                assert!(!overlaps(g.card, bar.pill), "the nav bar {px:?} shrunk={shrunk}");
                assert!(!overlaps(g.card, loot.card), "the floating loot card {px:?}");
                assert!(!overlaps(g.card, loot.lot), "Lot {px:?}");
                assert!(!overlaps(g.card, loot.pass), "Pass {px:?}");
                assert!(
                    g.card[1] + g.card[3] + 2.0 <= loot.card[1] + 0.6,
                    "a gap above the loot card {g:?} {:?}",
                    loot.card
                );
                assert!(!overlaps(g.card, letters), "legend letters {px:?}");
                assert!(!overlaps(g.card, numbers), "legend numbers {px:?}");
                assert!(!overlaps(g.card, map.tools), "map tools stay tappable {px:?}");
                assert!(!overlaps(g.card, map.done), "Drawing - Done stays tappable {px:?}");
                let mid = [g.card[0] + g.card[2] * 0.5, g.card[1] + 4.0];
                assert_eq!(target_hit(mid, g.card, panel), Some(TargetHit::Open));
                let above = g.card[1] - 6.0;
                if above > 1.0 {
                    assert_eq!(target_hit([g.card[0] + 4.0, above], g.card, panel), Some(TargetHit::Page));
                }
            }
        }
        let l = screen_layout([1080, 1920], 3.0);
        let bar = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0);
        let page = page_for(&l, CHAT_TAB, bar.occlude);
        let chrome = crate::client::thor_chat::chat_layout(&page, page.body, true, false, false);
        let footer = {
            let mut y0 = chrome.find[1];
            let mut y1 = chrome.find[1] + chrome.find[3];
            if chrome.reply[3] > 1.0 {
                y0 = y0.min(chrome.reply[1]);
                y1 = y1.max(chrome.reply[1] + chrome.reply[3]);
            }
            [chrome.find[0], y0, chrome.find[2], (y1 - y0).max(1.0)]
        };
        let g = target_card(&l, bar.pill, None, Some(footer), Some(chrome.pill), false);
        assert!(!g.one_line, "a tall chat page keeps the drop line");
        assert!(g.drop_n >= 1);
        assert!(!overlaps(g.card, footer), "Find and Reply {g:?} {footer:?}");
        assert!(!overlaps(g.card, chrome.pill), "the chat pill");
        assert!(!overlaps(g.card, bar.pill), "the nav pill on chat");
        let short = screen_layout([800, 480], 2.0);
        let short_bar = nav_geom(&short, &DEFAULT_NAV_PINS, 5, false, 0);
        let tight = [0.0, 48.0, short.size[0] as f32, (short_bar.pill[1] - 48.0).max(20.0)];
        let line = target_card(&short, short_bar.pill, None, Some(tight), None, false);
        assert!(line.hidden, "a footer that leaves no row hides the strip {line:?}");
        assert!(line.card[3] <= 1.0, "a hidden strip takes no space");
        let mut cover = TargetCover::clear();
        assert!(!cover.hides());
        cover.party = true;
        assert!(cover.hides());
        cover = TargetCover::clear();
        cover.text = true;
        assert!(cover.hides());
        let idle = target_bits(true, 1, 10, 80, 4);
        assert_eq!(idle, target_bits(true, 1, 10, 80, 4), "an idle card does not change the stamp");
        assert_ne!(idle, target_bits(true, 1, 10, 79, 4), "health");
        assert_ne!(idle, target_bits(true, 2, 10, 80, 4), "another mob");
        assert_ne!(idle, target_bits(true, 1, 11, 80, 4), "the same name in another slot");
        assert_ne!(idle, target_bits(true, 1, 10, 80, 5), "a new drop");
        assert_eq!(target_bits(false, 1, 10, 80, 4), 0);
    }

    #[test]
    fn the_target_strip_clears_the_map_readout_and_the_note() {
        for (px, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let l = screen_layout(px, density);
            let map = map_layout(&l);
            let bar = nav_geom(&l, &DEFAULT_NAV_PINS, 5, false, 0);
            let g = target_card(&l, bar.pill, None, None, None, true);
            let note = [map.map[0], bar.pill[1] - 2.0 - MAP_NOTE_H, map.map[2], MAP_NOTE_H];
            assert!(!overlaps(g.card, note), "the note band {px:?} {:?}", g.card);
            assert!(!overlaps(g.card, map.level), "the zoom readout {px:?} {:?}", g.card);
            assert!(!overlaps(g.card, map.tools), "tools stay clear {px:?}");
            assert!(!overlaps(g.card, bar.pill), "the pill {px:?}");
        }
    }
}
