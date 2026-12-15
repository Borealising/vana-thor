//! Treasure pool rows for the companion tab.
//!
//! Time left is five minutes from the instant this client first saw the drop (s2c 0x0D2).
//! The server's StartTime is a different clock (milliseconds since the map process started)
//! and is only the row order. Lot and Pass go through the game's own c2s 0x041 / 0x042.

use std::time::Instant;

use super::treasure::Slot;

/// Five minutes, the pool's lifetime (`treasure_livetime`).
pub const POOL_MS: u32 = 5 * 60 * 1000;

/// Milliseconds left. A drop just seen has the full five minutes. One already that old has none.
pub fn time_left_ms(seen: Instant, now: Instant) -> u32 {
    let age = now.saturating_duration_since(seen).as_millis();
    if age >= u128::from(POOL_MS) { 0 } else { POOL_MS - age as u32 }
}

/// True when this 0x0D2 starts a drop. A repeat of the item already in the slot, with the same
/// StartTime, is the server showing that drop again: [`keep_seen`] keeps the first instant.
pub fn slot_is_new(
    prev_state: u8,
    prev_item: u16,
    prev_start: u32,
    prev_seen: Option<Instant>,
    item: u16,
    start: u32,
) -> bool {
    if item == 0 {
        return false;
    }
    !(prev_state == 2 && prev_item == item && prev_start == start && prev_seen.is_some())
}

/// The instant to keep for a 0x0D2. The same item in the same slot keeps the instant it was first
/// seen with. A different item, or a slot that was empty, starts now, so a new drop reads 5:00.
pub fn keep_seen(
    prev_state: u8,
    prev_item: u16,
    prev_start: u32,
    prev_seen: Option<Instant>,
    item: u16,
    start: u32,
    now: Instant,
) -> Option<Instant> {
    if item == 0 {
        return None;
    }
    if prev_state == 2 && prev_item == item && prev_start == start {
        return prev_seen.or(Some(now));
    }
    Some(now)
}

/// `m:ss` from [`time_left_ms`].
pub fn format_left(ms: u32) -> String {
    let secs = ms / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// One pool slot the tab can show or act on. Built from [`Slot`].
#[derive(Clone, Debug)]
pub struct PoolSlot {
    pub index: u8,
    pub state: u8,
    pub item: u16,
    pub qty: u32,
    pub start: u32,
    /// When this client first saw the drop. None only for a row that has not been filled.
    pub seen: Option<Instant>,
    pub acted: u32,
    pub own_lot: i16,
    pub high_lot: u16,
    pub high_name: String,
}

impl PoolSlot {
    pub fn from_slot(index: u8, s: &Slot) -> Self {
        Self {
            index,
            state: s.state,
            item: s.item,
            qty: s.qty,
            start: s.start,
            seen: s.seen,
            acted: s.acted,
            own_lot: s.own_lot,
            high_lot: s.high_lot,
            high_name: s.high_name.clone(),
        }
    }
}

/// Still in the pool, and this character has not lotted or passed. Matches the treasure window.
pub fn slot_waiting(state: u8, item: u16, acted: u32, own_lot: i16) -> bool {
    state == 2 && item != 0 && !lot_mark(own_lot, acted) && !pass_mark(own_lot, acted)
}

fn lot_mark(own_lot: i16, acted: u32) -> bool {
    own_lot > 0 || (own_lot == 0 && acted == 2)
}

fn pass_mark(own_lot: i16, acted: u32) -> bool {
    own_lot == -1 || (own_lot == 0 && acted == 1)
}

/// Still in the pool, and we have not lotted or passed. Matches the treasure window's own tests.
pub fn eligible(s: &PoolSlot) -> bool {
    slot_waiting(s.state, s.item, s.acted, s.own_lot)
}

fn lotted(s: &PoolSlot) -> bool {
    lot_mark(s.own_lot, s.acted)
}

fn passed(s: &PoolSlot) -> bool {
    pass_mark(s.own_lot, s.acted)
}

/// The painted card's item is still waiting in that slot. A different item there is not a stand-in.
pub fn same_waiting(slots: &[PoolSlot], slot: u8, item: u16, start: u32) -> bool {
    slots.iter().any(|s| s.index == slot && s.item == item && s.start == start && eligible(s))
}

/// One Lot or Pass for the item the card drew. The first call spends the press. Another call
/// stays empty until the caller clears `held` after drawing the card again. A pool that no
/// longer holds that item spends the press and sends nothing.
pub fn press_painted(held: &mut bool, slot: u8, item: u16, start: u32, slots: &[PoolSlot]) -> Option<u8> {
    if *held {
        return None;
    }
    *held = true;
    same_waiting(slots, slot, item, start).then_some(slot)
}

/// Slots Lot all and Pass all may send for: in the pool, not yet answered, oldest StartTime first.
pub fn targets(slots: &[PoolSlot]) -> Vec<u8> {
    let mut rows: Vec<&PoolSlot> = slots.iter().filter(|s| eligible(s)).collect();
    rows.sort_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)));
    rows.into_iter().map(|s| s.index).collect()
}

/// The floating card's item: still waiting for this character, oldest StartTime, then the slot index.
pub fn oldest_waiting(slots: &[PoolSlot]) -> Option<&PoolSlot> {
    slots.iter().filter(|s| eligible(s)).min_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)))
}

/// How many items this character can still lot or pass.
pub fn waiting_count(slots: &[PoolSlot]) -> usize {
    slots.iter().filter(|s| eligible(s)).count()
}

/// `1/N` when more than one item is still waiting. The card always shows the oldest, so the place is 1.
pub fn waiting_mark(n: usize) -> Option<String> {
    (n > 1).then(|| format!("1/{n}"))
}

/// Our lot, or Pass, for the row.
pub fn mine_label(s: &PoolSlot) -> String {
    if passed(s) {
        "Pass".into()
    } else if s.own_lot > 0 {
        format!("You {}", s.own_lot)
    } else if lotted(s) {
        "Lot".into()
    } else {
        "—".into()
    }
}

/// The highest lot on the row.
pub fn high_label(s: &PoolSlot) -> String {
    if s.high_lot > 0 && !s.high_name.is_empty() {
        format!("{} {}", s.high_name, s.high_lot)
    } else if s.high_lot > 0 {
        s.high_lot.to_string()
    } else {
        "No lots".into()
    }
}

/// The pool list, the Lot / Pass row, and one Loot Rules button of the same height.
/// Five controls share the bottom row when each is still a finger target. Otherwise Loot Rules
/// is the row above that, and the four lot buttons keep the bottom edge. `body` already stops
/// at the nav pill, so these controls sit above it.
pub struct PoolChrome {
    pub list: [f32; 4],
    pub lots: [[f32; 4]; 4],
    pub rules: [f32; 4],
}

pub fn pool_chrome(body: [f32; 4], target: f32, gap: f32) -> PoolChrome {
    let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
    let width = body[2].max(1.0);
    let mut h = target.min((body[3] * 0.45).max(1.0)).max(1.0);
    let five = (width - gap * 4.0) / 5.0;
    let one_row = five + 0.5 >= h * 0.75;
    let rows = if one_row { 1.0 } else { 2.0 };
    let need = rows * h + gap * (rows - 1.0);
    if need + gap > body[3] {
        h = ((body[3] - gap * rows) / rows).max(1.0);
    }
    let lots_y = body[1] + (body[3] - h).max(0.0);
    let rules_y = if one_row { lots_y } else { (lots_y - gap - h).max(body[1]) };
    let top = rules_y.min(lots_y);
    let list = [body[0], body[1], width, (top - gap - body[1]).max(1.0)];
    if one_row {
        let w = five.max(1.0);
        let mut lots = [[0.0; 4]; 4];
        for i in 0..4 {
            lots[i] = [body[0] + (w + gap) * i as f32, lots_y, w, h];
        }
        let rules = [body[0] + (w + gap) * 4.0, rules_y, w, h];
        return PoolChrome { list, lots, rules };
    }
    let w = ((width - gap * 3.0) / 4.0).max(1.0);
    let mut lots = [[0.0; 4]; 4];
    for i in 0..4 {
        lots[i] = [body[0] + (w + gap) * i as f32, lots_y, w, h];
    }
    PoolChrome { list, lots, rules: [body[0], rules_y, w.min(width), h] }
}

impl PoolChrome {
    /// Lot, Pass, Lot all, Pass all, and Loot Rules, as one band. The target strip sits above it.
    pub fn band(&self) -> [f32; 4] {
        let mut x0 = self.rules[0];
        let mut y0 = self.rules[1];
        let mut x1 = self.rules[0] + self.rules[2];
        let mut y1 = self.rules[1] + self.rules[3];
        for r in &self.lots {
            x0 = x0.min(r[0]);
            y0 = y0.min(r[1]);
            x1 = x1.max(r[0] + r[2]);
            y1 = y1.max(r[1] + r[3]);
        }
        [x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)]
    }
}

/// One pool row. `body` opens the item card. Waiting rows put Lot and Pass on the right.
#[derive(Clone, Copy, Debug)]
pub struct PoolRowGeom {
    pub body: [f32; 4],
    /// Room left for the name after the icon. The caller shortens the text into this width.
    pub name: [f32; 4],
    /// Zero when the row already shows Lot or Pass instead of the buttons.
    pub lot: [f32; 4],
    pub pass: [f32; 4],
}

/// `row` is the full row. `lead` is the icon and the gap before the name.
/// Waiting rows keep Lot and Pass as wide command-menu bars on the right, at least the touch
/// target tall (`target`). The name uses what is left, and the caller runs `fit_label` on that
/// width. The bars shrink only when a one-glyph name still will not fit beside them.
pub fn pool_row(row: [f32; 4], target: f32, gap: f32, lead: f32, waiting: bool) -> PoolRowGeom {
    let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
    let lead = if lead.is_finite() { lead.max(0.0) } else { 0.0 };
    let x = row[0];
    let y = row[1];
    let w = row[2].max(1.0);
    let h = row[3].max(1.0);
    if !waiting {
        return PoolRowGeom {
            body: [x, y, w, h],
            name: [x + lead, y, (w - lead).max(1.0), h],
            lot: [0.0; 4],
            pass: [0.0; 4],
        };
    }
    let min_name = super::thor_logic::GLYPH;
    let pref_h = target.max(4.0).min(h);
    // lead, one glyph, a gap, then the two bars with a gap between them.
    let overhead = lead + min_name + gap * 2.0;
    let max_each = ((w - overhead) / 2.0).max(1.0);
    let (bw, bh) = super::thor_logic::menu_bar_size(pref_h, max_each);
    let pass_x = x + w - bw;
    let lot_x = pass_x - gap - bw;
    let name_x = x + lead;
    let name_w = (lot_x - gap - name_x).max(1.0);
    let by = y + ((h - bh) * 0.5).max(0.0);
    let body_w = (lot_x - gap - x).max(1.0).min(w);
    PoolRowGeom {
        body: [x, y, body_w, h],
        name: [name_x, y, name_w, h],
        lot: [lot_x, by, bw, bh],
        pass: [pass_x, by, bw, bh],
    }
}

/// The rules sheet: the scrolling list, and Back on the bottom edge of `body` (above the pill).
pub fn rules_sheet(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [f32; 4]) {
    let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
    let h = target.min((body[3] - gap).max(1.0) * 0.45).max(1.0);
    let y = body[1] + (body[3] - h).max(0.0);
    let list = [body[0], body[1], body[2].max(1.0), (y - gap - body[1]).max(1.0)];
    let back = [body[0], y, (body[2] * 0.45).max(h).min(body[2].max(1.0)), h];
    (list, back)
}

pub const LOT_LABELS: [&str; 4] = ["Lot", "Pass", "Lot all", "Pass all"];
pub const RULES_BUTTON: &str = "Loot Rules";

/// Rows the tab lists: in the pool, oldest first.
pub fn listed(slots: &[PoolSlot]) -> Vec<PoolSlot> {
    let mut rows: Vec<PoolSlot> = slots.iter().filter(|s| s.state == 2 && s.item != 0).cloned().collect();
    rows.sort_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)));
    rows
}

/// Loot Rules' own switches, in the order its mod.toml declares them. Missing keys keep those defaults.
pub const RULE_KEYS: [&str; 4] = ["on", "pass_rest", "drop", "stack"];
const RULE_DEFAULTS: [bool; 4] = [false, false, true, false];
pub const RULE_LABELS: [&str; 4] = ["Loot Rules", "Pass Everything Else", "Drop Listed Items", "Stack Loot"];
pub const INSTALL_LABEL: &str = "Install loot-rules";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub on: bool,
    pub pass_rest: bool,
    pub drop: bool,
    pub stack: bool,
}

impl Rules {
    pub const fn defaults() -> Self {
        Self { on: RULE_DEFAULTS[0], pass_rest: RULE_DEFAULTS[1], drop: RULE_DEFAULTS[2], stack: RULE_DEFAULTS[3] }
    }

    pub fn get(self, i: usize) -> bool {
        match i {
            0 => self.on,
            1 => self.pass_rest,
            2 => self.drop,
            3 => self.stack,
            _ => false,
        }
    }

    pub fn set(&mut self, i: usize, v: bool) {
        match i {
            0 => self.on = v,
            1 => self.pass_rest = v,
            2 => self.drop = v,
            3 => self.stack = v,
            _ => {}
        }
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self::defaults()
    }
}

/// `mod-data` beside an `FFXI_CONFIG` copy, else the data dir's. The same place the mod host writes.
fn mod_data() -> std::path::PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => std::path::PathBuf::from(p).with_file_name("mod-data"),
        None => crate::config::data_dir().join("mod-data"),
    }
}

/// Loot Rules' account settings file (`settings.json`). Character scope is not used: the mod declares none.
pub fn rules_file() -> std::path::PathBuf {
    mod_data().join("loot-rules").join("settings.json")
}

fn rules_from(v: &serde_json::Value) -> Rules {
    let mut r = Rules::defaults();
    for (i, key) in RULE_KEYS.iter().enumerate() {
        if let Some(b) = v.get(*key).and_then(|x| x.as_bool()) {
            r.set(i, b);
        }
    }
    r
}

/// The switches in `settings.json`. A missing file, a non-object, or a bad value keeps the mod's defaults.
pub fn read_rules_at(path: &std::path::Path) -> Rules {
    let Ok(meta) = std::fs::metadata(path) else { return Rules::defaults() };
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return Rules::defaults();
    }
    let Ok(bytes) = std::fs::read(path) else { return Rules::defaults() };
    serde_json::from_slice(&bytes).map(|v: serde_json::Value| rules_from(&v)).unwrap_or_else(|_| Rules::defaults())
}

pub fn read_rules() -> Rules {
    read_rules_at(&rules_file())
}

/// Writes one switch into the mod's settings object. Other keys already in the file stay.
/// The companion's switches go through `Host::apply_setting` instead; this is the file shape.
pub fn write_rule_at(path: &std::path::Path, key: &str, value: bool) -> Result<(), String> {
    if !RULE_KEYS.contains(&key) {
        return Err("not a loot-rules setting".into());
    }
    let mut v = if path.is_file() {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 64 * 1024 {
            return Err("settings file is too large".into());
        }
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(serde_json::Value::Null)
    } else {
        serde_json::Value::Null
    };
    if !v.is_object() {
        v = serde_json::json!({});
    }
    v[key] = serde_json::Value::Bool(value);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::write(&tmp, body) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

pub fn write_rule(key: &str, value: bool) -> Result<(), String> {
    write_rule_at(&rules_file(), key, value)
}

/// The mod folder is present (`mods/<id>/mod.toml`).
pub fn mod_installed(id: &str) -> bool {
    crate::config::mods_dir().join(id).join("mod.toml").is_file()
}

/// Starts the catalogue install of loot-rules, the same fetch and install the Mods window uses.
/// Tests do not download. A second install, including one the Mods window already started, is refused.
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
        let result = install_loot_rules();
        super::modsui::install_unlock();
        let _ = tx.send(result);
    });
    rx
}

fn install_loot_rules() -> Result<String, String> {
    let entries = super::catalogue::fetch_from(super::catalogue::Source::Standard, super::catalogue::List::Mods, &[])
        .map_err(|e| format!("{e:#}"))?;
    let entry = entries.into_iter().find(|e| e.id == "loot-rules").ok_or("loot-rules is not in the catalogue")?;
    let progress = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    super::catalogue::install(
        &entry,
        &super::catalogue::root_of(&entry),
        &progress,
        super::catalogue::Source::Standard,
        &[],
    )
    .map_err(|e| format!("{e:#}"))
}

/// One drop the tracker recorded: the item, who it came from, and who received it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub item: String,
    pub from: String,
    pub who: String,
}

const DROP_CAP: usize = 24;
const DROP_FILE_CAP: u64 = 256 * 1024;

fn clean_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// The character storage file the mod host uses (`character-{world}-{name}.json`).
pub fn tracker_character_file(world: &str, name: &str) -> std::path::PathBuf {
    mod_data().join("loot-tracker").join(format!("character-{}-{}.json", clean_key(world), clean_key(name)))
}

pub fn tracker_account_file() -> std::path::PathBuf {
    mod_data().join("loot-tracker").join("account.json")
}

fn push_drop(out: &mut Vec<Drop>, v: &serde_json::Value) {
    if out.len() >= DROP_CAP {
        return;
    }
    let Some(obj) = v.as_object() else { return };
    let item = obj.get("item").and_then(|x| x.as_str()).unwrap_or("").trim();
    if item.is_empty() || item.len() > 80 {
        return;
    }
    let from = obj.get("from").and_then(|x| x.as_str()).unwrap_or("").trim();
    let who = obj.get("who").and_then(|x| x.as_str()).unwrap_or("").trim();
    let who = if who.is_empty() { "—" } else { who };
    if out.iter().any(|d| d.item == item && d.from == from && d.who == who) {
        return;
    }
    out.push(Drop {
        item: item.chars().take(80).collect(),
        from: from.chars().take(80).collect(),
        who: who.chars().take(80).collect(),
    });
}

fn drops_in(v: &serde_json::Value, out: &mut Vec<Drop>) {
    for key in ["recent", "drops"] {
        if let Some(rows) = v.get(key).and_then(|x| x.as_array()) {
            for row in rows {
                push_drop(out, row);
            }
        }
    }
}

/// Rows from a tracker storage file. A missing, huge, or unreadable file is no rows.
pub fn drops_from_file(path: &std::path::Path) -> Vec<Drop> {
    let Ok(meta) = std::fs::metadata(path) else { return Vec::new() };
    if !meta.is_file() || meta.len() > DROP_FILE_CAP {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return Vec::new() };
    let mut out = Vec::new();
    drops_in(&v, &mut out);
    out
}

/// The tracker's saved rows from these two files. The character file first, then the account file.
pub fn saved_drops_at(character: &std::path::Path, account: &std::path::Path) -> Vec<Drop> {
    let mut out = drops_from_file(character);
    if out.len() < DROP_CAP {
        for row in drops_from_file(account) {
            if out.len() >= DROP_CAP {
                break;
            }
            if !out.iter().any(|d| d.item == row.item && d.from == row.from && d.who == row.who) {
                out.push(row);
            }
        }
    }
    out
}

/// The tracker's saved rows: the character file, then the account file, newest-looking order kept as stored.
pub fn saved_drops(world: &str, name: &str) -> Vec<Drop> {
    saved_drops_at(&tracker_character_file(world, name), &tracker_account_file())
}

/// A Loot window line: `Forest Hare: 1 killed — Hare Meat x1`. The mod does not name who received it.
pub fn drops_from_line(line: &str) -> Vec<Drop> {
    let Some((from, rest)) = line.split_once(':') else { return Vec::new() };
    let from = from.trim();
    if from.is_empty() {
        return Vec::new();
    }
    let Some((_, items)) = rest.split_once('\u{2014}') else { return Vec::new() };
    let mut out = Vec::new();
    for part in items.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let item = match part.rfind(" x") {
            Some(i) if part[i + 2..].chars().all(|c| c.is_ascii_digit()) => &part[..i],
            _ => part,
        };
        let item = item.trim();
        if item.is_empty() || out.len() >= DROP_CAP {
            continue;
        }
        out.push(Drop { item: item.to_string(), from: from.to_string(), who: "—".into() });
    }
    out
}

pub fn drops_from_lines(lines: &[String]) -> Vec<Drop> {
    let mut out = Vec::new();
    for line in lines {
        for row in drops_from_line(line) {
            if out.len() >= DROP_CAP {
                return out;
            }
            out.push(row);
        }
    }
    out
}

/// Seconds and size of a file, for the dirty hash. A missing file is 0.
pub fn file_stamp(path: &std::path::Path) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else { return 0 };
    let secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Seconds in the high half, size in the low half, so one changing cannot hide the other.
    secs.wrapping_shl(32) | (meta.len() & 0xffff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::thor_logic;

    fn slot(index: u8, state: u8, item: u16, start: u32, acted: u32, own: i16) -> PoolSlot {
        PoolSlot {
            index,
            state,
            item,
            qty: 1,
            start,
            seen: None,
            acted,
            own_lot: own,
            high_lot: 0,
            high_name: String::new(),
        }
    }

    #[test]
    fn a_new_item_starts_at_five_minutes() {
        let t0 = Instant::now();
        // The server's StartTime is not this clock. A fresh sight is 5:00 whatever that field says.
        let seen = keep_seen(0, 0, 0, None, 100, u32::MAX, t0).unwrap();
        assert_eq!(seen, t0);
        assert_eq!(time_left_ms(seen, t0), POOL_MS);
        assert_eq!(format_left(POOL_MS), "5:00");
        let later = t0 + std::time::Duration::from_millis(1_000);
        assert_eq!(time_left_ms(seen, later), POOL_MS - 1_000);
        assert_eq!(format_left(POOL_MS - 1_000), "4:59");
        assert_eq!(time_left_ms(seen, t0 + std::time::Duration::from_millis(u64::from(POOL_MS))), 0);
        assert_eq!(format_left(0), "0:00");
        assert_eq!(time_left_ms(seen, t0 + std::time::Duration::from_millis(u64::from(POOL_MS) + 50_000)), 0);
        // The same item resent (a lot update, or the pool again at zone-in) does not restart.
        let kept = keep_seen(2, 100, u32::MAX, Some(seen), 100, u32::MAX, later).unwrap();
        assert_eq!(kept, t0);
        assert!(slot_is_new(0, 0, 0, None, 100, u32::MAX));
        assert!(!slot_is_new(2, 100, u32::MAX, Some(seen), 100, u32::MAX));
        assert!(slot_is_new(2, 100, u32::MAX, Some(seen), 200, 1));
        assert_eq!(time_left_ms(kept, later), POOL_MS - 1_000);
        // A different item in the slot starts at 5:00 again.
        let fresh = keep_seen(2, 100, u32::MAX, Some(seen), 200, 1, later).unwrap();
        assert_eq!(fresh, later);
        assert_eq!(time_left_ms(fresh, later), POOL_MS);
    }

    #[test]
    fn lot_all_and_pass_all_skip_answered_and_gone_slots() {
        let slots = vec![
            slot(0, 2, 100, 50, 0, 0),
            slot(1, 2, 101, 10, 2, 0),
            slot(2, 3, 102, 5, 0, 0),
            slot(3, 2, 103, 20, 1, 0),
            slot(4, 2, 0, 1, 0, 0),
            slot(5, 2, 105, 40, 0, -1),
            slot(6, 2, 106, 30, 0, 40),
            slot(7, 2, 107, 15, 0, 0),
        ];
        // 7 (start 15), then 0 (start 50). 5 is passed. 1 and 6 are lotted, 3 passed, 2 gone, 4 empty.
        assert_eq!(targets(&slots), vec![7, 0]);
        assert!(!eligible(&slots[1]));
        assert!(!eligible(&slots[2]));
        assert!(!eligible(&slots[3]));
        assert!(!eligible(&slots[5]));
        assert!(!eligible(&slots[6]));
        assert_eq!(mine_label(&slots[3]), "Pass");
        assert_eq!(mine_label(&slots[6]), "You 40");
        let mut named = slots[0].clone();
        named.high_lot = 80;
        named.high_name = "Alice".into();
        assert_eq!(high_label(&named), "Alice 80");
        assert_eq!(high_label(&slots[0]), "No lots");
    }

    #[test]
    fn loot_rules_settings_round_trip_the_mod_file() {
        let dir = std::env::temp_dir().join(format!("thor-rules-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("mod-data").join("loot-rules").join("settings.json");
        assert_eq!(read_rules_at(&file), Rules::defaults());
        assert!(Rules::defaults().drop);
        assert!(!Rules::defaults().on);
        write_rule_at(&file, "on", true).unwrap();
        write_rule_at(&file, "drop", false).unwrap();
        write_rule_at(&file, "pass_rest", true).unwrap();
        let got = read_rules_at(&file);
        assert!(got.on && got.pass_rest && !got.drop && !got.stack);
        assert!(write_rule_at(&file, "nope", true).is_err());
        assert!(!Rules::defaults().get(4));
        assert!(!Rules::defaults().get(99));
        assert!(!file.with_extension("json.tmp").exists());
        std::fs::write(&file, b"not json").unwrap();
        assert_eq!(read_rules_at(&file), Rules::defaults());
        std::fs::write(&file, vec![b'x'; 70_000]).unwrap();
        assert_eq!(read_rules_at(&file), Rules::defaults());
        assert!(write_rule_at(&file, "drop", false).is_err());
        assert!(!file.with_extension("json.tmp").exists());
        let blocked = dir.join("mod-data").join("loot-rules").join("blocked.json");
        std::fs::create_dir_all(&blocked).unwrap();
        assert!(write_rule_at(&blocked, "drop", false).is_err());
        assert!(!blocked.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tracker_rows_come_from_its_file_and_skip_bad_ones() {
        let dir = std::env::temp_dir().join(format!("thor-drops-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("character-Test-Alice.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"recent":[{"item":"Hare Meat","from":"Forest Hare","who":"Alice"},{"item":""},{"no":1},{"item":"Beetle Jaw","from":"Beetle"}],"drops":[{"item":"Hare Meat","from":"Forest Hare","who":"Alice"}]}"#,
        )
        .unwrap();
        let rows = drops_from_file(&file);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].who, "Alice");
        assert_eq!(rows[1].who, "—");
        std::fs::write(&file, b"{").unwrap();
        assert!(drops_from_file(&file).is_empty());
        std::fs::write(&file, vec![b'y'; (DROP_FILE_CAP as usize) + 8]).unwrap();
        assert!(drops_from_file(&file).is_empty());
        let lines = vec!["Forest Hare: 1 killed — Hare Meat x1, Beetle Jaw x2".to_string()];
        let live = drops_from_lines(&lines);
        assert_eq!(live.len(), 2);
        assert_eq!(live[0].item, "Hare Meat");
        assert_eq!(live[0].from, "Forest Hare");
        assert_eq!(live[0].who, "—");
        assert_eq!(live[1].item, "Beetle Jaw");
        assert!(drops_from_line("Forest Hare: 1 killed").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] - 0.4 && b[0] < a[0] + a[2] - 0.4 && a[1] < b[1] + b[3] - 0.4 && b[1] < a[1] + a[3] - 0.4
    }

    /// The pool page is the list plus one control row. The rules toggles are not on it, and the row
    /// sits above the nav pill at the Thor's size.
    #[test]
    fn pool_page_fits_above_the_nav_pill_at_thor_size() {
        for density in [2.0_f32, 2.5] {
            let layout = thor_logic::screen_layout([1240, 1080], density);
            let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, 0);
            let page = thor_logic::page_for(&layout, thor_logic::TREASURE_TAB, bar.occlude);
            let chrome = pool_chrome(page.body, page.target, page.gap);
            let pill = bar.pill[1];
            assert!(
                (chrome.rules[1] - chrome.lots[0][1]).abs() < 0.6,
                "Loot Rules shares the Lot row at Thor size, d={density}: {:?}",
                chrome.rules
            );
            assert!((chrome.rules[3] - chrome.lots[0][3]).abs() < 0.6, "same height");
            let between = chrome.rules[1] - (chrome.list[1] + chrome.list[3]);
            assert!(between < page.gap + 1.0, "no rules rows between the list and the buttons: gap {between}");
            let mut rects = chrome.lots.to_vec();
            rects.push(chrome.rules);
            for r in &rects {
                assert!(r[1] + r[3] <= pill + 0.6, "control {r:?} meets the pill at {pill}");
                assert!(r[1] + r[3] <= page.body[1] + page.body[3] + 0.6, "control {r:?} leaves the page");
                assert!(r[3] + 0.6 >= page.target * 0.5, "short control {r:?}");
            }
            for (i, a) in rects.iter().enumerate() {
                for b in rects.iter().skip(i + 1) {
                    assert!(!overlaps(*a, *b), "{a:?} overlaps {b:?}");
                }
            }
            let (list, back) = rules_sheet(page.body, page.target, page.gap);
            assert!(back[1] + back[3] <= pill + 0.6, "sheet Back {back:?} meets the pill");
            assert!(list[1] + list[3] <= back[1] + 0.6, "sheet list covers Back");
            assert!((back[3] - chrome.lots[0][3]).abs() < 0.6, "Back is the same height as Lot");
        }
    }

    #[test]
    fn the_loot_card_takes_the_oldest_item_still_waiting() {
        // Lotted, passed, then two still waiting. The older start wins; an equal start keeps the lower slot.
        let rows = vec![
            slot(0, 2, 10, 50, 2, 0),
            slot(1, 2, 11, 5, 1, 0),
            slot(2, 2, 12, 40, 0, 0),
            slot(3, 2, 13, 20, 0, 0),
            slot(4, 2, 14, 20, 0, 0),
            slot(5, 0, 15, 1, 0, 0),
            slot(6, 2, 16, 8, 0, 4),
            slot(7, 2, 17, 9, 0, -1),
        ];
        let oldest = oldest_waiting(&rows).unwrap();
        assert_eq!(oldest.index, 3);
        assert_eq!(oldest.item, 13);
        assert_eq!(waiting_count(&rows), 3);
        assert_eq!(waiting_mark(1), None);
        assert_eq!(waiting_mark(3).as_deref(), Some("1/3"));
        let left: Vec<u8> = [rows[2].clone(), rows[3].clone(), rows[4].clone()]
            .iter()
            .filter(|s| eligible(s))
            .map(|s| s.index)
            .collect();
        assert_eq!(left, vec![2, 3, 4]);
        let answered = [rows[0].clone(), rows[1].clone(), rows[6].clone(), rows[7].clone()];
        assert!(answered.iter().all(|s| !eligible(s)));
        assert!(oldest_waiting(&answered).is_none());
    }

    #[test]
    fn two_quick_loot_card_passes_send_only_the_painted_item() {
        let older = slot(0, 2, 100, 10, 0, 0);
        let newer = slot(1, 2, 200, 30, 0, 0);
        let mut rows = vec![older, newer];
        let mut held = false;
        assert_eq!(press_painted(&mut held, 0, 100, 10, &rows), Some(0));
        rows[0].acted = 1;
        assert_eq!(press_painted(&mut held, 0, 100, 10, &rows), None, "the second pass waits for a new paint");
        assert!(eligible(&rows[1]), "the next item was not passed");
        assert!(!eligible(&rows[0]));

        // The lot was refused, so the painted item is still waiting. The press is still spent.
        let rows = vec![slot(0, 2, 100, 10, 0, 0), slot(1, 2, 200, 30, 0, 0)];
        let mut held = false;
        assert_eq!(press_painted(&mut held, 0, 100, 10, &rows), Some(0));
        assert_eq!(press_painted(&mut held, 0, 100, 10, &rows), None);
        assert!(eligible(&rows[0]) && eligible(&rows[1]));
        held = false;
        assert_eq!(press_painted(&mut held, 0, 100, 10, &rows), Some(0), "a new paint arms the same item again");

        // Awarded before the tap. The next item is oldest now, and the press still refuses it.
        let mut awarded = rows.clone();
        awarded[0].state = 0;
        let mut held = false;
        assert_eq!(press_painted(&mut held, 0, 100, 10, &awarded), None, "a shifted pool refuses");
        assert_eq!(oldest_waiting(&awarded).unwrap().item, 200);
        assert!(held);

        // The same slot now holds a different item. Do not lot that one either.
        let mut shifted = rows;
        shifted[0].item = 999;
        let mut held = false;
        assert_eq!(press_painted(&mut held, 0, 100, 10, &shifted), None);
        assert_eq!(oldest_waiting(&shifted).unwrap().item, 999);
        assert!(held);
    }

    /// A row bubble lots the item that row drew, not the oldest, and a shifted pool sends nothing.
    #[test]
    fn a_row_bubble_acts_on_its_painted_item_and_a_shifted_pool_refuses() {
        let rows = vec![slot(0, 2, 100, 10, 0, 0), slot(1, 2, 200, 30, 0, 0)];
        let mut held = false;
        assert_eq!(press_painted(&mut held, 1, 200, 30, &rows), Some(1));
        assert!(eligible(&rows[0]), "the other row was not lotted");
        assert_eq!(press_painted(&mut held, 1, 200, 30, &rows), None, "the second tap waits for a new paint");
        held = false;
        let mut shifted = rows;
        shifted[1].item = 100;
        shifted[1].start = 10;
        assert_eq!(press_painted(&mut held, 1, 200, 30, &shifted), None, "a shifted pool refuses");
        assert!(eligible(&shifted[0]) && eligible(&shifted[1]));
        assert!(held);
    }

    fn row_overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[2] > 1.0
            && b[2] > 1.0
            && a[0] < b[0] + b[2] - 0.4
            && b[0] < a[0] + a[2] - 0.4
            && a[1] < b[1] + b[3] - 0.4
            && b[1] < a[1] + a[3] - 0.4
    }

    fn inside_row(part: [f32; 4], row: [f32; 4]) -> bool {
        part[0] + 0.6 >= row[0]
            && part[1] + 0.6 >= row[1]
            && part[0] + part[2] <= row[0] + row[2] + 0.6
            && part[1] + part[3] <= row[1] + row[3] + 0.6
    }

    /// A long name does not shrink the bubbles. They shrink only once the name is down to one glyph.
    #[test]
    fn row_bubbles_shrink_only_after_the_name_is_one_glyph() {
        let target = 40.0;
        let gap = 4.0;
        let lead = 28.0;
        let h = 46.0;
        let wide = [0.0, 0.0, 320.0, h];
        let roomy = pool_row(wide, target, gap, lead, true);
        assert!(roomy.lot[2] > roomy.lot[3] + 0.5, "a wide row uses a bar {:?}", roomy.lot);
        assert!((roomy.lot[3] - target).abs() < 0.6, "height stays the touch target {:?}", roomy.lot);
        assert!(roomy.name[2] > thor_logic::GLYPH * 4.0, "the name keeps the spare width");
        let (bw, _bh) = (roomy.lot[2], roomy.lot[3]);
        let tight_w = lead + thor_logic::GLYPH + gap * 2.0 + bw * 2.0;
        let tight = pool_row([0.0, 10.0, tight_w, h], target, gap, lead, true);
        assert!((tight.lot[2] - bw).abs() < 0.6, "one glyph still leaves the bars {:?}", tight.lot);
        assert!((tight.name[2] - thor_logic::GLYPH).abs() < 1.5, "name {:?}", tight.name);
        let narrow = pool_row([0.0, 20.0, tight_w - 24.0, h], target, gap, lead, true);
        assert!(narrow.lot[2] + 0.6 < bw, "the bars give way once the name cannot {:?}", narrow.lot);
        assert!(narrow.lot[2] > narrow.lot[3] + 0.5, "a shrunk bar stays wide {:?}", narrow.lot);
        assert!(narrow.name[2] + 0.6 >= thor_logic::GLYPH, "the name stays one glyph {:?}", narrow.name);
        for (geom, row) in [(roomy, wide), (tight, [0.0, 10.0, tight_w, h]), (narrow, [0.0, 20.0, tight_w - 24.0, h])] {
            assert!(inside_row(geom.lot, row) && inside_row(geom.pass, row), "{geom:?}");
            assert!(!row_overlaps(geom.body, geom.lot));
            assert!(!row_overlaps(geom.lot, geom.pass));
            assert!(!row_overlaps(geom.name, geom.lot));
        }
        let answered = pool_row(wide, target, gap, lead, false);
        assert_eq!(answered.lot, [0.0; 4]);
        assert_eq!(answered.pass, [0.0; 4]);
        assert!((answered.body[2] - wide[2]).abs() < 0.6, "an answered row is the whole row");
    }

    /// Landscape, portrait, and a narrow panel. The bubbles stay in the row and on the list.
    #[test]
    fn pool_rows_fit_landscape_portrait_and_narrow() {
        for (px, density) in [([1240u32, 1080], 2.0), ([1080u32, 1920], 2.0), ([800u32, 480], 2.0)] {
            let layout = thor_logic::screen_layout(px, density);
            let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, 0);
            let page = thor_logic::page_for(&layout, thor_logic::TREASURE_TAB, bar.occlude);
            let chrome = pool_chrome(page.body, page.target, page.gap);
            let list = chrome.list;
            let row_h = (layout.target * 1.15).max(28.0).min(list[3].max(1.0));
            let icon = (row_h * 0.72).min(layout.target);
            let row = [list[0] + 2.0, list[1] + 4.0, (list[2] - 4.0).max(1.0), row_h];
            let geom = pool_row(row, layout.target, layout.gap, icon + 8.0, true);
            assert!(inside_row(geom.body, row), "body leaves the row on {px:?} {:?}", geom.body);
            assert!(inside_row(geom.lot, row) && inside_row(geom.pass, row), "bubbles leave the row on {px:?}");
            assert!(inside_row(geom.lot, list) && inside_row(geom.pass, list), "bubbles leave the list on {px:?}");
            assert!(geom.lot[2] > geom.lot[3] + 0.5, "Lot is a wide bar on {px:?} {:?}", geom.lot);
            assert!(!row_overlaps(geom.body, geom.lot), "body covers Lot on {px:?}");
            assert!(!row_overlaps(geom.lot, geom.pass), "bubbles overlap on {px:?}");
            assert!(!row_overlaps(geom.name, geom.lot), "the name covers Lot on {px:?}");
            let thumb = geom.lot[2] + 0.6 >= layout.target * 0.75;
            if thumb {
                assert!(geom.name[2] > 1.0, "no name room on {px:?}");
            } else {
                assert!(
                    geom.name[2] + 0.6 >= thor_logic::GLYPH,
                    "bubbles shrank before the name on {px:?} {:?}",
                    geom.name
                );
            }
            for button in chrome.lots.iter().chain(std::iter::once(&chrome.rules)) {
                assert!(!row_overlaps(geom.lot, *button), "Lot meets the bar on {px:?}");
                assert!(!row_overlaps(geom.pass, *button), "Pass meets the bar on {px:?}");
            }
        }
    }

    /// Lot and Pass stay a 7 mm target on the card and on a treasure row, clear of the icon and the name.
    #[test]
    fn menu_buttons_fit_three_screens() {
        let screens = [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)];
        for (px, density) in screens {
            let layout = thor_logic::screen_layout(px, density);
            let need = thor_logic::mm_to_px(7.0, density);
            let bar = thor_logic::nav_geom(&layout, &thor_logic::DEFAULT_NAV_PINS, 5, false, 0);
            let card = thor_logic::loot_card(&layout, bar.pill);
            let page = thor_logic::page_for(&layout, thor_logic::TREASURE_TAB, bar.occlude);
            let chrome = pool_chrome(page.body, page.target, page.gap);
            let list = chrome.list;
            let row_h = (layout.target * 1.15).max(28.0).min(list[3].max(1.0));
            let icon = (row_h * 0.72).min(layout.target);
            let row = [list[0] + 2.0, list[1] + 4.0, (list[2] - 4.0).max(1.0), row_h];
            let geom = pool_row(row, layout.target, layout.gap, icon + 8.0, true);
            for (what, r) in
                [("card Lot", card.lot), ("card Pass", card.pass), ("row Lot", geom.lot), ("row Pass", geom.pass)]
            {
                let (dw, dh) = (r[2] * layout.scale, r[3] * layout.scale);
                assert!(dw + 0.6 >= need && dh + 0.6 >= need, "{what} under 7 mm on {px:?} @{density} {r:?}");
                let stamp = super::super::game_ui::menu_button_stamp(r, false);
                let down = super::super::game_ui::menu_button_stamp(r, true);
                assert!(r[2] > r[3] + 0.5, "{what} is not a wide bar {r:?}");
                assert_ne!(stamp.tint, down.tint, "pressed tint");
                assert!(stamp.highlight.is_none() && down.highlight.is_some(), "pressed highlight");
                assert_eq!(stamp.slices, down.slices, "pressed does not move the bar");
                let mut covered = 0.0;
                for slice in stamp.slices {
                    assert!(inside_row(slice, r), "{what} slice leaves the button {slice:?} {r:?}");
                    covered += slice[2];
                }
                assert!((covered - r[2]).abs() < 0.6, "{what} slices do not fill the button");
                assert!((stamp.slices[0][2] - stamp.slices[2][2]).abs() < 0.6, "{what} caps differ");
                assert!(stamp.slices[1][2] > 0.0, "{what} middle slice is empty");
                let lit = down.highlight.expect("pressed highlight");
                assert!(inside_row(lit, r), "{what} highlight leaves the button {lit:?}");
            }
            assert!(!overlaps(card.lot, card.name) && !overlaps(card.pass, card.name), "card name {px:?}");
            assert!(!overlaps(card.lot, card.icon) && !overlaps(card.pass, card.icon), "card icon {px:?}");
            assert!(!overlaps(card.lot, card.pass), "card buttons {px:?}");
            assert!(!row_overlaps(geom.name, geom.lot) && !row_overlaps(geom.lot, geom.pass), "row {px:?}");
            assert!(geom.name[2] + 0.6 >= thor_logic::GLYPH, "row name {px:?}");
        }
    }
}
