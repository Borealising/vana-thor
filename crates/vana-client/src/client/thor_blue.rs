//! The Blue Magic tab. It is a list: opening it, scrolling it, and tapping a row send nothing.
//!
//! A teacher is recorded when a monster readies or uses a move whose DAT name equals a blue spell's
//! DAT name, and confirmed when that spell's learned bit appears within a few seconds of that
//! monster falling. A teacher is a kind of monster in a zone: the file stores the zone and the DAT
//! name, the same key the Bestiary uses, not one spawn's entity id. `job-data.txt`, when the player
//! has built one, adds teachers this character has not seen and the server's learn check. Without
//! that file, or without a RULE section, the page compares the spell's level with the Blue Mage
//! level and says so.

use super::World;
use super::jobdata::{self, LearnRule, Teacher, kind_key};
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
/// `K` or `T`, the numbers, and a name of [`NAME_CAP`] characters.
const NAME_CAP: usize = 48;
const LINE_CAP: usize = 96;
const FILE_CAP: u64 = 32 + (TEACH_CAP * LINE_CAP) as u64;
const SAVE_GAP: Duration = Duration::from_secs(1);

/// The header's note when `job-data.txt` is not there, so the page is not pretending to know the skill check.
pub const LEVELS_ONLY: &str = "levels only (no job-data.txt)";
/// An older job-data.txt has BLUE rows and no names. The header asks for a new file.
const REBUILD: &str = "rebuild job-data.txt";
/// The same ask on a short panel, where the full name does not fit.
const REBUILD_SHORT: &str = "rebuild data";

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
/// None when that spell's cap row is missing or the subtraction does not fit.
pub fn short_by(rule: &LearnRule, level: u16, skill: i32) -> Option<i32> {
    let can = rule.can_learn(level, skill)?;
    if can {
        return Some(0);
    }
    let need = rule.cap_at(level)?.checked_sub(rule.window)?;
    Some(need.saturating_sub(skill).max(0))
}

/// The data file listed skill ids for this spell, and this move is not one of them.
/// An empty list means the file did not name a skill, so the DAT-name join still counts.
pub fn skill_ok(listed: &[u32], skill: u16) -> bool {
    listed.is_empty() || listed.contains(&(skill as u32))
}

/// Another player's pet, a trust, a fellow, or a charmed monster is not a teacher.
/// The flags are the map's: trust, charm, a master, and this character's fellow.
pub fn skip_teacher(mob: bool, own_pet: bool, fellow: bool, trust: bool, charm: bool, mastered: bool) -> bool {
    !mob || own_pet || fellow || trust || charm || mastered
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
    pub rule: Option<&'a LearnRule>,
    pub book: &'a Book,
    pub data: Option<&'a jobdata::Book>,
    pub zone_name: &'a dyn Fn(u16) -> String,
    pub here: u16,
    pub chip: u8,
    pub family: u8,
    /// Header budget in layout pixels, and the short-panel form.
    pub header_w: f32,
    pub compact: bool,
}

fn first_fit(cands: &[String], width: f32, measure: &mut dyn FnMut(&str) -> f32) -> String {
    let mut shortest = cands.first().cloned().unwrap_or_default();
    for cand in cands {
        if measure(cand) < measure(&shortest) {
            shortest = cand.clone();
        }
        if measure(cand) <= width {
            return cand.clone();
        }
    }
    shortest
}

/// Header text that fits `width` layout pixels. A short panel is one line. A taller panel is two
/// when the full sentence does not fit. `levels_only` is the note for a missing RULE section.
/// `rebuild` asks for a new job-data.txt when BLUE has no names. A short panel uses the short form.
/// `measure` is the face the companion draws with: Inter on the modern skin, the DAT font on retail.
pub fn header_lines(
    learned: usize,
    total: usize,
    set_n: usize,
    slots: usize,
    used: u32,
    cap: u32,
    skill: i32,
    levels_only: bool,
    width: f32,
    compact: bool,
    rebuild: bool,
    measure: &mut dyn FnMut(&str) -> f32,
) -> Vec<String> {
    let full = format!("Learned {learned}/{total}   Set {set_n}/{slots} slots, {used}/{cap} points   Skill {skill}");
    let long_re = if rebuild { format!("   {REBUILD}") } else { String::new() };
    let short_re = if rebuild { format!("  {REBUILD_SHORT}") } else { String::new() };
    let levels = if levels_only { format!("   {LEVELS_ONLY}") } else { String::new() };
    let with_note = format!("{full}{levels}{long_re}");
    if compact {
        // The short panel always uses the short ask. The long filename does not fit beside the counts.
        let lv = if levels_only { "  lv" } else { "" };
        let one = [
            format!("{full}{levels}{short_re}"),
            format!("Learned {learned}/{total}  Set {set_n}/{slots}  {used}/{cap}  Skill {skill}{lv}{short_re}"),
            format!("L {learned}/{total}  S {set_n}/{slots}  {used}/{cap}  Sk {skill}{lv}{short_re}"),
            format!("L {learned}/{total}{short_re}"),
        ];
        return vec![first_fit(&one, width, measure)];
    }
    if measure(&with_note) <= width {
        return vec![with_note];
    }
    let top = [
        format!("Learned {learned}/{total}   Set {set_n}/{slots} slots"),
        format!("Learned {learned}/{total}  Set {set_n}/{slots}"),
        format!("L {learned}/{total}  S {set_n}/{slots}"),
    ];
    let note = if levels_only { format!("   {LEVELS_ONLY}") } else { String::new() };
    let short_note = if levels_only { "  levels only" } else { "" };
    let tiny = if levels_only { "  lv" } else { "" };
    let bot = [
        format!("{used}/{cap} points   Skill {skill}{note}{long_re}"),
        format!("{used}/{cap} pts  Skill {skill}{short_note}{short_re}"),
        format!("{used}/{cap}  Sk {skill}{tiny}{short_re}"),
    ];
    vec![first_fit(&top, width, measure), first_fit(&bot, width, measure)]
}

fn text_px(s: &str) -> f32 {
    crate::render::mtext::width(s, crate::render::mtext::Face::Regular, crate::render::mtext::TEXT_EM)
}

fn level_span(lo: u16, hi: u16) -> String {
    if lo == 0 && hi == 0 {
        String::new()
    } else if lo == hi {
        format!(", Lv {lo}")
    } else {
        format!(", Lv {lo}-{hi}")
    }
}

/// A teacher line. A missing name is the family and the level range, never a bare id.
fn teacher_line(who: &str, family: &str, zone: &str, lo: u16, hi: u16, from_data: bool) -> String {
    let name = if !who.is_empty() {
        who.to_string()
    } else if !family.is_empty() {
        family.to_string()
    } else {
        "Unknown".to_string()
    };
    let mark = if from_data { " (from data)" } else { "" };
    format!("{name}, {zone}{}{mark}", level_span(lo, hi))
}

fn family_label(id: u32) -> String {
    if id == 0 { String::new() } else { format!("Family {id}") }
}

struct ShownTeach {
    rank: (u8, u8, u16),
    line: String,
}

fn teaches_for(q: &Query, spell: u16) -> Vec<ShownTeach> {
    let mut out = Vec::new();
    for row in q.book.rows_of(spell) {
        let zone = (q.zone_name)(row.zone);
        let src = if row.confirmed { 0 } else { 1 };
        let place = if row.zone == q.here { 0 } else { 1 };
        out.push(ShownTeach {
            rank: (src, place, row.lo),
            line: teacher_line(&row.name, "", &zone, row.lo, row.hi, false),
        });
    }
    if let Some(data) = q.data {
        for t in data.blue_teachers(spell as u32) {
            let zone = (q.zone_name)(t.zone);
            let place = if t.zone == q.here { 0 } else { 1 };
            let family = if t.name.is_empty() { family_label(t.family) } else { String::new() };
            out.push(ShownTeach {
                rank: (2, place, t.lo),
                line: teacher_line(&t.name, &family, &zone, t.lo, t.hi, true),
            });
        }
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
            match short_by(rule, spell.level as u16, q.skill) {
                Some(short) if short > 0 => return format!("short {short} skill"),
                None if spell.level > q.blu_level => return format!("needs BLU {}", spell.level),
                _ => {}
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
/// `measure` is the face the page is drawn with, not a fixed Inter width.
pub fn build(q: &Query, measure: &mut dyn FnMut(&str) -> f32) -> Page {
    let teach = q.main && !q.sub;
    let mut families: Vec<u8> = q.spells.iter().map(|s| s.family).filter(|f| *f != 0).collect();
    families.sort_unstable();
    families.dedup();
    let learned_n = q.spells.iter().filter(|s| s.learned).count();
    let set_n = q.spells.iter().filter(|s| s.set).count();
    let used: u32 = q.spells.iter().filter(|s| s.set).map(|s| s.points as u32).sum();
    let header = header_lines(
        learned_n,
        q.spells.len(),
        set_n,
        q.slots,
        used,
        q.point_cap,
        q.skill,
        q.rule.is_none(),
        q.header_w,
        q.compact,
        q.data.is_some_and(|book| book.blue_nameless()),
        measure,
    )
    .join("\n");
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
        // The card reuses the row's teacher list. A sub job's card has the description, the
        // points and the family, and no teacher.
        rows.push(Row { id: spell.id, title, advice, card: card_lines(spell, &teachers, teach) });
    }
    let mode_note = if rows.is_empty() { "No spells".into() } else { String::new() };
    Page { header, rows, families, mode_note }
}

/// "Teaches: <spell>" when this monster is a recorded or data-file teacher of a missing spell.
/// Main Blue Mage only. The lowest spell id wins when several are missing.
pub fn notice_for(
    main: bool,
    notice_on: bool,
    target_name: &str,
    zone: u16,
    spells: &[(u16, &str, bool)],
    book: &Book,
    data: &[Teacher],
) -> Option<String> {
    if !main || !notice_on || kind_key(target_name).is_empty() {
        return None;
    }
    let mut best: Option<(u16, &str)> = None;
    for &(id, name, missing) in spells {
        if !missing || name.is_empty() {
            continue;
        }
        let recorded = book.teaches(id, zone, target_name);
        let from_file = data.iter().any(|t| {
            t.spell == id as u32 && t.zone == zone && !t.name.is_empty() && kind_key(&t.name) == kind_key(target_name)
        });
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

/// Y of the first card line. It sits under the close control, so a full-width line cannot run through the X.
pub fn card_text_top(plate: [f32; 4], close: [f32; 4]) -> f32 {
    (close[1] + close[3] + 4.0).max(plate[1] + 8.0)
}

/// The drawn step of one card line. The plate is sized from this, not from a fixed 16.
pub fn card_step(target: f32) -> f32 {
    16.0_f32.max(target.max(0.0) * 0.55)
}

/// How many 16-px plate rows cover `n` lines at [`card_step`].
pub fn plate_rows(n: usize, step: f32) -> usize {
    if n == 0 {
        return 1;
    }
    ((step * n as f32) / 16.0).ceil().max(1.0) as usize
}

/// Wrapped card lines. A line that is already short stays one row.
pub fn wrap_lines(lines: &[String], width: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        let rows = super::thor_chat::wrap_text(line, width.max(1.0), measure);
        if rows.is_empty() {
            out.push(String::new());
        } else {
            out.extend(rows);
        }
    }
    out
}

fn chrome(body: [f32; 4], target: f32, gap: f32, size: [u32; 2]) -> Chrome {
    let row_h = target.max(1.0);
    let gap = gap.max(0.0);
    let x = body[0];
    let y = body[1];
    let w = body[2].max(1.0);
    // The header is text, not a button. A short panel keeps one line so two spell rows still fit.
    let header_h = if page_mode(size) == PageMode::Line { 16.0 } else { 16.0 * 2.0 + gap };
    let header = [x, y, w, header_h];
    let mut cy = y + header_h + gap;
    let mut chips = [[0.0; 4]; 5];
    let two = page_mode(size) != PageMode::Line && w < 480.0;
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

/// One recorded teacher. A kind is a name in a zone, not one spawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obs {
    pub zone: u16,
    pub name: String,
    pub lo: u16,
    pub hi: u16,
    pub confirmed: bool,
}

#[derive(Clone, Debug)]
struct Fall {
    zone: u16,
    name: String,
    at: Instant,
    /// Spells this fall has already confirmed. One learn confirms one fall.
    used: Vec<u16>,
}

#[derive(Clone, Debug)]
struct Learn {
    spell: u16,
    at: Instant,
}

#[derive(Clone, Debug)]
struct Rec {
    spell: u16,
    zone: u16,
    name: String,
    lo: u16,
    hi: u16,
    confirmed: bool,
}

/// An older file stored a spawn id. It is not shown. The next time that spawn is seen, it
/// becomes a kind row. A spawn that is never seen again is left out of the page.
#[derive(Clone, Debug)]
struct Legacy {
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
    legacy: Vec<Legacy>,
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
            .map(|r| Obs { zone: r.zone, name: r.name.clone(), lo: r.lo, hi: r.hi, confirmed: r.confirmed })
            .collect()
    }

    pub fn teaches(&self, spell: u16, zone: u16, name: &str) -> bool {
        let key = kind_key(name);
        !key.is_empty() && self.rows.iter().any(|r| r.spell == spell && r.zone == zone && kind_key(&r.name) == key)
    }

    pub fn is_confirmed(&self, spell: u16, zone: u16, name: &str) -> bool {
        let key = kind_key(name);
        !key.is_empty()
            && self.rows.iter().any(|r| r.spell == spell && r.zone == zone && kind_key(&r.name) == key && r.confirmed)
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1).max(1);
    }

    fn row_at(&self, spell: u16, zone: u16, name: &str) -> Option<usize> {
        let key = kind_key(name);
        self.rows.iter().position(|r| r.spell == spell && r.zone == zone && kind_key(&r.name) == key)
    }

    /// Widen the level range. Returns whether the stored row changed.
    fn widen(row: &mut Rec, level: u16) -> bool {
        if level == 0 {
            return false;
        }
        let (lo, hi) = if row.lo == 0 && row.hi == 0 {
            (level, level)
        } else {
            (row.lo.min(level), row.hi.max(level))
        };
        if lo == row.lo && hi == row.hi {
            return false;
        }
        row.lo = lo;
        row.hi = hi;
        true
    }

    /// A monster readied or used this spell. `level` 0 leaves the range alone.
    /// `entity` migrates an older id-only row for that spawn into this kind.
    pub fn see(&mut self, spell: u16, zone: u16, level: u16, name: &str, entity: u32) {
        if spell == 0 || zone == 0 || self.hold {
            return;
        }
        let name = name.trim();
        if kind_key(name).is_empty() {
            return;
        }
        let mut changed = self.migrate(entity, zone, name);
        changed |= self.upsert(spell, zone, name, level, false);
        if changed {
            self.touch();
        }
    }

    /// Move id-only rows for this spawn onto the kind. They were not shown before this.
    fn migrate(&mut self, entity: u32, zone: u16, name: &str) -> bool {
        if entity == 0 {
            return false;
        }
        let mut taken = Vec::new();
        self.legacy.retain(|old| {
            if old.mob == entity && old.zone == zone {
                taken.push(old.clone());
                false
            } else {
                true
            }
        });
        if taken.is_empty() {
            return false;
        }
        for old in taken {
            let _ = self.upsert(old.spell, zone, name, 0, old.confirmed);
            if let Some(at) = self.row_at(old.spell, zone, name) {
                let row = &mut self.rows[at];
                if old.lo > 0 || old.hi > 0 {
                    let lo = if row.lo == 0 { old.lo } else { row.lo.min(old.lo) };
                    let hi = row.hi.max(old.hi);
                    row.lo = lo;
                    row.hi = hi;
                }
                if old.confirmed {
                    row.confirmed = true;
                }
            }
        }
        true
    }

    /// Insert or widen one kind row. `fresh_confirm` sets the bit when the row is new.
    fn upsert(&mut self, spell: u16, zone: u16, name: &str, level: u16, fresh_confirm: bool) -> bool {
        if let Some(at) = self.row_at(spell, zone, name) {
            let mut changed = false;
            if self.rows[at].name != name && kind_key(&self.rows[at].name) == kind_key(name) && self.rows[at].name.is_empty()
            {
                self.rows[at].name = name.to_string();
                changed = true;
            }
            changed |= Self::widen(&mut self.rows[at], level);
            if fresh_confirm && !self.rows[at].confirmed {
                self.rows[at].confirmed = true;
                changed = true;
            }
            return changed;
        }
        if self.rows.len() >= TEACH_CAP {
            return false;
        }
        let (lo, hi) = if level > 0 { (level, level) } else { (0, 0) };
        self.rows.push(Rec { spell, zone, name: name.to_string(), lo, hi, confirmed: fresh_confirm });
        true
    }

    fn confirm(&mut self, spell: u16, zone: u16, name: &str) {
        let Some(at) = self.row_at(spell, zone, name) else { return };
        if self.rows[at].confirmed {
            return;
        }
        self.rows[at].confirmed = true;
        self.touch();
    }

    fn prune(&mut self, at: Instant) {
        self.learns.retain(|l| at.saturating_duration_since(l.at) <= CONFIRM_WINDOW);
        self.falls.retain(|f| at.saturating_duration_since(f.at) <= CONFIRM_WINDOW);
    }

    fn within(a: Instant, b: Instant) -> bool {
        if a >= b { a.saturating_duration_since(b) <= CONFIRM_WINDOW } else { b.saturating_duration_since(a) <= CONFIRM_WINDOW }
    }

    /// The nearest fall of this spell that this learn has not already used.
    fn nearest_fall(&self, spell: u16, at: Instant) -> Option<usize> {
        let mut best_i: Option<usize> = None;
        let mut best_dt = Duration::ZERO;
        let mut best_at = at;
        for (i, fall) in self.falls.iter().enumerate() {
            if fall.used.contains(&spell) || !Self::within(at, fall.at) {
                continue;
            }
            if !self.teaches(spell, fall.zone, &fall.name) {
                continue;
            }
            let dt = if at >= fall.at { at.saturating_duration_since(fall.at) } else { fall.at.saturating_duration_since(at) };
            let better = best_i.is_none_or(|_| dt < best_dt || (dt == best_dt && fall.at > best_at));
            if better {
                best_i = Some(i);
                best_dt = dt;
                best_at = fall.at;
            }
        }
        best_i
    }

    /// Pair this learn with one fall and use the learn up. False when nothing is in the window.
    fn pair(&mut self, spell: u16, at: Instant) -> bool {
        let Some(i) = self.nearest_fall(spell, at) else { return false };
        let zone = self.falls[i].zone;
        let name = self.falls[i].name.clone();
        self.falls[i].used.push(spell);
        self.confirm(spell, zone, &name);
        true
    }

    /// The learned bit appeared. One bit confirms the nearest fall in the window, then is used up.
    pub fn learned(&mut self, spell: u16, at: Instant) {
        self.prune(at);
        if self.pair(spell, at) {
            return;
        }
        if self.learns.len() >= 32 {
            self.learns.remove(0);
        }
        self.learns.push(Learn { spell, at });
    }

    /// This monster fell. A bit that arrived a moment earlier confirms only this pairing.
    pub fn fell(&mut self, zone: u16, name: &str, at: Instant) {
        if zone == 0 || kind_key(name).is_empty() {
            return;
        }
        self.prune(at);
        if self.falls.len() >= 16 {
            self.falls.remove(0);
        }
        self.falls.push(Fall { zone, name: name.trim().to_string(), at, used: Vec::new() });
        let spells: Vec<u16> = self
            .rows
            .iter()
            .filter(|r| r.zone == zone && kind_key(&r.name) == kind_key(name))
            .map(|r| r.spell)
            .collect();
        let pending: Vec<(u16, Instant)> = self
            .learns
            .iter()
            .filter(|l| spells.contains(&l.spell))
            .map(|l| (l.spell, l.at))
            .collect();
        for (spell, when) in pending {
            if self.pair(spell, when) {
                if let Some(i) = self.learns.iter().position(|l| l.spell == spell && l.at == when) {
                    self.learns.remove(i);
                }
            }
        }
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
        let mut cols = line.splitn(7, '\t');
        let tag = cols.next();
        let Ok(spell) = cols.next().unwrap_or("").parse::<u16>() else { continue };
        if spell == 0 || book.rows.len() + book.legacy.len() >= TEACH_CAP {
            continue;
        }
        match tag {
            Some("K") => {
                let Ok(zone) = cols.next().unwrap_or("").parse::<u16>() else { continue };
                let Ok(lo) = cols.next().unwrap_or("").parse::<u16>() else { continue };
                let Ok(hi) = cols.next().unwrap_or("").parse::<u16>() else { continue };
                let Ok(flag) = cols.next().unwrap_or("").parse::<u8>() else { continue };
                let name = cols.next().unwrap_or("").trim();
                if zone == 0 || lo > hi || kind_key(name).is_empty() {
                    continue;
                }
                if book.rows.iter().any(|r| r.spell == spell && r.zone == zone && kind_key(&r.name) == kind_key(name)) {
                    continue;
                }
                book.rows.push(Rec {
                    spell,
                    zone,
                    name: name.to_string(),
                    lo,
                    hi,
                    confirmed: flag == 1,
                });
            }
            Some("T") => {
                let Ok(mob) = cols.next().unwrap_or("").parse::<u32>() else { continue };
                let Ok(zone) = cols.next().unwrap_or("").parse::<u16>() else { continue };
                let Ok(lo) = cols.next().unwrap_or("").parse::<u16>() else { continue };
                let Ok(hi) = cols.next().unwrap_or("").parse::<u16>() else { continue };
                let Ok(flag) = cols.next().unwrap_or("").parse::<u8>() else { continue };
                if cols.next().is_some() || mob == 0 || zone == 0 || lo > hi {
                    continue;
                }
                if book.legacy.iter().any(|r| r.spell == spell && r.mob == mob && r.zone == zone) {
                    continue;
                }
                book.legacy.push(Legacy { spell, mob, zone, lo, hi, confirmed: flag == 1 });
            }
            _ => {}
        }
    }
    book.seq = if book.rows.is_empty() && book.legacy.is_empty() { 0 } else { 1 };
    book
}

fn stored_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c == '\t' || c == '\n' || c == '\r' {
            out.push(' ');
        } else {
            out.push(c);
        }
        if out.chars().count() >= NAME_CAP {
            break;
        }
    }
    out.trim().to_string()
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
        text.push_str(&format!(
            "K\t{}\t{}\t{}\t{}\t{flag}\t{}\n",
            row.spell,
            row.zone,
            row.lo,
            row.hi,
            stored_name(&row.name)
        ));
    }
    for old in &book.legacy {
        let flag = u8::from(old.confirmed);
        text.push_str(&format!("T\t{}\t{}\t{}\t{}\t{}\t{flag}\n", old.spell, old.mob, old.zone, old.lo, old.hi));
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
    let wrote = save_at(path, book);
    if wrote {
        book.dirty = false;
    }
    // A failure waits out the same gap. The next frame must not try again immediately.
    book.saved_at = Some(now);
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
        let Some(name) = crate::dat::names::NameSource::spell(&*names, id as u32).filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        map.entry(name.trim().to_string()).or_insert(id);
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
    let (index, mut name, skip) = {
        let Some(e) = w.entities.get(&a.actor) else { return };
        let index = e.index;
        let name = e.name.clone();
        let skip = skip_teacher(
            e.mob,
            w.my_pet != 0 && index == w.my_pet,
            w.my_fellow != 0 && index == w.my_fellow,
            e.marks.trust,
            e.marks.charm,
            e.master != 0,
        );
        (index, name, skip)
    };
    name = name_or_listed(&name, a.actor, &w.npc_names);
    if skip {
        return;
    }
    ensure_join(w);
    let Some(spell) = spell_of_move(w, skill) else { return };
    if !skill_ok(&listed_skills(spell), skill) {
        return;
    }
    let level = w.bestiary.check_of(a.actor, index).map(|(lv, _)| lv as u16).unwrap_or(0);
    let zone = w.pos_zone;
    w.blue.see(spell, zone, level, &name, a.actor);
}

fn listed_skills(spell: u16) -> Vec<u32> {
    let Some(book) = jobdata::book() else { return Vec::new() };
    let mut ids: Vec<u32> = book.blue_teachers(spell as u32).iter().map(|t| t.skill).filter(|s| *s != 0).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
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
    let (mut name, actor_ours, claim_ours) = {
        let Some(ent) = w.entities.get(&target) else { return };
        if skip_teacher(
            ent.mob,
            w.my_pet != 0 && ent.index == w.my_pet,
            w.my_fellow != 0 && ent.index == w.my_fellow,
            ent.marks.trust,
            ent.marks.charm,
            ent.master != 0,
        ) {
            return;
        }
        let name = ent.name.clone();
        let actor_ours = actor == w.my_id
            || (w.my_pet != 0 && actor_index == w.my_pet)
            || w.party.party().any(|m| m.id == actor);
        let claim_ours = ent.claim != 0 && (ent.claim == w.my_id || w.party.party().any(|m| m.id == ent.claim));
        (name, actor_ours, claim_ours)
    };
    name = name_or_listed(&name, target, &w.npc_names);
    if !super::thor_bestiary::counts_defeat(message, actor_ours, true, actor == target, claim_ours) {
        return;
    }
    let zone = w.pos_zone;
    w.blue.fell(zone, &name, Instant::now());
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

fn merit_points(w: &World) -> u32 {
    w.merits.map_or(0, |m| (m.1 as u32 >> 7) & 0x3f)
}

fn point_cap(w: &World, level: u8) -> u32 {
    crate::dat::blumagic::points(level) + merit_points(w)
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
/// `measure` is the face this paint draws with.
pub fn open_page(
    w: &World,
    families: &[String],
    chip: u8,
    family: u8,
    size: [u32; 2],
    measure: &mut dyn FnMut(&str) -> f32,
) -> Page {
    let spells = catalog(w, families);
    let data_book = jobdata::book();
    let rule = data_book.as_ref().and_then(|b| b.blue_learn_rule());
    let (main, sub, level) = blu_side(w);
    let here = w.pos_zone;
    let zone_name = |z: u16| zone_label(w, z);
    build(&Query {
        spells: &spells,
        main,
        sub,
        blu_level: level,
        skill: blue_skill(w),
        slots: crate::dat::blumagic::slots(level),
        point_cap: point_cap(w, level),
        rule,
        book: &w.blue,
        data: data_book.as_deref(),
        zone_name: &zone_name,
        here,
        chip,
        family,
        header_w: (size[0] as f32 - 8.0).max(1.0),
        compact: page_mode(size) == PageMode::Line,
    }, measure)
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
/// A blank entity name is the zone list's name for that server id. The low 10 bits are not a key:
/// a dynamic index must not pick a static monster.
fn name_or_listed(live: &str, id: u32, names: &HashMap<u32, String>) -> String {
    if !live.trim().is_empty() {
        return live.to_string();
    }
    names.get(&id).cloned().unwrap_or_default()
}

fn live_name(w: &World, id: u32) -> String {
    let Some(e) = w.entities.get(&id) else { return String::new() };
    name_or_listed(&e.name, id, &w.npc_names)
}

pub fn notice_line(w: &World, notice_on: bool) -> Option<String> {
    let (main, _, _) = blu_side(w);
    if !main || !notice_on {
        return None;
    }
    let id = w.target?;
    let skip = {
        let ent = w.entities.get(&id)?;
        skip_teacher(
            ent.mob,
            w.my_pet != 0 && ent.index == w.my_pet,
            w.my_fellow != 0 && ent.index == w.my_fellow,
            ent.marks.trust,
            ent.marks.charm,
            ent.master != 0,
        )
    };
    if skip {
        return None;
    }
    let target_name = live_name(w, id);
    if kind_key(&target_name).is_empty() {
        return None;
    }
    let zone = w.pos_zone;
    let data_book = jobdata::book();
    let here: &[Teacher] = match &data_book {
        Some(book) => book.blue_at(zone, &target_name),
        None => &[],
    };
    let mut spells = Vec::new();
    for sid in 0x200u16..0x300 {
        let recorded = w.blue.teaches(sid, zone, &target_name);
        let from_file = here.iter().any(|t| t.spell == sid as u32);
        if !recorded && !from_file {
            continue;
        }
        let Some(name) = spell_name(w, sid) else { continue };
        let missing = !bit_on(&w.spells_known, sid);
        spells.push((sid, name, missing));
    }
    let borrowed: Vec<(u16, &str, bool)> = spells.iter().map(|(id, name, missing)| (*id, name.as_str(), *missing)).collect();
    notice_for(main, notice_on, &target_name, zone, &borrowed, &w.blue, here)
}

fn line_hash(line: &str) -> u64 {
    let mut h = 0u64;
    for b in line.bytes() {
        h = h.wrapping_mul(131).wrapping_add(b as u64);
    }
    h
}

struct NoticeSlot {
    target: u32,
    record: u64,
    data: u64,
    known: u64,
    zone: u16,
    name: u64,
    out: u64,
}

fn notice_cache() -> &'static std::sync::Mutex<Option<NoticeSlot>> {
    static CACHE: std::sync::Mutex<Option<NoticeSlot>> = std::sync::Mutex::new(None);
    &CACHE
}

pub fn notice_key(w: &World, notice_on: bool) -> u64 {
    let (main, _, _) = blu_side(w);
    if !main || !notice_on {
        return 0;
    }
    let target = w.target.unwrap_or(0);
    if target == 0 {
        return 0;
    }
    let record = w.blue.generation();
    let data = jobdata::stamp();
    let known = super::thor_lists::fold(&w.spells_known);
    let zone = w.pos_zone;
    let name = line_hash(&kind_key(&live_name(w, target)));
    if let Ok(guard) = notice_cache().lock()
        && let Some(slot) = guard.as_ref()
        && slot.target == target
        && slot.record == record
        && slot.data == data
        && slot.known == known
        && slot.zone == zone
        && slot.name == name
    {
        return slot.out;
    }
    let out = notice_line(w, notice_on).map(|line| line_hash(&line)).unwrap_or(0);
    if let Ok(mut guard) = notice_cache().lock() {
        *guard = Some(NoticeSlot { target, record, data, known, zone, name, out });
    }
    out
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
    pub level: u8,
    pub merits: u32,
    pub zone: u16,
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
    h = mix(h, w.target as u64);
    h = mix(h, w.level as u64);
    h = mix(h, w.merits as u64);
    mix(h, w.zone as u64)
}

pub fn wake_of(w: &World) -> Wake {
    let mut ext = Vec::with_capacity(0x9c * 2);
    for block in &w.ext_job {
        ext.extend_from_slice(block);
    }
    let (_, _, level) = blu_side(w);
    Wake {
        known: super::thor_lists::fold(&w.spells_known),
        ext: super::thor_lists::fold(&ext),
        skill: blue_skill(w) as u32,
        generation: w.blue.generation(),
        target: w.target.unwrap_or(0),
        level,
        merits: merit_points(w),
        zone: w.pos_zone,
    }
}

/// What a rebuild of the list depends on. The target is not one of them: the rows do not name it.
/// `ttf` is the face the header was measured with. Scrolling is not one of them.
pub fn list_stamp(wake: &Wake, data: u64, chip: u8, family: u8, size: [u32; 2], ttf: bool) -> u64 {
    let mut wake = *wake;
    wake.target = 0;
    let mut h = wake_hash(true, &wake);
    h = mix(h, data);
    h = mix(h, chip as u64);
    h = mix(h, family as u64);
    h = mix(h, size[0] as u64);
    h = mix(h, size[1] as u64);
    mix(h, u64::from(ttf))
}

/// What a rebuild of the list depends on. Scrolling is not one of them.
pub fn page_stamp(w: &World, chip: u8, family: u8, size: [u32; 2], ttf: bool) -> u64 {
    list_stamp(&wake_of(w), jobdata::stamp(), chip, family, size, ttf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(q: &Query) -> Page {
        build(q, &mut text_px)
    }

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
        book.see(520, 100, 4, "Sapling", 7);
        assert!(book.has_spell(520));
        assert!(!book.is_confirmed(520, 100, "Sapling"));
        let stamp = book.generation();
        book.see(520, 100, 4, "Sapling", 7);
        assert_eq!(book.generation(), stamp, "the same sight does not move the stamp");
        book.fell(100, "Sapling", t);
        book.learned(520, t + Duration::from_secs(2));
        assert!(book.is_confirmed(520, 100, "Sapling"));

        let mut late = Book::default();
        late.see(520, 100, 4, "Sapling", 7);
        late.fell(100, "Sapling", t);
        late.learned(520, t + Duration::from_secs(60));
        assert!(!late.is_confirmed(520, 100, "Sapling"), "a bit a minute later is not this kill");

        let mut first = Book::default();
        first.see(520, 100, 4, "Sapling", 7);
        first.learned(520, t);
        first.fell(100, "Sapling", t + Duration::from_secs(1));
        assert!(first.is_confirmed(520, 100, "Sapling"), "the bit can arrive before the defeat line");

        let mut none = Book::default();
        none.see(520, 100, 0, "Sapling", 7);
        none.learned(520, t);
        assert!(!none.is_confirmed(520, 100, "Sapling"), "a bit with no fall stays seen");
    }

    #[test]
    fn one_learn_confirms_the_nearest_fall_and_is_used_up() {
        let t = Instant::now();
        let mut book = Book::default();
        book.see(520, 100, 4, "Sapling", 7);
        book.see(520, 100, 4, "Hare", 8);
        book.fell(100, "Sapling", t);
        book.fell(100, "Hare", t + Duration::from_secs(5));
        book.learned(520, t + Duration::from_secs(6));
        assert!(book.is_confirmed(520, 100, "Hare"), "the nearer corpse");
        assert!(!book.is_confirmed(520, 100, "Sapling"), "the earlier corpse stays open");
    }

    #[test]
    fn a_name_match_ignores_case_and_underscores_and_never_prints_a_pool_id() {
        let mut book = Book::default();
        book.see(520, 100, 4, "Invented_Hare", 7);
        assert!(book.teaches(520, 100, "invented hare"));
        assert!(!book.teaches(520, 100, "50"));
        let data = jobdata::parse("V1\nBLUE\n520\t1\t10\t50\t100\t1\t5\tInvented_Hare\n").unwrap();
        let list = [(520u16, "Sprout Smack", true)];
        assert_eq!(
            notice_for(true, true, "Invented Hare", 100, &list, &Book::default(), data.blue_teachers(520)).as_deref(),
            Some("Teaches: Sprout Smack")
        );
        assert!(notice_for(true, true, "50", 100, &list, &Book::default(), data.blue_teachers(520)).is_none());
        assert!(skip_teacher(false, false, false, false, false, false));
        assert!(skip_teacher(true, true, false, false, false, false));
        assert!(skip_teacher(true, false, true, false, false, false));
        assert!(skip_teacher(true, false, false, true, false, false));
        assert!(skip_teacher(true, false, false, false, true, false));
        assert!(skip_teacher(true, false, false, false, false, true));
        assert!(!skip_teacher(true, false, false, false, false, false));
        assert!(skill_ok(&[], 300));
        assert!(skill_ok(&[300], 300));
        assert!(!skill_ok(&[301], 300));
    }

    #[test]
    fn filters_counts_and_the_learn_rule() {
        let book_rule = rule();
        let rule = book_rule.blue_learn_rule().unwrap();
        assert_eq!(short_by(rule, 10, 9), Some(12), "cap 50 minus the window 29 is 21, and 9 is 12 short");
        assert_eq!(short_by(rule, 10, 21), Some(0));
        let mut seen = Book::default();
        seen.see(520, 100, 3, "Sapling", 7);
        let spells = vec![
            spell(547, "Cocoon", 8, 5, "Vermin", 1, true, true),
            spell(519, "Foot Kick", 1, 9, "Beast", 2, true, false),
            spell(520, "Sprout Smack", 10, 10, "Plantoid", 3, false, false),
        ];
        let data = jobdata::parse(
            "V1\nBLUE\n520\t1\t10\t50\t100\t1\t5\tSapling\n520\t9\t10\t50\t101\t6\t8\n",
        )
        .unwrap();
        let zone: &dyn Fn(u16) -> String = &zone_of;
        fn page_of<'a>(
            spells: &'a [SpellFact],
            book: &'a Book,
            data: Option<&'a jobdata::Book>,
            zone: &'a dyn Fn(u16) -> String,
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
                rule,
                book,
                data: if has_file { data } else { None },
                zone_name: zone,
                here: 100,
                chip,
                family: 0,
                header_w: 1600.0,
                compact: false,
            }
        }
        let all = built(&page_of(&spells, &seen, Some(&data), zone, CHIP_ALL, false, None, 40));
        assert_eq!(all.rows.len(), 3);
        assert!(all.header.contains("Learned 2/3"));
        assert!(all.header.contains("Set 1/6 slots, 1/10 points"));
        assert!(all.header.contains("Skill 40"));
        assert!(all.header.contains(LEVELS_ONLY));
        assert_eq!(built(&page_of(&spells, &seen, Some(&data), zone, CHIP_MISSING, false, None, 40)).rows.len(), 1);
        assert_eq!(built(&page_of(&spells, &seen, Some(&data), zone, CHIP_SET, false, None, 40)).rows.len(), 1);
        assert_eq!(built(&page_of(&spells, &seen, Some(&data), zone, CHIP_SEEN, false, None, 40)).rows.len(), 1);
        let missing = built(&page_of(&spells, &seen, Some(&data), zone, CHIP_MISSING, false, None, 40));
        assert_eq!(missing.rows[0].advice, "needs BLU 10");
        let at_level = {
            let mut low = spells.clone();
            low[2].level = 4;
            built(&page_of(&low, &seen, Some(&data), zone, CHIP_MISSING, false, None, 40))
        };
        assert!(at_level.rows[0].advice.contains("Sapling"));
        assert!(!at_level.rows[0].advice.contains("from data"));
        let with = built(&page_of(&spells, &seen, Some(&data), zone, CHIP_MISSING, true, Some(rule), 9));
        assert!(!with.header.contains(LEVELS_ONLY));
        assert_eq!(with.rows[0].advice, "short 12 skill");
        assert!(with.rows[0].card.iter().any(|l| l.contains("Sapling") && !l.contains("from data")));
        assert!(with.rows[0].card.iter().any(|l| l.contains("(from data)")));
        assert!(with.rows[0].card.iter().any(|l| l.contains("Family 10")));
        assert!(with.rows[0].card.iter().all(|l| !l.split_whitespace().any(|w| w == "50")));
        let ready = built(&page_of(&spells, &seen, Some(&data), zone, CHIP_MISSING, true, Some(rule), 21));
        assert!(ready.rows[0].advice.contains("Sapling, West Ronfaure"));
        assert!(!ready.rows[0].advice.contains("from data"), "an observed teacher is preferred");
        let bare = jobdata::parse("V1\nBLUE\n520\t1\t10\t50\t100\t1\t5\tSapling\n").unwrap();
        let levels = built(&page_of(&spells, &seen, Some(&bare), zone, CHIP_ALL, true, bare.blue_learn_rule(), 40));
        assert!(levels.header.contains(LEVELS_ONLY), "a file with no RULE is levels only");
    }

    #[test]
    fn a_sub_blue_mage_has_no_teaching_advice_and_the_target_line_follows_the_main_job() {
        let mut seen = Book::default();
        seen.see(520, 100, 3, "Sapling", 7);
        let spells = vec![spell(520, "Sprout Smack", 4, 10, "Plantoid", 2, false, false)];
        let zone = zone_of;
        let page = built(&Query {
            spells: &spells,
            main: false,
            sub: true,
            blu_level: 20,
            skill: 40,
            slots: 8,
            point_cap: 15,
            rule: None,
            book: &seen,
            data: None,
            zone_name: &zone,
            here: 100,
            chip: CHIP_ALL,
            family: 0,
            header_w: 900.0,
            compact: false,
        });
        assert!(page.rows[0].advice.is_empty());
        assert!(page.rows[0].card.iter().all(|l| !l.contains("Sapling") && !l.contains("not seen yet")));
        assert!(page.rows[0].card.iter().any(|l| l.contains("set points")));
        let list = [(520u16, "Sprout Smack", true)];
        assert_eq!(
            notice_for(true, true, "Sapling", 100, &list, &seen, &[]).as_deref(),
            Some("Teaches: Sprout Smack")
        );
        assert!(notice_for(false, true, "Sapling", 100, &list, &seen, &[]).is_none(), "sub");
        assert!(notice_for(true, false, "Sapling", 100, &list, &seen, &[]).is_none(), "the notice setting");
        let known = [(520u16, "Sprout Smack", false)];
        assert!(notice_for(true, true, "Sapling", 100, &known, &seen, &[]).is_none(), "already learned");
        assert!(notice_for(true, true, "Hare", 100, &list, &seen, &[]).is_none(), "another monster");
        let file = jobdata::parse("V1\nBLUE\n520\t1\t10\t50\t100\t1\t5\tSapling\n").unwrap();
        assert_eq!(
            notice_for(true, true, "Sapling", 100, &list, &Book::default(), file.blue_teachers(520)).as_deref(),
            Some("Teaches: Sprout Smack")
        );
        assert!(
            notice_for(true, true, "50", 100, &list, &Book::default(), file.blue_teachers(520)).is_none(),
            "a pool number is not the teacher"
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
        book.see(520, 100, 4, "Sapling", 7);
        book.fell(100, "Sapling", t);
        book.learned(520, t + Duration::from_secs(1));
        assert!(book.dirty);
        flush(&mut book, &path, t, false);
        assert!(!book.dirty);
        book.see(547, 101, 2, "Hare", 8);
        assert!(book.dirty);
        flush(&mut book, &path, t, false);
        assert!(book.dirty, "a second write in the same second waits");
        flush(&mut book, &path, t, true);
        assert!(!book.dirty);
        let loaded = load_at(&path);
        assert!(!loaded.bad);
        assert!(loaded.is_confirmed(520, 100, "Sapling"));
        assert!(loaded.has_spell(547));
        let stored = std::fs::read_to_string(&path).unwrap();
        assert!(stored.contains("Sapling"), "the file keeps the kind name");
        assert!(stored.contains('\n') && stored.lines().any(|l| l.starts_with("K\t")));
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
        let wake = Wake { known: 1, ext: 2, skill: 187, generation: 3, target: 9, level: 40, merits: 2, zone: 100 };
        assert_eq!(wake_hash(true, &wake), wake_hash(true, &wake));
        assert_eq!(wake_hash(false, &wake), 0);
        let mut moved = wake;
        moved.skill = 188;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
        assert_eq!(wake_hash(false, &moved), 0, "another tab does not repaint on the skill");
        moved.skill = 187;
        moved.known = 4;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved));
        moved.known = 1;
        moved.level = 41;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved), "a level-up restamps");
        moved.level = 40;
        moved.merits = 3;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved), "a merit restamps");
        moved.merits = 2;
        moved.zone = 101;
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &moved), "a zone change restamps");
        let listed = list_stamp(&wake, 5, 1, 0, [800, 480], false);
        let retarget = Wake { target: 99, ..wake };
        assert_eq!(list_stamp(&retarget, 5, 1, 0, [800, 480], false), listed, "the list ignores the target");
        assert_ne!(wake_hash(true, &wake), wake_hash(true, &retarget), "the frame still follows the target");
        assert_ne!(list_stamp(&wake, 5, 1, 0, [800, 480], true), listed, "the face is part of the list stamp");
        let body = [0.0, 0.0, phone.size[0] as f32, phone.size[1] as f32];
        let phone_rows = layout(body, phone.target, phone.gap, phone.size, 40, 0.0, phone.target);
        let row_h = row_height(phone.size, phone.target, phone.gap);
        let full = phone_rows.rows.iter().filter(|r| r.rect[3] + 0.5 >= row_h).count();
        assert!(full >= 2, "800x480 keeps two spell rows, list {} row {}", phone_rows.list[3], row_h);
        assert!((phone_rows.header[3] - 16.0).abs() < 0.5, "the short header is one text line");
        assert_eq!(phone_rows.chips[0][1], phone_rows.chips[4][1], "chips share one row");
    }

    #[test]
    fn headers_fit_the_three_panel_widths_and_a_missing_cap_uses_levels() {
        for width in [386.0_f32, 278.0, 310.0, 900.0] {
            let mut measure = text_px;
            let lines = header_lines(2, 3, 1, 6, 1, 10, 40, true, width, false, false, &mut measure);
            assert!(!lines.is_empty());
            for line in &lines {
                assert!(text_px(line) <= width + 0.5, "{line:?} is wider than {width}");
            }
        }
        let huge = jobdata::parse("V1\nRULE\n-2147483648\t1\nCAP\n10\t1\n").unwrap();
        let rule = huge.blue_learn_rule().unwrap();
        assert_eq!(short_by(rule, 10, 0), None, "an overflowing window is unknown");
        assert_eq!(short_by(rule, 2, 0), None, "a missing cap row is unknown");
        let spells = vec![spell(520, "Sprout Smack", 12, 10, "Plantoid", 3, false, false)];
        let zone = zone_of;
        let page = built(&Query {
            spells: &spells,
            main: true,
            sub: false,
            blu_level: 8,
            skill: 0,
            slots: 6,
            point_cap: 10,
            rule: Some(rule),
            book: &Book::default(),
            data: None,
            zone_name: &zone,
            here: 100,
            chip: CHIP_ALL,
            family: 0,
            header_w: 900.0,
            compact: false,
        });
        assert_eq!(page.rows[0].advice, "needs BLU 12");
        let old = jobdata::parse("V1\nBLUE\n520\t1\t10\t50\t100\t1\t5\n").unwrap();
        assert!(old.blue_nameless());
        let mut wide = text_px;
        let ask = built(&Query {
            spells: &spells,
            main: true,
            sub: false,
            blu_level: 8,
            skill: 0,
            slots: 6,
            point_cap: 10,
            rule: None,
            book: &Book::default(),
            data: Some(&old),
            zone_name: &zone,
            here: 100,
            chip: CHIP_ALL,
            family: 0,
            header_w: 900.0,
            compact: false,
        });
        assert!(ask.header.contains(REBUILD), "{}", ask.header);
        let short = header_lines(2, 3, 1, 6, 1, 10, 40, true, 278.0, true, true, &mut wide);
        assert_eq!(short.len(), 1);
        assert!(short[0].contains(REBUILD_SHORT), "{short:?}");
        assert!(!short[0].contains("job-data.txt"), "a short panel uses the short ask");
        assert!(wide(short[0].as_str()) <= 278.5, "{short:?}");
        let mut dat = |s: &str| text_px(s) * 3.0;
        let retail = header_lines(2, 3, 1, 6, 1, 10, 40, false, 386.0, false, false, &mut dat);
        let inter = header_lines(2, 3, 1, 6, 1, 10, 40, false, 386.0, false, false, &mut wide);
        assert_ne!(retail, inter, "a wider face picks a different header");
    }

    #[test]
    fn a_failed_save_waits_a_second_and_old_rows_migrate_by_name() {
        let dir = temp_dir("save");
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("not-a-dir");
        std::fs::write(&blocker, b"x").unwrap();
        let bad = blocker.join("row.txt");
        let mut book = Book::default();
        let t = Instant::now();
        book.see(520, 100, 4, "Sapling", 7);
        flush(&mut book, &bad, t, false);
        assert!(book.dirty, "the failed write stays dirty");
        let good = dir.join("ok.txt");
        flush(&mut book, &good, t, false);
        assert!(!good.exists(), "the same second does not try again");
        flush(&mut book, &good, t + Duration::from_secs(1), false);
        assert!(good.is_file());
        assert!(!book.dirty);

        let old = parse("V1\nT\t520\t7\t100\t1\t4\t0\nK\t520\t100\t1\t4\t0\tSapling\nK\t520\t100\t2\t6\t0\tsapling\nK\t547\t100\t9\t1\t0\tHare\n");
        assert_eq!(old.rows_of(520).len(), 1, "a duplicate kind is dropped");
        assert_eq!(old.rows_of(520)[0].lo, 1);
        assert_eq!(old.rows_of(547).len(), 0);
        assert_eq!(old.legacy.len(), 1);
        let mut moved = old;
        let before = moved.generation();
        moved.see(520, 100, 4, "Sapling", 7);
        assert!(moved.generation() > before, "naming a legacy row moves the stamp");
        assert!(moved.teaches(520, 100, "Sapling"));
        assert!(moved.legacy.is_empty());
        let step = card_step(35.0);
        let long = "North ".repeat(30);
        let wrapped = wrap_lines(&[String::from("short"), long], 48.0, &mut text_px);
        assert!(wrapped.len() > 2);
        let rows = plate_rows(wrapped.len(), step);
        assert!(16.0 * rows as f32 + 0.01 >= step * wrapped.len() as f32);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_blank_name_uses_the_server_id_and_card_text_starts_under_the_x() {
        let mut names = HashMap::new();
        names.insert(0x0100, "Static".into());
        // 0x1100 and 0x0100 share the low 10 bits. The old scan would have returned Static.
        assert_eq!(name_or_listed("", 0x1100, &names), "");
        assert_eq!(name_or_listed("", 0x0100, &names), "Static");
        assert_eq!(name_or_listed("Live", 0x0100, &names), "Live");
        let body = [0.0, 0.0, 400.0, 320.0];
        let target = 36.0;
        let lines = 3usize;
        let step = card_step(target);
        let rows = plate_rows(lines, step).saturating_add(1);
        let plate = crate::client::thor_bestiary::card_plate(body, target, rows);
        let close = crate::client::thor_logic::help_close(plate, target);
        let top = card_text_top(plate, close);
        assert!(top + 0.01 >= close[1] + close[3], "text starts under the X");
        let last = top + step * lines as f32;
        assert!(last <= plate[1] + plate[3] - 4.0, "the last line stays inside the plate, last {last} plate {}", plate[1] + plate[3]);
    }
}
