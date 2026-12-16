//! The Blue Magic tab. It is a list: opening it, scrolling it, and tapping a row send nothing.
//!
//! A teacher is recorded when a monster readies or uses a move whose DAT name equals a blue spell's
//! DAT name, and confirmed when that spell's learned bit appears within a few seconds of that
//! monster falling. The file stores ids, not names. `job-data.txt`, when the player has built one,
//! adds teachers this character has not seen and the server's learn check. Without that file the
//! page compares the spell's level with the Blue Mage level and says so.

use super::World;
use super::jobdata::{self, LearnRule, Teacher};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// All, Missing, Set, Seen. The family control is the chip after these.
pub const CHIP_ALL: u8 = 0;
pub const CHIP_MISSING: u8 = 1;
pub const CHIP_SET: u8 = 2;
pub const CHIP_SEEN: u8 = 3;
pub const CHIP_FAMILY: u8 = 4;
pub const CHIP_N: u8 = 5;

/// How long after a monster falls a new learned bit still counts as that monster teaching it.
const CONFIRM_WINDOW: Duration = Duration::from_secs(20);
const TEACH_CAP: usize = 2048;
/// `T`, tabs, five numbers and a flag. A longer line is not this format.
const LINE_CAP: usize = 64;
const FILE_CAP: u64 = 32 + (TEACH_CAP * LINE_CAP) as u64;
const SAVE_GAP: Duration = Duration::from_secs(1);

/// The header's note when `job-data.txt` is not there, so the page is not pretending to know the skill check.
pub const LEVELS_ONLY: &str = "levels only (no job-data.txt)";

/// Portrait, and any panel tall enough to put the teacher under the name. A short landscape
/// (800×480 at the densities this screen uses) keeps one line and leaves teachers on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageMode {
    Wrap,
    Line,
}

pub fn page_mode(size: [u32; 2]) -> PageMode {
    let (w, h) = (size[0] as f32, size[1] as f32);
    if h > w + 1.0 {
        return PageMode::Wrap;
    }
    if h <= 220.0 { PageMode::Line } else { PageMode::Wrap }
}

pub fn chip_id(v: u8) -> u8 {
    if v <= CHIP_SEEN { v } else { CHIP_ALL }
}

/// The next family in the picker. `0` is every family. `present` is the family ids on the page.
pub fn next_family(current: u8, present: &[u8]) -> u8 {
    let mut list = vec![0u8];
    let mut rest: Vec<u8> = present.iter().copied().filter(|f| *f != 0).collect();
    rest.sort_unstable();
    rest.dedup();
    list.extend(rest);
    let at = list.iter().position(|f| *f == current).unwrap_or(0);
    list[(at + 1) % list.len()]
}

/// Blue magic skill still needed before the server's window. Zero when the character can learn it.
pub fn short_by(rule: &LearnRule, level: u16, skill: i32) -> i32 {
    if rule.can_learn(level, skill) {
        return 0;
    }
    let need = rule.cap_at(level).saturating_sub(rule.window);
    need.saturating_sub(skill).max(0)
}

/// Category 7 readies a skill when the argument is "ca". Category 11 is the mob skill itself.
/// Anything under 0x100 is not a mob-skill name in the DAT.
pub fn move_id(category: u8, arg: u32, value: u32) -> Option<u16> {
    let id = match category {
        7 if arg & 0xffff == 0x6163 => value as u16,
        11 => {
            let from_arg = (arg & 0xffff) as u16;
            if from_arg >= 0x100 { from_arg } else { value as u16 }
        }
        _ => return None,
    };
    (id >= 0x100).then_some(id)
}

/// The spell whose DAT name equals this mob skill's DAT name. Empty names do not match.
/// The tables are fixtures in tests and the client's own DAT names in play.
pub fn join_spell(spells: &[(&str, u16)], skills: &[(&str, u16)], skill: u16) -> Option<u16> {
    let name = skills.iter().find(|(_, id)| *id == skill).map(|(n, _)| n.trim())?;
    if name.is_empty() {
        return None;
    }
    spells.iter().find(|(n, _)| n.trim() == name).map(|(_, id)| *id)
}

fn bit_on(bits: &[u8], id: u16) -> bool {
    let i = id as usize;
    bits.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 != 0)
}

/// One blue spell the page can show. Tests fill this. The live page fills it from the DAT and the world.
#[derive(Clone, Debug)]
pub struct SpellFact {
    pub id: u16,
    pub name: String,
    pub level: u8,
    pub family: u8,
    pub family_name: String,
    pub points: u8,
    pub desc: String,
    pub learned: bool,
    pub set: bool,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: u16,
    pub title: String,
    /// The teacher, or how far the skill or the level is short. Empty for a sub Blue Mage.
    pub advice: String,
    pub card: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub header: String,
    pub rows: Vec<Row>,
    pub families: Vec<u8>,
    pub mode_note: String,
}

impl Page {
    pub fn empty() -> Self {
        Self {
            header: format!("Learned 0/0   Set 0/0 slots, 0/0 points   Skill 0   {LEVELS_ONLY}"),
            rows: Vec::new(),
            families: Vec::new(),
            mode_note: String::new(),
        }
    }
}

/// What the list is built from. `main` is Blue Mage as the main job. A sub job sets `sub` and
/// leaves teaching lines off.
pub struct Query<'a> {
    pub spells: &'a [SpellFact],
    pub main: bool,
    pub sub: bool,
    pub blu_level: u8,
    pub skill: i32,
    pub slots: usize,
    pub point_cap: u32,
    pub has_file: bool,
    pub rule: Option<&'a LearnRule>,
    pub book: &'a Book,
    pub data: &'a [Teacher],
    pub zone_name: &'a dyn Fn(u16) -> String,
    pub mob_name: &'a dyn Fn(u32, u16) -> String,
    pub here: u16,
    pub chip: u8,
    pub family: u8,
}

pub fn header_line(
    learned: usize,
    total: usize,
    set_n: usize,
    slots: usize,
    used: u32,
    cap: u32,
    skill: i32,
    has_file: bool,
) -> String {
    let mut s = format!("Learned {learned}/{total}   Set {set_n}/{slots} slots, {used}/{cap} points   Skill {skill}");
    if !has_file {
        s.push_str("   ");
        s.push_str(LEVELS_ONLY);
    }
    s
}

fn teacher_line(who: &str, id: u32, zone: &str, lo: u16, hi: u16, from_data: bool) -> String {
    let name = if who.is_empty() { id.to_string() } else { who.to_string() };
    let lv = if lo == 0 && hi == 0 {
        String::new()
    } else if lo == hi {
        format!(", Lv {lo}")
    } else {
        format!(", Lv {lo}-{hi}")
    };
    let mark = if from_data { " (from data)" } else { "" };
    format!("{name}, {zone}{lv}{mark}")
}

struct ShownTeach {
    rank: (u8, u8, u16),
    line: String,
}

fn teaches_for(q: &Query, spell: u16) -> Vec<ShownTeach> {
    let mut out = Vec::new();
    for row in q.book.rows_of(spell) {
        let who = (q.mob_name)(row.mob, row.zone);
        let zone = (q.zone_name)(row.zone);
        let src = if row.confirmed { 0 } else { 1 };
        let place = if row.zone == q.here { 0 } else { 1 };
        out.push(ShownTeach {
            rank: (src, place, row.lo),
            line: teacher_line(&who, row.mob, &zone, row.lo, row.hi, false),
        });
    }
    for t in q.data.iter().filter(|t| t.spell == spell as u32) {
        let who = (q.mob_name)(t.pool, t.zone);
        let zone = (q.zone_name)(t.zone);
        let place = if t.zone == q.here { 0 } else { 1 };
        out.push(ShownTeach {
            rank: (2, place, t.lo),
            line: teacher_line(&who, t.pool, &zone, t.lo, t.hi, true),
        });
    }
    out.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.line.cmp(&b.line)));
    out
}

fn advice_of(q: &Query, spell: &SpellFact, best: Option<&str>) -> String {
    if !q.main {
        return String::new();
    }
    if !spell.learned {
        if let Some(rule) = q.rule {
            let short = short_by(rule, spell.level as u16, q.skill);
            if short > 0 {
                return format!("short {short} skill");
            }
        } else if spell.level > q.blu_level {
            return format!("needs BLU {}", spell.level);
        }
    }
    if !spell.learned {
        return best.unwrap_or("not seen yet").to_string();
    }
    String::new()
}

fn card_lines(spell: &SpellFact, teachers: &[ShownTeach], main: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for part in spell.desc.split('\n') {
        let part = part.trim();
        if !part.is_empty() {
            lines.push(part.to_string());
        }
    }
    lines.push(format!("{} set points", spell.points));
    lines.push(spell.family_name.clone());
    if main {
        if teachers.is_empty() {
            lines.push("not seen yet".into());
        } else {
            for t in teachers {
                lines.push(t.line.clone());
            }
        }
    }
    lines
}

/// The filtered list. Header counts are the whole catalogue, not the chip.
pub fn build(q: &Query) -> Page {
    let teach = q.main && !q.sub;
    let mut families: Vec<u8> = q.spells.iter().map(|s| s.family).filter(|f| *f != 0).collect();
    families.sort_unstable();
    families.dedup();
    let learned_n = q.spells.iter().filter(|s| s.learned).count();
    let set_n = q.spells.iter().filter(|s| s.set).count();
    let used: u32 = q.spells.iter().filter(|s| s.set).map(|s| s.points as u32).sum();
    let header = header_line(learned_n, q.spells.len(), set_n, q.slots, used, q.point_cap, q.skill, q.has_file);
    let chip = chip_id(q.chip);
    let mut rows = Vec::new();
    for spell in q.spells {
        if q.family != 0 && spell.family != q.family {
            continue;
        }
        let seen = q.book.has_spell(spell.id);
        let keep = match chip {
            CHIP_MISSING => !spell.learned,
            CHIP_SET => spell.set,
            CHIP_SEEN => seen,
            _ => true,
        };
        if !keep {
            continue;
        }
        let teachers = if teach { teaches_for(q, spell.id) } else { Vec::new() };
        let best = teachers.first().map(|t| t.line.as_str());
        let advice = advice_of(q, spell, best);
        let state = if spell.set {
            "set"
        } else if spell.learned {
            "learned"
        } else {
            "missing"
        };
        let title = format!("{}   Lv {}   {}   {state}", spell.name, spell.level, spell.family_name);
        // The card still lists teachers when the row's advice is the skill gap. A sub job's card
        // has the description, the points and the family, and no teacher.
        let card_teachers = if teach { teaches_for(q, spell.id) } else { Vec::new() };
        rows.push(Row { id: spell.id, title, advice, card: card_lines(spell, &card_teachers, teach) });
    }
    let mode_note = if rows.is_empty() { "No spells".into() } else { String::new() };
    Page { header, rows, families, mode_note }
}

/// "Teaches: <spell>" when this monster is a recorded or data-file teacher of a missing spell.
/// Main Blue Mage only. The lowest spell id wins when several are missing.
pub fn notice_for(
    main: bool,
    notice_on: bool,
    mob: u32,
    zone: u16,
    spells: &[(u16, &str, bool)],
    book: &Book,
    data: &[Teacher],
) -> Option<String> {
    if !main || !notice_on || mob == 0 {
        return None;
    }
    let mut best: Option<(u16, &str)> = None;
    for &(id, name, missing) in spells {
        if !missing || name.is_empty() {
            continue;
        }
        let recorded = book.rows_of(id).iter().any(|r| r.mob == mob && r.zone == zone);
        let from_file = data.iter().any(|t| t.spell == id as u32 && t.pool == mob && t.zone == zone);
        if (recorded || from_file) && best.is_none_or(|(have, _)| id < have) {
            best = Some((id, name));
        }
    }
    best.map(|(_, name)| format!("Teaches: {name}"))
}

/// A mark in front of the name when the one-line strip cannot hold the Teaches line.
pub fn marked_name(name: &str) -> String {
    format!("● {name}")
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub index: usize,
    pub rect: [f32; 4],
    pub text_y: f32,
    /// Where the teacher line sits. Zero in [`PageMode::Line`]: the card holds it.
    pub advice_y: f32,
}

#[derive(Clone, Debug)]
pub struct BlueGeom {
    pub header: [f32; 4],
    pub chips: [[f32; 4]; 5],
    pub chip_n: u8,
    pub list: [f32; 4],
    pub rows: Vec<Placed>,
    pub content_h: f32,
    pub mode: PageMode,
}

fn row_in(list: [f32; 4], row: [f32; 4]) -> Option<[f32; 4]> {
    let y0 = row[1].max(list[1]);
    let y1 = (row[1] + row[3]).min(list[1] + list[3]);
    (y1 - y0 > 1.0).then_some([row[0], y0, row[2], y1 - y0])
}

pub fn row_height(size: [u32; 2], target: f32, gap: f32) -> f32 {
    let target = target.max(1.0);
    match page_mode(size) {
        PageMode::Line => target,
        PageMode::Wrap => target * 2.0 + gap.max(0.0),
    }
}

struct Chrome {
    header: [f32; 4],
    chips: [[f32; 4]; 5],
    chip_n: u8,
    list_y: f32,
}

fn chrome(body: [f32; 4], target: f32, gap: f32, size: [u32; 2]) -> Chrome {
    let row_h = target.max(1.0);
    let gap = gap.max(0.0);
    let x = body[0];
    let y = body[1];
    let w = body[2].max(1.0);
    let header = [x, y, w, row_h];
    let mut cy = y + row_h + gap;
    let mut chips = [[0.0; 4]; 5];
    let two = page_mode(size) == PageMode::Line || w < 480.0;
    if two {
        let cw = ((w - gap * 3.0) / 4.0).max(1.0);
        for i in 0..4 {
            chips[i] = [x + i as f32 * (cw + gap), cy, cw, row_h];
        }
        chips[4] = [x, cy + row_h + gap, w, row_h];
        cy += (row_h + gap) * 2.0;
    } else {
        let cw = ((w - gap * 4.0) / 5.0).max(1.0);
        for i in 0..5 {
            let width = if i == 4 { (w - 4.0 * (cw + gap)).max(1.0) } else { cw };
            chips[i] = [x + i as f32 * (cw + gap), cy, width, row_h];
        }
        cy += row_h + gap;
    }
    Chrome { header, chips, chip_n: CHIP_N, list_y: cy }
}

/// Y of the first spell row. The target strip stays below two of those rows.
pub fn list_top(body: [f32; 4], target: f32, gap: f32, size: [u32; 2]) -> f32 {
    chrome(body, target, gap, size).list_y
}

/// Header, chips, then the rows that meet the list. `bottom_pad` keeps the last row above the
/// bar and the target strip. A row scrolled off is not returned, so it is not a focus stop.
pub fn layout(
    body: [f32; 4],
    target: f32,
    gap: f32,
    size: [u32; 2],
    row_n: usize,
    scroll: f32,
    bottom_pad: f32,
) -> BlueGeom {
    let mode = page_mode(size);
    let row_h = row_height(size, target, gap);
    let gap = gap.max(0.0);
    let top = chrome(body, target, gap, size);
    let x = body[0];
    let w = body[2].max(1.0);
    let room = (body[1] + body[3] - top.list_y).max(1.0);
    let list_h = (room - bottom_pad.max(0.0)).clamp(1.0, room);
    let list = [x, top.list_y, w, list_h];
    let mut rows = Vec::new();
    let content_h = if row_n == 0 { 0.0 } else { row_n as f32 * row_h + (row_n - 1) as f32 * gap };
    let step = row_h + gap;
    for i in 0..row_n {
        let y = list[1] + i as f32 * step - scroll;
        let row = [x, y, w, row_h];
        let Some(rect) = row_in(list, row) else { continue };
        let text_y = y + (target.max(1.0) - 16.0).max(0.0) * 0.5;
        let advice_y = match mode {
            PageMode::Line => 0.0,
            PageMode::Wrap => text_y + target.max(1.0),
        };
        rows.push(Placed { index: i, rect, text_y, advice_y });
    }
    BlueGeom { header: top.header, chips: top.chips, chip_n: top.chip_n, list, rows, content_h, mode }
}

/// One recorded teacher. Ids only: a language change does not rewrite the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obs {
    pub mob: u32,
    pub zone: u16,
    pub lo: u16,
    pub hi: u16,
    pub confirmed: bool,
}

#[derive(Clone, Debug)]
struct Fall {
    mob: u32,
    zone: u16,
    at: Instant,
}

#[derive(Clone, Debug)]
struct Learn {
    spell: u16,
    at: Instant,
}

#[derive(Clone, Debug)]
struct Rec {
    spell: u16,
    mob: u32,
    zone: u16,
    lo: u16,
    hi: u16,
    confirmed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    rows: Vec<Rec>,
    /// Display names for this session. The file does not keep them.
    names: HashMap<(u32, u16), String>,
    falls: Vec<Fall>,
    learns: Vec<Learn>,
    joined: HashMap<String, u16>,
    joined_ok: bool,
    dirty: bool,
    pub bad: bool,
    hold: bool,
    who: String,
    path: PathBuf,
    saved_at: Option<Instant>,
    seq: u64,
    armed: bool,
}

impl Book {
    pub fn generation(&self) -> u64 {
        self.seq
    }

    pub fn has_spell(&self, spell: u16) -> bool {
        self.rows.iter().any(|r| r.spell == spell)
    }

    pub fn rows_of(&self, spell: u16) -> Vec<Obs> {
        self.rows
            .iter()
            .filter(|r| r.spell == spell)
            .map(|r| Obs { mob: r.mob, zone: r.zone, lo: r.lo, hi: r.hi, confirmed: r.confirmed })
            .collect()
    }

    pub fn is_confirmed(&self, spell: u16, mob: u32, zone: u16) -> bool {
        self.rows.iter().any(|r| r.spell == spell && r.mob == mob && r.zone == zone && r.confirmed)
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1).max(1);
    }

    /// A monster readied or used this spell. `level` 0 leaves the range alone.
    pub fn see(&mut self, spell: u16, mob: u32, zone: u16, level: u16, name: &str) {
        if spell == 0 || mob == 0 || zone == 0 || self.hold {
            return;
        }
        if !name.is_empty() {
            self.names.insert((mob, zone), name.to_string());
        }
        if let Some(at) = self.rows.iter().position(|r| r.spell == spell && r.mob == mob && r.zone == zone) {
            if level > 0 {
                let row = &self.rows[at];
                let (lo, hi) = if row.lo == 0 && row.hi == 0 {
                    (level, level)
                } else {
                    (row.lo.min(level), row.hi.max(level))
                };
                if lo != self.rows[at].lo || hi != self.rows[at].hi {
                    self.rows[at].lo = lo;
                    self.rows[at].hi = hi;
                    self.touch();
                }
            }
            return;
        }
        if self.rows.len() >= TEACH_CAP {
            return;
        }
        let (lo, hi) = if level > 0 { (level, level) } else { (0, 0) };
        self.rows.push(Rec { spell, mob, zone, lo, hi, confirmed: false });
        self.touch();
    }

    fn confirm(&mut self, spell: u16, mob: u32, zone: u16) {
        let Some(row) = self.rows.iter_mut().find(|r| r.spell == spell && r.mob == mob && r.zone == zone) else {
            return;
        };
        if row.confirmed {
            return;
        }
        row.confirmed = true;
        self.touch();
    }

    /// The learned bit appeared. Confirms a teacher that fell a moment earlier.
    pub fn learned(&mut self, spell: u16, at: Instant) {
        self.learns.retain(|l| at.saturating_duration_since(l.at) <= CONFIRM_WINDOW);
        if self.learns.len() >= 32 {
            self.learns.remove(0);
        }
        self.learns.push(Learn { spell, at });
        let hits: Vec<(u32, u16)> = self
            .falls
            .iter()
            .filter(|f| at >= f.at && at.saturating_duration_since(f.at) <= CONFIRM_WINDOW)
            .map(|f| (f.mob, f.zone))
            .collect();
        for (mob, zone) in hits {
            self.confirm(spell, mob, zone);
        }
    }

    /// This monster fell. A bit that arrived a moment earlier is confirmed too.
    pub fn fell(&mut self, mob: u32, zone: u16, at: Instant) {
        if mob == 0 || zone == 0 {
            return;
        }
        self.falls.retain(|f| at.saturating_duration_since(f.at) <= CONFIRM_WINDOW);
        if self.falls.len() >= 16 {
            self.falls.remove(0);
        }
        self.falls.push(Fall { mob, zone, at });
        let spells: Vec<u16> = self.rows.iter().filter(|r| r.mob == mob && r.zone == zone).map(|r| r.spell).collect();
        for spell in spells {
            let recent = self.learns.iter().any(|l| l.spell == spell && at.saturating_duration_since(l.at) <= CONFIRM_WINDOW);
            if recent {
                self.confirm(spell, mob, zone);
            }
        }
    }

    pub fn known_name(&self, mob: u32, zone: u16) -> Option<String> {
        self.names.get(&(mob, zone)).cloned()
    }
}

fn clean_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// `thor-blue/{world}-{character}.txt` beside the config file.
pub fn record_path(world: &str, name: &str) -> PathBuf {
    let parent = crate::config::config_path().parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    parent.join("thor-blue").join(format!("{}-{}.txt", clean_key(world), clean_key(name)))
}

fn header_ok(text: &str) -> bool {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).is_some_and(|l| l == "V1")
}

fn aside(path: &Path) -> bool {
    let mut name = path.as_os_str().to_owned();
    name.push(".bad");
    let dest = PathBuf::from(name);
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(path, dest).is_ok()
}

pub fn load_at(path: &Path) -> Book {
    let Ok(meta) = std::fs::metadata(path) else { return Book::default() };
    if !meta.is_file() {
        return Book::default();
    }
    if meta.len() > FILE_CAP {
        let mut book = Book::default();
        book.bad = true;
        book.hold = !aside(path);
        return book;
    }
    let Ok(bytes) = std::fs::read(path) else {
        let mut book = Book::default();
        book.hold = true;
        return book;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        let mut book = Book::default();
        book.bad = true;
        book.hold = !aside(path);
        return book;
    };
    if !header_ok(&text) {
        let mut book = Book::default();
        book.bad = true;
        book.hold = !aside(path);
        return book;
    }
    parse(&text)
}

pub fn parse(text: &str) -> Book {
    let mut book = Book::default();
    let mut header = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !header {
            if line != "V1" {
                return Book::default();
            }
            header = true;
            continue;
        }
        let mut cols = line.split('\t');
        if cols.next() != Some("T") {
            continue;
        }
        let Ok(spell) = cols.next().unwrap_or("").parse::<u16>() else { continue };
        let Ok(mob) = cols.next().unwrap_or("").parse::<u32>() else { continue };
        let Ok(zone) = cols.next().unwrap_or("").parse::<u16>() else { continue };
        let Ok(lo) = cols.next().unwrap_or("").parse::<u16>() else { continue };
        let Ok(hi) = cols.next().unwrap_or("").parse::<u16>() else { continue };
        let Ok(flag) = cols.next().unwrap_or("").parse::<u8>() else { continue };
        if cols.next().is_some() || spell == 0 || mob == 0 || zone == 0 || book.rows.len() >= TEACH_CAP {
            continue;
        }
        book.rows.push(Rec { spell, mob, zone, lo, hi, confirmed: flag == 1 });
    }
    book.seq = if book.rows.is_empty() { 0 } else { 1 };
    book
}

pub fn save_at(path: &Path, book: &Book) -> bool {
    if book.hold {
        return false;
    }
    let Some(parent) = path.parent() else { return false };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let mut text = String::from("V1\n");
    for row in &book.rows {
        let flag = u8::from(row.confirmed);
        text.push_str(&format!("T\t{}\t{}\t{}\t{}\t{}\t{flag}\n", row.spell, row.mob, row.zone, row.lo, row.hi));
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    let mut file = match std::fs::File::create(&tmp) {
        Ok(f) => f,
        Err(_) => {
            let _ = std::fs::remove_file(&tmp);
            return false;
        }
    };
    if file.write_all(text.as_bytes()).is_err() || file.sync_all().is_err() {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    drop(file);
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

fn flush(book: &mut Book, path: &Path, now: Instant, force: bool) {
    if !book.dirty || book.hold {
        return;
    }
    if !force && book.saved_at.is_some_and(|t| now.saturating_duration_since(t) < SAVE_GAP) {
        return;
    }
    if save_at(path, book) {
        book.dirty = false;
        book.saved_at = Some(now);
    }
}

fn who_now(world: &str, name: &str) -> String {
    format!("{}-{}", clean_key(world), clean_key(name))
}

fn ensure_loaded(w: &mut World) {
    if w.name.is_empty() || w.blue.who == who_now(&w.world_name, &w.name) {
        return;
    }
    if w.blue.dirty && !w.blue.path.as_os_str().is_empty() {
        let path = w.blue.path.clone();
        let _ = save_at(&path, &w.blue);
    }
    let path = record_path(&w.world_name, &w.name);
    let mut loaded = load_at(&path);
    loaded.who = who_now(&w.world_name, &w.name);
    loaded.path = path;
    loaded.armed = w.blue.armed;
    w.blue = loaded;
}

/// The recorder runs while the Blue Magic tab's setting is on. On a desktop build that is only
/// while the companion window is up. Android records either way, as the Bestiary does.
pub fn allow(setting: bool, companion: bool) -> bool {
    if !setting {
        return false;
    }
    #[cfg(any(test, target_os = "android"))]
    {
        let _ = companion;
        true
    }
    #[cfg(not(any(test, target_os = "android")))]
    {
        companion
    }
}

/// Called before this frame's packets, so a skill and a learned bit see the file already loaded.
pub fn arm(w: &mut World, setting: bool, companion: bool, notice: bool) {
    w.blue.armed = allow(setting, companion);
    if w.name.is_empty() {
        return;
    }
    if w.blue.armed || notice {
        ensure_loaded(w);
    }
}

/// Writes a dirty file, at most once a second unless the character is changing.
pub fn observe(w: &mut World) {
    if w.name.is_empty() || w.blue.path.as_os_str().is_empty() {
        return;
    }
    if !w.blue.dirty {
        return;
    }
    let path = w.blue.path.clone();
    flush(&mut w.blue, &path, Instant::now(), false);
}

fn ensure_join(w: &mut World) {
    if w.blue.joined_ok {
        return;
    }
    let (Some(acts), Some(names)) = (w.actions.clone(), w.names.clone()) else { return };
    let mut map = HashMap::new();
    for id in 0x200u16..0x300 {
        let Some(spell) = acts.spell(id) else { continue };
        if spell.kind != 6 {
            continue;
        }
        let Some(name) = crate::dat::names::NameSource::spell(&*names, id as u32).filter(|s| !s.is_empty()) else {
            continue;
        };
        map.entry(name).or_insert(id);
    }
    if map.is_empty() {
        return;
    }
    w.blue.joined = map;
    w.blue.joined_ok = true;
}

fn spell_of_move(w: &World, skill: u16) -> Option<u16> {
    let name = w.battle.as_ref().map(|b| b.mob_skill(skill)).unwrap_or_default();
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    w.blue.joined.get(name).copied()
}

/// One observer for a readied or finished mob skill. Players and our pet are not teachers.
pub fn on_action(w: &mut World, a: &crate::net::action::Action) {
    if !w.blue.armed || w.pos_zone == 0 {
        return;
    }
    let Some(skill) = move_id(a.category, a.arg, a.targets.first().and_then(|t| t.results.first()).map_or(0, |r| r.value))
    else {
        return;
    };
    let Some((index, name, mob)) = w.entities.get(&a.actor).map(|e| (e.index, e.name.clone(), e.mob)) else {
        return;
    };
    if !mob || (w.my_pet != 0 && index == w.my_pet) {
        return;
    }
    ensure_join(w);
    let Some(spell) = spell_of_move(w, skill) else { return };
    let level = w.bestiary.check_of(a.actor, index).map(|(lv, _)| lv as u16).unwrap_or(0);
    let zone = w.pos_zone;
    w.blue.see(spell, a.actor, zone, level, &name);
}

/// A new learned bit. Only bits that were off are passed in.
pub fn on_learned(w: &mut World, ids: &[usize]) {
    if !w.blue.armed || ids.is_empty() {
        return;
    }
    let now = Instant::now();
    for &i in ids {
        let Ok(id) = u16::try_from(i) else { continue };
        w.blue.learned(id, now);
    }
}

/// The Bestiary's defeat. Message 6 is our kill. Message 20 is the monster falling while we hold the claim.
pub fn on_fell(w: &mut World, actor: u32, actor_index: u16, target: u32, message: u16) {
    if !w.blue.armed || !matches!(message, 6 | 20) || w.pos_zone == 0 {
        return;
    }
    let Some(ent) = w.entities.get(&target) else { return };
    if !ent.mob {
        return;
    }
    let actor_ours = actor == w.my_id
        || (w.my_pet != 0 && actor_index == w.my_pet)
        || w.party.party().any(|m| m.id == actor);
    let claim_ours = ent.claim != 0 && (ent.claim == w.my_id || w.party.party().any(|m| m.id == ent.claim));
    if !super::thor_bestiary::counts_defeat(message, actor_ours, true, actor == target, claim_ours) {
        return;
    }
    let zone = w.pos_zone;
    w.blue.fell(target, zone, Instant::now());
}

fn blue_skill(w: &World) -> i32 {
    let Some(b) = w.skill_base else { return 0 };
    let v = b[43];
    if v == 0xffff { 0 } else { (v & 0x7fff) as i32 }
}

fn blu_side(w: &World) -> (bool, bool, u8) {
    let Some(st) = w.stats.as_ref() else { return (false, false, 0) };
    if st.main.0 == 16 {
        (true, false, st.main.1)
    } else if st.sub.0 == 16 {
        (false, true, st.sub.1)
    } else {
        (false, false, 0)
    }
}

fn point_cap(w: &World, level: u8) -> u32 {
    crate::dat::blumagic::points(level) + w.merits.map_or(0, |m| (m.1 as u32 >> 7) & 0x3f)
}

fn zone_label(w: &World, zone: u16) -> String {
    if let Some(cat) = super::gmdata::catalog()
        && let Some(n) = cat.zone_name(zone).filter(|s| !s.is_empty())
    {
        return n.to_string();
    }
    if let Some(names) = w.names.as_ref()
        && let Some(n) = crate::dat::names::NameSource::place(&**names, zone as u32).filter(|s| !s.is_empty())
    {
        return n;
    }
    format!("zone {zone}")
}

/// The page for this character. `families[id]` is the DAT family name when the menu string is loaded.
pub fn open_page(w: &World, families: &[String], chip: u8, family: u8) -> Page {
    let spells = catalog(w, families);
    let data_book = jobdata::book();
    let rule = data_book.as_ref().and_then(|b| b.blue_learn_rule());
    let has_file = data_book.is_some();
    let (main, sub, level) = blu_side(w);
    let here = w.pos_zone;
    let data: Vec<Teacher> = if let Some(book) = data_book.as_ref() {
        spells.iter().flat_map(|s| book.blue_teachers(s.id as u32).iter().cloned()).collect()
    } else {
        Vec::new()
    };
    let zone_name = |z: u16| zone_label(w, z);
    let mob_name = |id: u32, zone: u16| {
        if let Some(n) = w.blue.known_name(id, zone) {
            return n;
        }
        if zone == here {
            w.entities.get(&id).map(|e| e.name.clone()).filter(|n| !n.is_empty()).unwrap_or_default()
        } else {
            String::new()
        }
    };
    build(&Query {
        spells: &spells,
        main,
        sub,
        blu_level: level,
        skill: blue_skill(w),
        slots: crate::dat::blumagic::slots(level),
        point_cap: point_cap(w, level),
        has_file,
        rule,
        book: &w.blue,
        data: &data,
        zone_name: &zone_name,
        mob_name: &mob_name,
        here,
        chip,
        family,
    })
}

fn catalog(w: &World, families: &[String]) -> Vec<SpellFact> {
    let Some(acts) = w.actions.as_ref() else { return Vec::new() };
    let Some(blu) = w.blu_data.as_ref() else { return Vec::new() };
    let names = w.names.as_ref();
    let mut out = Vec::new();
    for id in 0x200u16..0x300 {
        let Some(spell) = acts.spell(id) else { continue };
        if spell.kind != 6 {
            continue;
        }
        let Some(entry) = blu.entry(id) else { continue };
        if entry.points == 0xff {
            continue;
        }
        let name = names
            .and_then(|n| crate::dat::names::NameSource::spell(&**n, id as u32))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Spell {id}"));
        let family_name = families
            .get(entry.family as usize)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Family {}", entry.family));
        let from_job = spell.levels[16].max(0) as u8;
        let level = if entry.level != 0 { entry.level } else { from_job };
        out.push(SpellFact {
            id,
            name,
            level,
            family: entry.family,
            family_name,
            points: entry.points,
            desc: blu.description(entry),
            learned: bit_on(&w.spells_known, id),
            set: super::bluset::is_set(w, id),
        });
    }
    out
}

fn spell_name(w: &World, id: u16) -> Option<String> {
    w.names.as_ref().and_then(|n| crate::dat::names::NameSource::spell(&**n, id as u32)).filter(|s| !s.is_empty())
}

/// The target card's line, or nothing. Sub Blue Mage, a learned spell, and a monster that teaches
/// nothing missing all stay quiet.
pub fn notice_line(w: &World, notice_on: bool) -> Option<String> {
    let (main, _, _) = blu_side(w);
    let id = w.target?;
    let ent = w.entities.get(&id)?;
    if !ent.mob {
        return None;
    }
    let data_book = jobdata::book();
    let data: Vec<Teacher> = if let Some(book) = data_book.as_ref() {
        (0x200u32..0x300).flat_map(|s| book.blue_teachers(s).iter().cloned()).collect()
    } else {
        Vec::new()
    };
    let mut spells = Vec::new();
    for sid in 0x200u16..0x300 {
        if !w.blue.has_spell(sid) && !data.iter().any(|t| t.spell == sid as u32 && t.pool == id && t.zone == w.pos_zone) {
            continue;
        }
        let Some(name) = spell_name(w, sid) else { continue };
        let missing = !bit_on(&w.spells_known, sid);
        spells.push((sid, name, missing));
    }
    let borrowed: Vec<(u16, &str, bool)> = spells.iter().map(|(id, name, missing)| (*id, name.as_str(), *missing)).collect();
    notice_for(main, notice_on, id, w.pos_zone, &borrowed, &w.blue, &data)
}

pub fn notice_key(w: &World, notice_on: bool) -> u64 {
    let Some(line) = notice_line(w, notice_on) else { return 0 };
    let mut h = 0u64;
    for b in line.bytes() {
        h = h.wrapping_mul(131).wrapping_add(b as u64);
    }
    h
}

/// Known spells, the blue set block, skill 43, the record and the target. Other tabs pass
/// `open` false and get a constant, so a skill-up does not repaint them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wake {
    pub known: u64,
    pub ext: u64,
    pub skill: u32,
    pub generation: u64,
    pub target: u32,
}

fn mix(h: u64, v: u64) -> u64 {
    h.wrapping_mul(0x100000001b3).wrapping_add(v)
}

pub fn wake_hash(open: bool, w: &Wake) -> u64 {
    if !open {
        return 0;
    }
    let mut h = mix(0, w.known);
    h = mix(h, w.ext);
    h = mix(h, w.skill as u64);
    h = mix(h, w.generation);
    mix(h, w.target as u64)
}

pub fn wake_of(w: &World) -> Wake {
    let mut ext = Vec::with_capacity(0x9c * 2);
    for block in &w.ext_job {
        ext.extend_from_slice(block);
    }
    Wake {
        known: super::thor_lists::fold(&w.spells_known),
        ext: super::thor_lists::fold(&ext),
        skill: blue_skill(w) as u32,
        generation: w.blue.generation(),
        target: w.target.unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(id: u16, name: &str, level: u8, family: u8, family_name: &str, points: u8, learned: bool, set: bool) -> SpellFact {
        SpellFact {
            id,
            name: name.into(),
            level,
            family,
            family_name: family_name.into(),
            points,
            desc: format!("{name} hits."),
            learned,
            set,
        }
    }

    fn rule_text() -> &'static str {
        "V1\nRULE\n29\t1\nCAP\n10\t50\n"
    }

    fn rule() -> jobdata::Book {
        jobdata::parse(rule_text()).unwrap()
    }

    fn zone_of(z: u16) -> String {
        if z == 100 { "West Ronfaure".into() } else { format!("zone {z}") }
    }

    fn mob_of(id: u32, _zone: u16) -> String {
        match id {
            7 => "Sapling".into(),
            42 => "Sapling".into(),
            _ => String::new(),
        }
    }

    #[test]
    fn the_dat_name_join_matches_a_move_to_its_spell() {
        let spells = [("Sprout Smack", 520u16), ("Cocoon", 547u16)];
        let skills = [("Sprout Smack", 300u16), ("Foot Kick", 301u16), ("", 302u16), ("  Cocoon  ", 303u16)];
        assert_eq!(join_spell(&spells, &skills, 300), Some(520));
        assert_eq!(join_spell(&spells, &skills, 303), Some(547));
        assert_eq!(join_spell(&spells, &skills, 301), None);
        assert_eq!(join_spell(&spells, &skills, 302), None);
        assert_eq!(move_id(7, 0x6163, 300), Some(300));
        assert_eq!(move_id(11, 300, 0), Some(300));
        assert_eq!(move_id(7, 0, 300), None, "an interrupt is not a ready");
        assert_eq!(move_id(4, 300, 0), None);
        assert_eq!(move_id(11, 1, 0), None, "a skill under 0x100 has no DAT name");
    }

    #[test]
    fn a_seen_teacher_is_confirmed_after_the_fall() {
        let t = Instant::now();
        let mut book = Book::default();
        book.see(520, 42, 100, 4, "Sapling");
        assert!(book.has_spell(520));
        assert!(!book.is_confirmed(520, 42, 100));
        let stamp = book.generation();
        book.see(520, 42, 100, 4, "Sapling");
        assert_eq!(book.generation(), stamp, "the same sight does not move the stamp");
        book.fell(42, 100, t);
        book.learned(520, t + Duration::from_secs(2));
        assert!(book.is_confirmed(520, 42, 100));

        let mut late = Book::default();
        late.see(520, 42, 100, 4, "");
        late.fell(42, 100, t);
        late.learned(520, t + Duration::from_secs(60));
        assert!(!late.is_confirmed(520, 42, 100), "a bit a minute later is not this kill");

        let mut first = Book::default();
        first.see(520, 42, 100, 4, "");
        first.learned(520, t);
        first.fell(42, 100, t + Duration::from_secs(1));
        assert!(first.is_confirmed(520, 42, 100), "the bit can arrive before the defeat line");

        let mut none = Book::default();
        none.see(520, 42, 100, 0, "");
        none.learned(520, t);
        assert!(!none.is_confirmed(520, 42, 100), "a bit with no fall stays seen");
    }

    #[test]
    fn filters_counts_and_the_learn_rule() {
        let book_rule = rule();
        let rule = book_rule.blue_learn_rule().unwrap();
        assert_eq!(short_by(rule, 10, 9), 12, "cap 50 minus the window 29 is 21, and 9 is 12 short");
        assert_eq!(short_by(rule, 10, 21), 0);
        let mut seen = Book::default();
        seen.see(520, 7, 100, 3, "Sapling");
        let spells = vec![
            spell(547, "Cocoon", 8, 5, "Vermin", 1, true, true),
            spell(519, "Foot Kick", 1, 9, "Beast", 2, true, false),
            spell(520, "Sprout Smack", 10, 10, "Plantoid", 3, false, false),
        ];
        let data = jobdata::parse("V1\nBLUE\n520\t1\t10\t42\t100\t1\t5\n").unwrap();
        let teachers = data.blue_teachers(520);
        let zone: &dyn Fn(u16) -> String = &zone_of;
        let mob: &dyn Fn(u32, u16) -> String = &mob_of;
        fn page_of<'a>(
            spells: &'a [SpellFact],
            book: &'a Book,
            teachers: &'a [Teacher],
            zone: &'a dyn Fn(u16) -> String,
            mob: &'a dyn Fn(u32, u16) -> String,
            chip: u8,
            has_file: bool,
            rule: Option<&'a LearnRule>,
            skill: i32,
        ) -> Query<'a> {
            Query {
                spells,
                main: true,
                sub: false,
                blu_level: 8,
                skill,
                slots: 6,
                point_cap: 10,
                has_file,
                rule,
                book,
                data: if has_file { teachers } else { &[] },
                zone_name: zone,
                mob_name: mob,
                here: 100,
                chip,
                family: 0,
            }
        }
        let all = build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_ALL, false, None, 40));
        assert_eq!(all.rows.len(), 3);
        assert!(all.header.contains("Learned 2/3"));
        assert!(all.header.contains("Set 1/6 slots, 1/10 points"));
        assert!(all.header.contains("Skill 40"));
        assert!(all.header.contains(LEVELS_ONLY));
        assert_eq!(build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_MISSING, false, None, 40)).rows.len(), 1);
        assert_eq!(build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_SET, false, None, 40)).rows.len(), 1);
        assert_eq!(build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_SEEN, false, None, 40)).rows.len(), 1);
        let missing = build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_MISSING, false, None, 40));
        assert_eq!(missing.rows[0].advice, "needs BLU 10");
        let at_level = {
            let mut low = spells.clone();
            low[2].level = 4;
            build(&page_of(&low, &seen, teachers, zone, mob, CHIP_MISSING, false, None, 40))
        };
        assert!(at_level.rows[0].advice.contains("Sapling"));
        assert!(!at_level.rows[0].advice.contains("from data"));
        let with = build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_MISSING, true, Some(rule), 9));
        assert!(!with.header.contains(LEVELS_ONLY));
        assert_eq!(with.rows[0].advice, "short 12 skill");
        assert!(with.rows[0].card.iter().any(|l| l.contains("Sapling") && !l.contains("from data")));
        assert!(with.rows[0].card.iter().any(|l| l.contains("(from data)")));
        let ready = build(&page_of(&spells, &seen, teachers, zone, mob, CHIP_MISSING, true, Some(rule), 21));
        assert!(ready.rows[0].advice.contains("Sapling, West Ronfaure"));
        assert!(!ready.rows[0].advice.contains("from data"), "an observed teacher is preferred");
    }

    #[test]
    fn a_sub_blue_mage_has_no_teaching_advice_and_the_target_line_follows_the_main_job() {
        let mut seen = Book::default();
        seen.see(520, 7, 100, 3, "");
        let spells = vec![spell(520, "Sprout Smack", 4, 10, "Plantoid", 2, false, false)];
        let zone = zone_of;
        let mob = mob_of;
        let page = build(&Query {
            spells: &spells,
            main: false,
            sub: true,
            blu_level: 20,
            skill: 40,
            slots: 8,
            point_cap: 15,
            has_file: false,
            rule: None,
            book: &seen,
            data: &[],
            zone_name: &zone,
            mob_name: &mob,
            here: 100,
            chip: CHIP_ALL,
            family: 0,
        });
        assert!(page.rows[0].advice.is_empty());
        assert!(page.rows[0].card.iter().all(|l| !l.contains("Sapling") && !l.contains("not seen yet")));
        assert!(page.rows[0].card.iter().any(|l| l.contains("set points")));
        let list = [(520u16, "Sprout Smack", true)];
        assert_eq!(
            notice_for(true, true, 7, 100, &list, &seen, &[]).as_deref(),
            Some("Teaches: Sprout Smack")
        );
        assert!(notice_for(false, true, 7, 100, &list, &seen, &[]).is_none(), "sub");
        assert!(notice_for(true, false, 7, 100, &list, &seen, &[]).is_none(), "the notice setting");
        let known = [(520u16, "Sprout Smack", false)];
        assert!(notice_for(true, true, 7, 100, &known, &seen, &[]).is_none(), "already learned");
        assert!(notice_for(true, true, 9, 100, &list, &seen, &[]).is_none(), "another monster");
        let file = jobdata::parse("V1\nBLUE\n520\t1\t10\t42\t100\t1\t5\n").unwrap();
        assert_eq!(
            notice_for(true, true, 42, 100, &list, &Book::default(), file.blue_teachers(520)).as_deref(),
            Some("Teaches: Sprout Smack")
        );
        assert_eq!(marked_name("Sapling"), "● Sapling");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("thor-blue-{}-{}-{tag}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_record_round_trips_and_a_bad_file_is_set_aside() {
        let dir = temp_dir("trip");
        let path = dir.join("A-B.txt");
        let mut book = Book::default();
        let t = Instant::now();
        book.see(520, 42, 100, 4, "Sapling");
        book.fell(42, 100, t);
        book.learned(520, t + Duration::from_secs(1));
        assert!(book.dirty);
        flush(&mut book, &path, t, false);
        assert!(!book.dirty);
        book.see(547, 8, 101, 2, "");
        assert!(book.dirty);
        flush(&mut book, &path, t, false);
        assert!(book.dirty, "a second write in the same second waits");
        flush(&mut book, &path, t, true);
        assert!(!book.dirty);
        let loaded = load_at(&path);
        assert!(!loaded.bad);
        assert!(loaded.is_confirmed(520, 42, 100));
        assert!(loaded.has_spell(547));
        assert!(loaded.known_name(42, 100).is_none(), "the file keeps the id, not the name");
        let bad_path = dir.join("bad.txt");
        std::fs::write(&bad_path, "not a record\n").unwrap();
        let bad = load_at(&bad_path);
        assert!(bad.bad && !bad.hold);
        let mut aside_name = bad_path.as_os_str().to_owned();
        aside_name.push(".bad");
        assert!(PathBuf::from(aside_name).is_file());
        let huge = dir.join("huge.txt");
        std::fs::write(&huge, vec![b'x'; (FILE_CAP as usize) + 8]).unwrap();
        let capped = load_at(&huge);
        assert!(capped.bad);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_three_panels_and_an_idle_stamp() {
        let tall = super::super::thor_logic::screen_for([1080, 1920], 2.0, super::super::thor_logic::Shown::all());
        let wide = super::super::thor_logic::screen_for([1240, 1080], 2.5, super::super::thor_logic::Shown::all());
        let phone = super::super::thor_logic::screen_for([800, 480], 2.0, super::super::thor_logic::Shown::all());
        assert_eq!(page_mode(tall.size), PageMode::Wrap);
        assert_eq!(page_mode(wide.size), PageMode::Wrap);
        assert_eq!(page_mode(phone.size), PageMode::Line);
        let body = [0.0, 0.0, phone.size[0] as f32, phone.size[1] as f32];
        let geom = layout(body, phone.target, phone.gap, phone.size, 6, 0.0, 0.0);
        assert!(matches!(geom.mode, PageMode::Line));
        assert!(geom.rows.iter().all(|r| r.advice_y == 0.0), "a short row has no teacher line");
        assert_eq!(geom.chip_n, 5);
        let wrapped = layout(
            [0.0, 0.0, tall.size[0] as f32, tall.size[1] as f32],
            tall.target,
            tall.gap,
            tall.size,
            2,
            0.0,
            0.0,
        );
        assert!(wrapped.rows.iter().all(|r| r.advice_y > r.text_y));
        let wake = Wake { known: 1, ext: 2, skill: 187, generation: 3, target: 9 };
        assert_eq!(wake_hash(true, &wake), wake_hash(true, &wake));
        assert_eq!(wake_hash(false, &wake), 0);
        let mut moved = wake;
        moved.skill = 188;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
        assert_eq!(wake_hash(false, &moved), 0, "another tab does not repaint on the skill");
        moved.skill = 187;
        moved.known = 4;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
    }
}
