//! The Gear tab's Upgrades view. Opening it, scrolling it, and tapping a row send nothing.
//!
//! For each equipment slot, the row is a piece this character holds that the current main job can
//! equip. A higher "+N" comes from the item list: the same base name, the same slot, and an
//! overlapping job. "+10" is not "+1". When `job-data.txt` has a step for that piece, the row names
//! the next trade. The card walks the rest of that chain. Without the file, or when the server has
//! no step, the row stays the item-list line and the card says so in one line.
//!
//! Ids from the file are looked up in the client's own name lists. A missing name is the kind
//! ("an NPC in <zone>", "an item"), never the number.

use super::World;
use super::jobdata::{self, Book, Upgrade};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
#[cfg(not(test))]
use std::sync::Mutex;

/// The equipped grid. The chip the Gear tab opens on.
pub const VIEW_EQUIPPED: u8 = 0;
/// The upgrade list.
pub const VIEW_UPGRADES: u8 = 1;

/// The row when this slot has nothing this job can take further.
pub const NO_HIGHER: &str = "no piece with a higher version";
/// The card when `job-data.txt` is not there.
pub const NO_FILE: &str = "No upgrade steps (no job-data.txt).";
/// The card when the file has no step for this piece.
pub const NO_ROW: &str = "This server has no upgrade step for this piece.";

const SLOT_NAMES: [&str; 16] = [
    "Main", "Sub", "Range", "Ammo", "Head", "Body", "Hands", "Legs", "Feet", "Neck", "Waist", "Ear 1", "Ear 2",
    "Ring 1", "Ring 2", "Back",
];

/// How far a chain may run. Artifact and relic trades are a handful of steps; a loop stops sooner.
const PATH_CAP: usize = 16;

pub fn view_id(v: u8) -> u8 {
    if v == VIEW_UPGRADES { VIEW_UPGRADES } else { VIEW_EQUIPPED }
}

/// A short panel (800×480 at the densities this screen uses) keeps one mark. The bag and the
/// next-step sentence sit on the card.
pub fn compact_panel(size: [u32; 2]) -> bool {
    size[1] <= 220
}

/// Slot, name and mark widths on a short panel. The 28 / 20 / 24 floors shrink when the row is narrower.
pub fn compact_widths(w: f32) -> [f32; 3] {
    let w = w.max(1.0);
    let mut slot_w = (w * 0.22).max(28.0);
    let mut mark_w = (w * 0.18).max(24.0);
    let mut name_w = (w - slot_w - mark_w).max(20.0);
    let sum = slot_w + mark_w + name_w;
    if sum > w {
        let scale = w / sum;
        slot_w *= scale;
        mark_w *= scale;
        name_w *= scale;
    }
    [slot_w, name_w, mark_w]
}

/// Plate rows for a path card. The pad, a tap and the paint share this, including the extra row
/// that keeps the text under the close square.
pub fn path_plate_rows(line_n: usize, step: f32) -> usize {
    super::thor_blue::plate_rows(line_n.max(1), step).saturating_add(1)
}

/// The base name and the "+N" rank. A trailing "+10" is rank 10, not a "+1" with a leftover 0.
/// An empty base (the whole name was "+1") is not a family.
pub fn split_rank(name: &str) -> (String, u16) {
    let name = name.trim();
    let bytes = name.as_bytes();
    let mut i = bytes.len();
    if i == 0 {
        return (String::new(), 0);
    }
    while i > 0 && bytes[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == bytes.len() || i == 0 || bytes[i - 1] != b'+' {
        return (name.to_string(), 0);
    }
    let Ok(num) = name[i..].parse::<u16>() else { return (name.to_string(), 0) };
    if num == 0 {
        return (name.to_string(), 0);
    }
    let mut end = i - 1;
    if end > 0 && bytes[end - 1] == b' ' {
        end -= 1;
    }
    let base = name[..end].trim();
    if base.is_empty() {
        return (name.to_string(), 0);
    }
    (base.to_string(), num)
}

/// Log name when the item has one, otherwise the short name. The family is the log name.
pub fn family_base(short: &str, log: &str) -> (String, u16) {
    let src = if log.trim().is_empty() { short } else { log };
    split_rank(src)
}

/// What the row prints. The log name is the one the family is built from.
pub fn piece_label(short: &str, log: &str) -> String {
    let log = log.trim();
    if log.is_empty() { short.trim().to_string() } else { log.to_string() }
}

/// One item from the item list, or a fixture standing in for one.
#[derive(Clone, Debug)]
pub struct Fact {
    pub id: u32,
    pub name: String,
    pub log: String,
    pub slots: u16,
    pub jobs: u32,
    pub level: u16,
}

/// One stack the client has been sent.
#[derive(Clone, Debug)]
pub struct Stack {
    pub id: u16,
    pub container: u8,
    pub count: u32,
    /// The equipment slot this stack is worn in. A bag copy is `None`, so it can fill any slot it fits.
    pub worn_slot: Option<u8>,
}

/// Same base name, the same slot mask, and a job in common.
pub fn same_family(a: &Fact, b: &Fact) -> bool {
    if a.slots == 0 || b.slots == 0 || a.slots != b.slots || a.jobs & b.jobs == 0 {
        return false;
    }
    let (ba, _) = family_base(&a.name, &a.log);
    let (bb, _) = family_base(&b.name, &b.log);
    !ba.is_empty() && ba == bb
}

/// Owned, a higher "+N" is also in a bag, or this piece is the top of its family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Owned,
    Higher,
    Top,
    Empty,
}

/// Name ink. PS2 scale, BGRA, the same order as the Gear page's other text.
pub fn tone_ink(tone: Tone) -> [u8; 4] {
    match tone {
        Tone::Owned => [0x80, 0x80, 0x80, 0x80],
        Tone::Higher => [0x80, 0x70, 0x40, 0x80],
        Tone::Top => [0x30, 0x78, 0x80, 0x80],
        Tone::Empty => [0x60, 0x60, 0x60, 0x80],
    }
}

/// A material on a step. `counted` is false for a named currency the bags do not hold as an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Material {
    pub name: String,
    pub need: u32,
    pub have: u32,
    pub complete: bool,
    pub counted: bool,
}

/// One trade, from this piece to the next.
#[derive(Clone, Debug)]
pub struct Step {
    pub from_name: String,
    pub to_name: String,
    pub place: String,
    pub materials: Vec<Material>,
}

/// Still to bring, summed along the path. A line the character already holds is left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopLine {
    pub name: String,
    pub need: u32,
    pub have: u32,
}

#[derive(Clone, Debug)]
pub struct Card {
    /// Set when there is no file, or this piece has no step. The card draws this and nothing else.
    pub note: Option<String>,
    pub steps: Vec<Step>,
    pub shopping: Vec<ShopLine>,
}

#[derive(Clone, Debug)]
pub struct CardLine {
    pub text: String,
    pub complete: bool,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub slot: u8,
    pub slot_name: String,
    pub name: String,
    pub bag: String,
    /// The wide mark: "+1 exists, Lv 74" or "next: Sagheera, 3 items".
    pub mark: String,
    /// The one mark on a short panel.
    pub short_mark: String,
    pub tone: Tone,
    pub card: Card,
    pub lines: Vec<CardLine>,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub job_label: String,
    pub rows: Vec<Row>,
    /// False when the armour and weapon files were not read. That page's key is not kept.
    pub list_ready: bool,
}

/// Names the page may print. An empty string means the client's lists have no name for that id.
pub struct Names<'a> {
    pub item: &'a dyn Fn(u32) -> String,
    pub zone: &'a dyn Fn(u16) -> String,
    pub npc: &'a dyn Fn(u32, u16) -> String,
}

/// What the list is built from. `book` is `job-data.txt` when the player has one.
pub struct Query<'a> {
    pub job: u8,
    pub job_level: u8,
    pub job_name: &'a str,
    pub catalog: &'a [Fact],
    /// Id to index in `catalog`. Built with the list, so a bag change does not scan it per stack.
    pub by_id: &'a HashMap<u32, usize>,
    pub held: &'a [Stack],
    pub book: Option<&'a Book>,
    pub names: Names<'a>,
}

/// "Mog Safe", or "worn" when the stack is equipped in this slot.
pub fn bag_label(container: u8, worn: bool) -> String {
    if worn { "worn".to_string() } else { super::textcmd::bag_name(container) }
}

fn job_bit(job: u8) -> u32 {
    if job == 0 || job >= 32 { 0 } else { 1u32 << job }
}

fn have_of(held: &[Stack], id: u32) -> u32 {
    held.iter().filter(|s| s.id as u32 == id).fold(0u32, |n, s| n.saturating_add(s.count))
}

/// A missing item name is "an item". The id is not printed.
fn item_name(names: &Names, id: u32) -> String {
    let n = (names.item)(id);
    let n = n.trim();
    if n.is_empty() { "an item".to_string() } else { n.to_string() }
}

/// A missing NPC is "an NPC in <zone>", or "an NPC" when the zone list has no name either.
fn npc_place(names: &Names, npc: u32, zone: u16) -> String {
    let who = (names.npc)(npc, zone);
    let who = who.trim();
    let zone_name = (names.zone)(zone);
    let zone_name = zone_name.trim();
    if !who.is_empty() {
        if zone_name.is_empty() { who.to_string() } else { format!("{who}, {zone_name}") }
    } else if !zone_name.is_empty() {
        format!("an NPC in {zone_name}")
    } else {
        "an NPC".to_string()
    }
}

fn npc_short(place: &str) -> &str {
    place.split(',').next().unwrap_or(place).trim()
}

fn left_of(held: &[Stack], id: u32, spent: &HashMap<u32, u32>) -> u32 {
    have_of(held, id).saturating_sub(spent.get(&id).copied().unwrap_or(0))
}

fn currency_material(
    names: &Names,
    held: &[Stack],
    currency: &str,
    amount: u32,
    spent: &HashMap<u32, u32>,
) -> Option<Material> {
    if currency.is_empty() || currency == "none" || amount == 0 {
        return None;
    }
    if let Some(rest) = currency.strip_prefix("item:") {
        let Ok(id) = rest.parse::<u32>() else { return None };
        let have = left_of(held, id, spent);
        return Some(Material {
            name: item_name(names, id),
            need: amount,
            have,
            complete: have >= amount,
            counted: true,
        });
    }
    Some(Material { name: currency.replace('_', " "), need: amount, have: 0, complete: false, counted: false })
}

fn trade_materials(names: &Names, held: &[Stack], up: &Upgrade, spent: &HashMap<u32, u32>) -> Vec<Material> {
    // Earlier steps stay in `spent`. Lines on this step take their share in order, including an
    // `item:` currency of an id the materials already used.
    let mut owing = spent.clone();
    let mut out = Vec::new();
    for &(id, need) in &up.items {
        if need == 0 {
            continue;
        }
        let have = left_of(held, id, &owing);
        out.push(Material { name: item_name(names, id), need, have, complete: have >= need, counted: true });
        let slot = owing.entry(id).or_insert(0);
        *slot = slot.saturating_add(need);
    }
    if let Some(c) = currency_material(names, held, &up.currency, up.amount, &owing) {
        out.push(c);
    }
    out
}

/// This step's items are gone for the steps after it.
fn note_spent(spent: &mut HashMap<u32, u32>, up: &Upgrade) {
    for &(id, need) in &up.items {
        if need == 0 {
            continue;
        }
        let slot = spent.entry(id).or_insert(0);
        *slot = slot.saturating_add(need);
    }
    if let Some(rest) = up.currency.strip_prefix("item:")
        && let Ok(id) = rest.parse::<u32>()
        && up.amount > 0
    {
        let slot = spent.entry(id).or_insert(0);
        *slot = slot.saturating_add(up.amount);
    }
}

fn fact_named(catalog: &[Fact], by_id: &HashMap<u32, usize>, id: u32, names: &Names) -> String {
    by_id
        .get(&id)
        .and_then(|&i| catalog.get(i))
        .map(|f| piece_label(&f.name, &f.log))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| item_name(names, id))
}

struct Cand<'a> {
    fact: &'a Fact,
    stack: &'a Stack,
    rank: u16,
    next: Option<&'a Fact>,
    higher_owned: bool,
    upgrade: bool,
    multi: bool,
    worn: bool,
}

fn choose(cands: &[Cand<'_>]) -> Option<usize> {
    let live: Vec<usize> =
        cands.iter().enumerate().filter(|(_, c)| c.upgrade || c.next.is_some()).map(|(i, _)| i).collect();
    if !live.is_empty() {
        if let Some(i) = live.iter().copied().find(|&i| cands[i].worn) {
            return Some(i);
        }
        if let Some(i) =
            live.iter().copied().filter(|&i| cands[i].upgrade).max_by_key(|&i| (cands[i].rank, cands[i].fact.id))
        {
            return Some(i);
        }
        return live.into_iter().max_by_key(|&i| (cands[i].rank, cands[i].fact.id));
    }
    let tops: Vec<usize> =
        cands.iter().enumerate().filter(|(_, c)| c.next.is_none() && c.multi).map(|(i, _)| i).collect();
    if tops.is_empty() {
        return None;
    }
    if let Some(i) = tops.iter().copied().find(|&i| cands[i].worn) {
        return Some(i);
    }
    tops.into_iter().max_by_key(|&i| (cands[i].rank, cands[i].fact.id))
}

fn tone_of(c: &Cand) -> Tone {
    if c.higher_owned {
        Tone::Higher
    } else if c.next.is_some() || c.upgrade {
        Tone::Owned
    } else {
        Tone::Top
    }
}

fn plus_mark(next: &Fact, rank: u16) -> (String, String) {
    let wide = if next.level == 0 { format!("+{rank} exists") } else { format!("+{rank} exists, Lv {}", next.level) };
    (wide, format!("+{rank}"))
}

fn next_mark(place: &str, item_n: usize, currency: Option<&str>) -> String {
    let who = npc_short(place);
    if item_n == 1 {
        format!("next: {who}, 1 item")
    } else if item_n > 1 {
        format!("next: {who}, {item_n} items")
    } else if let Some(c) = currency {
        format!("next: {who}, {c}")
    } else {
        format!("next: {who}")
    }
}

fn walk_path(
    start: u32,
    book: &Book,
    catalog: &[Fact],
    by_id: &HashMap<u32, usize>,
    held: &[Stack],
    names: &Names,
) -> (Vec<Step>, Vec<ShopLine>) {
    let mut steps = Vec::new();
    let mut seen = HashSet::new();
    let mut spent: HashMap<u32, u32> = HashMap::new();
    let mut cur = start;
    while steps.len() < PATH_CAP && seen.insert(cur) {
        let Some(up) = book.upgrade_from(cur).first() else { break };
        let materials = trade_materials(names, held, up, &spent);
        note_spent(&mut spent, up);
        steps.push(Step {
            from_name: fact_named(catalog, by_id, cur, names),
            to_name: fact_named(catalog, by_id, up.to, names),
            place: npc_place(names, up.npc, up.zone),
            materials,
        });
        if up.to == cur {
            break;
        }
        cur = up.to;
    }
    let mut sum: HashMap<u32, (String, u32)> = HashMap::new();
    let mut order = Vec::new();
    let mut at = start;
    let mut seen = HashSet::new();
    let mut walked = 0usize;
    while walked < PATH_CAP && seen.insert(at) {
        walked += 1;
        let Some(up) = book.upgrade_from(at).first() else { break };
        for &(id, need) in &up.items {
            if need == 0 {
                continue;
            }
            if let Some(slot) = sum.get_mut(&id) {
                slot.1 = slot.1.saturating_add(need);
            } else {
                order.push(id);
                sum.insert(id, (item_name(names, id), need));
            }
        }
        if let Some(rest) = up.currency.strip_prefix("item:")
            && let Ok(id) = rest.parse::<u32>()
            && up.amount > 0
        {
            if let Some(slot) = sum.get_mut(&id) {
                slot.1 = slot.1.saturating_add(up.amount);
            } else {
                order.push(id);
                sum.insert(id, (item_name(names, id), up.amount));
            }
        }
        if up.to == at {
            break;
        }
        at = up.to;
    }
    let mut shopping = Vec::new();
    for id in order {
        let Some((name, need)) = sum.get(&id) else { continue };
        let have = have_of(held, id);
        if have >= *need {
            continue;
        }
        shopping.push(ShopLine { name: name.clone(), need: *need, have });
    }
    (steps, shopping)
}

fn card_lines(card: &Card) -> Vec<CardLine> {
    if let Some(note) = &card.note {
        return vec![CardLine { text: note.clone(), complete: false }];
    }
    let mut lines = Vec::new();
    for (i, step) in card.steps.iter().enumerate() {
        if i > 0 {
            lines.push(CardLine { text: String::new(), complete: false });
        }
        lines.push(CardLine { text: format!("{}  →  {}", step.from_name, step.to_name), complete: false });
        lines.push(CardLine { text: step.place.clone(), complete: false });
        for m in &step.materials {
            let text = if m.counted {
                format!("{}  {}/{}", m.name, m.have, m.need)
            } else {
                format!("{} × {}", m.name, m.need)
            };
            lines.push(CardLine { text, complete: m.complete });
        }
    }
    if !card.shopping.is_empty() {
        lines.push(CardLine { text: String::new(), complete: false });
        lines.push(CardLine { text: "Shopping".into(), complete: false });
        for s in &card.shopping {
            let missing = s.need.saturating_sub(s.have);
            lines.push(CardLine { text: format!("{}  {missing} still", s.name), complete: false });
        }
    }
    lines
}

fn empty_row(slot: u8) -> Row {
    let slot_name = SLOT_NAMES.get(slot as usize).copied().unwrap_or("").to_string();
    let card = Card { note: Some(NO_HIGHER.into()), steps: Vec::new(), shopping: Vec::new() };
    let lines = card_lines(&card);
    Row {
        slot,
        slot_name,
        name: String::new(),
        bag: String::new(),
        mark: NO_HIGHER.into(),
        short_mark: String::new(),
        tone: Tone::Empty,
        card,
        lines,
    }
}

/// One row per equipment slot. Built when the bags, the job, or the data file change.
pub fn build(q: &Query) -> Page {
    let job_label = if q.job == 0 || q.job_name.is_empty() {
        String::new()
    } else if q.job_level == 0 {
        q.job_name.to_string()
    } else {
        format!("{}{}", q.job_name, q.job_level)
    };
    let bit = job_bit(q.job);
    let mut by_base: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, f) in q.catalog.iter().enumerate() {
        let (base, _) = family_base(&f.name, &f.log);
        if !base.is_empty() {
            by_base.entry(base).or_default().push(i);
        }
    }
    let owned: HashSet<u32> = q.held.iter().map(|s| s.id as u32).collect();
    let mut rows = Vec::with_capacity(16);
    for slot in 0..16u8 {
        if bit == 0 {
            rows.push(empty_row(slot));
            continue;
        }
        let mask = 1u16 << slot;
        let mut cands = Vec::new();
        for stack in q.held {
            // A piece worn in another slot is that slot's row. Its count still feeds the shopping list.
            if stack.worn_slot.is_some_and(|ws| ws != slot) {
                continue;
            }
            let Some(fact) = q.by_id.get(&(stack.id as u32)).and_then(|&i| q.catalog.get(i)) else { continue };
            if fact.slots & mask == 0 || fact.jobs & bit == 0 {
                continue;
            }
            let worn = stack.worn_slot == Some(slot);
            let (base, rank) = family_base(&fact.name, &fact.log);
            let siblings: Vec<&Fact> = by_base
                .get(&base)
                .map(|ix| {
                    ix.iter()
                        .filter_map(|&i| q.catalog.get(i))
                        .filter(|f| f.slots == fact.slots && f.jobs & bit != 0 && f.jobs & fact.jobs != 0)
                        .collect()
                })
                .unwrap_or_default();
            let next = siblings
                .iter()
                .copied()
                .filter(|f| family_base(&f.name, &f.log).1 > rank)
                .min_by_key(|f| family_base(&f.name, &f.log).1);
            let higher_owned = siblings.iter().any(|f| {
                let r = family_base(&f.name, &f.log).1;
                r > rank && owned.contains(&f.id)
            });
            let upgrade = q.book.is_some_and(|b| !b.upgrade_from(fact.id).is_empty());
            let multi = siblings.len() > 1 || rank > 0;
            cands.push(Cand { fact, stack, rank, next, higher_owned, upgrade, multi, worn });
        }
        let Some(ix) = choose(&cands) else {
            rows.push(empty_row(slot));
            continue;
        };
        let pick = &cands[ix];
        let slot_name = SLOT_NAMES[slot as usize].to_string();
        let name = piece_label(&pick.fact.name, &pick.fact.log);
        let bag = bag_label(pick.stack.container, pick.worn);
        let tone = tone_of(pick);
        let (mark, short_mark, card) = if let Some(book) = q.book.filter(|_| pick.upgrade) {
            let (steps, shopping) = walk_path(pick.fact.id, book, q.catalog, q.by_id, q.held, &q.names);
            if steps.is_empty() {
                let (mark, short) = pick
                    .next
                    .map(|n| plus_mark(n, family_base(&n.name, &n.log).1))
                    .unwrap_or_else(|| ("top".into(), "top".into()));
                let card = Card { note: Some(NO_ROW.into()), steps: Vec::new(), shopping: Vec::new() };
                (mark, short, card)
            } else {
                let up = book.upgrade_from(pick.fact.id).first();
                let place = steps[0].place.clone();
                let item_n = up.map(|u| u.items.iter().filter(|(_, n)| *n > 0).count()).unwrap_or(0)
                    + usize::from(up.is_some_and(|u| u.currency.starts_with("item:") && u.amount > 0));
                let named = up.and_then(|u| {
                    (item_n == 0 && !u.currency.is_empty() && u.currency != "none" && u.amount > 0)
                        .then(|| u.currency.replace('_', " "))
                });
                let mark = next_mark(&place, item_n, named.as_deref());
                let card = Card { note: None, steps, shopping };
                (mark, "next".into(), card)
            }
        } else if let Some(next) = pick.next {
            let (mark, short) = plus_mark(next, family_base(&next.name, &next.log).1);
            let note = if q.book.is_none() { NO_FILE } else { NO_ROW };
            let card = Card { note: Some(note.into()), steps: Vec::new(), shopping: Vec::new() };
            (mark, short, card)
        } else {
            let note = if q.book.is_none() { NO_FILE } else { NO_ROW };
            let card = Card { note: Some(note.into()), steps: Vec::new(), shopping: Vec::new() };
            ("top".into(), "top".into(), card)
        };
        let lines = card_lines(&card);
        rows.push(Row { slot, slot_name, name, bag, mark, short_mark, tone, card, lines });
    }
    Page { job_label, rows, list_ready: true }
}

/// The two chips and the label on the Gear name row. The grid under them is unchanged.
pub fn chip_band(name: [f32; 4]) -> ([[f32; 4]; 2], [f32; 4]) {
    let gap = 4.0;
    let usable = (name[2] - gap).max(2.0);
    let chip_w = (usable * 0.28).max(1.0);
    let chips =
        [[name[0], name[1], chip_w, name[3].max(1.0)], [name[0] + chip_w + gap, name[1], chip_w, name[3].max(1.0)]];
    let x = chips[1][0] + chips[1][2] + gap;
    let label = [x, name[1], (name[0] + name[2] - x).max(1.0), name[3].max(1.0)];
    (chips, label)
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub index: usize,
    pub rect: [f32; 4],
    pub text_y: f32,
}

#[derive(Clone, Debug)]
pub struct ListGeom {
    pub list: [f32; 4],
    pub rows: Vec<Placed>,
    pub max_scroll: f32,
}

pub fn row_height(target: f32) -> f32 {
    target.max(18.0)
}

/// Rows under the name band. `bottom_pad` keeps the last row above the target strip.
/// A row scrolled off the list is not returned, so it is not a focus stop.
pub fn list_layout(area: [f32; 4], target: f32, row_n: usize, scroll: f32, bottom_pad: f32) -> ListGeom {
    let row_h = row_height(target);
    let list_h = (area[3] - bottom_pad.max(0.0)).max(row_h.min(area[3]).max(1.0));
    let list = [area[0], area[1], area[2].max(1.0), list_h.min(area[3]).max(1.0)];
    let content = row_n as f32 * row_h;
    let max_scroll = (content - list[3]).max(0.0);
    let scroll = scroll.clamp(0.0, max_scroll);
    let mut rows = Vec::new();
    for i in 0..row_n {
        let y = list[1] + i as f32 * row_h - scroll;
        let rect = [list[0], y, list[2], row_h];
        if y + row_h <= list[1] + 0.4 || y >= list[1] + list[3] - 0.4 {
            continue;
        }
        let text_y = y + (row_h - 16.0).max(0.0) * 0.5;
        rows.push(Placed { index: i, rect, text_y });
    }
    ListGeom { list, rows, max_scroll }
}

/// The list under the name row. When the target strip is drawn, the list stops at its top.
/// On a short panel the page keeps one target of body, which can still cross that top.
pub fn list_area(body: [f32; 4], name: [f32; 4], strip_top: Option<f32>) -> [f32; 4] {
    let area = below_name(body, name);
    match strip_top {
        Some(top) => super::thor_focus::clip_above(area, top),
        None => area,
    }
}

/// The area under the Gear name row, the full page width.
pub fn below_name(body: [f32; 4], name: [f32; 4]) -> [f32; 4] {
    let y = name[1] + name[3];
    let bottom = body[1] + body[3];
    [body[0], y, body[2], (bottom - y).max(1.0)]
}

/// Mixed into the Gear frame hash while Upgrades is the open chip. Idle inputs leave it unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wake {
    pub slots: u64,
    pub job: u16,
    pub data: u64,
    /// 0 until item names are loaded. Replacing the names table (another folder or language) changes it.
    pub names: u64,
    /// Equipment cells. `set_equip` does not renew `slots`, so a worn swap is its own part of the key.
    pub equip: u64,
}

pub fn wake_hash(open: bool, w: &Wake) -> u64 {
    if !open {
        return 0;
    }
    let mix = |h: u64, v: u64| h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v);
    let mut h = 0x7570_6772u64;
    h = mix(h, w.slots);
    h = mix(h, w.job as u64);
    h = mix(h, w.data);
    h = mix(h, w.names);
    mix(h, w.equip)
}

/// Worn cells. An empty slot still mixes, so two patterns cannot share a hash by skipping a hole.
fn equip_stamp(equip: &[Option<(u8, u8)>; 16]) -> u64 {
    let mut h = 0x6571_7570u64;
    for (slot, cell) in equip.iter().enumerate() {
        let v = match cell {
            Some((c, i)) => (slot as u64) << 16 | u64::from(*c) << 8 | u64::from(*i),
            None => 0,
        };
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v.wrapping_add(1));
    }
    h
}

/// A loaded names table. Address 0 would look like "names not loaded", so a live table is at least 1.
fn names_token(ptr: u64, lang: u8) -> u64 {
    ptr.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(u64::from(lang)).max(1)
}

fn names_stamp(names: Option<&Arc<crate::dat::names::Names>>) -> u64 {
    let Some(n) = names else { return 0 };
    names_token(Arc::as_ptr(n) as u64, n.lang as u8)
}

pub fn wake_of(w: &World) -> Wake {
    let (job, level) = w.stats.as_ref().map(|s| (s.main.0, s.main.1)).unwrap_or((0, 0));
    Wake {
        slots: w.inv.slots_gen,
        job: (job as u16) << 8 | level as u16,
        data: jobdata::stamp(),
        names: names_stamp(w.names.as_ref()),
        equip: equip_stamp(&w.inv.equip),
    }
}

/// The key a paint may keep. An empty equipment list keeps nothing, so the next paint reads again.
pub fn kept_key(wake_key: u64, list_ready: bool) -> u64 {
    if list_ready { wake_key } else { 0 }
}

/// Rebuild when the stamp moved, or the cached page was built before the equipment list was read.
pub fn needs_rebuild(cached_ready: Option<bool>, stored_key: u64, wake_key: u64) -> bool {
    cached_ready != Some(true) || stored_key != wake_key
}

/// Width of one path-card line. A line in the close square's band ends before that square.
pub fn line_room(clip_x: f32, clip_w: f32, close: [f32; 4], y: f32, step: f32) -> f32 {
    let full = clip_w.max(1.0);
    let overlaps = y < close[1] + close[3] && y + step > close[1];
    if !overlaps {
        return full;
    }
    let room = close[0] - 4.0 - clip_x;
    if room < 1.0 { full } else { room.min(full).max(1.0) }
}

fn fact_of(it: &crate::dat::items::Item) -> Fact {
    Fact { id: it.id, name: it.name.clone(), log: it.singular.clone(), slots: it.slots, jobs: it.jobs, level: it.level }
}

/// Folder and language of one equipment read. A different install does not share the list.
#[derive(Clone, Copy, PartialEq, Eq)]
struct CatalogKey {
    lang: u8,
    files: u64,
}

struct EquipList {
    facts: Vec<Fact>,
    by_id: HashMap<u32, usize>,
}

fn index_facts(facts: &[Fact]) -> HashMap<u32, usize> {
    let mut by_id = HashMap::with_capacity(facts.len());
    for (i, f) in facts.iter().enumerate() {
        by_id.entry(f.id).or_insert(i);
    }
    by_id
}

fn empty_equip() -> Arc<EquipList> {
    Arc::new(EquipList { facts: Vec::new(), by_id: HashMap::new() })
}

/// A short or empty read is not stored. The next paint tries the files again.
fn store_catalog(complete: bool, rows: usize) -> bool {
    complete && rows > 0
}

fn cached_list(held: &Option<(CatalogKey, Arc<EquipList>)>, key: CatalogKey) -> Option<Arc<EquipList>> {
    held.as_ref().filter(|(k, _)| *k == key).map(|(_, list)| Arc::clone(list))
}

/// The equipment list, read once per folder and language. A test build does not walk the player's item files.
fn equip_catalog(items: &crate::dat::items::Items) -> Arc<EquipList> {
    #[cfg(test)]
    {
        let _ = items;
        return empty_equip();
    }
    #[cfg(not(test))]
    {
        static CACHE: Mutex<Option<(CatalogKey, Arc<EquipList>)>> = Mutex::new(None);
        let (lang, files) = items.source_key();
        let key = CatalogKey { lang, files };
        let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = cached_list(&guard, key) {
            return hit;
        }
        let read = items.equip_rows();
        if !store_catalog(read.complete, read.rows.len()) {
            return empty_equip();
        }
        let facts: Vec<Fact> = read
            .rows
            .iter()
            .map(|row| Fact {
                id: row.id,
                name: row.name.clone(),
                log: row.log.clone(),
                slots: row.slots,
                jobs: row.jobs,
                level: row.level,
            })
            .collect();
        let by_id = index_facts(&facts);
        let arc = Arc::new(EquipList { facts, by_id });
        log::info!("upgrades: read {} equipment records", arc.facts.len());
        *guard = Some((key, Arc::clone(&arc)));
        arc
    }
}

/// The page for this character. The caller keeps it until the bags, the job, the names, or the file change.
pub fn open_page(w: &World) -> Page {
    let (job, level) = w.stats.as_ref().map(|s| (s.main.0, s.main.1)).unwrap_or((0, 0));
    let job_name = super::items::JOBS.get(job as usize).copied().unwrap_or("");
    let book = jobdata::book();
    let base = w.names.as_ref().map(|n| equip_catalog(&n.items)).unwrap_or_else(empty_equip);
    let list_ready = !base.facts.is_empty();
    let worn_of: HashMap<(u8, u8), u8> =
        w.inv.equip.iter().enumerate().filter_map(|(slot, cell)| cell.map(|key| (key, slot as u8))).collect();
    let mut held = Vec::new();
    for (&(c, i), &(id, count)) in &w.inv.slots {
        if id == 0 || count == 0 || (c == 0 && i == 0) {
            continue;
        }
        held.push(Stack { id, container: c, count, worn_slot: worn_of.get(&(c, i)).copied() });
    }
    // The shared list is borrowed. A held piece the files did not list is appended on a copy.
    let mut extra = Vec::new();
    if let Some(names) = w.names.as_ref() {
        for s in &held {
            let id = s.id as u32;
            if base.by_id.contains_key(&id) || extra.iter().any(|f: &Fact| f.id == id) {
                continue;
            }
            if let Some(it) = names.items.peek(id)
                && it.slots != 0
            {
                extra.push(fact_of(&it));
            }
        }
    }
    let mut facts_buf = None;
    let mut ids_buf = None;
    if !extra.is_empty() {
        let mut facts = base.facts.clone();
        let mut ids = base.by_id.clone();
        for f in extra {
            let id = f.id;
            let ix = facts.len();
            facts.push(f);
            ids.entry(id).or_insert(ix);
        }
        facts_buf = Some(facts);
        ids_buf = Some(ids);
    }
    let catalog: &[Fact] = facts_buf.as_deref().unwrap_or(&base.facts);
    let by_id = ids_buf.as_ref().unwrap_or(&base.by_id);
    let zone_name = |z: u16| {
        w.names
            .as_ref()
            .and_then(|n| crate::dat::names::NameSource::place(&**n, z as u32))
            .filter(|s| !s.is_empty())
            .unwrap_or_default()
    };
    let npc_files: RefCell<HashMap<u16, HashMap<u32, String>>> = RefCell::new(HashMap::new());
    let npc_name = |id: u32, zone: u16| {
        if zone == w.pos_zone
            && let Some(n) = w.npc_names.get(&id).filter(|s| !s.is_empty())
        {
            return n.clone();
        }
        let mut files = npc_files.borrow_mut();
        let file = files.entry(zone).or_insert_with(|| {
            w.index.as_ref().and_then(|idx| super::read_npc_names(idx, zone).ok()).unwrap_or_default()
        });
        file.get(&id).cloned().unwrap_or_default()
    };
    let item_name = |id: u32| {
        by_id
            .get(&id)
            .and_then(|&i| catalog.get(i))
            .map(|f| piece_label(&f.name, &f.log))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                w.names.as_ref().and_then(|n| n.items.peek(id)).and_then(|it| {
                    let label = piece_label(&it.name, &it.singular);
                    (!label.is_empty()).then_some(label)
                })
            })
            .unwrap_or_default()
    };
    let names = Names { item: &item_name, zone: &zone_name, npc: &npc_name };
    let mut page =
        build(&Query { job, job_level: level, job_name, catalog, by_id, held: &held, book: book.as_deref(), names });
    page.list_ready = list_ready;
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(id: u32, name: &str, log: &str, slots: u16, jobs: u32, level: u16) -> Fact {
        Fact { id, name: name.into(), log: log.into(), slots, jobs, level }
    }

    fn stack(id: u16, container: u8, worn_slot: Option<u8>) -> Stack {
        Stack { id, container, count: 1, worn_slot }
    }

    fn stack_n(id: u16, container: u8, count: u32) -> Stack {
        Stack { id, container, count, worn_slot: None }
    }

    const HEAD: u16 = 1 << 4;
    const BODY: u16 = 1 << 5;
    const HANDS: u16 = 1 << 6;
    const WAR: u32 = 1 << 1;
    const MNK: u32 = 1 << 2;

    fn no_names(id: u32) -> String {
        match id {
            100 => "Bead".into(),
            101 => "Ore".into(),
            102 => "Silk".into(),
            _ => String::new(),
        }
    }

    fn zone_named(z: u16) -> String {
        if z == 77 { "Attohwa".into() } else { String::new() }
    }

    fn npc_blank(_id: u32, _zone: u16) -> String {
        String::new()
    }

    #[test]
    fn plus_ten_is_not_plus_one_and_the_log_name_groups_the_family() {
        let (b1, r1) = split_rank("Helm +1");
        let (b10, r10) = split_rank("Helm +10");
        assert_eq!(b1, "Helm");
        assert_eq!(b10, "Helm");
        assert_eq!((r1, r10), (1, 10));
        assert!(r10 > r1);
        assert_eq!(split_rank("Helm+1").0, "Helm");
        assert_eq!(split_rank("Helm +1 extra"), ("Helm +1 extra".into(), 0));
        assert_eq!(split_rank("+10"), ("+10".into(), 0));
        let short = fact(1, "S+1", "Long Name +1", HEAD, WAR, 50);
        let other = fact(2, "ZZ", "Long Name +10", HEAD, WAR, 74);
        assert!(same_family(&short, &other), "the log name groups them when the short names differ");
        let only_short_a = fact(3, "Cap +1", "", HEAD, WAR, 10);
        let only_short_b = fact(4, "Cap +10", "", HEAD, WAR, 20);
        assert!(same_family(&only_short_a, &only_short_b), "a missing log name uses the short name");
        let other_slot = fact(5, "Cap +1", "", BODY, WAR, 10);
        assert!(!same_family(&only_short_a, &other_slot));
        let mnk = fact(6, "Cap +2", "", HEAD, MNK, 12);
        assert!(!same_family(&only_short_a, &mnk), "jobs that do not overlap are not one family");
        let (base, rank) = family_base("S+1", "Long Name +1");
        assert_eq!((base.as_str(), rank), ("Long Name", 1));
    }

    fn helm_catalog() -> Vec<Fact> {
        vec![
            fact(10, "Helm", "Helm", HEAD, WAR, 40),
            fact(11, "Helm +1", "Helm +1", HEAD, WAR, 74),
            fact(12, "Helm +10", "Helm +10", HEAD, WAR, 80),
            fact(20, "Coat", "Coat", BODY, WAR, 40),
            fact(30, "Gloves", "Gloves", HANDS, MNK, 10),
            fact(31, "Mitts", "Mitts", HANDS, WAR, 12),
        ]
    }

    #[test]
    fn the_job_filter_and_the_bag_name() {
        let mut catalog = helm_catalog();
        catalog.push(fact(21, "Coat +1", "Coat +1", BODY, WAR, 55));
        let held = vec![stack(10, 1, None), stack(30, 0, None), stack(20, 0, Some(5))];
        let item = no_names;
        let zone = zone_named;
        let npc = npc_blank;
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: None,
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        assert_eq!(page.job_label, "WAR75");
        let head = &page.rows[4];
        assert_eq!(head.slot_name, "Head");
        assert_eq!(head.name, "Helm");
        assert_eq!(head.bag, "Mog Safe");
        assert_eq!(head.mark, "+1 exists, Lv 74");
        assert_eq!(head.tone, Tone::Owned);
        assert_eq!(head.card.note.as_deref(), Some(NO_FILE));
        let body = &page.rows[5];
        assert_eq!(body.name, "Coat");
        assert_eq!(body.bag, "worn");
        assert_eq!(body.mark, "+1 exists, Lv 55");
        let hands = &page.rows[6];
        assert_eq!(hands.mark, NO_HIGHER, "a piece this job cannot equip is not the row");
        assert!(page.rows.iter().all(|r| r.card.note.is_some()));
        let lone = fact(40, "Belt", "Belt", 1 << 10, WAR, 10);
        catalog.push(lone);
        let held = vec![stack(40, 0, Some(10))];
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: None,
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let waist = &page.rows[10];
        assert_eq!(waist.tone, Tone::Empty, "a lone piece with no higher version is not a row");
        assert!(waist.name.is_empty());
        assert_eq!(waist.mark, NO_HIGHER);
    }

    #[test]
    fn a_higher_version_in_a_bag_is_its_own_colour_and_plus_ten_is_the_later_one() {
        let catalog = helm_catalog();
        let item = no_names;
        let zone = zone_named;
        let npc = npc_blank;
        let worn = vec![stack(10, 1, Some(4)), stack(11, 0, None)];
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &worn,
            book: None,
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let head = &page.rows[4];
        assert_eq!(head.name, "Helm");
        assert_eq!(head.bag, "worn");
        assert_eq!(head.tone, Tone::Higher);
        assert_eq!(head.mark, "+1 exists, Lv 74");
        assert_ne!(head.mark, "+10 exists, Lv 80", "+10 is not the next step after the base");
        let both = vec![stack(10, 1, None), stack(11, 0, None)];
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &both,
            book: None,
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let head = &page.rows[4];
        assert_eq!(head.name, "Helm +1", "with nothing worn, the row is the higher piece you hold");
        assert_eq!(head.mark, "+10 exists, Lv 80");
        let owned_top = vec![stack(12, 1, None)];
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &owned_top,
            book: None,
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let head = &page.rows[4];
        assert_eq!(head.name, "Helm +10");
        assert_eq!(head.tone, Tone::Top);
        assert_eq!(head.short_mark, "top");
    }

    fn chain() -> Book {
        jobdata::parse(
            "V1\nUPGRADE\n\
10\t11\t99\t77\tnone\t0\t100:2,101:1\n\
11\t12\t42\t77\tancient_beastcoin\t20\t100:3,102:1\n",
        )
        .unwrap()
    }

    #[test]
    fn the_step_row_colours_materials_and_the_shopping_list_sums_the_path() {
        let catalog = helm_catalog();
        let held = vec![stack(10, 1, None), stack_n(100, 0, 4), stack_n(101, 0, 0)];
        let book = chain();
        let item = no_names;
        let zone = zone_named;
        let npc = |id: u32, _zone: u16| if id == 42 { "Sagheera".into() } else { String::new() };
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: Some(&book),
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let head = &page.rows[4];
        assert!(head.mark.starts_with("next: an NPC in Attohwa"), "{}", head.mark);
        assert!(!head.mark.contains("99"), "a missing NPC is not its id");
        assert!(!head.mark.contains("77"));
        assert_eq!(head.short_mark, "next");
        assert!(head.card.note.is_none());
        assert_eq!(head.card.steps.len(), 2);
        let first = &head.card.steps[0];
        assert_eq!(first.place, "an NPC in Attohwa");
        assert!(first.materials.iter().any(|m| m.name == "Bead" && m.complete && m.have == 4 && m.need == 2));
        assert!(first.materials.iter().any(|m| m.name == "Ore" && !m.complete && m.have == 0));
        let second = &head.card.steps[1];
        assert_eq!(second.place, "Sagheera, Attohwa");
        assert!(second.materials.iter().any(|m| m.name == "ancient beastcoin" && !m.counted && m.need == 20));
        assert!(
            second
                .materials
                .iter()
                .all(|m| !m.name.chars().any(|c| c.is_ascii_digit()) || m.name == "ancient beastcoin")
        );
        let bead = head.card.shopping.iter().find(|s| s.name == "Bead").unwrap();
        assert_eq!((bead.need, bead.have), (5, 4), "the two steps' beads are one line");
        let second_bead = head.card.steps[1].materials.iter().find(|m| m.name == "Bead").unwrap();
        assert_eq!(
            (second_bead.have, second_bead.need, second_bead.complete),
            (2, 3, false),
            "the second step is coloured from what is left after the first"
        );
        let second_line = head.lines.iter().find(|l| l.text.starts_with("Bead  2/3")).unwrap();
        assert!(!second_line.complete, "the card line uses that colour");
        assert!(head.card.shopping.iter().any(|s| s.name == "Ore" && s.need == 1));
        assert!(head.card.shopping.iter().any(|s| s.name == "Silk" && s.need == 1));
        assert!(head.card.shopping.iter().all(|s| s.have < s.need));
        assert!(head.card.shopping.iter().all(|s| s.name != "ancient beastcoin"));
        let unnamed = head.card.steps.iter().flat_map(|s| s.materials.iter()).find(|m| m.name == "an item");
        assert!(unnamed.is_none(), "the fixture names every trade item");
    }

    #[test]
    fn a_missing_item_name_is_the_kind_and_a_piece_with_no_row_stays_on_the_item_list() {
        let catalog = helm_catalog();
        let book = jobdata::parse("V1\nUPGRADE\n20\t21\t7\t8\titem:404\t2\t\n").unwrap();
        let held = vec![stack(10, 1, None), stack(20, 0, Some(5))];
        let item = |_id: u32| String::new();
        let zone = |_z: u16| String::new();
        let npc = npc_blank;
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 50,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: Some(&book),
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let head = &page.rows[4];
        assert_eq!(head.mark, "+1 exists, Lv 74");
        assert_eq!(head.card.note.as_deref(), Some(NO_ROW));
        assert!(head.card.steps.is_empty());
        let body = &page.rows[5];
        assert!(body.mark.contains("an NPC"), "{}", body.mark);
        assert!(!body.mark.contains('7') && !body.mark.contains('8'), "{}", body.mark);
        let step = &body.card.steps[0];
        assert_eq!(step.place, "an NPC");
        assert!(step.materials.iter().any(|m| m.name == "an item" && m.need == 2));
        assert!(step.materials.iter().all(|m| !m.name.contains("404")));
    }

    #[test]
    fn an_idle_stamp_holds_and_the_three_panels_clear_the_target_strip() {
        let wake = Wake { slots: 4, job: (1 << 8) | 75, data: 9, names: 0, equip: 0 };
        assert_eq!(wake_hash(true, &wake), wake_hash(true, &wake));
        assert_eq!(wake_hash(false, &wake), 0, "the equipped chip does not take the upgrade stamp");
        let mut moved = wake;
        moved.slots = 5;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
        moved.slots = 4;
        moved.job = (2 << 8) | 75;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
        moved.job = wake.job;
        moved.data = 10;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
        for (px, density) in [([1240u32, 1080], 2.5), ([1080u32, 1920], 3.0), ([800u32, 480], 2.0)] {
            let screen = super::super::thor_logic::screen_for(px, density, super::super::thor_logic::Shown::all());
            let bar =
                super::super::thor_logic::nav_geom(&screen, &super::super::thor_logic::DEFAULT_NAV_PINS, 5, false, 1);
            let under = super::super::thor_logic::page_for(&screen, 1, bar.occlude);
            let strip = super::super::thor_logic::target_card(&screen, bar.pill, None, None, None, false);
            let extra = if strip.hidden { 0.0 } else { (under.body[1] + under.body[3] - strip.card[1]).max(0.0) };
            let page = super::super::thor_logic::page_for(&screen, 1, bar.occlude + extra);
            let gear = super::super::thor_logic::gear_layout(&page);
            let (chips, _label) = chip_band(gear.name);
            let stop = (!strip.hidden).then_some(strip.card[1]);
            let area = list_area(page.body, gear.name, stop);
            let compact = compact_panel(page.size);
            let geom = list_layout(area, page.target, 16, 0.0, 0.0);
            assert_eq!(compact, px == [800, 480], "{px:?} layout {:?}", page.size);
            assert!(!geom.rows.is_empty(), "a row on {px:?}");
            for placed in &geom.rows {
                assert!(placed.rect[1] + 0.6 >= geom.list[1], "row above the list {px:?}");
                assert!(placed.rect[1] < geom.list[1] + geom.list[3], "row inside the list {px:?}");
            }
            if !strip.hidden {
                let floor = strip.card[1];
                assert!(
                    geom.list[1] + geom.list[3] <= floor + 1.0,
                    "the list runs under the target strip on {px:?}: list {:?} strip {floor}",
                    geom.list
                );
            }
            assert!(chips[0][1] + chips[0][3] <= area[1] + 0.6, "chips sit on the name row {px:?}");
            assert!((chips[0][1] - chips[1][1]).abs() < 0.1, "the two chips share a row");
        }
    }

    #[test]
    fn names_arriving_changes_the_stamp_and_an_empty_list_is_not_kept() {
        let wake = Wake { slots: 4, job: (1 << 8) | 75, data: 9, names: 0, equip: 0 };
        let key = wake_hash(true, &wake);
        let ready = Wake { names: 1, ..wake };
        assert_ne!(key, wake_hash(true, &ready), "item names arriving rebuilds the list");
        assert_ne!(key, 0, "an open stamp is not the empty-list sentinel");
        assert_eq!(kept_key(key, true), key);
        assert_eq!(kept_key(key, false), 0, "an empty equipment list does not keep the stamp");
        assert!(needs_rebuild(Some(false), key, key), "a page built before the files arrived is rebuilt");
        assert!(needs_rebuild(None, 0, key));
        assert!(!needs_rebuild(Some(true), key, key));
        assert!(needs_rebuild(Some(true), key, wake_hash(true, &ready)));
    }

    #[test]
    fn the_path_card_starts_under_the_close_and_a_line_in_that_band_stops_short() {
        let px = [1240u32, 1080];
        let screen = super::super::thor_logic::screen_for(px, 2.5, super::super::thor_logic::Shown::all());
        let bar = super::super::thor_logic::nav_geom(&screen, &super::super::thor_logic::DEFAULT_NAV_PINS, 5, false, 1);
        let page = super::super::thor_logic::page_for(&screen, 1, bar.occlude);
        let help = super::super::thor_logic::help_page(&page, bar.occlude);
        let step = super::super::thor_blue::card_step(help.target);
        let rows = path_plate_rows(4, step);
        assert_eq!(rows, super::super::thor_blue::plate_rows(4, step).saturating_add(1));
        let plate = super::super::thor_bestiary::card_plate(help.body, help.target, rows);
        let close = super::super::thor_bestiary::close_at(plate, help.target);
        let body = super::super::thor_blue::card_text_top(plate, close);
        assert!(
            body + 0.01 >= close[1] + close[3],
            "the first line starts under the close square, body {body} close {close:?}"
        );
        let clip_x = plate[0] + 8.0;
        let clip_w = (plate[2] - 16.0).max(1.0);
        let under = line_room(clip_x, clip_w, close, plate[1] + 8.0, step);
        assert!(under < clip_w, "a line in the close band is shorter than the row");
        assert!(clip_x + under <= close[0] + 0.01, "that line ends before the square");
        let clear = line_room(clip_x, clip_w, close, body, step);
        assert!((clear - clip_w).abs() < 0.01, "a line under the square keeps the full width");
    }

    #[test]
    fn an_equip_swap_changes_the_stamp_and_a_replaced_names_table_does_too() {
        let mut inv = super::super::items::Inventory::default();
        inv.set(0, 1, 10, 1);
        let bag_gen = inv.slots_gen;
        inv.set_equip(4, 1, 0);
        assert_eq!(inv.slots_gen, bag_gen, "equipping does not renew the bag generation");
        let bare = equip_stamp(&[None; 16]);
        let worn = equip_stamp(&inv.equip);
        assert_ne!(bare, worn);
        let wake = Wake { slots: bag_gen, job: (1 << 8) | 75, data: 9, names: 1, equip: bare };
        let swapped = Wake { equip: worn, ..wake };
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &swapped), "the worn cell is part of the page key");
        let here = names_token(0x1000, 1);
        let replaced = names_token(0x2000, 1);
        let other_lang = names_token(0x1000, 2);
        assert_ne!(here, 0);
        assert_ne!(here, replaced, "a replaced names table is a new key");
        assert_ne!(here, other_lang, "another language is a new key");
        let named = Wake { names: here, ..wake };
        let renamed = Wake { names: replaced, ..named };
        assert_ne!(wake_hash(true, &named), wake_hash(true, &renamed));
    }

    #[test]
    fn one_step_reserves_a_repeated_item_before_the_next_line() {
        let catalog = helm_catalog();
        let book = jobdata::parse("V1\nUPGRADE\n10\t11\t1\t77\titem:100\t3\t100:2\n").unwrap();
        let held = vec![stack(10, 1, None), stack_n(100, 0, 4)];
        let item = no_names;
        let zone = zone_named;
        let npc = npc_blank;
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: Some(&book),
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let mats = &page.rows[4].card.steps[0].materials;
        assert_eq!(mats.len(), 2);
        assert_eq!((mats[0].name.as_str(), mats[0].have, mats[0].need, mats[0].complete), ("Bead", 4, 2, true));
        assert_eq!(
            (mats[1].name.as_str(), mats[1].have, mats[1].need, mats[1].complete),
            ("Bead", 2, 3, false),
            "the currency line is coloured from what the material line still left"
        );
        let bead = page.rows[4].card.shopping.iter().find(|s| s.name == "Bead").unwrap();
        assert_eq!((bead.need, bead.have), (5, 4), "the shopping line is still the sum");
        let again = jobdata::parse("V1\nUPGRADE\n10\t11\t1\t77\tnone\t0\t100:2,100:3\n").unwrap();
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: Some(&again),
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let mats = &page.rows[4].card.steps[0].materials;
        assert_eq!((mats[0].have, mats[0].need, mats[0].complete), (4, 2, true));
        assert_eq!((mats[1].have, mats[1].need, mats[1].complete), (2, 3, false));
    }

    #[test]
    fn the_shopping_list_stops_at_the_same_step_cap() {
        let mut text = String::from("V1\nUPGRADE\n");
        for i in 1..40u32 {
            text.push_str(&format!("{i}\t{}\t1\t77\tnone\t0\t100:1\n", i + 1));
        }
        let book = jobdata::parse(&text).unwrap();
        let catalog = vec![fact(1, "Helm", "Helm", HEAD, WAR, 40)];
        let held = vec![stack(1, 0, None)];
        let item = no_names;
        let zone = zone_named;
        let npc = npc_blank;
        let ids = index_facts(&catalog);
        let page = build(&Query {
            job: 1,
            job_level: 75,
            job_name: "WAR",
            catalog: &catalog,
            by_id: &ids,
            held: &held,
            book: Some(&book),
            names: Names { item: &item, zone: &zone, npc: &npc },
        });
        let head = &page.rows[4];
        assert_eq!(head.card.steps.len(), PATH_CAP);
        let bead = head.card.shopping.iter().find(|s| s.name == "Bead").unwrap();
        assert_eq!(bead.need, PATH_CAP as u32, "steps past the cap are not in the shopping list");
    }

    #[test]
    fn a_partial_read_is_not_stored_and_another_install_misses() {
        assert!(!store_catalog(false, 12), "a short file is not a finished list");
        assert!(!store_catalog(true, 0), "an empty list is tried again");
        assert!(store_catalog(true, 12));
        let english = CatalogKey { lang: 1, files: 0x111 };
        let other_folder = CatalogKey { lang: 1, files: 0x222 };
        let japanese = CatalogKey { lang: 0, files: 0x111 };
        let list = Arc::new(EquipList { facts: vec![fact(1, "Helm", "Helm", HEAD, WAR, 40)], by_id: HashMap::new() });
        let held = Some((english, Arc::clone(&list)));
        assert!(cached_list(&held, english).is_some());
        assert!(cached_list(&held, other_folder).is_none(), "another folder does not reuse the list");
        assert!(cached_list(&held, japanese).is_none(), "another language does not reuse the list");
    }

    #[test]
    fn a_narrow_compact_row_stays_inside_the_width() {
        let wide = compact_widths(400.0);
        assert!(wide[0] >= 28.0 && wide[2] >= 24.0 && wide[1] >= 20.0);
        assert!((wide.iter().sum::<f32>() - 400.0).abs() < 1.0 || wide.iter().sum::<f32>() <= 400.0);
        let narrow = compact_widths(40.0);
        let sum = narrow.iter().sum::<f32>();
        assert!(sum <= 40.0 + 0.01, "28 + 24 + 20 does not overflow a 40-wide row, sum {sum}");
        assert!(narrow.iter().all(|w| *w > 0.0));
    }
}
