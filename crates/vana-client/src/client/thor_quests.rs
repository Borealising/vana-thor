//! Quest and mission steps for the Progress tab.
//!
//! `tools/gen_questdata.py` reads a LandSandBoat checkout and writes `quest-data.txt`. That file is
//! server data, so it is not committed. The client reads it from its data folder (and, on Android,
//! from Download). A missing or corrupt file does not crash: the tab says to see the README.
//! Nothing here is sent to the server.

use super::map::Region;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_RECORDS: usize = 4096;
const MAX_STEPS: usize = 64;
const MAX_NPCS: usize = 8;
const MAX_NEEDS: usize = 8;
const MAX_LINE: usize = 4096;
const RECHECK: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Atom {
    Avail,
    Current,
    Done,
    Key(u16),
    NoKey(u16),
    Item(u16, u32),
    Var,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Gate {
    atoms: Vec<Atom>,
}

#[derive(Clone, Debug)]
struct Npc {
    zone: u16,
    x: f32,
    z: f32,
    name: String,
    place: String,
}

#[derive(Clone, Debug)]
struct ItemNeed {
    count: u32,
    trade: bool,
    name: String,
}

#[derive(Clone, Debug)]
struct Step {
    gate: Gate,
    npcs: Vec<Npc>,
    items: Vec<ItemNeed>,
    keys: Vec<(u16, String)>,
    generated: String,
    walk: String,
}

impl Step {
    fn sentence(&self) -> &str {
        if !self.walk.is_empty() { &self.walk } else { &self.generated }
    }
}

#[derive(Clone, Debug)]
struct Record {
    mission: bool,
    log: u16,
    id: u16,
    area: String,
    name: String,
    steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Book {
    records: Vec<Record>,
}

/// What the client can see. Tests build this directly. The world copy is [`Seen::from_world`].
#[derive(Clone, Debug)]
pub struct Seen {
    quest_cur: [[u32; 8]; 11],
    quest_done: [[u32; 8]; 11],
    nation: u8,
    nation_mission: u16,
    rotz: u32,
    cop: u32,
    assault: u32,
    toau: u32,
    wotg: u32,
    campaign: u32,
    soa: u32,
    rov: u32,
    tvr: u32,
    /// CoP path nibbles (journal `cop_sub`). Branch missions complete from these, not from `cop` alone.
    cop_sub: u32,
    addons: u16,
    nations_done: [u32; 8],
    toau_wotg_done: [u32; 8],
    campaign_done: [u32; 16],
    keys: Vec<u32>,
    items: Vec<(u16, u32)>,
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            quest_cur: [[0; 8]; 11],
            quest_done: [[0; 8]; 11],
            nation: 0,
            nation_mission: 0xffff,
            rotz: 0xffff,
            cop: 0,
            assault: 0,
            toau: 0,
            wotg: 0,
            campaign: 0,
            soa: 0,
            rov: 0,
            tvr: 0,
            cop_sub: 0,
            addons: 0,
            nations_done: [0; 8],
            toau_wotg_done: [0; 8],
            campaign_done: [0; 16],
            keys: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl Seen {
    pub fn from_world(w: &super::World) -> Self {
        let j = &w.journal;
        let mut counts: std::collections::BTreeMap<u16, u32> = std::collections::BTreeMap::new();
        for &(id, count) in w.inv.slots.values() {
            if id != 0 && count != 0 {
                let slot = counts.entry(id).or_default();
                *slot = slot.saturating_add(count);
            }
        }
        Self {
            quest_cur: j.current,
            quest_done: j.completed,
            nation: j.nation,
            nation_mission: j.nation_mission,
            rotz: j.rotz,
            cop: j.cop,
            assault: j.current[6][4],
            toau: j.current[6][5],
            wotg: j.current[6][6],
            campaign: j.current[6][7],
            soa: j.soa,
            rov: j.rov,
            tvr: j.tvr,
            cop_sub: j.cop_sub,
            addons: j.addons,
            nations_done: j.nations_done,
            toau_wotg_done: j.toau_wotg_done,
            campaign_done: j.campaign_done,
            keys: w.key_items.clone(),
            items: counts.into_iter().collect(),
        }
    }

    /// Sets the current-quest bit. Completed stays clear. Tests build a journal by hand.
    #[cfg(test)]
    pub fn accept_quest(&mut self, log: u16, id: u16) {
        if let Some((area, bit)) = quest_slot(log, id) {
            self.quest_cur[area][bit / 32] |= 1 << (bit % 32);
            self.quest_done[area][bit / 32] &= !(1 << (bit % 32));
        }
    }

    #[cfg(test)]
    pub fn give_key(&mut self, id: u16) {
        let idx = (id >> 5) as usize;
        if self.keys.len() <= idx {
            self.keys.resize(idx + 1, 0);
        }
        self.keys[idx] |= 1 << (id & 31);
    }

    #[cfg(test)]
    pub fn give_item(&mut self, id: u16, count: u32) {
        if let Some(slot) = self.items.iter_mut().find(|it| it.0 == id) {
            slot.1 = slot.1.saturating_add(count);
        } else {
            self.items.push((id, count));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAct {
    None,
    Open(u16),
    Guide(u16, i32, i32),
    Fold,
}

#[derive(Clone, Debug)]
pub struct ViewRow {
    pub text: String,
    /// 0 plain, 1 the current step or a header, 2 a ticked step.
    pub tone: u8,
    pub act: RowAct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mark {
    ticked: bool,
    current: bool,
    progress: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tri {
    Yes,
    No,
    Unknown,
}

fn bit(words: &[u32], n: usize) -> bool {
    words.get(n / 32).is_some_and(|w| w >> (n % 32) & 1 != 0)
}

fn quest_slot(log: u16, id: u16) -> Option<(usize, usize)> {
    let n = id as u32;
    let (area, bitn) = match n {
        0..=255 => (log as usize, n as usize),
        1039..=1045 | 1047..=1049 => (9, n as usize - 1000),
        _ => return None,
    };
    (area <= 10 && bitn <= 255).then_some((area, bitn))
}

fn quest_bits(seen: &Seen, log: u16, id: u16) -> (bool, bool) {
    let Some((area, bitn)) = quest_slot(log, id) else { return (false, false) };
    (bit(&seen.quest_cur[area], bitn), bit(&seen.quest_done[area], bitn))
}

/// 0x056 sends SoA as `id * 2 + 0x6E` and RoV as `id + 0x6C` (LSB `0x056_mission.cpp`). The
/// generator stores the LSB id. `0` is a declined start. `999` is the client's empty sentinel.
fn expansion_lsb(raw: u32, log: u16) -> Option<u16> {
    if raw == 0 || raw == 999 {
        return None;
    }
    let id = match log {
        9 => {
            if raw < 0x6E || (raw - 0x6E) % 2 != 0 {
                return None;
            }
            (raw - 0x6E) / 2
        }
        10 => raw.checked_sub(0x6C)?,
        _ => return None,
    };
    u16::try_from(id).ok()
}

fn mission_current(seen: &Seen, log: u16, id: u16) -> bool {
    let id32 = id as u32;
    match log {
        0..=2 => seen.nation as u16 == log && seen.nation_mission == id && seen.nation_mission != 0xffff,
        3 => seen.rotz != 0xffff && seen.rotz == id32,
        4 => seen.cop == id32,
        5 => seen.assault != 0 && seen.assault == id32,
        6 => seen.toau == id32,
        7 => seen.campaign != 0 && seen.campaign == id32,
        8 => seen.wotg == id32,
        9 => expansion_lsb(seen.soa, 9) == Some(id),
        10 => expansion_lsb(seen.rov, 10) == Some(id),
        11 => seen.tvr >> 31 == 0 && (seen.tvr & 0xefff) != 999 && (seen.tvr & 0xefff) == id32,
        12..=14 => {
            let nib = (seen.addons >> (4 * (log - 12))) & 0xf;
            nib == id
        }
        _ => false,
    }
}

fn mission_done(seen: &Seen, log: u16, id: u16) -> bool {
    if mission_current(seen, log, id) {
        return false;
    }
    let idn = id as usize;
    match log {
        0..=3 => id < 64 && bit(&seen.nations_done, log as usize * 64 + idn),
        4 => cop_done(seen, id),
        5 => id < 0x80 && bit(&seen.quest_done[6], 128 + idn),
        6 => id < 0x40 && bit(&seen.toau_wotg_done, idn),
        7 => id < 0x200 && bit(&seen.campaign_done, idn),
        8 => id < 0x40 && bit(&seen.toau_wotg_done, 64 + idn),
        9 => expansion_lsb(seen.soa, 9).is_some_and(|cur| id < cur),
        10 => expansion_lsb(seen.rov, 10).is_some_and(|cur| id < cur),
        11 => {
            let v = seen.tvr & 0xefff;
            seen.tvr >> 31 == 0 && v != 999 && (id as u32) < v
        }
        12..=14 => id < ((seen.addons >> (4 * (log - 12))) & 0xf),
        _ => false,
    }
}

/// Promathia branches (journal `completed` for log 4). The current mission is excluded by the caller.
fn cop_done(seen: &Seen, id: u16) -> bool {
    let n = id as i64;
    let sub = seen.cop_sub as i64;
    let nib = |k: i64| (sub >> (4 * k)) & 0xf;
    let within = |base: i64, k: i64| (0..=nib(k)).contains(&(n - base));
    match seen.cop {
        0x145 => within(330, 0) || within(340, 1) || n <= 325,
        0x212 => within(540, 2) || within(550, 3) || within(560, 4) || n <= 530,
        c => n <= c as i64,
    }
}

fn is_current(seen: &Seen, rec: &Record) -> bool {
    if rec.mission { mission_current(seen, rec.log, rec.id) } else { quest_bits(seen, rec.log, rec.id).0 }
}

fn is_done(seen: &Seen, rec: &Record) -> bool {
    if rec.mission {
        mission_done(seen, rec.log, rec.id)
    } else {
        let (cur, done) = quest_bits(seen, rec.log, rec.id);
        done && !cur
    }
}

fn has_key(seen: &Seen, id: u16) -> bool {
    seen.keys.get((id >> 5) as usize).is_some_and(|w| w >> (id & 31) & 1 != 0)
}

fn item_count(seen: &Seen, id: u16) -> u32 {
    seen.items.iter().find(|it| it.0 == id).map(|it| it.1).unwrap_or(0)
}

fn eval_atom(atom: Atom, seen: &Seen, rec: &Record) -> Tri {
    let (cur, done_bit) = if rec.mission {
        (is_current(seen, rec), is_done(seen, rec))
    } else {
        let (c, d) = quest_bits(seen, rec.log, rec.id);
        (c, d)
    };
    let done = if rec.mission { is_done(seen, rec) } else { done_bit && !cur };
    match atom {
        Atom::Avail => {
            if cur || done_bit {
                Tri::No
            } else {
                Tri::Yes
            }
        }
        Atom::Current => {
            if done {
                Tri::No
            } else if cur {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        Atom::Done => {
            if done {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        Atom::Key(id) => {
            if has_key(seen, id) {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        Atom::NoKey(id) => {
            if has_key(seen, id) {
                Tri::No
            } else {
                Tri::Yes
            }
        }
        Atom::Item(id, n) => {
            if item_count(seen, id) >= n {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        Atom::Var => Tri::Unknown,
    }
}

fn eval_gate(gate: &Gate, seen: &Seen, rec: &Record) -> Tri {
    if gate.atoms.is_empty() {
        return if is_done(seen, rec) { Tri::No } else { Tri::Unknown };
    }
    let mut unknown = false;
    for atom in &gate.atoms {
        match eval_atom(*atom, seen, rec) {
            Tri::No => return Tri::No,
            Tri::Unknown => unknown = true,
            Tri::Yes => {}
        }
    }
    if unknown { Tri::Unknown } else { Tri::Yes }
}

fn has_var(gate: &Gate) -> bool {
    gate.atoms.iter().any(|atom| matches!(atom, Atom::Var))
}

/// A key item or a bag item this step asks for, which the client does not have yet.
fn unmet_need(gate: &Gate, seen: &Seen) -> bool {
    gate.atoms.iter().any(|atom| match atom {
        Atom::Key(id) => !has_key(seen, *id),
        Atom::Item(id, n) => item_count(seen, *id) < *n,
        _ => false,
    })
}

/// The gate is fully visible and a key item or bag item on it is already held.
fn met_need(gate: &Gate) -> bool {
    !has_var(gate) && gate.atoms.iter().any(|atom| matches!(atom, Atom::Key(_) | Atom::Item(_, _)))
}

/// The client can see this step is behind us: the quest left "available", or a "do not have this
/// key" step now has the key. A char var never passes. An unmet key or bag item never passes.
fn passed_visible(gate: &Gate, seen: &Seen, rec: &Record) -> bool {
    if has_var(gate) || unmet_need(gate, seen) {
        return false;
    }
    let open = is_current(seen, rec) || is_done(seen, rec);
    let past_avail = open && gate.atoms.iter().any(|atom| matches!(atom, Atom::Avail));
    let past_nokey = gate.atoms.iter().any(|atom| matches!(atom, Atom::NoKey(id) if has_key(seen, *id)));
    past_avail || past_nokey
}

fn marks(rec: &Record, seen: &Seen) -> Vec<Mark> {
    let n = rec.steps.len();
    if n == 0 {
        return Vec::new();
    }
    if is_done(seen, rec) {
        return vec![Mark { ticked: true, current: false, progress: false }; n];
    }
    let states: Vec<Tri> = rec.steps.iter().map(|s| eval_gate(&s.gate, seen, rec)).collect();
    // A later step ticks earlier ones only when the client can see a key or an item on that later
    // step. A bare "current" or "missing key" must not jump past a char var.
    let specific =
        states.iter().enumerate().rev().find(|&(i, state)| matches!(state, Tri::Yes) && met_need(&rec.steps[i].gate));
    let found = if let Some((i, _)) = specific {
        Some((i, false))
    } else {
        let mut at = None;
        for (i, state) in states.iter().enumerate() {
            if has_var(&rec.steps[i].gate) || matches!(state, Tri::Unknown) {
                at = Some((i, true));
                break;
            }
            if matches!(state, Tri::Yes) {
                at = Some((i, false));
                break;
            }
            if is_current(seen, rec) && unmet_need(&rec.steps[i].gate, seen) {
                at = Some((i, false));
                break;
            }
        }
        at
    };
    if let Some((cur, progress)) = found {
        return rec
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| {
                let tick = i < cur
                    && if specific.is_some() {
                        !has_var(&step.gate) && !unmet_need(&step.gate, seen)
                    } else {
                        passed_visible(&step.gate, seen, rec)
                    };
                Mark { ticked: tick, current: i == cur, progress: i == cur && progress }
            })
            .collect();
    }
    if is_current(seen, rec) {
        // Every condition the client can see has passed, and the quest is still open.
        let mut out = vec![Mark { ticked: true, current: false, progress: false }; n];
        out.push(Mark { ticked: false, current: true, progress: true });
        return out;
    }
    vec![Mark { ticked: false, current: false, progress: false }; n]
}

fn parse_gate(text: &str) -> Gate {
    let mut atoms = Vec::new();
    if text.is_empty() || text == "x" {
        return Gate { atoms };
    }
    for part in text.split('+') {
        let atom = match part {
            "a" => Some(Atom::Avail),
            "c" => Some(Atom::Current),
            "d" => Some(Atom::Done),
            "v" => Some(Atom::Var),
            "x" => None,
            p if p.starts_with('k') => p[1..].parse().ok().map(Atom::Key),
            p if p.starts_with('n') => p[1..].parse().ok().map(Atom::NoKey),
            p if p.starts_with('i') => {
                let mut bits = p[1..].split(':');
                let id = bits.next().and_then(|s| s.parse::<u16>().ok());
                let count = bits.next().unwrap_or("1").parse::<u32>().unwrap_or(1);
                id.filter(|_| count > 0).map(|id| Atom::Item(id, count))
            }
            _ => None,
        };
        if let Some(atom) = atom {
            atoms.push(atom);
        }
    }
    Gate { atoms }
}

fn field(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.len() >= limit {
            break;
        }
        if ch == '\t' || ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

/// `V1` tab-separated quest data. A file that is not quest data is an error. A bad line is skipped.
pub fn parse(text: &str) -> Result<Book, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err("quest data is too large".into());
    }
    let mut records = Vec::new();
    let mut saw = false;
    let mut cur: Option<Record> = None;
    let mut bare = false;
    let flush = |cur: &mut Option<Record>, records: &mut Vec<Record>, bare: bool| {
        if let Some(rec) = cur.take() {
            if records.len() < MAX_RECORDS {
                let mut rec = rec;
                if bare {
                    rec.steps.clear();
                }
                records.push(rec);
            }
        }
    };
    for raw in text.lines() {
        if raw.len() > MAX_LINE {
            continue;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !saw {
            if line != "V1" {
                return Err("expected V1".into());
            }
            saw = true;
            continue;
        }
        let mut cols = line.split('\t');
        match cols.next() {
            Some("Q" | "U") => {
                let tag = line.starts_with('U');
                flush(&mut cur, &mut records, bare);
                bare = tag;
                let kind = cols.next();
                let log: u16 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(u16::MAX);
                let id: u16 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(u16::MAX);
                let area = cols.next().unwrap_or("");
                let name = cols.next().unwrap_or("");
                if !matches!(kind, Some("q" | "m"))
                    || area.is_empty()
                    || name.is_empty()
                    || log == u16::MAX
                    || id == u16::MAX
                {
                    cur = None;
                    continue;
                }
                cur = Some(Record {
                    mission: kind == Some("m"),
                    log,
                    id,
                    area: field(area, 80),
                    name: field(name, 80),
                    steps: Vec::new(),
                });
            }
            Some("S") if cur.is_some() && !bare => {
                let _idx = cols.next();
                let gate = cols.next().unwrap_or("x");
                if let Some(rec) = cur.as_mut()
                    && rec.steps.len() < MAX_STEPS
                {
                    rec.steps.push(Step {
                        gate: parse_gate(gate),
                        npcs: Vec::new(),
                        items: Vec::new(),
                        keys: Vec::new(),
                        generated: String::new(),
                        walk: String::new(),
                    });
                }
            }
            Some("N") if cur.is_some() => {
                let zone: u16 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(u16::MAX);
                let x: f32 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(f32::NAN);
                let z: f32 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(f32::NAN);
                let name = cols.next().unwrap_or("");
                let place = cols.next().unwrap_or("");
                if let Some(step) = cur.as_mut().and_then(|r| r.steps.last_mut())
                    && zone != u16::MAX
                    && x.is_finite()
                    && z.is_finite()
                    && !name.is_empty()
                    && step.npcs.len() < MAX_NPCS
                {
                    step.npcs.push(Npc { zone, x, z, name: field(name, 80), place: field(place, 80) });
                }
            }
            Some("I") if cur.is_some() => {
                let id: u16 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let count: u32 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(1);
                let role = cols.next().unwrap_or("have");
                let name = cols.next().unwrap_or("");
                if let Some(step) = cur.as_mut().and_then(|r| r.steps.last_mut())
                    && id != 0
                    && !name.is_empty()
                    && step.items.len() < MAX_NEEDS
                {
                    step.items.push(ItemNeed { count: count.max(1), trade: role == "trade", name: field(name, 80) });
                }
            }
            Some("K") if cur.is_some() => {
                let id: u16 = cols.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let name = cols.next().unwrap_or("");
                if let Some(step) = cur.as_mut().and_then(|r| r.steps.last_mut())
                    && !name.is_empty()
                    && step.keys.len() < MAX_NEEDS
                {
                    step.keys.push((id, field(name, 80)));
                }
            }
            Some("G") if cur.is_some() => {
                let text = line.split_once('\t').map(|(_, rest)| rest).unwrap_or("");
                if let Some(step) = cur.as_mut().and_then(|r| r.steps.last_mut()) {
                    step.generated = field(text, 240);
                }
            }
            Some("W") if cur.is_some() => {
                let text = line.split_once('\t').map(|(_, rest)| rest).unwrap_or("");
                if let Some(step) = cur.as_mut().and_then(|r| r.steps.last_mut()) {
                    step.walk = field(text, 240);
                }
            }
            _ => {}
        }
    }
    if !saw {
        return Err("empty quest data".into());
    }
    flush(&mut cur, &mut records, bare);
    Ok(Book { records })
}

/// Flat distance and an 8-point compass. In world (x, z), +z is north.
pub fn distance_line(from: (f32, f32), to: (f32, f32)) -> String {
    let dist = super::thor_map::yalms(from, to);
    if !dist.is_finite() {
        return String::new();
    }
    let bear = super::thor_map::bearing(to.0 - from.0, to.1 - from.1);
    if bear.is_empty() {
        return "here".into();
    }
    format!("{} {bear}", dist.round() as i32)
}

/// The game's grid square for a point on `region`. Empty when there is no map record.
pub fn grid_label(region: Option<&Region>, x: f32, z: f32) -> String {
    let Some(r) = region else { return String::new() };
    let (px, py) = r.px(x, z);
    r.grid(px, py)
}

fn step_text(step: &Step, mark: Mark) -> String {
    let own = if !step.sentence().is_empty() {
        step.sentence().to_string()
    } else if let Some(item) = step.items.first() {
        let verb = if item.trade { "Trade" } else { "Have" };
        format!("{verb} {} {}", item.count, item.name)
    } else if let Some((_, name)) = step.keys.first() {
        format!("Key item: {name}")
    } else {
        String::new()
    };
    let sentence = if mark.progress && own.is_empty() {
        "in progress".to_string()
    } else if mark.progress {
        format!("in progress: {own}")
    } else if own.is_empty() {
        "Continue".to_string()
    } else {
        own
    };
    let mark_s = if mark.ticked {
        "[x]"
    } else if mark.current {
        if mark.progress { "[.]" } else { "[>]" }
    } else {
        "[ ]"
    };
    format!("{mark_s} {sentence}")
}

pub fn list_rows(book: &Book, seen: &Seen, view: u8, collapsed: bool) -> Vec<ViewRow> {
    let mut rows = Vec::new();
    let want = |r: &Record| match view {
        0 => !r.mission && is_current(seen, r),
        1 => r.mission && is_current(seen, r),
        _ => is_done(seen, r),
    };
    let mut idx: Vec<usize> = book.records.iter().enumerate().filter(|(_, r)| want(r)).map(|(i, _)| i).collect();
    if view == 2 {
        rows.push(ViewRow { text: format!("Completed ({})", idx.len()), tone: 1, act: RowAct::Fold });
        if collapsed {
            return rows;
        }
    }
    idx.sort_by(|&a, &b| {
        let (ra, rb) = (&book.records[a], &book.records[b]);
        ra.area.cmp(&rb.area).then(ra.name.cmp(&rb.name)).then(ra.id.cmp(&rb.id))
    });
    let mut area = "";
    for i in idx {
        let rec = &book.records[i];
        if rec.area != area {
            area = &rec.area;
            rows.push(ViewRow { text: rec.area.clone(), tone: 1, act: RowAct::None });
        }
        let mut text = rec.name.clone();
        if rec.steps.is_empty() {
            text.push_str("  no step data");
        }
        rows.push(ViewRow { text, tone: 0, act: RowAct::Open(i as u16) });
    }
    if rows.is_empty() {
        let text = if view == 1 { "No current missions." } else { "No current quests." };
        rows.push(ViewRow { text: text.into(), tone: 2, act: RowAct::None });
    }
    rows
}

pub fn detail_rows(
    book: &Book,
    seen: &Seen,
    index: u16,
    zone: u16,
    pos: (f32, f32),
    regions: &[Region],
) -> Vec<ViewRow> {
    let Some(rec) = book.records.get(index as usize) else {
        return vec![ViewRow { text: "quest data not found, see README".into(), tone: 2, act: RowAct::None }];
    };
    let mut rows = vec![ViewRow { text: rec.name.clone(), tone: 1, act: RowAct::None }];
    if rec.steps.is_empty() {
        rows.push(ViewRow { text: "no step data".into(), tone: 2, act: RowAct::None });
        return rows;
    }
    let marked = marks(rec, seen);
    for (i, step) in rec.steps.iter().enumerate() {
        let mark = marked.get(i).copied().unwrap_or(Mark { ticked: false, current: false, progress: false });
        let tone = if mark.ticked {
            2
        } else if mark.current {
            1
        } else {
            0
        };
        rows.push(ViewRow { text: step_text(step, mark), tone, act: RowAct::None });
        for npc in &step.npcs {
            let mut text = format!("  {}  {}", npc.name, npc.place);
            let placed = npc.x != 0.0 || npc.z != 0.0;
            if placed {
                text.push_str(&format!("  ({:.0}, {:.0})", npc.x, npc.z));
                let grid = grid_label(Region::find(regions, npc.zone).as_ref(), npc.x, npc.z);
                if !grid.is_empty() {
                    text.push(' ');
                    text.push_str(&grid);
                }
                if zone == npc.zone {
                    let dist = distance_line(pos, (npc.x, npc.z));
                    if !dist.is_empty() {
                        text.push(' ');
                        text.push_str(&dist);
                    }
                }
            }
            // A missing position is stored as the origin. A line to that point is not a guide.
            let act = if placed && zone == npc.zone {
                RowAct::Guide(npc.zone, npc.x.round() as i32, npc.z.round() as i32)
            } else {
                RowAct::None
            };
            rows.push(ViewRow { text, tone: 0, act });
        }
    }
    if marked.len() > rec.steps.len() {
        rows.push(ViewRow { text: "[.] in progress".into(), tone: 1, act: RowAct::None });
    }
    rows
}

/// The next mission in this log once the pinned one is complete. Quests stay put.
pub fn follow(book: &Book, seen: &Seen, pin: Pin) -> Option<Pin> {
    if !pin.mission {
        return None;
    }
    let Some(cur) = book.records.iter().find(|r| r.mission && r.log == pin.log && r.id == pin.id) else {
        return None;
    };
    if !is_done(seen, cur) {
        return None;
    }
    if let Some(live) = live_mission(seen, pin.log)
        && live != pin.id
        && book.records.iter().any(|r| r.mission && r.log == pin.log && r.id == live)
    {
        return Some(Pin { mission: true, log: pin.log, id: live });
    }
    book.records
        .iter()
        .filter(|r| r.mission && r.log == pin.log && r.id > pin.id && !is_done(seen, r))
        .min_by_key(|r| r.id)
        .map(|r| Pin { mission: true, log: r.log, id: r.id })
}

fn live_mission(seen: &Seen, log: u16) -> Option<u16> {
    let id = match log {
        0..=2 if seen.nation as u16 == log && seen.nation_mission != 0xffff => seen.nation_mission,
        3 if seen.rotz != 0xffff => seen.rotz as u16,
        4 => seen.cop as u16,
        5 if seen.assault != 0 => seen.assault as u16,
        6 => seen.toau as u16,
        7 if seen.campaign != 0 => seen.campaign as u16,
        8 => seen.wotg as u16,
        9 => return expansion_lsb(seen.soa, 9),
        10 => return expansion_lsb(seen.rov, 10),
        11 if seen.tvr >> 31 == 0 && (seen.tvr & 0xefff) != 999 => (seen.tvr & 0xefff) as u16,
        12..=14 => (seen.addons >> (4 * (log - 12))) & 0xf,
        _ => return None,
    };
    Some(id)
}

pub fn pin_text(book: &Book, seen: &Seen, pin: Pin, zone: u16, pos: (f32, f32)) -> String {
    let Some(rec) = book.records.iter().find(|r| r.mission == pin.mission && r.log == pin.log && r.id == pin.id) else {
        return String::new();
    };
    if rec.steps.is_empty() {
        return trim_line(&format!("{}: no step data", rec.name));
    }
    let marked = marks(rec, seen);
    if marked.len() > rec.steps.len() {
        return trim_line(&format!("{}: in progress", rec.name));
    }
    if let Some((i, _)) = marked.iter().enumerate().find(|(_, m)| m.current) {
        let step = &rec.steps[i];
        let mut line = format!("{}: {}", rec.name, step.sentence());
        if let Some(npc) = step.npcs.iter().find(|n| n.zone == zone && (n.x != 0.0 || n.z != 0.0)) {
            let dist = distance_line(pos, (npc.x, npc.z));
            if !dist.is_empty() && dist != "here" {
                line.push(' ');
                line.push_str(&dist);
            }
        }
        return trim_line(&line);
    }
    if is_done(seen, rec) {
        return trim_line(&format!("{}: complete", rec.name));
    }
    trim_line(&format!("{}: {}", rec.name, rec.steps.first().map(|s| s.sentence()).unwrap_or("")))
}

fn trim_line(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.len() >= 160 {
            break;
        }
        out.push(ch);
    }
    out
}

/// Journal, bags and zone. No position: walking does not change it. A detail view adds the position itself.
pub fn state_bits(w: &super::World) -> u64 {
    let j = &w.journal;
    let mut h = j.received as u64;
    h ^= j.nation_mission as u64 ^ (j.nation as u64) << 16;
    h ^= j.rotz as u64 ^ (j.cop as u64) << 1;
    h ^= j.soa as u64 ^ j.rov as u64 ^ j.tvr as u64 ^ j.addons as u64 ^ j.cop_sub as u64;
    h ^= j.current[6][4] as u64 ^ (j.current[6][5] as u64) << 8;
    h ^= j.current[6][6] as u64 ^ (j.current[6][7] as u64) << 8;
    h ^= w.inv.slots_gen;
    h ^= fold_words(&w.key_items);
    h ^= w.pos_zone as u64;
    // Quest bits and the mission done-lists. `received` only says which records arrived, not what they hold.
    let mut n = 64_u64;
    for row in &j.current {
        n = mix_words(&mut h, row, n);
    }
    for row in &j.completed {
        n = mix_words(&mut h, row, n);
    }
    mix_words(&mut h, &j.nations_done, n);
    n = mix_words(&mut h, &j.toau_wotg_done, n.wrapping_add(100));
    mix_words(&mut h, &j.campaign_done, n.wrapping_add(200));
    h
}

fn mix_words(h: &mut u64, words: &[u32], mut n: u64) -> u64 {
    for w in words {
        n = n.wrapping_add(1);
        *h ^= (*w as u64).wrapping_mul(n | 1);
    }
    n
}

fn fold_words(words: &[u32]) -> u64 {
    let mut h = words.len() as u64;
    for (i, w) in words.iter().enumerate() {
        h ^= (*w as u64).wrapping_mul(i as u64 + 1);
    }
    h
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub mission: bool,
    pub log: u16,
    pub id: u16,
}

pub fn pin_path() -> PathBuf {
    crate::config::config_path()
        .parent()
        .map(|p| p.join("thor-quest-pin.txt"))
        .unwrap_or_else(|| PathBuf::from("thor-quest-pin.txt"))
}

pub fn load_pin(path: &Path) -> Option<Pin> {
    let text = read_capped(path, 256)?;
    let mut cols = text.split_whitespace();
    let kind = cols.next()?;
    let log: u16 = cols.next()?.parse().ok()?;
    let id: u16 = cols.next()?.parse().ok()?;
    matches!(kind, "q" | "m").then_some(Pin { mission: kind == "m", log, id })
}

pub fn save_pin(path: &Path, pin: Option<Pin>) -> bool {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
        && std::fs::create_dir_all(dir).is_err()
    {
        return false;
    }
    let text = match pin {
        Some(p) => format!("{}\t{}\t{}\n", if p.mission { "m" } else { "q" }, p.log, p.id),
        None => String::new(),
    };
    let tmp = path.with_extension("txt.tmp");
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

fn read_capped(path: &Path, max: u64) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(max + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > max {
        return None;
    }
    String::from_utf8(buf).ok()
}

fn data_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "android")]
    {
        vec![
            crate::config::data_dir().join("quest-data.txt"),
            PathBuf::from("/storage/emulated/0/Download/quest-data.txt"),
            PathBuf::from("/storage/emulated/0/vana-thor/quest-data.txt"),
        ]
    }
    #[cfg(not(target_os = "android"))]
    {
        vec![crate::config::data_dir().join("quest-data.txt")]
    }
}

struct Source {
    path: PathBuf,
    modified: SystemTime,
    len: u64,
}

struct Cache {
    checked: Instant,
    source: Option<Source>,
    /// A file that started with `V1` but did not parse. Kept so the same bytes are not read again.
    failed: Option<Source>,
    book: Option<Arc<Book>>,
    stamp: u64,
}

fn cache() -> &'static Mutex<Option<Cache>> {
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    &CACHE
}

fn source_of(path: &Path) -> Option<Source> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    Some(Source {
        path: path.to_path_buf(),
        modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        len: meta.len(),
    })
}

fn same_file(a: &Source, b: &Source) -> bool {
    a.path == b.path && a.modified == b.modified && a.len == b.len
}

fn file_stamp(src: &Source) -> u64 {
    let secs = src.modified.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (src.len ^ secs).max(1)
}

fn refresh(now: Instant) {
    let Ok(mut slot) = cache().lock() else { return };
    if slot.is_none() {
        *slot = Some(Cache {
            checked: now.checked_sub(RECHECK).unwrap_or(now),
            source: None,
            failed: None,
            book: None,
            stamp: 0,
        });
    }
    let Some(cache) = slot.as_mut() else { return };
    // The first call always looks. After that, at most once a minute, and only the file's time and size.
    let first = cache.stamp == 0 && cache.book.is_none() && cache.failed.is_none();
    if !first && now.saturating_duration_since(cache.checked) < RECHECK {
        return;
    }
    cache.checked = now;
    let paths = data_paths();
    let mut saw = false;
    for path in &paths {
        let Some(src) = source_of(path) else { continue };
        saw = true;
        if cache.source.as_ref().is_some_and(|s| same_file(s, &src)) {
            return;
        }
        // A corrupt file is not parsed again until its time or size changes.
        if cache.failed.as_ref().is_some_and(|s| same_file(s, &src)) {
            continue;
        }
        if let Some(text) = read_capped(path, MAX_BYTES)
            && let Ok(book) = parse(&text)
        {
            if cache.failed.as_ref().is_some_and(|s| s.path == src.path) {
                cache.failed = None;
            }
            cache.stamp = file_stamp(&src);
            cache.source = Some(src);
            cache.book = Some(Arc::new(book));
            return;
        }
        let stamp = file_stamp(&src);
        if cache.source.as_ref().is_some_and(|s| s.path == src.path) {
            cache.source = None;
            cache.book = None;
        }
        cache.failed = Some(src);
        if cache.book.is_none() {
            cache.stamp = stamp;
        }
    }
    if !saw && (cache.source.is_some() || cache.book.is_some() || cache.failed.is_some() || cache.stamp == 0) {
        cache.source = None;
        cache.failed = None;
        cache.book = None;
        cache.stamp = 1;
    }
}

pub fn book() -> Option<Arc<Book>> {
    refresh(Instant::now());
    cache().lock().ok().and_then(|c| c.as_ref().and_then(|c| c.book.clone()))
}

pub fn book_stamp() -> u64 {
    refresh(Instant::now());
    cache().lock().ok().and_then(|c| c.as_ref().map(|c| c.stamp)).unwrap_or(0)
}

struct Live {
    shown: bool,
    pin: Option<Pin>,
    line: String,
    state: u64,
    pos: (i32, i32),
    track: bool,
    loaded: bool,
}

fn live() -> &'static Mutex<Live> {
    static LIVE: Mutex<Live> = Mutex::new(Live {
        shown: true,
        pin: None,
        line: String::new(),
        state: u64::MAX,
        pos: (i32::MIN, i32::MIN),
        track: false,
        loaded: false,
    });
    &LIVE
}

pub fn set_shown(on: bool) {
    if let Ok(mut live) = live().lock() {
        if live.shown != on {
            live.shown = on;
            live.state = u64::MAX;
            if !on {
                live.line.clear();
            }
        }
    }
}

pub fn set_pin(pin: Option<Pin>) {
    if let Ok(mut live) = live().lock() {
        live.pin = pin;
        live.loaded = true;
        live.state = u64::MAX;
    }
}

pub fn current_pin() -> Option<Pin> {
    live().lock().ok().and_then(|l| l.pin)
}

/// Mixed into the Progress hash so pinning, or the storyline moving the pin, redraws the line.
pub fn pin_stamp() -> u64 {
    match current_pin() {
        Some(p) => 1 << 48 | (p.mission as u64) << 32 | (p.log as u64) << 16 | p.id as u64,
        None => 0,
    }
}

pub fn identity(book: &Book, index: u16) -> Option<Pin> {
    book.records.get(index as usize).map(|r| Pin { mission: r.mission, log: r.log, id: r.id })
}

/// Rebuilds the top-screen line when the quest, the bags, or a same-zone step has moved.
/// Standing still does not allocate. Tests do not read the player's pin file.
pub fn tick_live(w: &super::World) {
    #[cfg(test)]
    {
        let _ = w;
        return;
    }
    #[cfg(not(test))]
    {
        let (shown, mut pin, loaded) = match live().lock() {
            Ok(l) => (l.shown, l.pin, l.loaded),
            Err(_) => return,
        };
        // The saved pin loads even when the line is off, so the page can still say Unpin.
        if !loaded {
            pin = load_pin(&pin_path());
            if let Ok(mut live) = live().lock() {
                live.pin = pin;
                live.loaded = true;
            }
        }
        if !shown {
            if let Ok(mut live) = live().lock() {
                live.line.clear();
            }
            return;
        }
        let Some(pin) = pin else {
            if let Ok(mut live) = live().lock() {
                live.line.clear();
                live.state = 0;
            }
            return;
        };
        // book_stamp changes when quest-data.txt appears or is replaced.
        let state = state_bits(w) ^ book_stamp();
        let quant = (w.pos.x.round() as i32, w.pos.z.round() as i32);
        let skip = live().lock().ok().is_some_and(|l| l.state == state && (!l.track || l.pos == quant));
        if skip {
            return;
        }
        let Some(book) = book() else {
            if let Ok(mut live) = live().lock() {
                live.line.clear();
                live.state = state;
            }
            return;
        };
        let seen = Seen::from_world(w);
        let mut pin = pin;
        // One completed mission moves the pin to the next in that story. A loop stops at 8.
        for _ in 0..8 {
            match follow(&book, &seen, pin) {
                Some(next) if next != pin => pin = next,
                _ => break,
            }
        }
        if current_pin() != Some(pin) {
            let _ = save_pin(&pin_path(), Some(pin));
            set_pin(Some(pin));
        }
        let line = pin_text(&book, &seen, pin, w.pos_zone, (w.pos.x, w.pos.z));
        let track = same_zone(&book, &seen, pin, w.pos_zone);
        if let Ok(mut live) = live().lock() {
            if live.line != line {
                live.line = line;
            }
            live.state = state;
            live.pos = quant;
            live.track = track;
            live.pin = Some(pin);
        }
    }
}

fn same_zone(book: &Book, seen: &Seen, pin: Pin, zone: u16) -> bool {
    let Some(rec) = book.records.iter().find(|r| r.mission == pin.mission && r.log == pin.log && r.id == pin.id) else {
        return false;
    };
    let marked = marks(rec, seen);
    marked
        .iter()
        .enumerate()
        .find(|(_, m)| m.current)
        .and_then(|(i, _)| rec.steps.get(i))
        .is_some_and(|s| s.npcs.iter().any(|n| n.zone == zone && (n.x != 0.0 || n.z != 0.0)))
}

pub fn with_line(f: impl FnOnce(&str)) {
    if let Ok(live) = live().lock() {
        f(&live.line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> &'static str {
        "\
V1
Q\tq\t1\t1\tBastok\tTrade One
S\t0\ta
N\t234\t10.500\t-20.250\tTalib\tBastok Mines
G\tTalib in Bastok Mines
S\t1\tc
N\t234\t10.500\t-20.250\tTalib\tBastok Mines
I\t90\t4\ttrade\tZinc Ore
G\tTrade 4 Zinc Ore to Talib
Q\tq\t1\t2\tBastok\tKey One
S\t0\tc+n1
K\t1\tZeruhn Report
G\tKey item: Zeruhn Report
U\tq\t1\t3\tBastok\tBroken One
"
    }

    #[test]
    fn parses_a_good_file_and_refuses_a_bad_one() {
        let book = parse(sample()).unwrap();
        assert_eq!(book.records.len(), 3);
        assert_eq!(book.records[0].name, "Trade One");
        assert_eq!(book.records[0].steps.len(), 2);
        assert!(book.records[0].steps[1].items[0].trade);
        assert!(book.records[2].steps.is_empty());
        assert!(parse("this is not quest data").is_err());
        assert!(parse("").is_err());
        let huge = "V1\n".to_string() + &"Q\tq\t1\t1\tBastok\tX\n".repeat(MAX_RECORDS + 10);
        let book = parse(&huge).unwrap();
        assert_eq!(book.records.len(), MAX_RECORDS);
        let mut big = String::from("V1\n");
        big.push_str(&"x".repeat(MAX_BYTES as usize));
        assert!(parse(&big).is_err());
    }

    #[test]
    fn a_file_over_the_cap_is_not_read() {
        let dir = std::env::temp_dir().join(format!("thor-quest-cap-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("big.txt");
        std::fs::write(&path, "0123456789abcdefEXTRA").unwrap();
        assert!(read_capped(&path, 16).is_none());
        std::fs::write(&path, "0123456789abcdef").unwrap();
        assert_eq!(read_capped(&path, 16).as_deref(), Some("0123456789abcdef"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn steps_tick_from_status_keys_and_items() {
        let book = parse(sample()).unwrap();
        let seen = Seen::default();
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        assert!(rows.iter().any(|r| r.text.starts_with("[>]") && r.text.contains("Talib")));
        assert!(rows.iter().any(|r| r.text.starts_with("[ ]") && r.text.contains("Zinc")));
        let mut seen = Seen::default();
        seen.accept_quest(1, 1);
        let rows = detail_rows(&book, &seen, 0, 234, (10.5, -20.25), &[]);
        assert!(rows.iter().any(|r| r.text.starts_with("[x]")));
        assert!(rows.iter().any(|r| r.text.starts_with("[>]") && r.text.contains("Zinc")));
        assert!(rows.iter().any(|r| r.text.contains("here")));
        assert!(rows.iter().any(|r| matches!(r.act, RowAct::Guide(234, _, _))));
        let away = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        assert!(away.iter().all(|r| !matches!(r.act, RowAct::Guide(_, _, _))));
        let mut seen = Seen::default();
        seen.accept_quest(1, 2);
        let rows = detail_rows(&book, &seen, 1, 0, (0.0, 0.0), &[]);
        assert!(rows.iter().any(|r| r.text.starts_with("[>]") && r.text.contains("Zeruhn")));
        seen.give_key(1);
        let rows = detail_rows(&book, &seen, 1, 0, (0.0, 0.0), &[]);
        assert!(rows.iter().any(|r| r.text.contains("in progress")));
        let mut seen = Seen::default();
        seen.quest_done[1][0] |= 1 << 3;
        let bare = list_rows(&book, &seen, 2, false);
        assert!(bare.iter().any(|r| r.text.contains("no step data")));
    }

    #[test]
    fn a_char_var_step_is_in_progress_without_a_tick() {
        let text = "\
V1
Q\tq\t1\t4\tBastok\tVar One
S\t0\tc+v
G\tWait for the mines
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        seen.accept_quest(1, 4);
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        let step = rows.iter().find(|r| r.text.contains("mines")).unwrap();
        assert!(step.text.starts_with("[.]"));
        assert!(step.text.contains("in progress"));
        assert!(!step.text.starts_with("[x]"));
    }

    #[test]
    fn a_visible_later_step_is_current_when_an_earlier_var_is_unknown() {
        let text = "\
V1
Q\tq\t1\t6\tBastok\tPast the var
S\t0\tc+v
G\tWait
S\t1\tc+k2
G\tBring the key
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        seen.accept_quest(1, 6);
        seen.give_key(2);
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        let wait = rows.iter().find(|r| r.text.contains("Wait")).unwrap();
        let bring = rows.iter().find(|r| r.text.contains("key")).unwrap();
        // The char var is not ticked just because a later key is already held.
        assert!(!wait.text.starts_with("[x]"), "{}", wait.text);
        assert!(bring.text.starts_with("[>]"), "{}", bring.text);
    }

    #[test]
    fn a_cop_branch_mission_is_completed_from_the_path_nibble() {
        let text = "\
V1
Q\tm\t4\t330\tPromathia\tPath
S\t0\tc
G\tWalk
Q\tm\t4\t332\tPromathia\tLater
S\t0\tc
G\tLater
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        seen.cop = 0x145;
        seen.cop_sub = 0x01;
        let rows = list_rows(&book, &seen, 2, false);
        assert!(rows.iter().any(|r| r.text.contains("Path")));
        assert!(rows.iter().all(|r| !r.text.contains("Later")));
    }

    #[test]
    fn an_item_in_the_bag_makes_that_step_current() {
        let book = parse("V1\nQ\tq\t1\t5\tBastok\tBag One\nS\t0\ti90:4\nG\tHold the ore\n").unwrap();
        let mut seen = Seen::default();
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        assert!(rows.iter().any(|r| r.text.starts_with("[ ]")));
        seen.give_item(90, 4);
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        assert!(rows.iter().any(|r| r.text.starts_with("[>]") && r.text.contains("ore")));
    }

    #[test]
    fn distance_and_grid_match_the_map() {
        // +z is north, the same way the map picture and the grid rows are drawn.
        assert_eq!(distance_line((0.0, 0.0), (0.0, 10.0)), "10 N");
        assert_eq!(distance_line((0.0, 0.0), (0.0, -10.0)), "10 S");
        assert_eq!(distance_line((0.0, 0.0), (10.0, 0.0)), "10 E");
        assert_eq!(distance_line((0.0, 0.0), (0.0, 0.0)), "here");
        let region = Region { zone: 104, key: 0, num: 0, flags: 0, scale: 1, ki: 1, file: 5, ox: -264, oy: -256 };
        // Jugner Forest: (G-8) is north of (G-15). The line points south.
        assert_eq!(grid_label(Some(&region), -200.0, 0.0), "(G-8)");
        assert_eq!(grid_label(Some(&region), -200.0, -1050.0), "(G-15)");
        assert_eq!(distance_line((-200.0, 0.0), (-200.0, -1050.0)), "1050 S");
        assert_eq!(grid_label(None, 0.0, 0.0), "");
    }

    #[test]
    fn the_pin_file_round_trips_and_a_bad_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("thor-quest-pin-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("thor-quest-pin.txt");
        let pin = Pin { mission: true, log: 4, id: 12 };
        assert!(save_pin(&path, Some(pin)));
        assert_eq!(load_pin(&path), Some(pin));
        assert!(save_pin(&path, None));
        assert_eq!(load_pin(&path), None);
        std::fs::write(&path, "not a pin").unwrap();
        assert_eq!(load_pin(&path), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_finished_mission_pin_moves_to_the_next_one() {
        let text = "\
V1
Q\tm\t1\t0\tBastok\tFirst
S\t0\tc
G\tFirst step
Q\tm\t1\t1\tBastok\tSecond
S\t0\tc
G\tSecond step
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        seen.nation = 1;
        seen.nation_mission = 1;
        // Mission 0 is no longer current. Mark it completed the way the nation log does.
        seen.nations_done[2] = 1; // log 1, bit 0 is word 2 (64 bits per nation: words 2..3 are Bastok).
        let pin = Pin { mission: true, log: 1, id: 0 };
        let next = follow(&book, &seen, pin);
        assert_eq!(next, Some(Pin { mission: true, log: 1, id: 1 }));
    }

    #[test]
    fn soa_and_rov_decode_the_packet_before_comparing() {
        let text = "\
V1
Q\tm\t9\t0\tSeekers of Adoulin\tRumors
S\t0\tc
G\tRumors
Q\tm\t9\t1\tSeekers of Adoulin\tGeomagnetron
S\t0\tc
G\tGeomagnetron
Q\tm\t9\t5\tSeekers of Adoulin\tPinned
S\t0\tc
G\tPinned
Q\tm\t9\t31\tSeekers of Adoulin\tSluices
S\t0\tc
G\tSluices
Q\tm\t10\t0\tRhapsodies of Vana'diel\tRhapsodies
S\t0\tc
G\tRhapsodies
Q\tm\t10\t30\tRhapsodies of Vana'diel\tBeyond
S\t0\tc
G\tBeyond
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        // A fresh character: current 0 is sent as SoA 110 and RoV 108, not as those LSB ids.
        seen.soa = 0x6E;
        seen.rov = 0x6C;
        let done = list_rows(&book, &seen, 2, false);
        let done_text = done.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n");
        assert!(!done_text.contains("Pinned"), "{done_text}");
        assert!(!done_text.contains("Sluices"), "{done_text}");
        assert!(!done_text.contains("Beyond"), "{done_text}");
        let current = list_rows(&book, &seen, 1, false);
        assert!(current.iter().any(|r| r.text.contains("Rumors")));
        assert!(current.iter().any(|r| r.text.contains("Rhapsodies")));
        assert!(current.iter().all(|r| !r.text.contains("Pinned") && !r.text.contains("Sluices")));
        // The pinned later mission is not done, so it does not jump to the encoded number.
        assert_eq!(follow(&book, &seen, Pin { mission: true, log: 9, id: 5 }), None);
        seen.soa = 1 * 2 + 0x6E;
        assert_eq!(
            follow(&book, &seen, Pin { mission: true, log: 9, id: 0 }),
            Some(Pin { mission: true, log: 9, id: 1 })
        );
    }

    #[test]
    fn behind_the_sluices_does_not_tick_var_steps_from_a_later_status() {
        // The shape the generator used to emit, including the trailing current section.
        let text = "\
V1
Q\tm\t9\t31\tSeekers of Adoulin\tBehind the Sluices
S\t0\tc+n2450+v
G\tNo key yet
S\t1\tc+k2450+v
G\tKey and var
S\t2\tc+k2450
G\tHave the key
S\t3\tc+v
G\tLater var
S\t4\tc
G\tStill current
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        seen.soa = 31 * 2 + 0x6E;
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        let no_key = rows.iter().find(|r| r.text.contains("No key")).unwrap();
        let have = rows.iter().find(|r| r.text.contains("Have the key")).unwrap();
        let still = rows.iter().find(|r| r.text.contains("Still current")).unwrap();
        assert!(no_key.text.starts_with("[.]"), "{}", no_key.text);
        assert!(!have.text.starts_with("[x]") && !have.text.starts_with("[>]"), "{}", have.text);
        assert!(!still.text.starts_with("[>]") && !still.text.starts_with("[x]"), "{}", still.text);
        assert!(rows.iter().filter(|r| r.text.starts_with("[x]")).count() == 0);
        seen.give_key(2450);
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        let have = rows.iter().find(|r| r.text.contains("Have the key")).unwrap();
        let no_key = rows.iter().find(|r| r.text.contains("No key")).unwrap();
        assert!(have.text.starts_with("[>]"), "{}", have.text);
        assert!(!no_key.text.starts_with("[x]"), "{}", no_key.text);
    }

    #[test]
    fn a_shot_in_the_dark_stops_on_the_var_step() {
        let text = "\
V1
Q\tq\t4\t1\tOther Areas\tA Shot in the Dark
S\t0\ta
G\tAvailable
S\t1\tv
G\tThe var
S\t2\tc
G\tAccepted
S\t3\td
G\tDone
";
        let book = parse(text).unwrap();
        let seen = Seen::default();
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        assert!(rows.iter().any(|r| r.text.starts_with("[>]") && r.text.contains("Available")));
        assert!(rows.iter().any(|r| r.text.starts_with("[ ]") && r.text.contains("The var")));
        let mut seen = Seen::default();
        seen.accept_quest(4, 1);
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        let var = rows.iter().find(|r| r.text.contains("The var")).unwrap();
        let accepted = rows.iter().find(|r| r.text.contains("Accepted")).unwrap();
        assert!(rows.iter().any(|r| r.text.starts_with("[x]") && r.text.contains("Available")));
        assert!(var.text.starts_with("[.]"), "{}", var.text);
        assert!(accepted.text.starts_with("[ ]"), "{}", accepted.text);
    }

    #[test]
    fn an_unmet_key_step_stays_current() {
        let text = "\
V1
Q\tq\t1\t7\tBastok\tNeeds a key
S\t0\ta
G\tAsk
S\t1\tc+k5
G\tBring key
Q\tq\t1\t8\tBastok\tThen the key
S\t0\ta
G\tAsk
S\t1\tc
G\tRemind
S\t2\tc+k5
G\tBring key
";
        let book = parse(text).unwrap();
        let mut seen = Seen::default();
        seen.accept_quest(1, 7);
        let rows = detail_rows(&book, &seen, 0, 0, (0.0, 0.0), &[]);
        let ask = rows.iter().find(|r| r.text.contains("Ask")).unwrap();
        let bring = rows.iter().find(|r| r.text.contains("Bring")).unwrap();
        assert!(ask.text.starts_with("[x]"), "{}", ask.text);
        assert!(bring.text.starts_with("[>]"), "{}", bring.text);
        seen.give_key(5);
        seen.accept_quest(1, 8);
        let rows = detail_rows(&book, &seen, 1, 0, (0.0, 0.0), &[]);
        let remind = rows.iter().find(|r| r.text.contains("Remind")).unwrap();
        let bring = rows.iter().find(|r| r.text.contains("Bring")).unwrap();
        assert!(remind.text.starts_with("[x]"), "{}", remind.text);
        assert!(bring.text.starts_with("[>]"), "{}", bring.text);
    }

    #[test]
    fn a_bad_id_is_skipped_and_needs_are_capped() {
        let book = parse("V1\nQ\tq\t1\tbad\tBastok\tNope\nQ\tq\t1\t1\tBastok\tYes\nS\t0\tc\n").unwrap();
        assert_eq!(book.records.len(), 1);
        assert_eq!(book.records[0].name, "Yes");
        let mut lines = String::from("V1\nQ\tq\t1\t1\tBastok\tCap\nS\t0\tc\n");
        for i in 1..=20 {
            lines.push_str(&format!("I\t{i}\t1\thave\tItem{i}\nK\t{i}\tKey{i}\n"));
        }
        let book = parse(&lines).unwrap();
        assert_eq!(book.records[0].steps[0].items.len(), MAX_NEEDS);
        assert_eq!(book.records[0].steps[0].keys.len(), MAX_NEEDS);
    }
}
