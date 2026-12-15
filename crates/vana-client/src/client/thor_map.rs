//! The companion Map tab's own marks: the game's grid, then names, pins, tracking, party, habitats
//! and the guide line. Drawing stays in `thor_ui`. This module places things and keeps the files.
//!
//! The grid uses `Region::grid` (32-pixel cells, 16 in from the map origin). Nothing here estimates a cell.

use super::map::Region;
use super::minimap;

/// What the corner prints, matching `map::grid_text`: nothing without ground or in a room, "(?-?)" when
/// the sub-key under the player has no map record, otherwise that record's own `Region::grid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Square {
    Hidden,
    Unknown,
    /// Column index (`'A'` + n) and row index (the printed number is `row + 1`).
    At {
        col: i32,
        row: i32,
        ox: i16,
        oy: i16,
    },
}

impl Square {
    /// The corner text. `At` is formatted by `Region::grid` on a pixel inside that cell, so it cannot
    /// drift from the game's string.
    pub fn text(&self) -> String {
        match *self {
            Square::Hidden => String::new(),
            Square::Unknown => "(?-?)".into(),
            Square::At { col, row, ox, oy } => {
                let mut r = blank_region();
                r.ox = ox;
                r.oy = oy;
                let px = ox as i32 + 16 + col * 32;
                let py = oy as i32 + 16 + row * 32;
                r.grid(px, py)
            }
        }
    }
}

fn blank_region() -> Region {
    Region { zone: 0, key: 0, num: 0, flags: 0, scale: 1, ki: -1, file: 0, ox: 0, oy: 0 }
}

/// `exact` is the record for the sub-key under the player, and only when that record needs a map
/// (`grid_text`'s filter). `show` is false without ground or in a room.
///
/// The column and row use the same toward-zero division as `Region::grid`. The 16 px border
/// (offsets -31..=-1) stays in column A / row 1, which is what the game prints there. A pixel a full
/// cell past that border is the `@` column, also matching `Region::grid`.
pub fn square(show: bool, exact: Option<Region>, x: f32, z: f32) -> Square {
    if !show {
        return Square::Hidden;
    }
    let Some(r) = exact else { return Square::Unknown };
    let (px, py) = r.px(x, z);
    Square::At { col: (px - r.ox as i32 - 16) / 32, row: (py - r.oy as i32 - 16) / 32, ox: r.ox, oy: r.oy }
}

/// How the Map tab places the picture. The same numbers `map_page` used before the grid, kept here so
/// a label and a dot cannot disagree.
#[derive(Clone, Copy, Debug)]
pub struct Xform {
    pub z: f32,
    pub s: f32,
    pub origin: [f32; 2],
    ox: f32,
    oy: f32,
}

pub fn xform(region: &Region, area: [f32; 4], span: f32, pan: [f32; 2], pos: (f32, f32)) -> Xform {
    let z = area[2] / span.max(1.0);
    let s = minimap::px_per_unit(region);
    let (cx, cy) = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
    let (px, py) = (pos.0 * s, -pos.1 * s);
    Xform {
        z,
        s,
        origin: [cx + (region.ox as f32 - px) * z - pan[0], cy + (region.oy as f32 - py) * z - pan[1]],
        ox: region.ox as f32,
        oy: region.oy as f32,
    }
}

impl Xform {
    /// Map pixel `(mpx, mpy)` on the picture. The image's top-left is the region's origin.
    pub fn screen(&self, mpx: f32, mpy: f32) -> [f32; 2] {
        [self.origin[0] + (mpx - self.ox) * self.z, self.origin[1] + (mpy - self.oy) * self.z]
    }

    /// World `(x, z)` on the picture.
    pub fn world(&self, x: f32, z: f32) -> [f32; 2] {
        self.screen(x * self.s, -z * self.s)
    }

    /// The world point under a layout pixel. The inverse of [`Self::world`].
    pub fn ground(&self, at: [f32; 2]) -> (f32, f32) {
        let z = if self.z.abs() < 1e-4 { 1e-4 } else { self.z };
        let s = if self.s.abs() < 1e-4 { 1e-4 } else { self.s };
        let mpx = self.ox + (at[0] - self.origin[0]) / z;
        let mpy = self.oy + (at[1] - self.origin[1]) / z;
        (mpx / s, -mpy / s)
    }
}

/// World point at the middle of the picture after `pan` (layout pixels, the same shift [`xform`] applies).
/// X follows the pan; Z is flipped with the map, matching [`Xform::world`].
pub fn panned_centre(region: &Region, area_w: f32, span: f32, pan: [f32; 2], me: (f32, f32)) -> (f32, f32) {
    let ppu = minimap::px_per_unit(region);
    let z = area_w / span.max(1.0);
    let yalm = |px: f32| px / (z * ppu).max(1e-6);
    (me.0 + yalm(pan[0]), me.1 - yalm(pan[1]))
}

/// One axis label. `text` is static (`"A"` .. `"Z"`, `"1"` .. `"32"`). `at` is the top-left of the glyphs,
/// already on the map's top or left edge. The caller does not allocate a string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisLabel {
    pub text: &'static str,
    pub at: [f32; 2],
    /// Centre of the cell, in map pixels. Tests check this against `Region::grid`.
    pub cell: (i32, i32),
    pub column: bool,
}

const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W",
    "X", "Y", "Z",
];
const NUMBERS: [&str; 32] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20",
    "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32",
];

/// One companion glyph, the same width `thor_logic::GLYPH` uses, so a legend chip matches the layout.
const AXIS_GLYPH: f32 = 8.0;

fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// The parchment chip `draw_grid` paints for one axis label. Letters are centred on the column;
/// numbers sit on the left edge, 8 px up from the row centre so the chip straddles that line.
pub fn axis_chip(label: &AxisLabel) -> [f32; 4] {
    let w = label.text.chars().count() as f32 * AXIS_GLYPH;
    let (x, y) = if label.column { (label.at[0] - w * 0.5, label.at[1]) } else { (label.at[0], label.at[1] - 8.0) };
    [x - 1.0, y - 1.0, w + 2.0, CHIP_H]
}

/// Column letters along the top edge, row numbers down the left, each at its own cell. A label is kept
/// when its cell centre is inside the area (8 px in, so a glyph is not cut in half) and on the 512-pixel
/// picture. Pan and zoom move the centres with the picture. Nothing is dropped below a control stack:
/// the controls sit outside these strips. A column letter that would cover `square` (the current-square
/// chip) or a label already kept is skipped, and the chip stays. A zero `square` blocks nothing.
/// `show` is false in a room or without ground, where the game draws no grid.
pub fn place_axes(region: &Region, xf: &Xform, area: [f32; 4], show: bool, square: [f32; 4], out: &mut Vec<AxisLabel>) {
    out.clear();
    if !show {
        return;
    }
    let (left, top, right, bottom) = (area[0] + 8.0, area[1] + 8.0, area[0] + area[2] - 8.0, area[1] + area[3] - 8.0);
    let block_square = square[2] > 1.0 && square[3] > 1.0;
    let taken =
        |out: &[AxisLabel], label: &AxisLabel| out.iter().any(|kept| rects_overlap(axis_chip(label), axis_chip(kept)));
    // The picture is 512 px. Cells run A–P and 1–16; Q–Z and 17–32 sit in the margin past the image.
    // Numbers first, so a letter that would sit on a row number yields the corner to the number.
    for n in 0..16 {
        let mpy = region.oy as i32 + 16 + n * 32 + 16;
        if !on_sheet(region.oy as i32, mpy) {
            continue;
        }
        let at = xf.screen(region.ox as f32, mpy as f32);
        if at[1] < top || at[1] > bottom {
            continue;
        }
        let label = AxisLabel { text: NUMBERS[n as usize], at: [area[0] + 1.0, at[1]], cell: (0, n), column: false };
        if taken(out, &label) {
            continue;
        }
        out.push(label);
    }
    for n in 0..16 {
        let mpx = region.ox as i32 + 16 + n * 32 + 16;
        if !on_sheet(region.ox as i32, mpx) {
            continue;
        }
        let at = xf.screen(mpx as f32, region.oy as f32);
        if at[0] < left || at[0] > right {
            continue;
        }
        let label = AxisLabel { text: LETTERS[n as usize], at: [at[0], area[1] + 1.0], cell: (n, 0), column: true };
        if (block_square && rects_overlap(axis_chip(&label), square)) || taken(out, &label) {
            continue;
        }
        out.push(label);
    }
}

/// A cell centre lies on the 512-pixel map picture, including the last pixel of column P / row 16.
fn on_sheet(origin: i32, centre: i32) -> bool {
    (0..=512).contains(&(centre - origin))
}

/// How many kind-names the map labels. A call for help, then a claim, then the nearest; the rest wait.
pub const KIND_CAP: usize = 8;

/// Colours that stay apart on the parchment map. Index is [`colour_index`], stable for a name.
pub const PALETTE: [[f32; 4]; 12] = [
    [0.12, 0.28, 0.72, 1.0],
    [0.05, 0.42, 0.22, 1.0],
    [0.62, 0.12, 0.12, 1.0],
    [0.38, 0.12, 0.58, 1.0],
    [0.05, 0.40, 0.48, 1.0],
    [0.58, 0.28, 0.05, 1.0],
    [0.15, 0.18, 0.48, 1.0],
    [0.55, 0.10, 0.32, 1.0],
    [0.22, 0.32, 0.08, 1.0],
    [0.42, 0.18, 0.08, 1.0],
    [0.10, 0.55, 0.62, 1.0],
    [0.48, 0.22, 0.42, 1.0],
];

/// FNV-1a over the name's bytes. The same name is the same colour in every session.
pub fn colour_index(name: &str) -> usize {
    let mut h = 0x811c9dc5u32;
    for b in name.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h as usize % PALETTE.len()
}

pub fn dot_rgba(name: &str) -> [f32; 4] {
    PALETTE[colour_index(name)]
}

/// A party member's diamond. Cyan, kept off the kind palette.
pub const PARTY_DOT_RGBA: [f32; 4] = [0.20, 0.78, 0.86, 1.0];

/// An alliance member's diamond.
pub const ALLIANCE_DOT_RGBA: [f32; 4] = [0.30, 0.45, 0.92, 1.0];

/// Parchment behind a short label. Grid letters and names are read against this.
pub const PAPER_RGB: [f32; 3] = [0.93, 0.86, 0.68];

/// A light card for legend text that used to sit on a dark panel.
pub const CARD_RGB: [f32; 3] = [0.96, 0.94, 0.88];

/// Pale gold behind an NM name, so the chip is not the parchment a kind uses.
pub const NM_CHIP_RGB: [f32; 3] = [0.98, 0.90, 0.58];

/// A label chip's height in pixels. The dark-red NM edge adds one pixel on each side.
pub const CHIP_H: f32 = 15.0;

/// Stacked NM labels step by this, so one chip (and its edge) does not cover the name above.
pub const NM_ROW: f32 = CHIP_H + 2.0;

/// Near-black companion ink, about #111. Channel order is BGRA; 0x80 is full.
pub const MAP_INK: [u8; 4] = [0x09, 0x09, 0x09, 0x80];

/// Notable-monster name: a strong dark red, about #661010. The gold chip and its edge keep it apart from a kind.
pub const NM_INK: [u8; 4] = [0x08, 0x08, 0x33, 0x80];

/// Wide Scan's copy of that name. The same red, lighter, still clear of the parchment.
pub const NM_SCAN_INK: [u8; 4] = [0x12, 0x0e, 0x50, 0x80];

pub fn paper(alpha: f32) -> [f32; 4] {
    [PAPER_RGB[0], PAPER_RGB[1], PAPER_RGB[2], alpha]
}

pub fn nm_paper() -> [f32; 4] {
    [NM_CHIP_RGB[0], NM_CHIP_RGB[1], NM_CHIP_RGB[2], 1.0]
}

pub fn card(alpha: f32) -> [f32; 4] {
    [CARD_RGB[0], CARD_RGB[1], CARD_RGB[2], alpha]
}

fn srgb_lin(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * srgb_lin(rgb[0]) + 0.7152 * srgb_lin(rgb[1]) + 0.0722 * srgb_lin(rgb[2])
}

/// WCAG contrast of companion ink (BGRA, 0x80 = full) on an sRGB background.
pub fn contrast_on(ink: [u8; 4], bg: [f32; 3]) -> f32 {
    let rgb = [ink[2] as f32 / 128.0, ink[1] as f32 / 128.0, ink[0] as f32 / 128.0];
    let a = luminance(rgb);
    let b = luminance(bg);
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

fn ink_byte(v: f32) -> u8 {
    (v * 128.0).round().clamp(0.0, 128.0) as u8
}

fn to_bgra(rgb: [f32; 3]) -> [u8; 4] {
    [ink_byte(rgb[2]), ink_byte(rgb[1]), ink_byte(rgb[0]), 0x80]
}

/// The dot colour as companion ink. Scaled toward black until it clears about 4.5:1 on [`PAPER_RGB`].
pub fn ink_rgba(rgba: [f32; 4]) -> [u8; 4] {
    let mut rgb = [rgba[0], rgba[1], rgba[2]];
    let mut ink = to_bgra(rgb);
    for _ in 0..8 {
        if contrast_on(ink, PAPER_RGB) >= 4.5 {
            return ink;
        }
        rgb = [rgb[0] * 0.82, rgb[1] * 0.82, rgb[2] * 0.82];
        ink = to_bgra(rgb);
    }
    ink
}

/// Companion ink for a kind's name: the same colour as its dot, darkened for the parchment.
pub fn label_ink(name: &str) -> [u8; 4] {
    palette_ink()[colour_index(name)]
}

fn palette_ink() -> &'static [[u8; 4]; 12] {
    static INKS: std::sync::LazyLock<[[u8; 4]; 12]> = std::sync::LazyLock::new(|| PALETTE.map(ink_rgba));
    &INKS
}

/// A dot the map can label or tap. `live` is cleared at the start of a paint and set when the dot is still there,
/// so a name string is kept while the monster stays and dropped when it leaves.
#[derive(Clone, Debug)]
pub struct DotSeen {
    pub id: u32,
    pub name: String,
    pub dist: f32,
    pub at: [f32; 2],
    /// World position, so a tap can track the dot without another lookup.
    pub x: f32,
    pub z: f32,
    /// Living monster, not an NM. Those share a colour and compete for the eight labels.
    pub monster: bool,
    pub nm: bool,
    pub live: bool,
    /// Claimed by us, our party, or someone else. Named ahead of an unclaimed kind.
    pub claimed: bool,
    /// Call for help. Named ahead of a claim.
    pub aggro: bool,
}

/// One kind's label, on the dot chosen for that name: a call for help, then a claim, then the nearest.
#[derive(Clone, Debug)]
pub struct KindSlot {
    pub name: String,
    pub dist: f32,
    pub at: [f32; 2],
}

/// Nameplate claim. `same_party` is our party (the same party-number bits). `alliance` means the claimer
/// is on the alliance list: another party of it is the nameplate's red/magenta blend (`name_colour`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimTint {
    None,
    Party,
    /// Another party of our alliance.
    Alliance,
    Other,
}

/// Our claim and our party's, the colour `draw_mark` paints for [`crate::client::thor_ui::Mark::Ours`].
pub const CLAIM_OURS: [f32; 4] = [0.9, 0.18, 0.14, 1.0];
/// Someone outside the alliance. [`crate::client::thor_ui::Mark::Other`].
pub const CLAIM_OTHER: [f32; 4] = [0.82, 0.28, 0.75, 1.0];

pub fn claim_tint(claim: u32, mine: u32, same_party: bool, alliance: bool) -> ClaimTint {
    if claim == 0 {
        ClaimTint::None
    } else if claim == mine || same_party {
        ClaimTint::Party
    } else if alliance {
        ClaimTint::Alliance
    } else {
        ClaimTint::Other
    }
}

/// The square colour. Alliance is half of ours and half of someone else's, the nameplate blend
/// `(c(6) >> 1) + (c(7) >> 1)` in these colours.
pub fn claim_rgba(tint: ClaimTint) -> [f32; 4] {
    match tint {
        ClaimTint::None | ClaimTint::Party => CLAIM_OURS,
        ClaimTint::Other => CLAIM_OTHER,
        ClaimTint::Alliance => [
            (CLAIM_OURS[0] + CLAIM_OTHER[0]) * 0.5,
            (CLAIM_OURS[1] + CLAIM_OTHER[1]) * 0.5,
            (CLAIM_OURS[2] + CLAIM_OTHER[2]) * 0.5,
            1.0,
        ],
    }
}

/// Label rank: a call for help, then a claim, then everyone else. Distance breaks the tie.
fn label_rank(d: &DotSeen) -> u8 {
    if d.aggro {
        0
    } else if d.claimed {
        1
    } else {
        2
    }
}

/// The indices in `dots` to label: one per monster name, at most `cap`. Order is a call for help, then a
/// claim, then the nearest. `order` is scratch. NMs and empty names are skipped (`monster` is false for those).
pub fn nearest_monsters(dots: &[DotSeen], cap: usize, order: &mut Vec<usize>, out: &mut Vec<usize>) {
    order.clear();
    for (i, d) in dots.iter().enumerate() {
        if d.monster && !d.nm && !d.name.is_empty() {
            order.push(i);
        }
    }
    order.sort_by(|&a, &b| {
        label_rank(&dots[a]).cmp(&label_rank(&dots[b])).then(dots[a].dist.total_cmp(&dots[b].dist)).then(a.cmp(&b))
    });
    out.clear();
    for i in order.iter().copied() {
        let name = dots[i].name.as_str();
        if out.iter().any(|&j| dots[j].name == name) {
            continue;
        }
        out.push(i);
        if out.len() == cap {
            break;
        }
    }
}

/// Copies the chosen dots into `slots`. The strings are replaced only when the set of names changes.
pub fn assign_kinds(dots: &[DotSeen], picked: &[usize], slots: &mut Vec<KindSlot>) {
    let same = slots.len() == picked.len() && picked.iter().zip(slots.iter()).all(|(i, s)| dots[*i].name == s.name);
    if same {
        for (slot, i) in slots.iter_mut().zip(picked) {
            slot.dist = dots[*i].dist;
            slot.at = dots[*i].at;
        }
        return;
    }
    slots.clear();
    for i in picked {
        let d = &dots[*i];
        slots.push(KindSlot { name: d.name.clone(), dist: d.dist, at: d.at });
    }
}

/// Where the current-square text sits: the top-right of the map, in the letter row. The tools button is below that row.
pub fn square_at(area: [f32; 4], text_w: f32) -> [f32; 2] {
    [(area[0] + area[2] - text_w - 6.0).max(area[0] + 2.0), area[1] + 2.0]
}

/// The map pixel at the centre of column `col` or row `row` (the same cell `Region::grid` names).
pub fn cell_centre(region: &Region, index: i32, column: bool) -> i32 {
    let origin = if column { region.ox } else { region.oy };
    origin as i32 + 16 + index * 32 + 16
}

/// Pins kept for one zone. A long-press drops one; the list renames, recolours and deletes.
pub const PIN_CAP: usize = 48;
/// Glyphs in a pin name. The game's own marker name is 15; this is a little longer and still one line.
pub const PIN_NAME: usize = 24;
/// Freehand strokes in one zone, and points across all of them.
pub const STROKE_CAP: usize = 32;
pub const POINT_CAP: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub x: f32,
    pub z: f32,
    pub colour: u8,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub colour: u8,
    pub pts: Vec<[f32; 2]>,
}

/// Beside `config.json`, not inside it. A missing directory is created on save.
pub fn marks_dir() -> std::path::PathBuf {
    crate::config::config_path()
        .parent()
        .map(|p| p.join("thor-map"))
        .unwrap_or_else(|| std::path::PathBuf::from("thor-map"))
}

fn zone_file(dir: &std::path::Path, zone: u16, kind: &str) -> std::path::PathBuf {
    dir.join(format!("z{zone:04}-{kind}.txt"))
}

pub fn pin_name(raw: &str) -> String {
    let mut s: String = raw.chars().filter(|c| !c.is_control()).take(PIN_NAME).collect();
    s = s.trim().to_string();
    if s.is_empty() { "Pin".into() } else { s }
}

/// A missing file, a non-UTF8 file, or a file of junk is an empty list. A bad line is skipped.
/// A file larger than [`FILE_CAP`] is read only up to that cap.
pub fn load_pins(dir: &std::path::Path, zone: u16) -> Vec<Pin> {
    let Some(text) = read_text(&zone_file(dir, zone, "pins")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        if out.len() >= PIN_CAP {
            break;
        }
        let mut parts = line.splitn(4, ' ');
        let (Some(xs), Some(zs), Some(cs), Some(name)) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(x), Ok(z), Ok(colour)) = (xs.parse::<f32>(), zs.parse::<f32>(), cs.parse::<u16>()) else {
            continue;
        };
        if !x.is_finite() || !z.is_finite() {
            continue;
        }
        out.push(Pin { x, z, colour: (colour as usize % PALETTE.len()) as u8, name: pin_name(name) });
    }
    out
}

pub fn save_pins(dir: &std::path::Path, zone: u16, pins: &[Pin]) -> bool {
    let mut text = String::new();
    for p in pins.iter().take(PIN_CAP) {
        text.push_str(&format!("{} {} {} {}\n", p.x, p.z, p.colour as usize % PALETTE.len(), pin_name(&p.name)));
    }
    write_text(&zone_file(dir, zone, "pins"), &text)
}

/// `S <colour>` starts a stroke. Following `x z` lines are its points. Junk lines are skipped.
pub fn load_strokes(dir: &std::path::Path, zone: u16) -> Vec<Stroke> {
    let Some(text) = read_text(&zone_file(dir, zone, "draw")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut points = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("S ") {
            if out.len() >= STROKE_CAP || points >= POINT_CAP {
                break;
            }
            let colour = rest.trim().parse::<u16>().unwrap_or(0);
            out.push(Stroke { colour: (colour as usize % PALETTE.len()) as u8, pts: Vec::new() });
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(xs), Some(zs)) = (parts.next(), parts.next()) else { continue };
        let (Ok(x), Ok(z)) = (xs.parse::<f32>(), zs.parse::<f32>()) else { continue };
        if !x.is_finite() || !z.is_finite() || points >= POINT_CAP {
            continue;
        }
        if let Some(s) = out.last_mut() {
            s.pts.push([x, z]);
            points += 1;
        }
    }
    out.retain(|s| s.pts.len() >= 2);
    out
}

pub fn save_strokes(dir: &std::path::Path, zone: u16, strokes: &[Stroke]) -> bool {
    let mut text = String::new();
    let mut points = 0usize;
    for s in strokes.iter().take(STROKE_CAP) {
        if points >= POINT_CAP {
            break;
        }
        text.push_str(&format!("S {}\n", s.colour as usize % PALETTE.len()));
        for p in &s.pts {
            if points >= POINT_CAP {
                break;
            }
            text.push_str(&format!("{} {}\n", p[0], p[1]));
            points += 1;
        }
    }
    write_text(&zone_file(dir, zone, "draw"), &text)
}

pub const HAB_KINDS: usize = 24;
pub const HAB_POINTS: usize = 40;
const HAB_MERGE: f32 = 8.0;

/// Where one monster kind has been seen. `hull` is the outline, rebuilt only when a point is added.
#[derive(Clone, Debug, PartialEq)]
pub struct Habitat {
    pub name: String,
    pub points: Vec<(f32, f32)>,
    pub hull: Vec<(f32, f32)>,
}

/// `K name` starts a kind. Following `x z` lines are places it stood. Junk is skipped.
pub fn load_habitat(dir: &std::path::Path, zone: u16) -> Vec<Habitat> {
    let Some(text) = read_text(&zone_file(dir, zone, "habitat")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cur: Option<Habitat> = None;
    let finish = |out: &mut Vec<Habitat>, mut h: Habitat| {
        // A kind with no points would take a slot and never draw. Drop it.
        if h.name.is_empty() || h.points.is_empty() || out.len() >= HAB_KINDS {
            return;
        }
        rebuild_hull(&mut h);
        out.push(h);
    };
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("K ") {
            if let Some(h) = cur.take() {
                finish(&mut out, h);
            }
            if out.len() >= HAB_KINDS {
                break;
            }
            cur = Some(Habitat { name: clip_name(name, 48), points: Vec::new(), hull: Vec::new() });
            continue;
        }
        let Some(h) = cur.as_mut() else { continue };
        if h.points.len() >= HAB_POINTS {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(xs), Some(zs)) = (parts.next(), parts.next()) else { continue };
        let (Ok(x), Ok(z)) = (xs.parse::<f32>(), zs.parse::<f32>()) else { continue };
        if x.is_finite() && z.is_finite() {
            h.points.push((x, z));
        }
    }
    if let Some(h) = cur {
        finish(&mut out, h);
    }
    out
}

pub fn save_habitat(dir: &std::path::Path, zone: u16, kinds: &[Habitat]) -> bool {
    let mut text = String::new();
    for k in kinds.iter().take(HAB_KINDS) {
        let name = clip_name(&k.name, 48);
        if name.is_empty() {
            continue;
        }
        text.push_str("K ");
        text.push_str(&name);
        text.push('\n');
        for &(x, z) in k.points.iter().take(HAB_POINTS) {
            text.push_str(&format!("{x} {z}\n"));
        }
    }
    write_text(&zone_file(dir, zone, "habitat"), &text)
}

/// Drops one zone's file, or every habitat file when `zone` is none. A missing directory is fine.
pub fn forget_habitat(dir: &std::path::Path, zone: Option<u16>) {
    if let Some(z) = zone {
        let _ = std::fs::remove_file(zone_file(dir, z, "habitat"));
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let name = ent.file_name();
        let s = name.to_string_lossy();
        if s.starts_with('z') && s.ends_with("-habitat.txt") {
            let _ = std::fs::remove_file(ent.path());
        }
    }
}

/// Remembers a place a kind stood. A point within eight yalms of one already kept is not a new point.
pub fn note_habitat(kinds: &mut Vec<Habitat>, name: &str, x: f32, z: f32) -> bool {
    note_habitats(kinds, &[(name, x, z)])
}

/// Remembers every spot from one look at the zone. A kind that is in `spots` is not evicted to make
/// room for another, so a full list of visible kinds does not rewrite the file every frame. A point
/// that a visible mob is still standing on is not the one dropped when a kind is full.
pub fn note_habitats(kinds: &mut Vec<Habitat>, spots: &[(&str, f32, f32)]) -> bool {
    // Present names and each name's spots, once. `note_one` used to scan `spots` again for every kind and point.
    let mut present = std::collections::HashSet::with_capacity(spots.len());
    let mut by_name: std::collections::HashMap<&str, Vec<(f32, f32)>> =
        std::collections::HashMap::with_capacity(spots.len());
    for &(name, x, z) in spots {
        present.insert(clip_name(name, 48));
        by_name.entry(name).or_default().push((x, z));
    }
    let mut changed = false;
    for &(name, x, z) in spots {
        let near = by_name.get(name).map(Vec::as_slice).unwrap_or(&[]);
        if note_one(kinds, name, x, z, &present, near) {
            changed = true;
        }
    }
    changed
}

/// `stored` is already clipped. True when `raw`, trimmed and with controls removed, is that name.
fn clipped_eq(stored: &str, raw: &str) -> bool {
    stored.chars().eq(raw.trim().chars().filter(|c| !c.is_control()).take(48))
}

fn note_one(
    kinds: &mut Vec<Habitat>,
    name: &str,
    x: f32,
    z: f32,
    present: &std::collections::HashSet<String>,
    near_spots: &[(f32, f32)],
) -> bool {
    if !x.is_finite() || !z.is_finite() || !name.trim().chars().any(|c| !c.is_control()) {
        return false;
    }
    let idx = if let Some(i) = kinds.iter().position(|k| clipped_eq(&k.name, name)) {
        i
    } else if kinds.len() >= HAB_KINDS {
        let Some(drop) = kinds.iter().position(|k| !present.contains(k.name.as_str())) else {
            return false;
        };
        kinds.remove(drop);
        kinds.push(Habitat { name: clip_name(name, 48), points: Vec::new(), hull: Vec::new() });
        kinds.len() - 1
    } else {
        kinds.push(Habitat { name: clip_name(name, 48), points: Vec::new(), hull: Vec::new() });
        kinds.len() - 1
    };
    // Most recently seen at the end, so the next eviction takes the oldest kind that is not on screen.
    if idx + 1 != kinds.len() {
        let k = kinds.remove(idx);
        kinds.push(k);
    }
    let k = kinds.last_mut().unwrap();
    if k.points.iter().any(|p| (p.0 - x).hypot(p.1 - z) < HAB_MERGE) {
        return false;
    }
    if k.points.len() >= HAB_POINTS {
        let near = |p: &(f32, f32)| near_spots.iter().any(|s| (s.0 - p.0).hypot(s.1 - p.1) < HAB_MERGE);
        let Some(drop) = k.points.iter().position(|p| !near(p)) else {
            return false;
        };
        k.points.remove(drop);
    }
    k.points.push((x, z));
    rebuild_hull(k);
    true
}

fn rebuild_hull(h: &mut Habitat) {
    h.hull.clear();
    if h.points.len() < 3 {
        h.hull.extend(h.points.iter().copied());
        return;
    }
    let mut pts = h.points.clone();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pts.dedup_by(|a, b| (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05);
    // Three copies of one point used to fall through and pop an empty hull.
    if pts.len() < 3 {
        h.hull.extend(pts);
        return;
    }
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut lower = Vec::new();
    for p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.0 {
            lower.pop();
        }
        lower.push(*p);
    }
    let mut upper = Vec::new();
    for p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.0 {
            upper.pop();
        }
        upper.push(*p);
    }
    lower.pop();
    upper.pop();
    h.hull = lower;
    h.hull.extend(upper);
}

/// 1 clears the zone on screen, 2 clears every zone. The map reads it once.
static HABITAT_RESET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn ask_habitat_reset(which: u8) {
    if which == 1 || which == 2 {
        HABITAT_RESET.store(which, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn take_habitat_reset() -> u8 {
    HABITAT_RESET.swap(0, std::sync::atomic::Ordering::Relaxed)
}

/// Bytes read from a marks file. The save side is already capped; this stops a huge or corrupt file
/// from being pulled into memory on the UI thread.
const FILE_CAP: u64 = 64 * 1024;

fn clip_name(raw: &str, n: usize) -> String {
    raw.trim().chars().filter(|c| !c.is_control()).take(n).collect()
}

fn read_text(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(FILE_CAP).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 >= FILE_CAP
        && let Some(i) = buf.iter().rposition(|b| *b == b'\n')
    {
        buf.truncate(i);
    }
    String::from_utf8(buf).ok()
}

/// Writes `text` to a sibling temp file and renames it over `path`, so a kill mid-write leaves the
/// previous file instead of a truncated one.
fn write_text(path: &std::path::Path, text: &str) -> bool {
    let Some(parent) = path.parent() else { return false };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp_name);
    if std::fs::write(&tmp, text).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// The minimap already builds a dot list each frame. Pins are a few more entries on that list.
/// Drawings are polylines, which that list cannot hold, so they stay on the bottom screen.
struct MiniPins {
    zone: u16,
    dots: Vec<(f32, f32, u32, bool)>,
}

static MINI_PINS: std::sync::Mutex<MiniPins> = std::sync::Mutex::new(MiniPins { zone: u16::MAX, dots: Vec::new() });

pub fn pin_argb(colour: u8) -> u32 {
    let c = PALETTE[colour as usize % PALETTE.len()];
    let ch = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u32;
    0x8000_0000 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2])
}

pub fn mini_pins(zone: u16) -> Vec<(f32, f32, u32, bool)> {
    MINI_PINS.lock().ok().filter(|g| g.zone == zone).map(|g| g.dots.clone()).unwrap_or_default()
}

/// World `(dx, dz)`. `+z` is north, matching the map picture (`mpy = -z`) and the grid rows.
/// Callers pass world deltas, including the guide line and quest distance. Eight names, 45 degrees each.
pub fn bearing(dx: f32, dz: f32) -> &'static str {
    if !dx.is_finite() || !dz.is_finite() || (dx == 0.0 && dz == 0.0) {
        return "";
    }
    let deg = dx.atan2(dz).to_degrees();
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let i = ((deg + 22.5).rem_euclid(360.0) / 45.0) as usize % 8;
    NAMES[i]
}

/// Flat distance in yalms, the same (x, z) distance Wide Scan prints.
pub fn yalms(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

/// A tracked point on the picture. `at` when it is on the map, `edge` when the arrow sits on the border.
#[derive(Clone, Copy, Debug)]
pub struct TrackSpot {
    pub dist: f32,
    pub at: Option<[f32; 2]>,
    pub edge: Option<[f32; 2]>,
    pub dir: [f32; 2],
}

/// `from` is the player arrow, `to` is the target, both in layout pixels. `dist` is the yalms already measured.
pub fn track_spot(from: [f32; 2], to: [f32; 2], area: [f32; 4], dist: f32) -> TrackSpot {
    let aim = |a: [f32; 2], b: [f32; 2]| {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx.hypot(dy).max(0.001);
        [dx / len, dy / len]
    };
    let inside = to[0] >= area[0] + 4.0
        && to[1] >= area[1] + 4.0
        && to[0] <= area[0] + area[2] - 4.0
        && to[1] <= area[1] + area[3] - 4.0;
    if inside {
        return TrackSpot { dist, at: Some(to), edge: None, dir: aim(from, to) };
    }
    let inset = 12.0;
    let (left, top) = (area[0] + inset, area[1] + inset);
    let (right, bottom) = (area[0] + area[2] - inset, area[1] + area[3] - inset);
    // A map shorter than the inset has no box to hit. The arrow still has to be a finite point.
    if left > right || top > bottom {
        let c = [area[0] + area[2] * 0.5, area[1] + area[3] * 0.5];
        return TrackSpot { dist, at: None, edge: Some(c), dir: aim(from, to) };
    }
    // Cast from inside the box. A player arrow already off the same side as the target used to
    // miss every edge and then treat `f32::MAX` as a hit, which is infinite.
    let origin = [from[0].clamp(left, right), from[1].clamp(top, bottom)];
    let dx = to[0] - origin[0];
    let dy = to[1] - origin[1];
    let mut t_hit = f32::INFINITY;
    if dx.abs() > 1e-4 {
        for edge_x in [left, right] {
            let t = (edge_x - origin[0]) / dx;
            if t > 0.0 {
                let y = origin[1] + t * dy;
                if y >= top && y <= bottom {
                    t_hit = t_hit.min(t);
                }
            }
        }
    }
    if dy.abs() > 1e-4 {
        for edge_y in [top, bottom] {
            let t = (edge_y - origin[1]) / dy;
            if t > 0.0 {
                let x = origin[0] + t * dx;
                if x >= left && x <= right {
                    t_hit = t_hit.min(t);
                }
            }
        }
    }
    let edge = if t_hit.is_finite() {
        [origin[0] + t_hit * dx, origin[1] + t_hit * dy]
    } else {
        [to[0].clamp(left, right), to[1].clamp(top, bottom)]
    };
    TrackSpot { dist, at: None, edge: Some(edge), dir: aim(origin, to) }
}

struct PartyFix {
    id: u32,
    zone: u16,
    x: f32,
    z: f32,
    at: std::time::Instant,
}

/// How long a MapGroup position is drawn after it arrives. Older than this, it is not a position.
pub const PARTY_FIX_SECS: u64 = 30;

/// World positions from s2c 0x0A0. The companion never asks for them.
static PARTY_FIX: std::sync::Mutex<Vec<PartyFix>> = std::sync::Mutex::new(Vec::new());

/// Bumped when the cache changes, so an idle map redraws a new position.
static PARTY_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn bump_party() {
    PARTY_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn party_gen() -> u64 {
    PARTY_GEN.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn note_party(id: u32, zone: u16, x: f32, z: f32) {
    note_party_at(id, zone, x, z, std::time::Instant::now());
}

pub fn note_party_at(id: u32, zone: u16, x: f32, z: f32, at: std::time::Instant) {
    if !x.is_finite() || !z.is_finite() {
        return;
    }
    let Ok(mut g) = PARTY_FIX.lock() else { return };
    if let Some(p) = g.iter_mut().find(|p| p.id == id) {
        p.zone = zone;
        p.x = x;
        p.z = z;
        p.at = at;
        bump_party();
        return;
    }
    if g.len() >= 18 {
        g.remove(0);
    }
    g.push(PartyFix { id, zone, x, z, at });
    bump_party();
}

pub fn party_at(id: u32, zone: u16) -> Option<(f32, f32)> {
    party_at_by(id, zone, std::time::Instant::now())
}

/// The cached spot, unless it is older than [`PARTY_FIX_SECS`] at `now`.
pub fn party_at_by(id: u32, zone: u16, now: std::time::Instant) -> Option<(f32, f32)> {
    let age = std::time::Duration::from_secs(PARTY_FIX_SECS);
    PARTY_FIX.lock().ok().and_then(|g| {
        g.iter()
            .find(|p| p.id == id && p.zone == zone && now.saturating_duration_since(p.at) <= age)
            .map(|p| (p.x, p.z))
    })
}

/// Serialises tests that share [`PARTY_FIX`].
#[cfg(test)]
pub(crate) fn party_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Drops every cached position. A zone change, a relog, and leaving the world all call this.
pub fn clear_party() {
    let Ok(mut g) = PARTY_FIX.lock() else { return };
    if g.is_empty() {
        return;
    }
    g.clear();
    bump_party();
}

/// Drops fixes whose id is gone, or whose zone is no longer that member's zone.
pub fn prune_party(live: &[(u32, u16)]) {
    let Ok(mut g) = PARTY_FIX.lock() else { return };
    let before = g.len();
    g.retain(|p| live.iter().any(|&(id, zone)| id == p.id && zone == p.zone));
    if g.len() != before {
        bump_party();
    }
}

/// Pins, and the tracked point drawn larger (`target`).
pub fn publish_marks(zone: u16, pins: &[Pin], track: Option<(f32, f32)>) {
    let mut dots: Vec<(f32, f32, u32, bool)> =
        pins.iter().take(PIN_CAP).map(|p| (p.x, p.z, pin_argb(p.colour), false)).collect();
    if let Some((x, z)) = track {
        dots.push((x, z, 0x80e0_4040, true));
    }
    if let Ok(mut g) = MINI_PINS.lock() {
        g.zone = zone;
        g.dots = dots;
    }
}

/// The pins list over a short map. `f32::clamp` panics when its lower bound is above its upper bound,
/// which a map under 40 px tall used to hit.
/// The pins list, starting at `below` (under the control stack) and ending by `floor` (the bar's top).
pub fn pin_panel_rect(area: [f32; 4], below: f32, floor: f32) -> [f32; 4] {
    let w = area[2].min(300.0).max(40.0).min(area[2].max(1.0));
    let top = below.max(area[1]);
    let limit = if floor > top + 1.0 { floor.min(area[1] + area[3]) } else { area[1] + area[3] };
    let room = (limit - top).max(1.0);
    let want = area[3] * 0.7;
    let h = if room < 36.0 { room } else { want.clamp(36.0, room) };
    [area[0] + 2.0, top, w, h]
}

/// How a walk search ended. `Working` means another step can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathEnd {
    Working,
    Found,
    Blocked,
    Capped,
}

/// Cells expanded on one guide line, and how long one step may run. The search is the same A* as
/// `entry::zone_path` (1-unit cells, `Ground::walk` as the edge test) with a much smaller cap.
pub const GUIDE_NODE_CAP: usize = 800;
pub const GUIDE_STEP_NODES: usize = 40;
pub const GUIDE_STEP_MS: u128 = 2;
/// The cached path is kept until the player or the target moves this many yalms.
pub const GUIDE_MOVE: f32 = 4.0;

const WALK_DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

fn cell_of(x: f32, z: f32) -> (i32, i32) {
    (x.round() as i32, z.round() as i32)
}

fn cell_dist(a: (i32, i32), b: (i32, i32)) -> f32 {
    ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32)
}

/// A* over 1-unit cells. `walk(from, to)` is `Ground::walk`: the step is open when it lands within
/// 0.15 of `to`. Spread `step` across frames. A cap or a wall leaves [`PathEnd::Capped`] or
/// [`PathEnd::Blocked`] and an empty path, which the map draws as a straight line.
pub struct WalkSearch {
    goal: (i32, i32),
    pos: std::collections::HashMap<(i32, i32), [f32; 3]>,
    cost: std::collections::HashMap<(i32, i32), f32>,
    came: std::collections::HashMap<(i32, i32), (i32, i32)>,
    open: std::collections::BinaryHeap<(std::cmp::Reverse<i64>, (i32, i32))>,
    closed: std::collections::HashSet<(i32, i32)>,
    expanded: usize,
    node_cap: usize,
    end: Option<PathEnd>,
    path: Vec<(f32, f32)>,
}

impl WalkSearch {
    pub fn begin(from: [f32; 3], to: [f32; 2], node_cap: usize) -> Self {
        let s0 = cell_of(from[0], from[2]);
        let goal = cell_of(to[0], to[1]);
        let mut pos = std::collections::HashMap::new();
        pos.insert(s0, from);
        let mut cost = std::collections::HashMap::new();
        cost.insert(s0, 0.0);
        let mut open = std::collections::BinaryHeap::new();
        open.push((std::cmp::Reverse((cell_dist(s0, goal) * 100.0) as i64), s0));
        let mut s = Self {
            goal,
            pos,
            cost,
            came: std::collections::HashMap::new(),
            open,
            closed: std::collections::HashSet::new(),
            expanded: 0,
            node_cap: node_cap.max(1),
            end: None,
            path: Vec::new(),
        };
        if s0 == goal || cell_dist(s0, goal) < 1.5 {
            s.path = vec![(from[0], from[2]), (to[0], to[1])];
            s.end = Some(PathEnd::Found);
        }
        s
    }

    pub fn path(&self) -> &[(f32, f32)] {
        &self.path
    }

    pub fn step(
        &mut self,
        nodes: usize,
        millis: u128,
        walk: &mut dyn FnMut([f32; 3], [f32; 3]) -> [f32; 3],
    ) -> PathEnd {
        if let Some(end) = self.end {
            return end;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(millis.max(1) as u64);
        let budget = nodes.max(1);
        let mut n = 0usize;
        let mut stale = 0usize;
        while n < budget {
            if n > 0 && std::time::Instant::now() >= deadline {
                return PathEnd::Working;
            }
            if self.expanded >= self.node_cap {
                self.end = Some(PathEnd::Capped);
                self.path.clear();
                return PathEnd::Capped;
            }
            let Some((_, c)) = self.open.pop() else {
                self.end = Some(PathEnd::Blocked);
                self.path.clear();
                return PathEnd::Blocked;
            };
            if !self.closed.insert(c) {
                stale += 1;
                if stale > budget.saturating_mul(4) {
                    return PathEnd::Working;
                }
                continue;
            }
            if c == self.goal || cell_dist(c, self.goal) < 1.5 {
                self.finish(c, walk);
                return PathEnd::Found;
            }
            self.expanded += 1;
            n += 1;
            let p = self.pos[&c];
            let g0 = self.cost[&c];
            for (dx, dz) in WALK_DIRS {
                let next = (c.0 + dx, c.1 + dz);
                let want = [next.0 as f32, p[1], next.1 as f32];
                let got = walk(p, want);
                if !got[0].is_finite() || !got[2].is_finite() {
                    continue;
                }
                if (got[0] - want[0]).hypot(got[2] - want[2]) > 0.15 {
                    continue;
                }
                let g = g0 + ((dx * dx + dz * dz) as f32).sqrt();
                if self.cost.get(&next).is_some_and(|&old| g >= old - 1e-3) {
                    continue;
                }
                self.cost.insert(next, g);
                self.pos.insert(next, got);
                self.came.insert(next, c);
                let key = ((g + cell_dist(next, self.goal)) * 100.0) as i64;
                self.open.push((std::cmp::Reverse(key), next));
            }
        }
        PathEnd::Working
    }

    fn finish(&mut self, end_cell: (i32, i32), walk: &mut dyn FnMut([f32; 3], [f32; 3]) -> [f32; 3]) {
        let mut cells = vec![end_cell];
        let mut c = end_cell;
        for _ in 0..=self.node_cap {
            let Some(&p) = self.came.get(&c) else { break };
            cells.push(p);
            c = p;
        }
        cells.reverse();
        let mut keep = vec![0usize];
        let mut i = 0usize;
        let mut checks = 0usize;
        while i + 1 < cells.len() {
            let mut j = i + 1;
            while j + 1 < cells.len() && checks < 48 {
                checks += 1;
                let (a, b) = (self.pos[&cells[i]], self.pos[&cells[j + 1]]);
                let got = walk(a, b);
                if (got[0] - b[0]).hypot(got[2] - b[2]) > 0.15 {
                    break;
                }
                j += 1;
            }
            keep.push(j);
            i = j;
            if checks >= 48 {
                break;
            }
        }
        if i + 1 < cells.len() {
            for k in (i + 1)..cells.len() {
                keep.push(k);
            }
        }
        self.path = keep
            .into_iter()
            .map(|k| {
                let p = self.pos[&cells[k]];
                (p[0], p[2])
            })
            .collect();
        self.end = Some(PathEnd::Found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jugner Forest, the values `map::jugner_region` checks: scale 1, origin (-264, -256).
    fn jugner() -> Region {
        Region { zone: 104, key: 0, num: 0, flags: 0, scale: 1, ki: 1, file: 5, ox: -264, oy: -256 }
    }

    #[test]
    fn squares_match_the_games_grid() {
        let r = jugner();
        assert_eq!(r.px(-200.0, -1050.0), (-39, 209));
        assert_eq!(r.grid(-39, 209), "(G-15)");
        let at = square(true, Some(r), -200.0, -1050.0);
        assert_eq!(at.text(), "(G-15)");
        let (px, py) = (-264 + 16 + 6 * 32, -256 + 16 + 8 * 32);
        assert_eq!(r.grid(px, py), "(G-9)");
        // A pixel inside that cell is the same square the corner prints.
        let g9 = Square::At { col: 6, row: 8, ox: r.ox, oy: r.oy };
        assert_eq!(g9.text(), "(G-9)");
        assert_eq!(square(false, Some(r), -200.0, -1050.0), Square::Hidden);
        assert_eq!(square(true, None, -200.0, -1050.0).text(), "(?-?)");
    }

    #[test]
    fn axis_labels_sit_on_the_cells_the_game_names() {
        let r = jugner();
        let area = [0.0, 0.0, 480.0, 360.0];
        // Whole map, no pan: every cell centre of the 512 image is on the picture.
        let xf = xform(&r, area, 512.0, [0.0, 0.0], (0.0, 0.0));
        let mut labels = Vec::new();
        place_axes(&r, &xf, area, true, [0.0; 4], &mut labels);
        let g = labels.iter().find(|l| l.column && l.text == "G").expect("column G");
        assert_eq!(g.cell.0, 6);
        assert_eq!(cell_centre(&r, 6, true), -264 + 16 + 6 * 32 + 16);
        // The letter's screen x is the cell centre. Standing in that cell is column G.
        let centre = cell_centre(&r, 6, true);
        let screen = xf.screen(centre as f32, r.oy as f32);
        assert!((g.at[0] - screen[0]).abs() < 0.01, "{} vs {}", g.at[0], screen[0]);
        assert!((g.at[1] - area[1] - 1.0).abs() < 0.01);
        let sample = r.grid(centre, -256 + 16 + 8 * 32);
        assert!(sample.starts_with("(G-"), "{sample}");

        let nine = labels.iter().find(|l| !l.column && l.text == "9").expect("row 9");
        assert_eq!(nine.cell.1, 8);
        let row_c = cell_centre(&r, 8, false);
        let screen = xf.screen(r.ox as f32, row_c as f32);
        assert!((nine.at[1] - screen[1]).abs() < 0.01);
        assert!((nine.at[0] - 1.0).abs() < 0.01);
        assert_eq!(r.grid(-264 + 16 + 6 * 32, row_c), "(G-9)");
    }

    #[test]
    fn labels_follow_pan_and_zoom() {
        let r = jugner();
        let area = [10.0, 20.0, 400.0, 300.0];
        let mut still = Vec::new();
        let mut moved = Vec::new();
        let a = xform(&r, area, 512.0, [0.0, 0.0], (-200.0, -1050.0));
        let b = xform(&r, area, 512.0, [30.0, -12.0], (-200.0, -1050.0));
        place_axes(&r, &a, area, true, [0.0; 4], &mut still);
        place_axes(&r, &b, area, true, [0.0; 4], &mut moved);
        let ga = still.iter().find(|l| l.text == "G" && l.column).unwrap();
        let gb = moved.iter().find(|l| l.text == "G" && l.column).unwrap();
        assert!((ga.at[0] - gb.at[0] - 30.0).abs() < 0.01, "pan slides the letter");
        // A closer zoom (half the span) doubles the gap between G and H.
        let close = xform(&r, area, 256.0, [0.0, 0.0], (-200.0, -1050.0));
        let mut near = Vec::new();
        place_axes(&r, &close, area, true, [0.0; 4], &mut near);
        let gap = |ls: &[AxisLabel]| {
            let g = ls.iter().find(|l| l.text == "G" && l.column).unwrap().at[0];
            let h = ls.iter().find(|l| l.text == "H" && l.column).unwrap().at[0];
            h - g
        };
        assert!((gap(&near) - 2.0 * gap(&still)).abs() < 0.05, "zoom spreads the cells");
    }

    #[test]
    fn a_name_keeps_its_colour_and_the_palette_is_distinct() {
        assert_eq!(colour_index("Goblin"), colour_index("Goblin"));
        assert_eq!(dot_rgba("Leech"), dot_rgba("Leech"));
        let mut seen = std::collections::BTreeSet::new();
        for name in [
            "Goblin",
            "Leech",
            "Crab",
            "Bee",
            "Bat",
            "Rabbit",
            "Sheep",
            "Worm",
            "Funguar",
            "Sapling",
            "Orc",
            "Yagudo",
            "Quadav",
            "Antica",
            "Gigas",
            "Mandragora",
        ] {
            seen.insert(colour_index(name));
            assert_eq!(colour_index(name), colour_index(&name.to_string()));
        }
        assert!(seen.len() >= 8, "the names spread across the palette, got {}", seen.len());
        for i in 0..PALETTE.len() {
            for j in i + 1..PALETTE.len() {
                let d = (0..3).map(|c| (PALETTE[i][c] - PALETTE[j][c]).abs()).fold(0.0f32, f32::max);
                assert!(d >= 0.12, "palette {i} and {j} are too close ({d})");
            }
        }
    }

    #[test]
    fn map_ink_clears_the_parchment() {
        let shown = |ink: [u8; 4]| [ink[2] as f32 / 128.0, ink[1] as f32 / 128.0, ink[0] as f32 / 128.0];
        let lead = |rgb: [f32; 3]| (0..3).max_by(|&a, &b| rgb[a].total_cmp(&rgb[b])).unwrap();
        let margin = |rgb: [f32; 3]| {
            let i = lead(rgb);
            rgb[i] - (0..3).filter(|&k| k != i).map(|k| rgb[k]).fold(0.0, f32::max)
        };
        for (i, dot) in PALETTE.iter().enumerate() {
            let ink = ink_rgba(*dot);
            assert_eq!(ink[3], 0x80, "palette {i} alpha");
            let rgb = shown(ink);
            for c in 0..3 {
                assert!(rgb[c] <= dot[c] + 1.0 / 128.0, "palette {i} ink is lighter than the dot");
            }
            let src = [dot[0], dot[1], dot[2]];
            assert!(margin(src) > 0.05, "palette {i} is chromatic");
            assert_eq!(lead(rgb), lead(src), "palette {i} keeps its strongest channel");
            let k = contrast_on(ink, PAPER_RGB);
            assert!(k >= 4.5, "palette {i} contrast {k}");
        }
        // The party dots are brighter than the kind palette. They still have to read.
        for (name, dot) in [("party", PARTY_DOT_RGBA), ("alliance", ALLIANCE_DOT_RGBA)] {
            let ink = ink_rgba(dot);
            assert_eq!(ink[3], 0x80, "{name}");
            let src = [dot[0], dot[1], dot[2]];
            assert_eq!(lead(shown(ink)), lead(src), "{name} keeps its strongest channel");
            assert!(contrast_on(ink, PAPER_RGB) >= 4.5, "{name}");
        }
        let white = ink_rgba([1.0, 1.0, 1.0, 1.0]);
        assert_eq!(white[3], 0x80);
        assert!(contrast_on(white, PAPER_RGB) >= 4.5);
        for ink in [MAP_INK, NM_INK, NM_SCAN_INK] {
            assert_eq!(ink[3], 0x80);
        }
        assert!(contrast_on(MAP_INK, PAPER_RGB) >= 4.5);
        assert!(contrast_on(MAP_INK, CARD_RGB) >= 4.5);
        let live_k = contrast_on(NM_INK, PAPER_RGB);
        let scan_k = contrast_on(NM_SCAN_INK, PAPER_RGB);
        assert!(live_k >= 4.5 && scan_k >= 4.5, "{live_k} {scan_k}");
        assert!(scan_k < live_k, "Wide Scan is the quieter red: {scan_k} vs {live_k}");
        assert!(contrast_on(NM_INK, NM_CHIP_RGB) >= 4.5);
        assert!(contrast_on(NM_SCAN_INK, NM_CHIP_RGB) >= 4.5);
        assert!(NM_INK[2] > NM_INK[0] && NM_INK[2] > NM_INK[1], "an NM stays red");
        assert!(NM_SCAN_INK[2] > NM_SCAN_INK[0] && NM_SCAN_INK[2] > NM_SCAN_INK[1], "a scan stays red");
        assert_ne!(NM_INK, NM_SCAN_INK);
        // About #111: 0x09 / 0x80 of full is just under 18/255.
        assert!(MAP_INK[0] <= 0x12 && MAP_INK[1] <= 0x12 && MAP_INK[2] <= 0x12);
    }

    fn seen(name: &str, dist: f32) -> DotSeen {
        DotSeen {
            id: 0,
            name: name.into(),
            dist,
            at: [dist, 0.0],
            x: 0.0,
            z: 0.0,
            monster: true,
            nm: false,
            live: true,
            claimed: false,
            aggro: false,
        }
    }

    #[test]
    fn labels_cap_at_eight_nearest_kinds_on_the_closest_dot() {
        let mut dots = Vec::new();
        // Two of kind A: the farther one must not take the label.
        dots.push(seen("A", 9.0));
        dots.push(seen("A", 1.0));
        for (n, name) in ["B", "C", "D", "E", "F", "G", "H", "I", "J"].iter().enumerate() {
            dots.push(seen(name, 2.0 + n as f32));
        }
        let mut order = Vec::new();
        let mut out = Vec::new();
        nearest_monsters(&dots, KIND_CAP, &mut order, &mut out);
        assert_eq!(out.len(), KIND_CAP);
        assert_eq!(dots[out[0]].name, "A");
        assert_eq!(dots[out[0]].dist, 1.0, "the label sits on the nearer A");
        let names: Vec<_> = out.iter().map(|&i| dots[i].name.as_str()).collect();
        assert!(!names.contains(&"J"), "the farthest kind is past the cap: {names:?}");
        assert!(names.contains(&"B") && names.contains(&"H"));
        // An NM is not one of the eight.
        dots.push(DotSeen { nm: true, name: "Leaping Lizzy".into(), dist: 0.1, ..seen("x", 0.1) });
        nearest_monsters(&dots, KIND_CAP, &mut order, &mut out);
        assert!(out.iter().all(|&i| dots[i].name != "Leaping Lizzy"));
        let mut slots = Vec::new();
        assign_kinds(&dots, &out, &mut slots);
        let again = slots.clone();
        assign_kinds(&dots, &out, &mut slots);
        assert_eq!(slots.len(), again.len());
        assert!(slots.iter().zip(&again).all(|(a, b)| a.name == b.name));
    }

    #[test]
    fn a_track_ring_reports_flat_distance_and_an_edge_arrow() {
        assert!((yalms((0.0, 0.0), (3.0, 4.0)) - 5.0).abs() < 0.001);
        let area = [0.0, 0.0, 200.0, 100.0];
        let on = track_spot([100.0, 50.0], [120.0, 60.0], area, 5.0);
        assert!(on.at == Some([120.0, 60.0]) && on.edge.is_none());
        assert!((on.dist - 5.0).abs() < 0.001);
        let off = track_spot([100.0, 50.0], [400.0, 50.0], area, 80.0);
        let edge = off.edge.expect("an arrow on the edge");
        assert!(off.at.is_none());
        assert!((edge[0] - 188.0).abs() < 0.5 && (edge[1] - 50.0).abs() < 0.5, "{edge:?}");
        assert!(off.dir[0] > 0.9, "the arrow points toward the target");
    }

    #[test]
    fn a_bearing_uses_north_as_plus_z() {
        assert_eq!(bearing(0.0, 10.0), "N");
        assert_eq!(bearing(10.0, 0.0), "E");
        assert_eq!(bearing(0.0, -10.0), "S");
        assert_eq!(bearing(-10.0, 0.0), "W");
        assert_eq!(bearing(10.0, 10.0), "NE");
    }

    #[test]
    fn a_party_position_is_remembered_for_that_zone() {
        let _hold = party_test_lock();
        note_party(0xabc, 104, 12.0, -4.0);
        assert_eq!(party_at(0xabc, 104), Some((12.0, -4.0)));
        assert_eq!(party_at(0xabc, 105), None);
        note_party(0xabc, 104, 3.0, 5.0);
        assert_eq!(party_at(0xabc, 104), Some((3.0, 5.0)));
    }

    #[test]
    fn habitats_round_trip_and_a_bad_file_is_empty() {
        let dir = std::env::temp_dir().join(format!(
            "thor-hab-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let mut kinds = Vec::new();
        assert!(note_habitat(&mut kinds, "Goblin", 0.0, 0.0));
        assert!(!note_habitat(&mut kinds, "Goblin", 3.0, 1.0), "inside eight yalms merges");
        assert!(note_habitat(&mut kinds, "Goblin", 40.0, 0.0));
        assert!(note_habitat(&mut kinds, "Goblin", 40.0, 40.0));
        assert!(note_habitat(&mut kinds, "Goblin", 0.0, 40.0));
        assert!(note_habitat(&mut kinds, "Goblin", 20.0, 20.0), "the middle is kept as a point");
        assert_eq!(kinds[0].hull.len(), 4, "the middle is inside the outline");
        assert!(save_habitat(&dir, 104, &kinds));
        let loaded = load_habitat(&dir, 104);
        assert_eq!(loaded[0].name, "Goblin");
        assert_eq!(loaded[0].points.len(), 5);
        assert_eq!(loaded[0].hull.len(), 4);
        std::fs::write(zone_file(&dir, 104, "habitat"), [0xff, 0xfe]).unwrap();
        assert!(load_habitat(&dir, 104).is_empty(), "a non-UTF8 file loads empty");
        std::fs::write(zone_file(&dir, 104, "habitat"), "not a habitat\n").unwrap();
        assert!(load_habitat(&dir, 104).is_empty());
        assert!(save_habitat(&dir, 104, &kinds));
        assert!(save_habitat(&dir, 105, &kinds));
        forget_habitat(&dir, Some(104));
        assert!(load_habitat(&dir, 104).is_empty());
        assert!(!load_habitat(&dir, 105).is_empty());
        forget_habitat(&dir, None);
        assert!(load_habitat(&dir, 105).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn scratch() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "thor-map-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_point_on_the_picture_comes_back_as_the_same_world_point() {
        let r = jugner();
        let xf = xform(&r, [0.0, 0.0, 400.0, 300.0], 512.0, [12.0, -8.0], (-200.0, -1050.0));
        let at = xf.world(40.0, -80.0);
        let (x, z) = xf.ground(at);
        assert!((x - 40.0).abs() < 0.02 && (z + 80.0).abs() < 0.02, "{x} {z}");
    }

    #[test]
    fn pins_and_strokes_round_trip_and_a_bad_file_is_empty() {
        let dir = scratch();
        let pins = vec![
            Pin { x: -12.5, z: 40.0, colour: 3, name: "Camp".into() },
            Pin { x: 1.0, z: -2.0, colour: 99, name: "  Gate\n".into() },
        ];
        assert!(save_pins(&dir, 104, &pins));
        let back = load_pins(&dir, 104);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].name, "Camp");
        assert_eq!(back[1].name, "Gate");
        assert_eq!(back[1].colour, (99 % PALETTE.len()) as u8);
        assert!(load_pins(&dir, 999).is_empty(), "a missing file is an empty list");
        std::fs::write(dir.join("z0104-pins.txt"), [0xff, 0xfe]).unwrap();
        assert!(load_pins(&dir, 104).is_empty(), "a non-UTF8 file is empty");
        std::fs::write(dir.join("z0104-pins.txt"), b"not a pin\n1.5 2.5 1 Spring\n???\n").unwrap();
        let kept = load_pins(&dir, 104);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].name, "Spring");

        let strokes = vec![Stroke { colour: 2, pts: vec![[0.0, 0.0], [1.0, 2.0], [3.0, 4.0]] }];
        assert!(save_strokes(&dir, 104, &strokes));
        assert_eq!(load_strokes(&dir, 104), strokes);
        std::fs::write(dir.join("z0104-draw.txt"), b"S 1\n0 0\nbad\n1 1\nS no\n2 2\n3 3\n").unwrap();
        let drawn = load_strokes(&dir, 104);
        assert_eq!(drawn.len(), 2, "a junk point is skipped, both strokes remain: {drawn:?}");
        assert_eq!(drawn[0].pts.len(), 2);
        std::fs::write(dir.join("z0104-draw.txt"), b"\xff").unwrap();
        assert!(load_strokes(&dir, 104).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// World point whose map pixel is `(px, py)` on a scale-1 region (`px_of`'s inverse).
    fn world_at(px: i32, py: i32) -> (f32, f32) {
        let k = 2560.0;
        ((px as f32 - 0.5) * k / 512.0, (-py as f32 - 0.5) * k / 512.0)
    }

    #[test]
    fn the_border_matches_the_games_square() {
        let r = jugner();
        let (bx, by) = (r.ox as i32 + 8, r.oy as i32 + 8);
        let (x, z) = world_at(bx, by);
        assert_eq!(r.px(x, z), (bx, by));
        let border = square(true, Some(r), x, z);
        assert_eq!(border.text(), r.grid(bx, by));
        assert_eq!(border.text(), r.grid(r.ox as i32 + 16, r.oy as i32 + 16), "the 16 px border is column A");
        let (px, py) = (r.ox as i32 - 16, r.oy as i32 + 16);
        let (x, z) = world_at(px, py);
        assert_eq!(square(true, Some(r), x, z).text(), r.grid(px, py));
        assert!(r.grid(px, py).starts_with("(@-"), "a full cell past the border is @");
    }

    #[test]
    fn axes_stay_on_the_picture_and_off_in_a_room() {
        let r = jugner();
        let area = [0.0, 0.0, 800.0, 800.0];
        // Pan so column Q and row 17 would sit on the panel if the picture did not stop at 512.
        let xf = xform(&r, area, 512.0, [400.0, 400.0], (0.0, 0.0));
        let q = r.ox as i32 + 16 + 16 * 32 + 16;
        let at = xf.screen(q as f32, r.oy as f32);
        assert!(
            at[0] >= area[0] && at[0] <= area[0] + area[2],
            "Q would land on the panel without the picture limit: {}",
            at[0]
        );
        let mut labels = Vec::new();
        place_axes(&r, &xf, area, true, [0.0; 4], &mut labels);
        assert!(labels.iter().all(|l| l.text != "Q"), "Q is past the 512 px picture");
        for l in &labels {
            if l.column {
                assert!(l.text.as_bytes()[0] < b'Q', "{}", l.text);
            } else {
                let n: i32 = l.text.parse().unwrap();
                assert!(n <= 16, "{n}");
            }
        }
        place_axes(&r, &xf, area, false, [0.0; 4], &mut labels);
        assert!(labels.is_empty(), "a room draws no axes");
    }

    #[test]
    fn a_square_chip_keeps_its_corner_and_drops_the_letter() {
        let r = jugner();
        let area = [0.0, 0.0, 480.0, 360.0];
        let xf = xform(&r, area, 256.0, [0.0, 0.0], (0.0, 0.0));
        let mut labels = Vec::new();
        place_axes(&r, &xf, area, true, [0.0; 4], &mut labels);
        let letter = labels.iter().find(|l| l.column).expect("a letter");
        let name = letter.text;
        let chip = axis_chip(letter);
        place_axes(&r, &xf, area, true, chip, &mut labels);
        assert!(labels.iter().all(|l| !(l.column && l.text == name)), "{name} sat on the square chip");
        let rows: Vec<_> = labels.iter().filter(|l| !l.column).collect();
        assert!(!rows.is_empty());
        for l in &rows {
            assert!((l.at[0] - 1.0).abs() < 0.01, "row {} stays on the left edge", l.text);
        }
        // The old avoid rect restacked every number below the controls. They stay on their rows.
        assert!(rows.iter().any(|l| l.at[1] < 80.0), "a number near the top is not pushed down");
        let cols: Vec<f32> = labels.iter().filter(|l| l.column).map(|l| l.at[0]).collect();
        for w in cols.windows(2) {
            assert!(w[0] < w[1], "letters stay left to right {cols:?}");
        }
        let ys: Vec<f32> = rows.iter().map(|l| l.at[1]).collect();
        for w in ys.windows(2) {
            assert!(w[0] < w[1], "numbers stay top to bottom {ys:?}");
        }
    }

    #[test]
    fn a_short_map_does_not_panic_the_pins_list() {
        let area = [0.0, 10.0, 120.0, 30.0];
        let panel = pin_panel_rect(area, area[1] + 18.0, area[1] + area[3]);
        assert!(panel[3].is_finite() && panel[3] >= 1.0, "{panel:?}");
        assert!(panel[3] <= 30.0, "{panel:?}");
        let tall = pin_panel_rect([0.0, 0.0, 200.0, 400.0], 18.0, 400.0);
        assert!((tall[3] - 280.0).abs() < 0.1, "{tall:?}");
    }

    #[test]
    fn an_off_screen_arrow_stays_on_the_map() {
        let area = [0.0, 0.0, 200.0, 100.0];
        let same = track_spot([-40.0, 50.0], [-180.0, 50.0], area, 20.0);
        let e = same.edge.expect("edge");
        assert!(e[0].is_finite() && e[1].is_finite(), "{e:?}");
        assert!((e[0] - 12.0).abs() < 1.0, "{e:?}");
        assert!(same.dir[0] < -0.5, "points toward the target");
        let opp = track_spot([-40.0, 50.0], [400.0, 50.0], area, 40.0);
        let e = opp.edge.expect("edge");
        assert!(e[0].is_finite() && (e[0] - 188.0).abs() < 1.0, "the exit edge, {e:?}");
        let tiny = track_spot([5.0, 5.0], [80.0, 5.0], [0.0, 0.0, 10.0, 10.0], 8.0);
        let e = tiny.edge.expect("edge");
        assert!(e[0].is_finite() && e[1].is_finite(), "{e:?}");
    }

    #[test]
    fn a_party_fix_ages_out_and_leaves_with_the_member() {
        let _hold = party_test_lock();
        let t0 = std::time::Instant::now();
        note_party_at(0x111, 104, 8.0, -2.0, t0);
        assert_eq!(party_at_by(0x111, 104, t0), Some((8.0, -2.0)));
        let later = t0 + std::time::Duration::from_secs(PARTY_FIX_SECS + 1);
        assert_eq!(party_at_by(0x111, 104, later), None, "a stale fix is not drawn");
        note_party_at(0x222, 104, 1.0, 1.0, t0);
        prune_party(&[(0x222, 104)]);
        assert_eq!(party_at_by(0x111, 104, t0), None, "a member who left is dropped");
        assert_eq!(party_at_by(0x222, 104, t0), Some((1.0, 1.0)));
        prune_party(&[(0x222, 105)]);
        assert_eq!(party_at_by(0x222, 104, t0), None, "a member in another zone is dropped");
        note_party_at(0x333, 104, 4.0, 4.0, t0);
        clear_party();
        assert_eq!(party_at_by(0x333, 104, t0), None);
    }

    #[test]
    fn a_walk_finds_a_path_caps_and_falls_back() {
        let mut open = |_: [f32; 3], to: [f32; 3]| to;
        let mut found = WalkSearch::begin([0.0, 5.0, 0.0], [4.0, 0.0], 100);
        let end = found.step(200, 2_000, &mut open);
        assert_eq!(end, PathEnd::Found);
        let path = found.path();
        assert!(path.len() >= 2, "{path:?}");
        let last = path[path.len() - 1];
        assert!((last.0 - 4.0).hypot(last.1) < 1.5, "{last:?}");

        let mut capped = WalkSearch::begin([0.0, 5.0, 0.0], [80.0, 0.0], 4);
        let end = capped.step(200, 2_000, &mut open);
        assert_eq!(end, PathEnd::Capped);
        assert!(capped.path().is_empty());

        let mut wall = |from: [f32; 3], _: [f32; 3]| from;
        let mut blocked = WalkSearch::begin([0.0, 5.0, 0.0], [6.0, 0.0], 100);
        let end = blocked.step(200, 2_000, &mut wall);
        assert_eq!(end, PathEnd::Blocked);
        assert!(blocked.path().is_empty());
    }

    #[test]
    fn a_huge_or_empty_kind_file_stays_bounded() {
        let dir = scratch();
        let mut huge = vec![b'x'; 2 * 1024 * 1024];
        huge.extend(b"\n1.0 2.0 1 Kept\n");
        std::fs::write(dir.join("z0104-pins.txt"), &huge).unwrap();
        let started = std::time::Instant::now();
        let pins = load_pins(&dir, 104);
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert!(pins.len() <= PIN_CAP);
        assert!(pins.iter().all(|p| p.name != "Kept"), "bytes past the cap are not read");

        std::fs::write(dir.join("z0104-habitat.txt"), "K Ghost\nK Goblin\n1 1\n1 1\n1 1\nK \nnot a point\nK Empty\n")
            .unwrap();
        let hab = load_habitat(&dir, 104);
        assert_eq!(hab.len(), 1, "an empty kind is dropped: {hab:?}");
        assert_eq!(hab[0].name, "Goblin");
        assert_eq!(hab[0].hull.len(), 1, "duplicate points do not empty the outline");
        assert!(save_habitat(&dir, 104, &hab));
        assert!(!dir.join("z0104-habitat.txt.tmp").exists(), "the temp file is renamed away");
        assert_eq!(load_habitat(&dir, 104)[0].name, "Goblin");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dense_crowd_keeps_every_live_dot_and_caps_labels() {
        let mut dots = Vec::new();
        for i in 0..60 {
            let mut d = seen(&format!("Kind{i}"), i as f32);
            d.id = i as u32;
            dots.push(d);
        }
        dots[58].claimed = true;
        dots[58].dist = 90.0;
        dots[59].aggro = true;
        dots[59].dist = 100.0;
        let mut order = Vec::new();
        let mut out = Vec::new();
        nearest_monsters(&dots, KIND_CAP, &mut order, &mut out);
        assert_eq!(out.len(), KIND_CAP, "names stay capped");
        assert_eq!(dots[out[0]].name, "Kind59", "a call for help is named first");
        assert_eq!(dots[out[1]].name, "Kind58", "a claim is named next");
        assert!(!out.iter().any(|&i| dots[i].name == "Kind57"), "the farthest plain kind loses its slot");
    }

    #[test]
    fn claim_colours_follow_the_nameplate() {
        assert_eq!(claim_tint(0, 5, false, false), ClaimTint::None);
        assert_eq!(claim_tint(5, 5, false, false), ClaimTint::Party);
        assert_eq!(claim_tint(9, 5, true, true), ClaimTint::Party);
        assert_eq!(claim_tint(9, 5, false, true), ClaimTint::Alliance);
        assert_eq!(claim_tint(9, 5, false, false), ClaimTint::Other);
        let ours = claim_rgba(ClaimTint::Party);
        let other = claim_rgba(ClaimTint::Other);
        let blend = claim_rgba(ClaimTint::Alliance);
        for i in 0..3 {
            assert!((blend[i] - (ours[i] + other[i]) * 0.5).abs() < 1e-5, "alliance is the nameplate blend");
        }
    }

    #[test]
    fn a_farther_call_or_claim_names_the_kind() {
        let mut plain = seen("Hare", 5.0);
        plain.id = 1;
        let mut calling = seen("Hare", 90.0);
        calling.id = 2;
        calling.aggro = true;
        let mut claimed = seen("Crab", 80.0);
        claimed.id = 3;
        claimed.claimed = true;
        let mut near = seen("Bee", 4.0);
        near.id = 4;
        // Same distance and rank: the earlier index keeps the label.
        let mut tie_a = seen("Wasp", 10.0);
        tie_a.id = 5;
        let mut tie_b = seen("Wasp", 10.0);
        tie_b.id = 6;
        let dots = vec![plain, calling, near, claimed, tie_a, tie_b];
        let mut order = Vec::new();
        let mut out = Vec::new();
        nearest_monsters(&dots, KIND_CAP, &mut order, &mut out);
        let names: Vec<_> = out.iter().map(|&i| dots[i].name.as_str()).collect();
        assert_eq!(dots[out[0]].id, 2, "the calling Hare is named, not the nearer plain one: {names:?}");
        assert_eq!(dots[out[1]].id, 3, "a claim is next");
        assert_eq!(out.iter().filter(|&&i| dots[i].name == "Hare").count(), 1);
        let wasp = out.iter().find(|&&i| dots[i].name == "Wasp").copied().unwrap();
        assert_eq!(dots[wasp].id, 5, "a distance tie keeps the earlier dot");
    }

    /// 60 dots through the map transform, and more than one name, clear of each other and of the nav bar.
    #[test]
    fn a_crowd_stays_readable_on_companion_screens() {
        use super::super::thor_logic::{
            DEFAULT_NAV_PINS, KIND_LABEL_HOME, legend_gutters, map_label_blocks, map_layout, mm_to_px, nav_geom,
            place_labels_into, screen_layout,
        };
        let screens = [([1240u32, 1080], 2.5f32), ([1080, 1920], 3.0), ([800, 480], 2.0)];
        let region = blank_region();
        for &(px, density) in &screens {
            let layout = screen_layout(px, density);
            let placed = map_layout(&layout);
            let area = placed.map;
            let touch = layout.scale * placed.tools[2].min(placed.tools[3]);
            let need = mm_to_px(7.0, density);
            assert!(touch + 0.6 >= need, "{px:?} tools {touch} need {need}");
            // The same bar `map_page` asks `current_nav` for on a fresh model.
            let bar = nav_geom(&layout, &DEFAULT_NAV_PINS, 5, false, 0).pill;
            let (top, left) = legend_gutters(area);
            // How far the bar reaches up into the picture. The distance from the picture's top down to the
            // bar used to be subtracted instead, which left the small panel with room for one name.
            let bar_h = (area[1] + area[3] - bar[1]).max(0.0);
            let inner = [
                area[0] + left[2] + 12.0,
                area[1] + top[3] + 20.0,
                (area[2] - left[2] - placed.tools[2] - 70.0).max(40.0),
                (area[3] - top[3] - bar_h.min(area[3] * 0.4) - 24.0).max(40.0),
            ];
            let xf = xform(&region, area, 160.0, [0.0; 2], (0.0, 0.0));
            let mut centres = Vec::new();
            for i in 0..60 {
                let c = (i % 10) as f32;
                let r = (i / 10) as f32;
                let sx = inner[0] + (c + 0.5) * (inner[2] / 10.0);
                let sy = inner[1] + (r + 0.5) * (inner[3] / 6.0);
                let (x, z) = xf.ground([sx, sy]);
                let at = xf.world(x, z);
                assert!(
                    at[0] >= area[0] - 8.0
                        && at[1] >= area[1] - 8.0
                        && at[0] <= area[0] + area[2] + 8.0
                        && at[1] <= area[1] + area[3] + 8.0,
                    "{px:?} dot {at:?} outside the map clip {area:?}"
                );
                centres.push(at);
            }
            let step = (centres[1][0] - centres[0][0]).abs();
            assert!(step > 4.0, "{px:?} dots sit on top of each other ({step})");
            // The first two kinds share a dot, so the chips collide. Priority is the rank index, as `map_page`
            // passes it: a call for help, then a claim, then the nearest. The other kinds sit further down.
            let labels: Vec<(f32, f32, f32, f32)> = (0..KIND_CAP)
                .map(|i| {
                    let at = if i < 2 { centres[0] } else { centres[i * 7] };
                    (at[0], at[1], i as f32, 48.0)
                })
                .collect();
            let mut occupied = map_label_blocks(&placed, bar);
            let at = place_labels_into(&labels, NM_ROW, &mut occupied, area, Some(KIND_LABEL_HOME));
            let named: Vec<(f32, f32)> = at.iter().flatten().copied().collect();
            assert!(named.len() > 1 && named.len() <= KIND_CAP, "{px:?} names {}, area {area:?}", named.len());
            let mut rects = Vec::new();
            for spot in named {
                let r = [spot.0, spot.1, 48.0, NM_ROW];
                assert!(
                    r[0] >= area[0] - 0.5
                        && r[1] >= area[1] - 0.5
                        && r[0] + r[2] <= area[0] + area[2] + 0.5
                        && r[1] + r[3] <= area[1] + area[3] + 0.5,
                    "{px:?} label {r:?} outside {area:?}"
                );
                assert!(!rects_overlap(r, bar), "{px:?} a name covers the nav bar {r:?} {bar:?}");
                assert!(!rects_overlap(r, placed.tools), "{px:?} a name covers the tools button");
                assert!(rects.iter().all(|prev| !rects_overlap(r, *prev)), "{px:?} two names overlap {r:?}");
                rects.push(r);
            }
        }
    }
}
