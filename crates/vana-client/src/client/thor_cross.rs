//! The companion's crossbar, on Hotbars' gamepad sets.
//!
//! Slots come from the mod (`pad_slots` / `pad_put`). Nothing here sends a packet, and nothing
//! here reads or writes the mod's macro files: a slot still fires when Hotbars' filter runs it.

use std::path::{Path, PathBuf};

/// Hotbars' folder name and manifest id.
pub const MOD_ID: &str = "hotbar";

pub const SIDES: [Side; 3] = [Side::Lt, Side::Rt, Side::Both];
pub const SIDE_NAME: [&str; 3] = ["LT", "RT", "LT + RT"];
pub const SIDE_KEY: [&str; 3] = ["lt", "rt", "lr"];
/// D-pad, then the face buttons, in the order Hotbars lays the two diamonds.
pub const BUTTONS: [&str; 8] = ["up", "right", "down", "left", "y", "b", "a", "x"];
pub const BUTTON_HINT: [&str; 8] = ["Up", "R", "Dn", "L", "Y", "B", "A", "X"];

const JOBS: [&str; 23] = [
    "-", "WAR", "MNK", "WHM", "BLM", "RDM", "THF", "PLD", "DRK", "BST", "BRD", "RNG", "SAM", "NIN", "DRG", "SMN",
    "BLU", "COR", "PUP", "DNC", "SCH", "GEO", "RUN",
];

/// Shown while Hotbars still reports that its macro file could not be read.
pub const BAD_FILE: &str = "Hotbars' macro file could not be read.";

/// One trigger layer. Both held is the third set, as Hotbars' `lr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Lt = 0,
    Rt = 1,
    Both = 2,
}

impl Side {
    pub fn from_index(i: u8) -> Option<Self> {
        match i {
            0 => Some(Self::Lt),
            1 => Some(Self::Rt),
            2 => Some(Self::Both),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        SIDE_KEY[self as usize]
    }
}

/// The layer a pair of triggers selects. Neither held is none.
pub fn layer(lt: bool, rt: bool) -> Option<Side> {
    match (lt, rt) {
        (true, true) => Some(Side::Both),
        (true, false) => Some(Side::Lt),
        (false, true) => Some(Side::Rt),
        (false, false) => None,
    }
}

/// `pad_held`'s answer: `"lt"`, `"rt"` or `"lr"`. Anything else is no layer.
pub fn side_named(name: &str) -> Option<Side> {
    match name {
        "lt" => Some(Side::Lt),
        "rt" => Some(Side::Rt),
        "lr" => Some(Side::Both),
        _ => None,
    }
}

/// Why a slot is dim. Recast wins, then a reason it cannot be used, then MP, then TP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dim {
    Ready,
    Recast(u32),
    Cant,
    LowMp,
    LowTp,
}

/// `recast_secs` is what is left. `tp_need` is 0 when the action does not spend TP. `can` is false
/// when the job cannot cast it, or a pet command has no pet.
pub fn dim(recast_secs: f32, mp_cost: u32, mp: u32, tp_need: u32, tp: u32, can: bool) -> Dim {
    if recast_secs > 0.0 {
        let secs = recast_secs.ceil().clamp(1.0, 5999.0) as u32;
        return Dim::Recast(secs);
    }
    if !can {
        return Dim::Cant;
    }
    if mp_cost > mp {
        return Dim::LowMp;
    }
    if tp_need > 0 && tp < tp_need {
        return Dim::LowTp;
    }
    Dim::Ready
}

/// "12" or "1:05", the way Hotbars prints a recast.
pub fn recast_text(secs: u32) -> String {
    if secs >= 60 { format!("{}:{:02}", secs / 60, secs % 60) } else { secs.to_string() }
}

/// Main job abbreviation and the sub key (`"-"` with no sub). None until the main job is known.
pub fn job_pair(main: u8, sub: u8) -> Option<(&'static str, &'static str)> {
    let main = JOBS.get(main as usize).copied().filter(|s| *s != "-")?;
    let sub = if sub == 0 { "-" } else { JOBS.get(sub as usize).copied().unwrap_or("-") };
    Some((main, sub))
}

/// `/ma "Cure" <t>`. A quote in the name is dropped so the line stays one command.
pub fn action_line(cmd: &str, name: &str, target: &str) -> String {
    let name: String = name.chars().filter(|c| *c != '"' && *c != '\n' && *c != '\r').take(48).collect();
    let target: String = target.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    if target.is_empty() { format!("/{cmd} \"{name}\"") } else { format!("/{cmd} \"{name}\" <{target}>") }
}

/// Enemy (bit 0x20) aims at the target. A spell that can hit the caster and not an enemy aims at self.
pub fn aim(targets: u16) -> &'static str {
    if targets & 0x20 != 0 {
        "t"
    } else if targets & 0x01 != 0 {
        "me"
    } else {
        "t"
    }
}

/// What a slot stores. A library pick keeps the reference the mod already uses.
#[derive(Clone, Debug, PartialEq)]
pub enum Put {
    Clear,
    Macro { name: String, lines: Vec<String> },
    Ref(String),
}

/// The value `pad_put` takes. Null clears the slot.
pub fn put_json(put: &Put) -> serde_json::Value {
    match put {
        Put::Clear => serde_json::Value::Null,
        Put::Ref(id) => serde_json::json!({ "ref": id }),
        Put::Macro { name, lines } => serde_json::json!({ "name": name, "lines": lines }),
    }
}

/// One diamond slot after a read. `face` is filled by [`bind_face`].
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub name: String,
    pub lines: Vec<String>,
    pub face: Face,
}

/// Ids the client already has, so the page can draw an icon and judge MP, TP and recast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Face {
    pub spell: Option<u16>,
    pub ability: Option<u16>,
    pub item: Option<u16>,
    pub mp: u32,
    pub tp_need: u32,
    pub timer: Option<u16>,
    pub pet: bool,
}

/// What `pad_slots` reported.
#[derive(Clone, Debug)]
pub struct Book {
    pub slots: Vec<Slot>,
    pub library: Vec<LibRow>,
    pub missing: bool,
    pub bad: Option<&'static str>,
    pub rev: u64,
    /// `"gamepad"` or `"hotbars"`, the mode the mod is actually using.
    pub mode: String,
}

impl Book {
    fn empty() -> Self {
        Self { slots: empty_slots(), library: Vec::new(), missing: true, bad: None, rev: 0, mode: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibRow {
    pub id: String,
    pub name: String,
}

fn empty_slots() -> Vec<Slot> {
    (0..24).map(|_| Slot { name: String::new(), lines: Vec::new(), face: Face::default() }).collect()
}

/// `pad_slots`' table. A missing table is an empty set. A reported read failure keeps [`BAD_FILE`].
pub fn book_of(v: &serde_json::Value) -> Book {
    let Some(obj) = v.as_object() else { return Book::empty() };
    let mut book = Book {
        slots: empty_slots(),
        library: Vec::new(),
        missing: false,
        bad: obj.get("bad").and_then(|b| b.as_str()).filter(|s| !s.is_empty()).map(|_| BAD_FILE),
        rev: obj.get("rev").and_then(|n| n.as_u64()).unwrap_or(0),
        mode: obj.get("mode").and_then(|m| m.as_str()).unwrap_or("").to_string(),
    };
    if let Some(slots) = obj.get("slots").and_then(|s| s.as_array()) {
        for (slot, cell) in book.slots.iter_mut().zip(slots.iter()) {
            *slot = slot_of(cell);
        }
    }
    if let Some(lib) = obj.get("library").and_then(|l| l.as_array()) {
        for row in lib.iter().take(200) {
            let id = row.get("id").and_then(|i| i.as_str()).unwrap_or("").trim();
            let name = row.get("name").and_then(|n| n.as_str()).unwrap_or("").trim();
            if id.is_empty() || name.is_empty() {
                continue;
            }
            book.library.push(LibRow { id: id.chars().take(16).collect(), name: name.chars().take(48).collect() });
        }
    }
    book
}

fn slot_of(cell: &serde_json::Value) -> Slot {
    if cell.get("empty").and_then(|e| e.as_bool()) == Some(true) {
        return Slot { name: String::new(), lines: Vec::new(), face: Face::default() };
    }
    let name = cell.get("name").and_then(|n| n.as_str()).unwrap_or("").trim();
    let lines: Vec<String> = cell
        .get("lines")
        .and_then(|l| l.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|l| l.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(8)
                .map(|s| s.chars().take(160).collect())
                .collect()
        })
        .unwrap_or_default();
    let name =
        if name.is_empty() { lines.first().cloned().unwrap_or_default() } else { name.chars().take(80).collect() };
    Slot { name, lines, face: Face::default() }
}

/// Order-sensitive mix of the view, so a same-length swap still counts as a change.
pub fn view_stamp(book: &Book) -> u64 {
    let mut h = book.rev;
    for slot in &book.slots {
        h = mix_str(h, &slot.name);
        for line in &slot.lines {
            h = mix_str(h, line);
        }
    }
    for row in &book.library {
        h = mix_str(h, &row.id);
        h = mix_str(h, &row.name);
    }
    h = mix_str(h, &book.mode);
    if book.bad.is_some() {
        h ^= 0x51;
    }
    h
}

fn mix_str(mut h: u64, text: &str) -> u64 {
    h = h.wrapping_mul(0x100000001b3).wrapping_add(0xff);
    for b in text.bytes() {
        h = h.wrapping_mul(0x100000001b3).wrapping_add(b as u64);
    }
    h
}

/// `mod-data/hotbar`, where the host writes the mod's settings.
pub fn hotbar_dir() -> PathBuf {
    let root = match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("mod-data"),
        None => crate::config::data_dir().join("mod-data"),
    };
    root.join(MOD_ID)
}

/// Hotbars' character settings file. The name matches the host's `char_file`: letters and digits, no length cut.
pub fn mode_path(dir: &Path, world: &str, name: &str) -> PathBuf {
    let clean = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    dir.join(format!("settings-character-{}-{}.json", clean(world), clean(name)))
}

/// The Mode setting in that file. None when the file is missing or has no mode.
pub fn read_mode(path: &Path) -> Option<String> {
    let v = read_settings(path)?;
    v.get("mode").and_then(|m| m.as_str()).map(str::to_string)
}

/// A bool in a settings file. None when the file or the key is missing.
pub fn read_bool(path: &Path, key: &str) -> Option<bool> {
    read_settings(path)?.get(key).and_then(|v| v.as_bool())
}

fn read_settings(path: &Path) -> Option<serde_json::Value> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 64 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// What the Crossbar tab says while the triggers belong to Hotbars.
pub const HOLD: &str = "Hold LT, RT, or both, then a button. Those triggers belong to the crossbar.";

/// How often the companion reads the held triggers. A held overlay repaints on the same gap.
pub const READ_GAP: std::time::Duration = std::time::Duration::from_millis(33);

/// At most two lines, each no wider than `max_w`. One line when `text` already fits.
/// Words stay whole unless a single word is wider than `max_w`.
pub fn wrap_two(text: &str, max_w: f32, mut measure: impl FnMut(&str) -> f32) -> [String; 2] {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return [String::new(), String::new()];
    }
    let full = words.join(" ");
    if !max_w.is_finite() || max_w <= 0.0 || measure(&full) <= max_w {
        return [full, String::new()];
    }
    // The longest first line that still leaves a second line inside the width.
    let mut best = 0usize;
    for i in 1..words.len() {
        let a = words[..i].join(" ");
        let b = words[i..].join(" ");
        if measure(&a) <= max_w && measure(&b) <= max_w {
            best = i;
        }
    }
    if best > 0 {
        return [words[..best].join(" "), words[best..].join(" ")];
    }
    let mut i = 1usize;
    while i < words.len() && measure(&words[..i].join(" ")) <= max_w {
        i += 1;
    }
    let i = i.saturating_sub(1).max(1);
    let first =
        if measure(words[0]) <= max_w { words[..i].join(" ") } else { cut_width(words[0], max_w, &mut measure) };
    let rest = if i < words.len() { words[i..].join(" ") } else { String::new() };
    [first, cut_width(&rest, max_w, &mut measure)]
}

fn cut_width(text: &str, max_w: f32, measure: &mut impl FnMut(&str) -> f32) -> String {
    if text.is_empty() || measure(text) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        out.push(ch);
        if measure(&out) > max_w {
            out.pop();
            break;
        }
    }
    out
}

/// The installed mod declares the companion's game-screen switch. The catalogue's Hotbars does not.
pub fn has_crossbar_setting() -> bool {
    let path = crate::config::mods_dir().join(MOD_ID).join("mod.toml");
    let Ok(meta) = std::fs::metadata(&path) else { return false };
    if meta.len() > 256 * 1024 {
        return false;
    }
    std::fs::read_to_string(path)
        .is_ok_and(|text| text.contains("\n[settings.show_crossbar]") || text.starts_with("[settings.show_crossbar]"))
}

/// The first command Hotbars would treat as an action. The same commands as its `KIND` table.
pub fn first_command(lines: &[String]) -> Option<(&'static str, String)> {
    const KINDS: &[(&str, &str)] = &[
        ("/magic ", "ma"),
        ("/song ", "ma"),
        ("/ninjutsu ", "ma"),
        ("/ma ", "ma"),
        ("/so ", "ma"),
        ("/nin ", "ma"),
        ("/jobability ", "ja"),
        ("/ja ", "ja"),
        ("/weaponskill ", "ws"),
        ("/ws ", "ws"),
        ("/pet ", "pet"),
        ("/item ", "item"),
        ("/equip ", "item"),
    ];
    for line in lines {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let Some((kind, skip)) =
            KINDS.iter().find_map(|(pre, kind)| lower.starts_with(pre).then_some((*kind, pre.len())))
        else {
            continue;
        };
        let rest = trimmed.get(skip..).unwrap_or("").trim();
        let name = quoted_name(rest);
        if !name.is_empty() {
            return Some((kind, name));
        }
    }
    None
}

fn quoted_name(rest: &str) -> String {
    let rest = rest.trim();
    if let Some(at) = rest.find('"') {
        return rest[at + 1..].split('"').next().unwrap_or("").trim().to_string();
    }
    rest.split_whitespace().next().unwrap_or("").to_string()
}

/// Fills `face` from the slot's lines. The lookups are the client's own tables.
/// A weapon skill has no recast timer: Hotbars shades it by TP only.
pub fn bind_face(
    lines: &[String],
    spell: impl Fn(&str) -> Option<(u16, u32)>,
    ability: impl Fn(&str, &str) -> Option<AbilFacts>,
    item: impl Fn(&str) -> Option<u16>,
) -> Face {
    let Some((kind, name)) = first_command(lines) else { return Face::default() };
    match kind {
        "ma" => spell(&name).map(|(id, mp)| Face { spell: Some(id), mp, ..Face::default() }).unwrap_or_default(),
        "ja" | "ws" | "pet" => ability(&name, kind)
            .map(|a| Face {
                ability: Some(a.id),
                tp_need: if kind == "ws" || a.weaponskill { 1000 } else { 0 },
                timer: if kind == "ws" || a.weaponskill { None } else { a.timer },
                pet: kind == "pet" || a.pet,
                ..Face::default()
            })
            .unwrap_or_default(),
        "item" => item(&name).map(|id| Face { item: Some(id), ..Face::default() }).unwrap_or_default(),
        _ => Face::default(),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AbilFacts {
    pub id: u16,
    pub timer: Option<u16>,
    pub weaponskill: bool,
    pub pet: bool,
}

/// Gap between diamond cells. The board and the live overlay share it.
const CELL_GAP: f32 = 3.0;
/// Up, right, down, left. [`BUTTONS`] is this order, then the face buttons.
const DIAMOND_SPOTS: [(f32, f32); 4] = [(1.0, 0.0), (2.0, 1.0), (1.0, 2.0), (0.0, 1.0)];

/// The index a Crossbar hit stores (`Kind::Cross`). Layer 0 is LT, 1 is RT, 2 is both.
/// `button` is 0..8 in [`BUTTONS`] order: the d-pad, then the face buttons.
pub fn slot_index(layer: u8, button: u8) -> u8 {
    layer.min(2).saturating_mul(8).saturating_add(button.min(7))
}

/// One diamond. `rect` is clipped to `body`.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub index: u8,
    pub rect: [f32; 4],
}

/// One held layer: an opaque card and its eight slots, centred above the floating bar.
#[derive(Clone, Copy, Debug)]
pub struct LiveLayer {
    pub backing: [f32; 4],
    pub cells: [Cell; 8],
    /// Where the layer name sits, at the top of the diamonds.
    pub title_at: [f32; 2],
}

/// The layer `layer` (0 LT, 1 RT, 2 both) as two diamonds. D-pad on the left, face buttons on the right.
/// `pad` is the bar's clearance (what scrolling pages store as `nav_clear`). The card stays inside `body`
/// and above that clearance. Cell indices are [`slot_index`].
pub fn live_layer(body: [f32; 4], pad: f32, layer: u8) -> LiveLayer {
    let layer = layer.min(2);
    let gap = CELL_GAP;
    let margin = 4.0_f32;
    let head = 16.0_f32;
    let room_w = body[2].max(1.0);
    let room_h = (body[3] - pad.max(0.0)).max(1.0);
    let max_w = ((room_w - gap * 5.0 - margin * 2.0) / 6.0).max(1.0);
    let max_h = ((room_h - head - gap * 2.0 - margin * 2.0) / 3.0).max(1.0);
    let cell = max_w.min(max_h).min(72.0);
    let diamond = cell * 3.0 + gap * 2.0;
    let row_w = diamond * 2.0 + gap;
    let block_h = head + diamond;
    let left = body[0] + (room_w - row_w).max(0.0) / 2.0;
    let top = body[1] + (room_h - block_h).max(0.0) / 2.0;
    let mut cells = [Cell { index: 0, rect: [0.0; 4] }; 8];
    for diamond_i in 0..2 {
        let dx = left + diamond_i as f32 * (diamond + gap);
        for k in 0..4 {
            let (sx, sy) = DIAMOND_SPOTS[k];
            let button = (diamond_i * 4 + k) as u8;
            let rect = [dx + sx * (cell + gap), top + head + sy * (cell + gap), cell, cell];
            cells[button as usize] = Cell { index: slot_index(layer, button), rect };
        }
    }
    let backing = [left - margin, top - margin, row_w + margin * 2.0, block_h + margin * 2.0];
    let room = [body[0], body[1], room_w, room_h];
    let backing = clamp_rect(backing, room);
    LiveLayer { backing, cells, title_at: [left, top] }
}

fn clamp_rect(r: [f32; 4], room: [f32; 4]) -> [f32; 4] {
    let x1 = room[0] + room[2];
    let y1 = room[1] + room[3];
    let x = r[0].clamp(room[0], (x1 - 1.0).max(room[0]));
    let y = r[1].clamp(room[1], (y1 - 1.0).max(room[1]));
    let w = r[2].min(x1 - x).max(1.0);
    let h = r[3].min(y1 - y).max(1.0);
    [x, y, w, h]
}

/// A layer's title, at that layer's own top-left, not at whichever cell happens to be visible.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub layer: u8,
    pub x: f32,
    pub y: f32,
}

/// The three layers. When a cell would be under 32 units tall the board uses a fixed size and scrolls.
/// `scroll` past the end is pulled back, so a stale picker scroll cannot push every cell off the page.
/// `pad` is empty space after the last layer, so those cells can scroll clear of the bar.
/// Cells and titles that miss `body` are left out; a cell that only partly meets it is clipped to `body`.
pub fn board(body: [f32; 4], scroll: f32, pad: f32) -> (Vec<Cell>, Vec<Head>, f32) {
    let gap = CELL_GAP;
    let head = 16.0_f32;
    let margin = 4.0_f32;
    let inner_w = (body[2] - margin * 2.0).max(1.0);
    let inner_h = (body[3] - margin * 2.0).max(1.0);
    let cell_w = ((inner_w - gap * 5.0) / 6.0).floor().max(8.0);
    let cell_h = ((inner_h - head * 3.0 - gap * 8.0) / 9.0).floor();
    let cell = if cell_h >= 32.0 { cell_w.min(cell_h).min(72.0) } else { cell_w.min(36.0) };
    let diamond = cell * 3.0 + gap * 2.0;
    let row_w = diamond * 2.0 + gap;
    let row_h = head + diamond;
    let total = margin + 3.0 * row_h + 2.0 * gap;
    // `pad` is the bar. The last cells can scroll clear of it, and no further when they already sit above it.
    let max = (total + pad.max(0.0) - body[3]).max(0.0);
    let scroll = scroll.clamp(0.0, max);
    let mut cells = Vec::with_capacity(24);
    let mut heads = Vec::with_capacity(3);
    for layer in 0..3 {
        let top = body[1] + margin + layer as f32 * (row_h + gap) - scroll;
        let left = body[0] + (body[2] - row_w).max(margin) / 2.0;
        if meets([left, top, row_w.max(1.0), head], body) {
            heads.push(Head { layer: layer as u8, x: left, y: top });
        }
        for diamond_i in 0..2 {
            let dx = left + diamond_i as f32 * (diamond + gap);
            for k in 0..4 {
                let (sx, sy) = DIAMOND_SPOTS[k];
                let index = slot_index(layer as u8, (diamond_i * 4 + k) as u8);
                let rect = [dx + sx * (cell + gap), top + head + sy * (cell + gap), cell, cell];
                if let Some(rect) = clip_to(rect, body) {
                    // A cell that scrolls is at least 32. A sliver of one is not a hit target; scroll to it.
                    let sliver = cell >= 32.0 && (rect[2] < 32.0 || rect[3] < 32.0);
                    if !sliver {
                        cells.push(Cell { index, rect });
                    }
                }
            }
        }
    }
    (cells, heads, max)
}

fn meets(r: [f32; 4], body: [f32; 4]) -> bool {
    r[0] < body[0] + body[2] && r[0] + r[2] > body[0] && r[1] < body[1] + body[3] && r[1] + r[3] > body[1]
}

fn clip_to(r: [f32; 4], body: [f32; 4]) -> Option<[f32; 4]> {
    let x0 = r[0].max(body[0]);
    let y0 = r[1].max(body[1]);
    let x1 = (r[0] + r[2]).min(body[0] + body[2]);
    let y1 = (r[1] + r[3]).min(body[1] + body[3]);
    let w = x1 - x0;
    let h = y1 - y0;
    (w > 1.0 && h > 1.0).then_some([x0, y0, w, h])
}

/// The list above a Back button. Rects are clipped to the list.
pub fn split_list(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [f32; 4]) {
    let back_h = target.min(body[3] * 0.22).max(1.0);
    let back = [body[0], body[1] + body[3] - back_h, body[2], back_h];
    let list_h = (body[3] - back_h - gap).max(1.0);
    ([body[0], body[1], body[2], list_h], back)
}

pub fn visible_rows(list: [f32; 4], row_h: f32, n: usize, scroll: f32) -> Vec<(u16, [f32; 4])> {
    let mut out = Vec::new();
    let row_h = row_h.max(1.0);
    let scroll = scroll.max(0.0);
    let mut y = list[1] - (scroll % row_h);
    let bottom = list[1] + list[3];
    for i in (scroll / row_h).floor() as usize..n {
        if y >= bottom {
            break;
        }
        let top = y.max(list[1]);
        let h = (y + row_h - 1.0).min(bottom) - top;
        if h > 1.0
            && let Ok(id) = u16::try_from(i)
        {
            out.push((id, [list[0], top, list[2], h]));
        }
        y += row_h;
    }
    out
}

include!(concat!(env!("OUT_DIR"), "/hotbar_bundle.rs"));

/// Copies this build's Hotbars into `dest`, replacing a folder that is already there.
/// The mod's saved macros live under mod-data and are not touched.
pub fn install_bundle_into(dest: &Path) -> Result<(), String> {
    if BUNDLE.is_empty() {
        return Err("this build has no Hotbars to install".into());
    }
    let work = dest.with_extension("installing");
    let _ = std::fs::remove_dir_all(&work);
    for (rel, text) in BUNDLE {
        if rel.split(['/', '\\']).any(|p| p == ".." || p.is_empty()) {
            let _ = std::fs::remove_dir_all(&work);
            return Err("Hotbars' bundle has a bad path".into());
        }
        let path = work.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if let Err(e) = std::fs::write(&path, text) {
            let _ = std::fs::remove_dir_all(&work);
            return Err(e.to_string());
        }
    }
    if !work.join("mod.toml").is_file() {
        let _ = std::fs::remove_dir_all(&work);
        return Err("Hotbars has no mod.toml".into());
    }
    let old = dest.with_extension("replaced");
    let _ = std::fs::remove_dir_all(&old);
    if dest.exists()
        && let Err(e) = std::fs::rename(dest, &old)
    {
        let _ = std::fs::remove_dir_all(&work);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&work, dest) {
        let _ = std::fs::rename(&old, dest);
        let _ = std::fs::remove_dir_all(&work);
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Installs this build's Hotbars. Tests do not write the mods folder.
pub fn begin_install() -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    if cfg!(test) {
        let _ = tx.send(Err("install is not run from tests".into()));
        return rx;
    }
    if !super::modsui::install_lock() {
        let _ = tx.send(Err("another install is already running".into()));
        return rx;
    }
    std::thread::spawn(move || {
        let result = install_hotbar();
        super::modsui::install_unlock();
        let _ = tx.send(result);
    });
    rx
}

fn install_hotbar() -> Result<String, String> {
    let dest = crate::config::mods_dir().join(MOD_ID);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    install_bundle_into(&dest)?;
    super::lua::grant_manifest(&dest);
    Ok(MOD_ID.to_string())
}

pub fn mod_installed() -> bool {
    crate::config::mods_dir().join(MOD_ID).join("mod.toml").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_follows_the_triggers() {
        assert_eq!(layer(false, false), None);
        assert_eq!(layer(true, false), Some(Side::Lt));
        assert_eq!(layer(false, true), Some(Side::Rt));
        assert_eq!(layer(true, true), Some(Side::Both));
        assert_eq!(side_named("lr"), Some(Side::Both));
        assert_eq!(side_named("nope"), None);
    }

    #[test]
    fn dimming_from_recast_mp_and_tp() {
        assert_eq!(dim(0.0, 8, 40, 0, 0, true), Dim::Ready);
        assert_eq!(dim(12.2, 8, 0, 1000, 0, false), Dim::Recast(13));
        assert_eq!(dim(0.0, 88, 40, 0, 3000, true), Dim::LowMp);
        assert_eq!(dim(0.0, 0, 100, 1000, 500, true), Dim::LowTp);
        assert_eq!(dim(0.0, 0, 100, 0, 3000, false), Dim::Cant);
        assert_eq!(dim(0.0, 0, 0, 0, 0, true), Dim::Ready);
        assert_eq!(recast_text(65), "1:05");
        assert_eq!(recast_text(9), "9");
    }

    #[test]
    fn a_view_from_the_mod_keeps_slots_library_and_a_bad_read() {
        let raw = serde_json::json!({
            "rev": 4,
            "mode": "gamepad",
            "slots": [
                { "name": "Cure", "lines": ["/ma \"Cure\" <t>"], "ref": "3" },
                { "empty": true }
            ],
            "library": [{ "id": "3", "name": "Cure" }],
        });
        let book = book_of(&raw);
        assert_eq!(book.slots[0].name, "Cure");
        assert_eq!(book.slots[0].lines, vec!["/ma \"Cure\" <t>".to_string()]);
        assert!(book.slots[1].name.is_empty());
        assert_eq!(book.library[0].id, "3");
        assert_eq!(book.mode, "gamepad");
        assert!(book.bad.is_none());
        let swapped = serde_json::json!({
            "rev": 4,
            "slots": [
                { "name": "Dia", "lines": ["/ma \"Dia\" <t>"] },
                { "name": "Cure", "lines": ["/ma \"Cure\" <t>"] }
            ]
        });
        assert_ne!(view_stamp(&book), view_stamp(&book_of(&swapped)), "a same-sized swap still changes the stamp");
        let bad = book_of(&serde_json::json!({ "bad": "corrupt", "slots": [] }));
        assert_eq!(bad.bad, Some(BAD_FILE));
        assert_ne!(view_stamp(&book_of(&serde_json::json!({ "rev": 4, "slots": [] }))), view_stamp(&bad));
    }

    #[test]
    fn the_bundle_is_this_builds_hotbars_and_installs_it() {
        let text = BUNDLE.iter().find(|(n, _)| *n == "mod.toml").map(|(_, t)| *t).unwrap_or("");
        assert!(text.contains("[settings.show_crossbar]"), "the bundled Hotbars has no game-screen switch");
        assert!(BUNDLE.iter().any(|(n, t)| *n == "init.lua" && t.contains("pad_slots") && t.contains("pad_put")));
        let dest = std::env::temp_dir().join(format!("thor-hotbar-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);
        install_bundle_into(&dest).unwrap();
        let installed = std::fs::read_to_string(dest.join("mod.toml")).unwrap();
        assert!(installed.contains("[settings.show_crossbar]"));
        assert!(!dest.join("tests").exists(), "tests are not installed");
        std::fs::write(dest.join("mod.toml"), "name = \"old\"\n").unwrap();
        install_bundle_into(&dest).unwrap();
        let replaced = std::fs::read_to_string(dest.join("mod.toml")).unwrap();
        assert!(replaced.contains("[settings.show_crossbar]"), "a second install leaves the catalogue copy");
        assert!(!dest.with_extension("replaced").exists());
        assert!(!dest.with_extension("installing").exists());
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn the_diamonds_stay_inside_and_do_not_overlap() {
        let body = [0.0, 40.0, 420.0, 520.0];
        let (cells, heads, max) = board(body, 0.0, 0.0);
        assert_eq!(cells.len(), 24);
        assert_eq!(max, 0.0);
        assert_eq!(heads.len(), 3);
        for i in 0..cells.len() {
            let a = cells[i].rect;
            assert!(a[0] >= body[0] - 0.1 && a[1] >= body[1] - 0.1);
            assert!(a[0] + a[2] <= body[0] + body[2] + 0.1);
            assert!(a[1] + a[3] <= body[1] + body[3] + 0.1);
            for b in cells.iter().skip(i + 1) {
                let c = b.rect;
                let overlap = a[0] < c[0] + c[2] - 0.4
                    && c[0] < a[0] + a[2] - 0.4
                    && a[1] < c[1] + c[3] - 0.4
                    && c[1] < a[1] + a[3] - 0.4;
                assert!(!overlap, "{a:?} {c:?}");
            }
        }
        let (short, _, max) = board([0.0, 0.0, 200.0, 70.0], 0.0, 0.0);
        assert!(short.len() < 24 && short.len() > 0);
        assert!(max > 0.0);
        let (scrolled, _, _) = board([0.0, 0.0, 200.0, 70.0], max + 400.0, 0.0);
        assert!(!scrolled.is_empty(), "a scroll past the end still shows the last cells");
        for cell in &scrolled {
            assert!(cell.rect[1] >= -0.1 && cell.rect[1] + cell.rect[3] <= 70.1);
        }
        // Tall enough to shrink cells under 32, wide enough that the scroll size stays tappable.
        let (mid, mid_heads, mid_max) = board([0.0, 0.0, 420.0, 260.0], 0.0, 0.0);
        assert!(mid_max > 0.0);
        assert!(mid.iter().all(|c| c.rect[2] >= 32.0 && c.rect[3] >= 32.0));
        let layer0 = mid_heads.iter().find(|h| h.layer == 0).copied();
        let (moved, moved_heads, _) = board([0.0, 0.0, 420.0, 260.0], 20.0, 0.0);
        if let (Some(a), Some(b)) = (layer0, moved_heads.iter().find(|h| h.layer == 0)) {
            assert!((a.x - b.x).abs() < 0.1, "the layer title stays on the layer, not on the next cell");
        }
        assert!(moved.iter().all(|c| c.rect[1] >= -0.1 && c.rect[1] + c.rect[3] <= 260.1));
    }

    #[test]
    fn a_line_names_its_action() {
        assert_eq!(first_command(&["/echo hi".into(), "/ma \"Cure II\" <t>".into()]).unwrap().1, "Cure II");
        assert_eq!(first_command(&["/ws \"Raging Axe\" <t>".into()]).unwrap().0, "ws");
        assert_eq!(first_command(&["/song \"Valor Minuet\" <me>".into()]).unwrap(), ("ma", "Valor Minuet".into()));
        assert_eq!(first_command(&["/nin \"Utsusemi: Ni\" <me>".into()]).unwrap().0, "ma");
        assert_eq!(first_command(&["/equip ring1 \"Warp Ring\"".into()]).unwrap(), ("item", "Warp Ring".into()));
        assert_eq!(aim(0x20), "t");
        assert_eq!(aim(0x01), "me");
        assert_eq!(job_pair(3, 4), Some(("WHM", "BLM")));
        assert_eq!(job_pair(0, 1), None);
        assert_eq!(job_pair(1, 0), Some(("WAR", "-")));
        let face = bind_face(&["/ma \"Cure\" <t>".into()], |n| (n == "Cure").then_some((1, 8)), |_, _| None, |_| None);
        assert_eq!(face.spell, Some(1));
        assert_eq!(face.mp, 8);
        let ws = bind_face(
            &["/ws \"Raging Axe\" <t>".into()],
            |_| None,
            |n, _| {
                (n == "Raging Axe").then_some(AbilFacts { id: 0x20, timer: Some(40), weaponskill: true, pet: false })
            },
            |_| None,
        );
        assert_eq!(ws.tp_need, 1000);
        assert_eq!(ws.timer, None, "a weapon skill is not another ability's recast");
        let long = "W".repeat(40);
        let path = mode_path(Path::new("/tmp"), &long, "Nym雪");
        let file = path.file_name().unwrap().to_string_lossy();
        assert!(file.contains(&long), "a long world name is not cut: {file}");
        assert!(!file.contains('雪'), "a non-ascii character is dropped, as the host's file name does");
    }

    /// The live card sits in the companion body above the bar, at the Thor panel and a small one.
    /// Slot indices are `layer * 8 + button`, the same index `Kind::Cross` stores.
    #[test]
    fn the_live_overlay_fits_above_the_bar_and_maps_slots() {
        let sizes = [[1240u32, 1080], [800, 480]];
        for px in sizes {
            let layout = super::super::thor_logic::screen_layout(px, 2.0);
            let bar =
                super::super::thor_logic::nav_geom(&layout, &super::super::thor_logic::DEFAULT_NAV_PINS, 5, false, 0);
            let nav_clear = bar.occlude;
            let body = layout.body;
            let floor = body[1] + body[3] - nav_clear;
            for layer in 0..3u8 {
                let live = live_layer(body, nav_clear, layer);
                let b = live.backing;
                assert!(b[0] >= body[0] - 0.1 && b[1] >= body[1] - 0.1, "{px:?} backing origin {b:?}");
                assert!(b[0] + b[2] <= body[0] + body[2] + 0.1, "{px:?} backing right {b:?}");
                assert!(b[1] + b[3] <= floor + 0.1, "{px:?} backing {b:?} crosses nav_clear {nav_clear}");
                assert_eq!(live.cells.len(), 8);
                for i in 0..8 {
                    let a = live.cells[i].rect;
                    assert_eq!(live.cells[i].index, slot_index(layer, i as u8));
                    assert_eq!(live.cells[i].index, layer * 8 + i as u8);
                    assert!(a[0] >= b[0] - 0.1 && a[1] >= b[1] - 0.1, "{a:?} outside {b:?}");
                    assert!(a[0] + a[2] <= b[0] + b[2] + 0.1 && a[1] + a[3] <= b[1] + b[3] + 0.1);
                    for c in live.cells.iter().skip(i + 1) {
                        let d = c.rect;
                        let overlap = a[0] < d[0] + d[2] - 0.4
                            && d[0] < a[0] + a[2] - 0.4
                            && a[1] < d[1] + d[3] - 0.4
                            && d[1] < a[1] + a[3] - 0.4;
                        assert!(!overlap, "{px:?} {a:?} {d:?}");
                    }
                }
            }
        }
        let tall = [0.0, 40.0, 420.0, 520.0];
        let (board_cells, _, _) = board(tall, 0.0, 0.0);
        for layer in 0..3u8 {
            let live = live_layer(tall, 0.0, layer);
            let from_board: Vec<u8> = board_cells.iter().filter(|c| c.index / 8 == layer).map(|c| c.index).collect();
            let from_live: Vec<u8> = live.cells.iter().map(|c| c.index).collect();
            assert_eq!(from_live, from_board, "layer {layer} does not match the board");
        }
    }

    /// The Crossbar tab's first line is two lines at the Thor panel, and neither runs past the body.
    #[test]
    fn the_hold_line_wraps_inside_the_thor_body() {
        let layout = super::super::thor_logic::screen_layout([1240, 1080], 2.0);
        let max_w = (layout.body[2] - 8.0).max(1.0);
        // Companion labels use the game font's advances. 8 is a wide latin glyph, and that width
        // already makes this sentence miss the Thor body on one line.
        let measure = |s: &str| s.chars().count() as f32 * 8.0;
        assert!(measure(HOLD) > max_w, "one line does not fit the Thor body");
        let [a, b] = wrap_two(HOLD, max_w, measure);
        assert!(!a.is_empty() && !b.is_empty(), "HOLD takes two lines");
        assert!(measure(&a) <= max_w, "{a} wider than {max_w}");
        assert!(measure(&b) <= max_w, "{b} wider than {max_w}");
        assert_eq!(
            format!("{a} {b}").split_whitespace().collect::<Vec<_>>(),
            HOLD.split_whitespace().collect::<Vec<_>>()
        );
    }
}
