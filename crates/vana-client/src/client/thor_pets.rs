//! The Pets tab. Everything it shows is already in memory: the pet, its commands, the job's timers
//! and the automaton block. Opening the page sends nothing. A tap runs one command, and only when
//! Companion settings allow it.
//!
//! The snapshot tests build a [`Facts`] value. [`facts_of`] is the reader the page uses. `World` has
//! no test constructor, so the reader is type-checked by compiling and the cases run on `Facts`.

use super::World;
use super::thor_cross::{self, action_line};
use super::thor_logic;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// SMN, BST, PUP. Main or sub.
pub fn pet_job(main: u8, sub: u8) -> bool {
    matches!(main, 15 | 9 | 18) || matches!(sub, 15 | 9 | 18)
}

pub fn blue_job(main: u8, sub: u8) -> bool {
    main == 16 || sub == 16
}

/// Fishing has no job gate. The tab stays hidden until that page is drawn.
pub fn fishing_applies() -> bool {
    true
}

pub fn is_bst(main: u8, sub: u8) -> bool {
    main == 9 || sub == 9
}

pub fn is_pup(main: u8, sub: u8) -> bool {
    main == 18 || sub == 18
}

/// Ammo slot (bit 3) and jobs equal to Beastmaster only. A jug shared with another job is left out.
pub fn is_bst_ammo(slots: u16, jobs: u32) -> bool {
    slots & (1 << 3) != 0 && jobs == (1 << 9)
}

/// 0 commands, 1 job. Anything else is commands.
pub fn chip_id(v: u8) -> u8 {
    if v == 1 { 1 } else { 0 }
}

const ELEMENTS: [&str; 8] = ["Fire", "Ice", "Wind", "Earth", "Thunder", "Water", "Light", "Dark"];
/// Water is `Wa` so it is not the same letter as Wind.
const LETTERS: [&str; 8] = ["F", "I", "W", "E", "T", "Wa", "L", "D"];
const SKILLS: [&str; 3] = ["Melee", "Ranged", "Magic"];
const STATS: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
const SP_NAMES: [&str; 3] = ["Astral Flow", "Familiar", "Overdrive"];

/// How the short and tall panels split the two lists. Layout units, not the pixel aspect: 800×480 and
/// 1920×1080 are both wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageMode {
    /// One line of header, then Commands | Job.
    Chips,
    /// Header, then commands, then the job list, in one column.
    Column,
    /// Header, then the two lists side by side.
    Split,
}

pub fn page_mode(size: [u32; 2]) -> PageMode {
    let (w, h) = (size[0] as f32, size[1] as f32);
    if h > w + 1.0 {
        return PageMode::Column;
    }
    let short = h <= 220.0;
    let square = (h - w).abs() <= w * 0.08 && w <= 360.0;
    if short || square { PageMode::Chips } else { PageMode::Split }
}

/// Seconds as `m:ss`. A fraction still on the clock is the next whole second.
pub fn clock(secs: i32) -> String {
    let s = secs.max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

/// `charges(40, 3, 90, (0, 0))` is one filled dot and `next 0:10`. No rule (a sub BST: the charge
/// function tests the sub job against Scholar) is the word alone.
pub fn ready_text(left: i32, n: i32, full: i32, calc: (u8, i16)) -> String {
    let Some((next, have, _)) = super::timers::charges(left.max(0), n, full, calc) else {
        return "Ready".into();
    };
    let slots = n.max(0) as usize;
    let have = have.clamp(0, slots as i32) as usize;
    let mut dots = String::new();
    for i in 0..slots {
        dots.push(if i < have { '●' } else { '○' });
    }
    if have < slots && next > 0 { format!("Ready {dots} next {}", clock(next)) } else { format!("Ready {dots}") }
}

/// A tap runs the row when the setting is on, the row is usable, and a two-hour (timer 0) was held.
/// Timer 900 is "no recast", not a two-hour, so a tap runs it.
pub fn tap_runs(tap_on: bool, held: bool, dim: bool, timer: u16) -> bool {
    tap_on && !dim && (timer != 0 || held)
}

/// One ability the page can show. `kind` is the ability record's kind.
#[derive(Clone, Debug)]
pub struct Cmd {
    pub name: String,
    pub kind: u8,
    pub sub: u8,
    /// The ability record's cost. Blood pacts show [`Self::mp`], which is this after the effect math.
    #[allow(dead_code)]
    pub cost: u16,
    pub timer: u16,
    pub targets: u16,
    pub mp: u16,
    pub recast: f32,
    pub dim: bool,
}

/// Folders (kind 2 with a sub-list) go on the job side. Kind 6, 10 and 0x12 are the pacts and Ready
/// moves, and every one of them stays a command. A folder whose own timer is "none" (900) borrows
/// the first move's timer, so Blood Pact: Rage shows that recast without hiding the move.
pub fn classify(rows: &[Cmd]) -> (Vec<Cmd>, Vec<Cmd>) {
    let mut commands = Vec::new();
    let mut timers = Vec::new();
    for c in rows {
        if c.kind == 2 && c.sub != 0 {
            timers.push(c.clone());
            continue;
        }
        commands.push(c.clone());
    }
    for t in &mut timers {
        if t.timer != 900 {
            continue;
        }
        if let Some(child) = commands.iter().find(|c| c.kind == t.sub && c.timer != 900) {
            t.timer = child.timer;
            t.recast = child.recast;
        }
    }
    (commands, timers)
}

/// Whether a Ready row is dim, and the recast it shows. `rule` is [`super::timers::charge_rule`]
/// (`None` when stats have not arrived). A sub BST gets `Some((0, _))`: no charges to count, so the
/// row stays undimmed and the server answers. With charges, the move is usable while `have` covers
/// its cost (a cost of 0 still needs one charge). The clock is the time to the next charge, not
/// the time until every charge is stored.
pub fn ready_row(rule: Option<(i32, i32)>, left: i32, cost: u16, calc: (u8, i16)) -> (bool, f32) {
    let Some((n, full)) = rule else {
        return (false, 0.0);
    };
    let Some((next, have, _)) = super::timers::charges(left.max(0), n, full, calc) else {
        return (false, 0.0);
    };
    let need = (cost as i32).max(1);
    if have >= need { (false, 0.0) } else { (true, next.max(0) as f32) }
}

#[derive(Clone, Debug)]
pub struct Status {
    pub id: u16,
    pub name: String,
    pub rem: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Food {
    pub name: String,
    pub count: u32,
    pub equipped: bool,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub element: u8,
    pub desc: String,
}

#[derive(Clone, Debug)]
pub struct Auto {
    pub name: String,
    pub hp: (u16, u16),
    pub mp: (u16, u16),
    pub skills: [(u16, u16); 3],
    pub stats: [(u16, i16); 7],
    pub head: String,
    pub frame: String,
    pub attachments: usize,
    pub used: [i32; 8],
    pub cap: [i32; 8],
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug)]
pub struct Ready {
    pub left: i32,
    pub n: i32,
    pub full: i32,
    pub calc: (u8, i16),
}

/// What the page is drawn from. Tests fill this. The live page fills it from the world.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub main: u8,
    pub sub: u8,
    pub pet_out: bool,
    pub pet_name: String,
    pub sync: bool,
    pub hpp: u8,
    pub mpp: u8,
    pub tp: u16,
    pub target_name: String,
    pub yalms: Option<u32>,
    pub commands: Vec<Cmd>,
    pub timers: Vec<Cmd>,
    pub sp: Option<Cmd>,
    pub statuses: Vec<Status>,
    /// Maneuvers in the order the status list has them. Element 0 is Fire.
    pub maneuvers: Vec<u8>,
    pub ready: Option<Ready>,
    pub auto: Option<Auto>,
    pub food: Vec<Food>,
    /// Attachment modifier totals from `job-data.txt`. Empty when that file is absent.
    pub totals: Vec<String>,
}

/// What a Pets row does. `None` is the existing pet command (or a line that only displays).
/// Loadout rows never put text in `command`, so painting the list does not send a packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    Save,
    Apply(u8),
    Pick(u8),
    Rename,
    Delete,
    Cancel,
    AskYes,
    AskNo,
    Shift,
    Type(char),
    TypeBack,
    TypeOk,
    DraftCancel,
}

/// One painted row. An empty `command` is not sent. `hold` is a two-hour: a tap is not enough.
/// `red` is a saved part this character does not own.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub command: String,
    pub hold: bool,
    pub dim: bool,
    pub timer: u16,
    pub act: Act,
    pub red: bool,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub header: String,
    pub detail: String,
    pub hpp: Option<u8>,
    pub mpp: Option<u8>,
    pub tp: Option<u16>,
    pub commands: Vec<Line>,
    pub job: Vec<Line>,
}

impl Page {
    pub fn empty() -> Self {
        Self {
            header: "No pet out".into(),
            detail: String::new(),
            hpp: None,
            mpp: None,
            tp: None,
            commands: Vec::new(),
            job: Vec::new(),
        }
    }
}

fn quiet(text: String) -> Line {
    Line { text, command: String::new(), hold: false, dim: true, timer: 900, act: Act::None, red: false }
}

fn left_text(recast: f32, timer: u16) -> String {
    if timer == 900 || recast <= 0.0 { "ready".into() } else { clock(recast.ceil() as i32) }
}

fn cmd_line(c: &Cmd) -> Line {
    let mut text = c.name.clone();
    if super::magic::ability_kind(c.kind) == 6 {
        text.push_str(&format!("  {} MP", c.mp));
    }
    text.push_str("  ");
    text.push_str(&left_text(c.recast, c.timer));
    let verb = if c.kind == 1 { "ja" } else { "pet" };
    Line {
        text,
        command: action_line(verb, &c.name, thor_cross::aim(c.targets)),
        hold: c.timer == 0,
        dim: c.dim,
        timer: c.timer,
        act: Act::None,
        red: false,
    }
}

fn sp_line(sp: &Cmd, statuses: &[Status]) -> Line {
    let up = statuses.iter().find(|s| s.name == sp.name);
    let (text, dim) = if let Some(s) = up {
        let text = match s.rem {
            Some(r) => format!("{}  {}", sp.name, clock(r as i32)),
            None => format!("{}  up", sp.name),
        };
        (text, true)
    } else {
        (format!("{}  {}", sp.name, left_text(sp.recast, sp.timer)), sp.dim || sp.recast > 0.0)
    };
    Line {
        text,
        command: action_line("ja", &sp.name, thor_cross::aim(sp.targets)),
        hold: true,
        dim,
        timer: 0,
        act: Act::None,
        red: false,
    }
}

fn stat_text(base: u16, bonus: i16) -> String {
    if bonus > 0 {
        format!("{base} +{bonus}")
    } else if bonus < 0 {
        format!("{base} {bonus}")
    } else {
        base.to_string()
    }
}

/// The two lists and the header. Commands are dropped while no pet is out. The job list stays.
pub fn page_from(f: &Facts) -> Page {
    let (header, hpp, mpp, tp) = if !f.pet_out {
        ("No pet out".into(), None, None, None)
    } else if f.sync {
        (format!("{}  HP {}%  MP {}%  TP {}", f.pet_name, f.hpp, f.mpp, f.tp), Some(f.hpp), Some(f.mpp), Some(f.tp))
    } else {
        (format!("{}  HP {}%", f.pet_name, f.hpp), Some(f.hpp), None, None)
    };
    let mut detail = Vec::new();
    if f.pet_out && !f.target_name.is_empty() {
        detail.push(format!("Attacking {}", f.target_name));
    }
    if f.pet_out
        && let Some(y) = f.yalms
    {
        detail.push(format!("{y} y from you"));
    }
    let mut commands = Vec::new();
    if f.pet_out {
        commands.extend(f.commands.iter().map(cmd_line));
    }
    let mut job = Vec::new();
    if let Some(sp) = &f.sp {
        job.push(sp_line(sp, &f.statuses));
    }
    for t in &f.timers {
        // Ready's job row is the charge line below. The folder would only repeat that clock.
        if t.sub == 0x12 {
            continue;
        }
        job.push(quiet(format!("{}  {}", t.name, left_text(t.recast, t.timer))));
    }
    if is_bst(f.main, f.sub) {
        let text = match &f.ready {
            Some(r) => ready_text(r.left, r.n, r.full, r.calc),
            None => "Ready".into(),
        };
        job.push(quiet(text));
    }
    for name in ["Avatar's Favor", "Overload"] {
        if let Some(s) = f.statuses.iter().find(|s| s.name == name) {
            let text = match s.rem {
                Some(r) => format!("{name}  {}", clock(r as i32)),
                None => format!("{name}  up"),
            };
            job.push(quiet(text));
        }
    }
    if !f.maneuvers.is_empty() {
        let marks: Vec<&str> = f.maneuvers.iter().filter_map(|&e| LETTERS.get(e as usize).copied()).collect();
        if !marks.is_empty() {
            job.push(quiet(marks.join(" ")));
        }
    }
    for food in &f.food {
        let equipped = if food.equipped { " (equipped)" } else { "" };
        job.push(quiet(format!("{} x{}{equipped}", food.name, food.count)));
    }
    if let Some(auto) = &f.auto {
        if !auto.name.is_empty() {
            job.push(quiet(auto.name.clone()));
        }
        job.push(quiet(format!("HP {}/{}  MP {}/{}", auto.hp.0, auto.hp.1, auto.mp.0, auto.mp.1)));
        for (i, (cur, max)) in auto.skills.iter().copied().enumerate() {
            job.push(quiet(format!("{} {cur}/{max}", SKILLS[i])));
        }
        for (i, (base, bonus)) in auto.stats.iter().copied().enumerate() {
            job.push(quiet(format!("{} {}", STATS[i], stat_text(base, bonus))));
        }
        let head = if auto.head.is_empty() { "head" } else { auto.head.as_str() };
        let frame = if auto.frame.is_empty() { "frame" } else { auto.frame.as_str() };
        job.push(quiet(format!("{head}, {frame}, {} attachments", auto.attachments)));
        for line in &f.totals {
            job.push(quiet(line.clone()));
        }
        for e in 0..8usize {
            let parts: Vec<&str> =
                auto.parts.iter().filter(|p| p.element as usize == e).map(|p| p.desc.as_str()).collect();
            let n = f.maneuvers.iter().filter(|&&m| m as usize == e).count();
            if parts.is_empty() && auto.used[e] == 0 && auto.cap[e] == 0 && n == 0 {
                continue;
            }
            job.push(quiet(format!("{} {}/{}  maneuvers {n}", ELEMENTS[e], auto.used[e], auto.cap[e])));
            for desc in parts {
                job.push(quiet(one_line(desc)));
            }
        }
    }
    Page { header, detail: detail.join("   "), hpp, mpp, tp, commands, job }
}

/// Maneuver elements in status order. A title of "{Element} Maneuver" wins. An empty title counts
/// only when the id is 300 + element (the job-gauges mod's ids). A different title on that id does not.
pub fn maneuver_order(statuses: &[Status]) -> Vec<u8> {
    let mut out = Vec::new();
    for s in statuses {
        let by_name = ELEMENTS.iter().position(|e| s.name == format!("{e} Maneuver"));
        let elem = match by_name {
            Some(e) => e,
            None if s.name.is_empty() && (300..=307).contains(&s.id) => (s.id - 300) as usize,
            _ => continue,
        };
        out.push(elem as u8);
    }
    out
}

fn cmd_of(w: &World, index: u16, a: &crate::dat::actions::Ability) -> Cmd {
    let mut recast = super::magic::ability_recast(w, a.timer);
    let mut dim = super::magic::ability_check(w, index).is_some();
    if a.kind == 0x12 {
        let rule = super::timers::charge_rule(w, a.kind);
        let calc = w.ability_calc.get(&a.timer).copied().unwrap_or((0, 0));
        let (short, show) = ready_row(rule, recast.ceil() as i32, a.cost, calc);
        dim |= short;
        recast = show;
    } else if a.timer != 900 && recast > 0.0 {
        dim = true;
    }
    Cmd {
        name: super::magic::ability_name(w, index),
        kind: a.kind,
        sub: a.sub,
        cost: a.cost,
        timer: a.timer,
        targets: a.targets,
        mp: super::magic::ability_mp(w, a.cost),
        recast,
        dim,
    }
}

/// One line. Attachment help is stored with newlines; a row is one line tall.
fn one_line(desc: &str) -> String {
    desc.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bags the player can use in the field. Mog Safe, Storage and the Locker are not among them,
/// and neither is the recycle bin or the temporary bag.
fn food_bag(container: u8) -> bool {
    matches!(container, 0 | 5 | 6 | 7 | 8 | 10..=16)
}

/// The live page. Safe to call with no pet, no actions table, and no item names.
pub fn snapshot(w: &World) -> Page {
    page_from(&facts_of(w))
}

pub fn facts_of(w: &World) -> Facts {
    let (main, sub) = w.stats.as_ref().map(|s| (s.main.0, s.sub.0)).unwrap_or((0, 0));
    let mut f = Facts { main, sub, ..Facts::default() };
    if w.my_pet != 0
        && let Some((_, e)) = w.entity_at(w.my_pet)
    {
        f.pet_out = true;
        f.pet_name = super::monstrosity::name(e).to_string();
        f.hpp = e.hpp;
        let y = super::thor_map::yalms((w.pos.x, w.pos.z), (e.pos.x, e.pos.z));
        if y.is_finite() {
            f.yalms = Some(y.round().max(0.0) as u32);
        }
    } else if w.my_pet != 0 {
        f.pet_out = true;
        f.pet_name = "Pet".into();
    }
    if let Some(p) = w.pet_sync.filter(|p| p.index == w.my_pet && w.my_pet != 0) {
        f.sync = true;
        f.hpp = p.hpp;
        f.mpp = p.mpp;
        f.tp = p.tp;
        if p.target != 0
            && let Some(e) = w.entities.get(&p.target)
        {
            let name = super::monstrosity::name(e);
            if !name.is_empty() {
                f.target_name = name.to_string();
            }
        }
    }
    if let Some(acts) = w.actions.as_ref() {
        let mut raw = Vec::new();
        for ty in [2u16, 6, 10, 0x12] {
            for i in super::magic::ability_rows(w, ty) {
                if let Some(a) = acts.abilities.get(i as usize) {
                    raw.push(cmd_of(w, i, a));
                }
            }
        }
        (f.commands, f.timers) = classify(&raw);
        let prefer = match main {
            15 => Some("Astral Flow"),
            9 => Some("Familiar"),
            18 => Some("Overdrive"),
            _ => match sub {
                15 => Some("Astral Flow"),
                9 => Some("Familiar"),
                18 => Some("Overdrive"),
                _ => None,
            },
        };
        let mut sp = None;
        for i in super::magic::ability_rows(w, 1) {
            let Some(a) = acts.abilities.get(i as usize) else { continue };
            if a.timer != 0 {
                continue;
            }
            let c = cmd_of(w, i, a);
            let named = prefer.is_some_and(|n| c.name == n) || SP_NAMES.contains(&c.name.as_str());
            if sp.is_none() || named {
                sp = Some(c);
                if named {
                    break;
                }
            }
        }
        f.sp = sp;
    }
    let now = (super::vana_now(w) as u32).wrapping_mul(60);
    for i in 0..32 {
        let id = w.buffs[i];
        if id == 0 || id == 0xffff {
            continue;
        }
        let end = w.buff_timers.as_ref().filter(|t| t.0[i] == id).map_or(0x7fff_ffff, |t| t.1[i]);
        let name = w.battle.as_ref().map(|b| b.status_title(id)).unwrap_or_default();
        let rem = (end != 0x7fff_ffff).then(|| {
            let secs = (end.wrapping_sub(now).wrapping_add(59) as i32) / 60;
            secs.max(0) as u32
        });
        f.statuses.push(Status { id, name, rem });
    }
    f.maneuvers = maneuver_order(&f.statuses);
    if is_bst(main, sub) {
        if let Some((n, full)) = super::timers::charge_rule(w, 0x12) {
            let row =
                w.actions.as_ref().and_then(|acts| acts.abilities.iter().find(|a| a.kind == 0x12 && a.timer != 900));
            let left = row.map(|a| super::magic::ability_recast(w, a.timer).ceil() as i32).unwrap_or(0);
            let calc = row.and_then(|a| w.ability_calc.get(&a.timer).copied()).unwrap_or((0, 0));
            f.ready = Some(Ready { left, n, full, calc });
        }
    }
    if is_bst(main, sub)
        && let Some(info) = w.item_info.as_ref()
    {
        let equipped = w.inv.equip[3].and_then(|key| w.inv.slots.get(&key).map(|s| s.0));
        let mut counts: Vec<(u16, String, u32, bool)> = Vec::new();
        for (&(container, _), &(id, n)) in &w.inv.slots {
            if !food_bag(container) {
                continue;
            }
            let Some(it) = info.item(id) else { continue };
            if !is_bst_ammo(it.slots, it.jobs) {
                continue;
            }
            if let Some(row) = counts.iter_mut().find(|r| r.0 == id) {
                row.2 += n;
                row.3 |= equipped == Some(id);
            } else {
                counts.push((id, it.name.clone(), n, equipped == Some(id)));
            }
        }
        f.food = counts.into_iter().map(|(_, name, count, equipped)| Food { name, count, equipped }).collect();
    }
    if is_pup(main, sub)
        && let Some(side) = super::pupset::side(w)
        && let Some(b) = super::pupset::status_block(w)
        && let Some(v) = super::pupset::read_auto(b)
    {
        let (used, cap) = super::pupset::capacity(w, side);
        let mut head = String::new();
        let mut frame = String::new();
        let mut attachments = 0usize;
        let mut parts = Vec::new();
        let mut fitted = Vec::new();
        for i in 0..14 {
            let Some(id) = super::pupset::slot_item(i, super::pupset::slot(w, side, i)) else { continue };
            if i >= 2 {
                attachments += 1;
                fitted.push(id as u32);
            }
            let name = super::pupset::item_name(w, id);
            if i == 0 {
                head = name;
            } else if i == 1 {
                frame = name;
            } else if let Some((kind, _)) = super::pupset::rec(w, id)
                && (2..10).contains(&kind)
            {
                let desc = super::pupset::help_text(w, id).map(|(_, _, d)| one_line(&d)).unwrap_or_default();
                if !desc.is_empty() {
                    parts.push(Part { element: (kind - 2) as u8, desc });
                }
            }
        }
        f.auto = Some(Auto {
            name: v.name,
            hp: v.hp,
            mp: v.mp,
            skills: v.skills,
            stats: v.stats,
            head,
            frame,
            attachments,
            used,
            cap,
            parts,
        });
        // The file is optional. With it, one block sums the equipped attachments. Without it the page is unchanged.
        let overdrive = f.statuses.iter().any(|s| s.name == "Overdrive");
        if let Some(book) = super::jobdata::book() {
            f.totals = super::jobdata::attachment_totals(
                book.as_ref(),
                &fitted,
                &f.maneuvers,
                overdrive,
                v.hp.1 as i32,
                v.mp.1 as i32,
            );
        }
    }
    f
}

/// What a TP change, a recast tick, or an automaton byte has to mix into the frame hash.
#[derive(Clone, Copy, Debug)]
pub struct Wake {
    pub pet: u16,
    pub hpp: u8,
    pub mpp: u8,
    pub tp: u16,
    pub target: u32,
    pub ext: u64,
    pub buffs: u64,
    pub known: u64,
    pub recast_running: bool,
    pub sec: u64,
    /// Rounded yalms from the player to the pet. 0 when the pet has no position.
    pub yalm: u32,
    /// Player MP. A Blood Pact row dims when this drops under the cost.
    pub mp: u32,
    /// Inventory generation, so a biscuit used or moved repaints the count.
    pub slots: u64,
    /// Ammo equip slot `(container, index)`, or 0 when that slot is empty.
    pub equip: u32,
    /// Avatar's Favor, Overload, or a pet two-hour is counting down.
    pub status_tick: bool,
}

fn mix(h: u64, v: u64) -> u64 {
    h.wrapping_mul(0x100000001b3).wrapping_add(v)
}

/// Other tabs pass `open` false and get a constant, so a pet's TP does not dirty them. A running
/// recast mixes the unix second only while this tab is open.
pub fn wake_hash(open: bool, w: &Wake) -> u64 {
    if !open {
        return 0;
    }
    let mut h = mix(0, w.pet as u64);
    h = mix(h, w.hpp as u64);
    h = mix(h, w.mpp as u64);
    h = mix(h, w.tp as u64);
    h = mix(h, w.target as u64);
    h = mix(h, w.ext);
    h = mix(h, w.buffs);
    h = mix(h, w.known);
    h = mix(h, w.yalm as u64);
    h = mix(h, w.mp as u64);
    h = mix(h, w.slots);
    h = mix(h, w.equip as u64);
    if w.recast_running || w.status_tick {
        h = mix(h, w.sec);
    }
    h
}

fn shown_status_tick(w: &World) -> bool {
    for i in 0..32 {
        let id = w.buffs[i];
        if id == 0 || id == 0xffff {
            continue;
        }
        let end = w.buff_timers.as_ref().filter(|t| t.0[i] == id).map_or(0x7fff_ffff, |t| t.1[i]);
        if end == 0x7fff_ffff {
            continue;
        }
        let name = w.battle.as_ref().map(|b| b.status_title(id)).unwrap_or_default();
        if SP_NAMES.contains(&name.as_str()) || name == "Avatar's Favor" || name == "Overload" {
            return true;
        }
    }
    false
}

pub fn wake_of(w: &World) -> Wake {
    let sync = w.pet_sync.filter(|p| p.index == w.my_pet && w.my_pet != 0);
    let mut hpp = sync.map(|p| p.hpp).unwrap_or(0);
    let mut yalm = 0u32;
    if w.my_pet != 0
        && let Some((_, e)) = w.entity_at(w.my_pet)
    {
        if sync.is_none() {
            hpp = e.hpp;
        }
        let y = super::thor_map::yalms((w.pos.x, w.pos.z), (e.pos.x, e.pos.z));
        if y.is_finite() {
            yalm = y.round().max(0.0) as u32;
        }
    }
    let mut ext = 0u64;
    for (side, block) in w.ext_job.iter().enumerate() {
        ext = mix(ext, side as u64);
        for (i, b) in block.iter().enumerate().take(0x9c) {
            if *b != 0 {
                ext = mix(ext, (i as u64) << 8 | *b as u64);
            }
        }
    }
    let mut buffs = 0u64;
    for (i, id) in w.buffs.iter().enumerate() {
        if *id != 0 && *id != 0xffff {
            buffs = mix(buffs, (i as u64) << 16 | *id as u64);
        }
    }
    let mut known = 0u64;
    if let Some(bits) = super::monstrosity::ability_bits(w) {
        for (i, b) in bits.iter().enumerate() {
            known = mix(known, (i as u64) << 8 | *b as u64);
        }
    }
    let recast_running =
        w.ability_recast.values().any(|t| t.saturating_duration_since(std::time::Instant::now()).as_secs_f32() > 0.0);
    let sec = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let equip = w.inv.equip[3].map(|(c, i)| (u32::from(c) << 8) | u32::from(i)).unwrap_or(0);
    Wake {
        pet: w.my_pet,
        hpp,
        mpp: sync.map(|p| p.mpp).unwrap_or(0),
        tp: sync.map(|p| p.tp).unwrap_or(0),
        target: sync.map(|p| p.target).unwrap_or(0),
        ext,
        buffs,
        known,
        recast_running,
        sec,
        yalm,
        mp: w.vitals.map(|v| v.1).unwrap_or(0),
        slots: w.inv.slots_gen,
        equip,
        status_tick: shown_status_tick(w),
    }
}

#[derive(Clone, Debug)]
pub struct PetsGeom {
    pub header: [f32; 4],
    pub detail: [f32; 4],
    pub chips: [[f32; 4]; 2],
    pub chip_n: u8,
    pub list: [f32; 4],
    /// Rows that meet the list. `rect` is clipped to the list; `text_y` is the unclipped glyph line.
    pub commands: Vec<Placed>,
    pub job: Vec<Placed>,
    pub content_h: f32,
    pub mode: PageMode,
}

/// One row the list is showing. The hit stays inside the list. The glyph is drawn at `text_y`,
/// which can sit above the list so a clip cuts it instead of stacking it on the next row.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub index: usize,
    pub rect: [f32; 4],
    pub text_y: f32,
}

fn row_in(list: [f32; 4], row: [f32; 4]) -> Option<[f32; 4]> {
    let y0 = row[1].max(list[1]);
    let y1 = (row[1] + row[3]).min(list[1] + list[3]);
    (y1 - y0 > 1.0).then_some([row[0], y0, row[2], y1 - y0])
}

fn place_column(list: [f32; 4], n: usize, row_h: f32, gap: f32, scroll: f32, base: usize) -> (Vec<Placed>, f32) {
    let mut out = Vec::new();
    if n == 0 {
        return (out, 0.0);
    }
    let step = row_h + gap;
    let content = n as f32 * row_h + (n - 1) as f32 * gap;
    for i in 0..n {
        let y = list[1] + i as f32 * step - scroll;
        let row = [list[0], y, list[2], row_h];
        let Some(rect) = row_in(list, row) else { continue };
        let text_y = row[1] + (row[3] - 16.0).max(0.0) * 0.5;
        out.push(Placed { index: base + i, rect, text_y });
    }
    (out, content)
}

struct Chrome {
    header: [f32; 4],
    detail: [f32; 4],
    chips: [[f32; 4]; 2],
    chip_n: u8,
    list_y: f32,
}

fn chrome(body: [f32; 4], target: f32, gap: f32, size: [u32; 2]) -> Chrome {
    let mode = page_mode(size);
    let row_h = target.max(1.0);
    let gap = gap.max(0.0);
    let x = body[0];
    let y = body[1];
    let w = body[2].max(1.0);
    let header = [x, y, w, row_h];
    let detail = if mode == PageMode::Chips { [x, y + row_h, w, 0.0] } else { [x, y + row_h, w, row_h] };
    let mut cy = detail[1] + detail[3];
    let mut chips = [[0.0; 4]; 2];
    let chip_n = if mode == PageMode::Chips { 2 } else { 0 };
    if chip_n == 2 {
        let cw = ((w - gap) / 2.0).max(1.0);
        chips[0] = [x, cy, cw, row_h];
        chips[1] = [x + cw + gap, cy, (w - cw - gap).max(1.0), row_h];
        cy += row_h + gap;
    }
    Chrome { header, detail, chips, chip_n, list_y: cy }
}

/// Y of the first command or job row. The target strip stays below two of these rows.
pub fn list_top(body: [f32; 4], target: f32, gap: f32, size: [u32; 2]) -> f32 {
    chrome(body, target, gap, size).list_y
}

/// Header, optional chips, then the rows that are on screen. `bottom_pad` keeps the last row above
/// the floating bar. A row that is scrolled off is not returned, so it is not a focus stop.
pub fn layout(
    body: [f32; 4],
    target: f32,
    gap: f32,
    size: [u32; 2],
    cmd_n: usize,
    job_n: usize,
    chip: u8,
    scroll: f32,
    bottom_pad: f32,
) -> PetsGeom {
    let mode = page_mode(size);
    let row_h = target.max(1.0);
    let gap = gap.max(0.0);
    let top = chrome(body, target, gap, size);
    let Chrome { header, detail, chips, chip_n, list_y: cy } = top;
    let x = body[0];
    let w = body[2].max(1.0);
    let room = (body[1] + body[3] - cy).max(1.0);
    let list_h = (room - bottom_pad.max(0.0)).clamp(1.0, room);
    let list = [x, cy, w, list_h];
    let (commands, job, content_h) = match mode {
        PageMode::Chips => {
            if chip == 1 {
                let (rows, h) = place_column(list, job_n, row_h, gap, scroll, 0);
                (Vec::new(), rows, h)
            } else {
                let (rows, h) = place_column(list, cmd_n, row_h, gap, scroll, 0);
                (rows, Vec::new(), h)
            }
        }
        PageMode::Column => {
            // The job list continues under the commands, so its rows are shifted by that block.
            let shift = if cmd_n == 0 { 0.0 } else { cmd_n as f32 * (row_h + gap) };
            let (left, lh) = place_column(list, cmd_n, row_h, gap, scroll, 0);
            let (right, rh) = place_column(list, job_n, row_h, gap, scroll - shift, cmd_n);
            let content = match (cmd_n == 0, job_n == 0) {
                (true, true) => 0.0,
                (false, true) => lh,
                (true, false) => rh,
                (false, false) => lh + gap + rh,
            };
            (left, right, content)
        }
        PageMode::Split => {
            let col_w = ((w - gap) / 2.0).max(1.0);
            let left_list = [x, list[1], col_w, list[3]];
            let right_list = [x + col_w + gap, list[1], (w - col_w - gap).max(1.0), list[3]];
            let (left, lh) = place_column(left_list, cmd_n, row_h, gap, scroll, 0);
            let (right, rh) = place_column(right_list, job_n, row_h, gap, scroll, cmd_n);
            (left, right, lh.max(rh))
        }
    };
    PetsGeom { header, detail, chips, chip_n, list, commands, job, content_h, mode }
}

/// The lines the open chip shows, in the order the hits are stored.
pub fn visible_lines(page: &Page, mode: PageMode, chip: u8) -> Vec<Line> {
    match mode {
        PageMode::Chips if chip == 1 => page.job.clone(),
        PageMode::Chips => page.commands.clone(),
        _ => {
            let mut all = page.commands.clone();
            all.extend(page.job.iter().cloned());
            all
        }
    }
}

/// Saved automaton loadouts. One file per character, same discipline as the Bestiary record:
/// a V1 header, a size cap, a damaged file moved aside as `.bad`, and a flush that waits a second.
pub const LOADOUT_CAP: usize = 32;
const NAME_CAP: usize = 16;
/// `L`, a tab, a 16-character name (four bytes each), a tab, 28 hex digits, a newline.
const LINE_CAP: usize = 2 + 1 + NAME_CAP * 4 + 1 + 28 + 1;
const FILE_CAP: u64 = 32 + (LOADOUT_CAP * LINE_CAP) as u64;
const SAVE_GAP: Duration = Duration::from_secs(1);
/// How long a step waits for the s2c 0x044 echo before the queue stops.
pub const ECHO_WAIT: Duration = Duration::from_secs(5);
/// Longer than this between two steps, the queue stops. A companion that was gone and came back
/// does not resume a queue it could not show.
pub const STEP_GAP: Duration = Duration::from_secs(10);
/// Apply is dimmed while `thor_pets_tap` is off. The line names that switch.
pub const TAP_HINT: &str = "Turn on Pet commands on tap";
/// A saved byte with no item record, or the wrong kind of part for its slot.
pub const UNKNOWN_PART: &str = "Unknown part in this loadout";

/// One saved set: the 14 slot bytes (head, frame, 12 attachments), the same bytes the PUP block stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loadout {
    pub name: String,
    pub slots: [u8; 14],
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub rows: Vec<Loadout>,
    pub dirty: bool,
    pub hold: bool,
    pub bad: bool,
    pub path: PathBuf,
    pub who: String,
    pub saved_at: Option<Instant>,
}

impl Book {
    pub const fn blank() -> Self {
        Self {
            rows: Vec::new(),
            dirty: false,
            hold: false,
            bad: false,
            path: PathBuf::new(),
            who: String::new(),
            saved_at: None,
        }
    }
}

/// One packet the queue will send. `RemoveAll` is the window's Remove All body. `Set` is one slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    RemoveAll,
    Set { slot: usize, value: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// Slot bytes after each step, starting from the slots the plan was built on.
    pub after: Vec<[u8; 14]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Zone,
    Job,
    Activated,
    Echo,
    Timeout,
    /// More than [`STEP_GAP`] since the queue started or since the last step was sent.
    Stall,
    Capacity,
    Retail,
    Cancel,
    NoBlock,
}

impl Stop {
    pub fn text(self) -> &'static str {
        match self {
            Stop::Zone => "Stopped: you changed zones",
            Stop::Job => "Stopped: you changed jobs",
            Stop::Activated => "Stopped: the automaton is out",
            Stop::Echo => "Stopped: the server answered differently",
            Stop::Timeout => "Stopped: no answer",
            Stop::Stall => "Stopped: timed out",
            Stop::Capacity => "Stopped: that part does not fit",
            Stop::Retail => "Off on a PlayOnline login",
            Stop::Cancel => "",
            Stop::NoBlock => "Stopped: no automaton data",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Wait,
    Send(Step),
    Done,
    Stop(Stop),
}

/// The world as the queue reads it. Tests fill this. The live tick fills it from `World`.
pub struct Live {
    pub now: Instant,
    pub zone: u16,
    /// `World::zone_user_gen`. A Mog House keeps the zone number and still increments this.
    pub zone_gen: u64,
    /// A zone change is in progress (`World::zoning_since`). The step is not sent.
    pub zoning: bool,
    /// In a Mog House (`World::myroom`). Entering or leaving flips this without a new zone number.
    pub house: bool,
    pub main: u8,
    pub sub: u8,
    pub activated: bool,
    pub retail_locked: bool,
    pub cancel: bool,
    pub slots: Option<[u8; 14]>,
    pub bonus: i32,
    pub throttle_ready: bool,
    /// The Pets panel is on. Off, the queue ends without a packet. Zone and job are checked first
    /// so those stops still name themselves.
    pub panel: bool,
}

#[derive(Clone, Copy)]
struct WaitEcho {
    sent: Instant,
    before: [u8; 14],
    expect: [u8; 14],
}

/// A queue the player started. Opening the panel does not build one.
pub struct Apply {
    plan: Plan,
    /// The step that has not finished. While an echo is outstanding this is that step.
    at: usize,
    waiting: Option<WaitEcho>,
    zone: u16,
    zone_gen: u64,
    house: bool,
    /// When the queue started, then when the last step was sent.
    last_step: Instant,
    /// Copied at the start, so a later edit of the book is not this queue.
    name: String,
    main: u8,
    sub: u8,
    side: usize,
}

impl Apply {
    /// 1-based step and the plan length, for "Applying 5/14".
    pub fn progress(&self) -> (u16, u16) {
        let total = self.plan.steps.len().max(1);
        let n = (self.at + 1).min(total);
        (n as u16, total as u16)
    }

    pub fn side(&self) -> usize {
        self.side
    }

    /// The zone-in counter, the Mog House flag and the name, copied before the first packet.
    pub(super) fn arm(&mut self, now: Instant, zone_gen: u64, house: bool, name: String) {
        self.last_step = now;
        self.zone_gen = zone_gen;
        self.house = house;
        self.name = name;
    }

    pub(super) fn loadout_name(&self) -> &str {
        &self.name
    }
}

/// A name of 1 to 16 characters. Controls and tabs are dropped, the same way the other record
/// files drop characters that would break a line. Empty is refused.
pub fn clean_name(raw: &str) -> Option<String> {
    let s: String = raw.chars().filter(|c| !c.is_control() && *c != '\t').take(NAME_CAP).collect();
    let s = s.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn clean_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// `{world}-{character}` with the same characters the record filename keeps.
pub fn character_key(world: &str, name: &str) -> String {
    format!("{}-{}", clean_key(world), clean_key(name))
}

/// `thor-pup/{world}-{character}.txt` beside the config file.
pub fn record_path(world: &str, name: &str) -> PathBuf {
    let parent = crate::config::config_path().parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    parent.join("thor-pup").join(format!("{}-{}.txt", clean_key(world), clean_key(name)))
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

fn hex_slots(slots: &[u8; 14]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(28);
    for b in slots {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

fn parse_hex(s: &str) -> Option<[u8; 14]> {
    if s.len() != 28 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 14];
    let bytes = s.as_bytes();
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = (bytes[i * 2] as char).to_digit(16)?;
        let lo = (bytes[i * 2 + 1] as char).to_digit(16)?;
        *slot = ((hi << 4) | lo) as u8;
    }
    Some(out)
}

fn parse_line(line: &str) -> Option<Loadout> {
    let mut cols = line.split('\t');
    if cols.next() != Some("L") {
        return None;
    }
    let name = cols.next()?;
    let hex = cols.next()?;
    if cols.next().is_some() {
        return None;
    }
    let cleaned = clean_name(name)?;
    if cleaned != name {
        return None;
    }
    Some(Loadout { name: cleaned, slots: parse_hex(hex)? })
}

pub fn parse(text: &str) -> Result<Book, ()> {
    let mut book = Book::default();
    let mut header = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !header {
            if line != "V1" {
                return Err(());
            }
            header = true;
            continue;
        }
        if book.rows.len() >= LOADOUT_CAP {
            break;
        }
        let row = parse_line(line).ok_or(())?;
        book.rows.push(row);
    }
    if !header {
        return Err(());
    }
    book.dirty = false;
    Ok(book)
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
    match parse(&text) {
        Ok(book) => book,
        Err(()) => {
            let mut book = Book::default();
            book.bad = true;
            book.hold = !aside(path);
            book
        }
    }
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
    for row in book.rows.iter().take(LOADOUT_CAP) {
        text.push_str(&format!("L\t{}\t{}\n", row.name, hex_slots(&row.slots)));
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

pub fn flush(book: &mut Book, path: &Path, now: Instant, force: bool) {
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
    // A failure waits out the same gap. The next frame must not try the disk again.
    book.saved_at = Some(now);
}

fn next_name(rows: &[Loadout]) -> String {
    for n in 1..=LOADOUT_CAP {
        let name = format!("Loadout {n}");
        if !rows.iter().any(|r| r.name == name) {
            return name;
        }
    }
    "Loadout".into()
}

pub fn insert_current(book: &mut Book, slots: [u8; 14]) -> Result<usize, &'static str> {
    // `bad` with `hold` clear means the damaged file was moved aside. The book is empty and can be saved.
    // Only a failed set-aside (`hold`) keeps saving off.
    if book.hold {
        return Err("the loadout file could not be read");
    }
    if book.rows.len() >= LOADOUT_CAP {
        return Err("32 loadouts: delete one first");
    }
    book.rows.push(Loadout { name: next_name(&book.rows), slots });
    book.dirty = true;
    Ok(book.rows.len() - 1)
}

pub fn rename_at(book: &mut Book, index: usize, raw: &str) -> Result<(), &'static str> {
    if book.hold {
        return Err("the loadout file could not be read");
    }
    let name = clean_name(raw).ok_or("name it")?;
    if book.rows.iter().enumerate().any(|(i, r)| i != index && r.name == name) {
        return Err("that name is in use");
    }
    let row = book.rows.get_mut(index).ok_or("no loadout")?;
    row.name = name;
    book.dirty = true;
    Ok(())
}

pub fn delete_at(book: &mut Book, index: usize) -> bool {
    if book.hold || index >= book.rows.len() {
        return false;
    }
    book.rows.remove(index);
    book.dirty = true;
    true
}

fn nibble(n: u32, e: usize) -> i32 {
    (n >> (4 * e) & 0xf) as i32
}

/// Used and allowed element totals for a set of slot bytes. `None` when a fitted part has no item record,
/// so the queue will not send a step it cannot check.
pub fn element_totals(
    slots: &[u8; 14],
    bonus: i32,
    cost: &impl Fn(u16) -> Option<u32>,
) -> Option<([i32; 8], [i32; 8])> {
    let (mut used, mut cap) = ([0; 8], [0; 8]);
    for i in 0..14 {
        let b = slots[i];
        if b == 0 {
            continue;
        }
        let id = super::pupset::slot_item(i, b)?;
        let n = cost(id)?;
        let to = if i < 2 { &mut cap } else { &mut used };
        for e in 0..8 {
            to[e] += nibble(n, e);
        }
    }
    for c in &mut cap {
        *c += bonus;
    }
    Some((used, cap))
}

pub fn within_capacity(slots: &[u8; 14], bonus: i32, cost: &impl Fn(u16) -> Option<u32>) -> bool {
    element_totals(slots, bonus, cost).is_some_and(|(used, cap)| used.iter().zip(cap).all(|(u, c)| *u <= c))
}

fn apply_step(slots: [u8; 14], step: Step) -> [u8; 14] {
    let mut s = slots;
    match step {
        Step::RemoveAll => {
            for b in &mut s[2..] {
                *b = 0;
            }
        }
        Step::Set { slot, value } if slot < 14 => s[slot] = value,
        Step::Set { .. } => {}
    }
    s
}

/// The slots to aim for. A missing head or frame stays as it is (those are never removed). A missing
/// attachment is left off. An empty saved head or frame also stays.
pub fn desired_slots(current: [u8; 14], saved: [u8; 14], owned: impl Fn(usize, u8) -> bool) -> [u8; 14] {
    let mut d = current;
    for i in 0..2 {
        if saved[i] != 0 && owned(i, saved[i]) {
            d[i] = saved[i];
        }
    }
    for i in 2..14 {
        d[i] = if saved[i] != 0 && owned(i, saved[i]) { saved[i] } else { 0 };
    }
    d
}

/// Names of saved parts this character does not own. Heads and frames that are empty are not listed.
pub fn missing_parts(
    saved: [u8; 14],
    owned: impl Fn(usize, u8) -> bool,
    name: impl Fn(usize, u8) -> String,
) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..14 {
        if saved[i] != 0 && !owned(i, saved[i]) {
            let n = name(i, saved[i]);
            out.push(if n.is_empty() { format!("part {}", saved[i]) } else { n });
        }
    }
    out
}

pub fn ask_line(names: &[String]) -> String {
    format!("Go on without {}?", names.join(", "))
}

fn kind_for_slot(slot: usize, kind: u16) -> bool {
    match slot {
        0 => kind == 0,
        1 => kind == 1,
        _ => kind >= 2,
    }
}

fn part_label(name: &impl Fn(usize, u8) -> String, slot: usize, byte: u8) -> String {
    let n = name(slot, byte);
    if n.is_empty() { format!("part {byte}") } else { n }
}

/// One line when the whole desired set cannot be placed. `None` means every part has a record of the
/// right kind, no attachment is listed twice, and the element totals fit the head and frame it ends on.
pub fn reject_set(
    desired: [u8; 14],
    bonus: i32,
    rec: impl Fn(u16) -> Option<(u16, u32)>,
    name: impl Fn(usize, u8) -> String,
) -> Option<String> {
    let mut nibbles = [0u32; 14];
    for slot in 0..14 {
        let byte = desired[slot];
        if byte == 0 {
            continue;
        }
        let Some(id) = super::pupset::slot_item(slot, byte) else {
            return Some(UNKNOWN_PART.into());
        };
        let Some((kind, n)) = rec(id) else {
            return Some(UNKNOWN_PART.into());
        };
        if !kind_for_slot(slot, kind) {
            return Some(UNKNOWN_PART.into());
        }
        nibbles[slot] = n;
    }
    let mut seen = [false; 256];
    for slot in 2..14 {
        let byte = desired[slot];
        if byte == 0 {
            continue;
        }
        if seen[byte as usize] {
            return Some(format!("Doesn't fit: {}", part_label(&name, slot, byte)));
        }
        seen[byte as usize] = true;
    }
    let mut cap = [bonus; 8];
    for slot in 0..2 {
        if desired[slot] == 0 {
            continue;
        }
        for e in 0..8 {
            cap[e] += nibble(nibbles[slot], e);
        }
    }
    let mut used = [0i32; 8];
    for slot in 2..14 {
        let byte = desired[slot];
        if byte == 0 {
            continue;
        }
        let mut next = used;
        for e in 0..8 {
            next[e] += nibble(nibbles[slot], e);
        }
        if next.iter().zip(cap).any(|(u, c)| *u > c) {
            return Some(format!("Doesn't fit: {}", part_label(&name, slot, byte)));
        }
        used = next;
    }
    None
}

/// Heads and frames are not removed. Attachments have to match, including the ones left off.
fn slots_reached(state: [u8; 14], desired: [u8; 14]) -> bool {
    (0..2).all(|i| desired[i] == 0 || state[i] == desired[i]) && (2..14).all(|i| state[i] == desired[i])
}

/// Remove All, then head, then frame, then attachments. Each state is checked so a big attachment
/// is off before a smaller head is on, and before several small attachments replace it. A part that
/// cannot be placed drops the whole plan, including a leading Remove All.
pub fn plan(current: [u8; 14], desired: [u8; 14], bonus: i32, cost: impl Fn(u16) -> Option<u32>) -> Plan {
    let mut steps = Vec::new();
    let mut after = Vec::new();
    let mut state = current;
    if state == desired {
        return Plan { steps, after };
    }
    let attach_on = state[2..].iter().any(|b| *b != 0);
    let head_or_frame = state[0] != desired[0] || state[1] != desired[1];
    let attach_diff = (2..14).any(|i| state[i] != desired[i]);
    if attach_on && (attach_diff || head_or_frame) {
        for b in &mut state[2..] {
            *b = 0;
        }
        steps.push(Step::RemoveAll);
        after.push(state);
    }
    for slot in 0..2 {
        if state[slot] == desired[slot] || desired[slot] == 0 {
            continue;
        }
        let mut trial = state;
        trial[slot] = desired[slot];
        if !within_capacity(&trial, bonus, &cost) {
            return Plan { steps: Vec::new(), after: Vec::new() };
        }
        state = trial;
        steps.push(Step::Set { slot, value: desired[slot] });
        after.push(state);
    }
    for slot in 2..14 {
        if desired[slot] == 0 || state[slot] == desired[slot] {
            continue;
        }
        let mut trial = state;
        trial[slot] = desired[slot];
        if !within_capacity(&trial, bonus, &cost) {
            return Plan { steps: Vec::new(), after: Vec::new() };
        }
        state = trial;
        steps.push(Step::Set { slot, value: desired[slot] });
        after.push(state);
    }
    if !slots_reached(state, desired) {
        return Plan { steps: Vec::new(), after: Vec::new() };
    }
    Plan { steps, after }
}

pub fn begin(
    current: [u8; 14],
    desired: [u8; 14],
    bonus: i32,
    cost: impl Fn(u16) -> Option<u32>,
    zone: u16,
    main: u8,
    sub: u8,
    side: usize,
) -> Option<Apply> {
    let plan = plan(current, desired, bonus, cost);
    if plan.steps.is_empty() {
        return None;
    }
    Some(Apply {
        plan,
        at: 0,
        waiting: None,
        zone,
        zone_gen: 0,
        house: false,
        last_step: Instant::now(),
        name: String::new(),
        main,
        sub,
        side,
    })
}

fn gate(apply: &Apply, live: &Live) -> Option<Stop> {
    if live.cancel {
        return Some(Stop::Cancel);
    }
    // pos_zone does not change for a Mog House. The zone-in counter and the house flag do.
    // zoning is the gap before that zone-in, when a step must not go out.
    if live.zoning || live.zone != apply.zone || live.zone_gen != apply.zone_gen || live.house != apply.house {
        return Some(Stop::Zone);
    }
    if live.main != apply.main || live.sub != apply.sub {
        return Some(Stop::Job);
    }
    if !live.panel {
        return Some(Stop::Cancel);
    }
    if live.now.saturating_duration_since(apply.last_step) > STEP_GAP {
        return Some(Stop::Stall);
    }
    if live.retail_locked {
        return Some(Stop::Retail);
    }
    if live.activated {
        return Some(Stop::Activated);
    }
    if live.slots.is_none() {
        return Some(Stop::NoBlock);
    }
    None
}

/// One look at the queue. `Wait` sends nothing. A `Send` is one packet; the caller records it with
/// [`note_sent`]. No `Apply` means the panel is only being shown.
pub fn pump(apply: Option<&mut Apply>, live: &Live, cost: impl Fn(u16) -> Option<u32>) -> Decision {
    let Some(apply) = apply else { return Decision::Wait };
    advance(apply, live, cost)
}

fn advance(apply: &mut Apply, live: &Live, cost: impl Fn(u16) -> Option<u32>) -> Decision {
    if let Some(why) = gate(apply, live) {
        return Decision::Stop(why);
    }
    let slots = live.slots.unwrap_or([0; 14]);
    if let Some(wait) = apply.waiting.clone() {
        if slots == wait.expect {
            apply.waiting = None;
            apply.at += 1;
        } else if slots == wait.before {
            if live.now.saturating_duration_since(wait.sent) >= ECHO_WAIT {
                return Decision::Stop(Stop::Timeout);
            }
            return Decision::Wait;
        } else {
            return Decision::Stop(Stop::Echo);
        }
    }
    loop {
        if apply.at >= apply.plan.steps.len() {
            return Decision::Done;
        }
        let step = apply.plan.steps[apply.at];
        let next = apply_step(slots, step);
        if next == slots {
            apply.at += 1;
            continue;
        }
        if !within_capacity(&next, live.bonus, &cost) {
            return Decision::Stop(Stop::Capacity);
        }
        if !live.throttle_ready {
            return Decision::Wait;
        }
        return Decision::Send(step);
    }
}

/// The packet went out. The echo has to come back as `expect`, which is the live slots with this step applied.
pub fn note_sent(apply: &mut Apply, now: Instant, before: [u8; 14], step: Step) {
    apply.last_step = now;
    apply.waiting = Some(WaitEcho { sent: now, before, expect: apply_step(before, step) });
}

/// Glyphs of `glyph` px, cut so the result fits `width`. The painter uses the real font; this is the same rule.
pub fn clip_glyphs(name: &str, width: f32, glyph: f32) -> String {
    if width <= 0.0 || glyph <= 0.0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0.0;
    for ch in name.chars() {
        if used + glyph > width && !out.is_empty() {
            break;
        }
        if used + glyph > width {
            break;
        }
        out.push(ch);
        used += glyph;
    }
    out
}

/// One part under a loadout name. `missing` is drawn red.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartLine {
    pub text: String,
    pub missing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadoutView {
    pub name: String,
    pub parts: Vec<PartLine>,
}

/// What the PUP block of the job list is drawn from.
#[derive(Clone, Debug)]
pub struct Panel {
    pub loadouts: Vec<LoadoutView>,
    pub applying: Option<(u16, u16)>,
    pub ask: String,
    pub draft: Option<String>,
    pub shift: bool,
    pub refusal: String,
    pub dim_apply: bool,
    pub note: String,
    pub picked: Option<u8>,
    pub full: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            loadouts: Vec::new(),
            applying: None,
            ask: String::new(),
            draft: None,
            shift: false,
            refusal: String::new(),
            dim_apply: false,
            note: String::new(),
            picked: None,
            full: false,
        }
    }
}

fn button(text: impl Into<String>, act: Act) -> Line {
    Line { text: text.into(), command: String::new(), hold: false, dim: false, timer: 900, act, red: false }
}

fn info(text: impl Into<String>) -> Line {
    Line { text: text.into(), command: String::new(), hold: false, dim: true, timer: 900, act: Act::None, red: false }
}

/// The PUP block. Every line has an empty command: drawing it sends nothing.
pub fn panel_lines(p: &Panel) -> Vec<Line> {
    let mut out = Vec::new();
    if let Some(draft) = &p.draft {
        out.push(info(format!("Name: {draft}")));
        if !p.note.is_empty() {
            out.push(info(p.note.clone()));
        }
        // OK and Cancel sit above the letter list, so they are on screen without scrolling past it.
        out.push(button("OK", Act::TypeOk));
        out.push(button("Cancel", Act::DraftCancel));
        out.push(button(if p.shift { "Shift on" } else { "Shift" }, Act::Shift));
        for ch in 'a'..='z' {
            let shown = if p.shift { ch.to_ascii_uppercase() } else { ch };
            out.push(button(shown.to_string(), Act::Type(ch)));
        }
        for ch in '0'..='9' {
            out.push(button(ch.to_string(), Act::Type(ch)));
        }
        out.push(button("Space", Act::Type(' ')));
        out.push(button("Back", Act::TypeBack));
        return out;
    }
    if let Some((n, total)) = p.applying {
        out.push(info(format!("Applying {n}/{total}")));
        out.push(button("Cancel", Act::Cancel));
    }
    if p.applying.is_none() && !p.ask.is_empty() {
        out.push(info(p.ask.clone()));
        out.push(button("Yes", Act::AskYes));
        out.push(button("No", Act::AskNo));
    }
    if !p.note.is_empty() {
        out.push(info(p.note.clone()));
    }
    if !p.refusal.is_empty() {
        out.push(info(p.refusal.clone()));
    }
    let busy = p.applying.is_some() || !p.ask.is_empty();
    if p.full {
        out.push(info("32 loadouts: delete one first"));
    } else if !busy {
        out.push(button("Save current", Act::Save));
    }
    for (i, row) in p.loadouts.iter().enumerate() {
        let Ok(id) = u8::try_from(i) else { continue };
        let name = if p.picked == Some(id) { format!("> {}", row.name) } else { row.name.clone() };
        out.push(button(name, Act::Pick(id)));
        for part in &row.parts {
            let mut line = info(part.text.clone());
            if part.missing {
                line.dim = false;
                line.red = true;
            }
            out.push(line);
        }
        if !busy {
            let mut apply = button("Apply", Act::Apply(id));
            apply.dim = p.dim_apply;
            out.push(apply);
        }
    }
    if p.picked.is_some() && !busy {
        out.push(button("Rename", Act::Rename));
        out.push(button("Delete", Act::Delete));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(name: &str, recast: f32) -> Cmd {
        Cmd { name: name.into(), kind: 1, sub: 0, cost: 0, timer: 0, targets: 1, mp: 0, recast, dim: false }
    }

    fn pact(name: &str, mp: u16, recast: f32) -> Cmd {
        Cmd { name: name.into(), kind: 6, sub: 0, cost: mp, timer: 900, targets: 0x20, mp, recast, dim: false }
    }

    #[test]
    fn no_pet_keeps_the_job_list_and_drops_commands() {
        let page = page_from(&Facts {
            main: 15,
            pet_out: false,
            commands: vec![pact("Predator Claws", 152, 0.0)],
            sp: Some(sp("Astral Flow", 0.0)),
            ..Facts::default()
        });
        assert_eq!(page.header, "No pet out");
        assert!(page.commands.is_empty());
        assert!(page.job.iter().any(|l| l.text.starts_with("Astral Flow")));
    }

    fn move_row(name: &str, kind: u8, timer: u16, recast: f32) -> Cmd {
        Cmd { name: name.into(), kind, sub: 0, cost: 1, timer, targets: 0x20, mp: 0, recast, dim: false }
    }

    #[test]
    fn a_pet_out_lists_every_pact_and_keeps_the_folder_on_the_job_side() {
        // The DAT shape: kind 2 sub 6 is the folder. Kind 6 rows are the pacts, Claw first.
        let folder = Cmd {
            name: "Blood Pact: Rage".into(),
            kind: 2,
            sub: 6,
            cost: 0,
            timer: 900,
            targets: 0,
            mp: 0,
            recast: 0.0,
            dim: true,
        };
        let claw = move_row("Claw", 6, 40, 12.0);
        let mut predator = pact("Predator Claws", 152, 12.2);
        predator.timer = 40;
        let (commands, timers) = classify(&[folder, claw, predator]);
        assert!(commands.iter().any(|c| c.name == "Claw"), "the first pact stays a command");
        assert!(commands.iter().any(|c| c.name == "Predator Claws"));
        assert!(commands.iter().all(|c| c.kind != 2));
        let rage = timers.iter().find(|c| c.name == "Blood Pact: Rage").unwrap();
        assert_eq!(rage.timer, 40, "a folder with no timer borrows the first pact");
        assert!((rage.recast - 12.0).abs() < 0.01);
        let page = page_from(&Facts {
            main: 15,
            pet_out: true,
            pet_name: "Garuda".into(),
            sync: true,
            hpp: 82,
            mpp: 40,
            tp: 1000,
            commands,
            timers,
            ..Facts::default()
        });
        assert!(page.header.contains("Garuda"));
        assert!(page.header.contains("HP 82%"));
        assert_eq!(page.tp, Some(1000));
        let row = page.commands.iter().find(|l| l.text.contains("Predator Claws")).unwrap();
        assert!(row.text.contains("152 MP"));
        assert!(row.text.contains("0:13"), "{}", row.text);
        assert!(row.command.starts_with("/pet \"Predator Claws\""));
        assert!(page.commands.iter().any(|l| l.text.starts_with("Claw")));
        assert!(!page.commands.iter().any(|l| l.text.contains("Blood Pact")));
        assert!(page.job.iter().any(|l| l.text.contains("Blood Pact: Rage") && l.text.contains("0:12")));
    }

    #[test]
    fn ready_moves_stay_commands_and_a_charge_left_is_usable() {
        let folder = Cmd {
            name: "Ready".into(),
            kind: 2,
            sub: 0x12,
            cost: 0,
            timer: 900,
            targets: 0,
            mp: 0,
            recast: 0.0,
            dim: true,
        };
        let foot = move_row("Foot Kick", 0x12, 102, 30.0);
        let carrot = move_row("Wild Carrot", 0x12, 102, 30.0);
        let (commands, timers) = classify(&[folder, foot, carrot]);
        assert_eq!(commands.len(), 2);
        assert!(commands.iter().all(|c| c.kind == 0x12));
        assert_eq!(timers.len(), 1);
        assert_eq!(timers[0].name, "Ready");
        // Two of three charges: the timer is 30s and the move is still usable.
        let (dim, show) = ready_row(Some((3, 90)), 30, 1, (0, 0));
        assert!(!dim);
        assert_eq!(show, 0.0);
        let (dim, show) = ready_row(Some((3, 90)), 90, 1, (0, 0));
        assert!(dim, "no charge left");
        assert!((show - 30.0).abs() < 0.01, "the clock is the next charge, not the full refill");
        let (dim, show) = ready_row(Some((0, 90)), 30, 1, (0, 0));
        assert!(!dim && show == 0.0, "a sub BST has no charges to count");
        let (dim, _) = ready_row(None, 30, 1, (0, 0));
        assert!(!dim);
    }

    #[test]
    fn a_sub_beastmaster_shows_ready_and_food_and_not_the_summoner_list() {
        let page = page_from(&Facts {
            main: 1,
            sub: 9,
            pet_out: true,
            pet_name: "Hare Familiar".into(),
            sync: false,
            hpp: 100,
            ready: None,
            food: vec![Food { name: "Alpha Biscuit".into(), count: 12, equipped: true }],
            ..Facts::default()
        });
        assert!(page.job.iter().any(|l| l.text == "Ready"));
        assert!(page.job.iter().any(|l| l.text == "Alpha Biscuit x12 (equipped)"));
        assert!(!page.job.iter().any(|l| l.text.contains("Astral Flow") || l.text.contains("Blood Pact")));
        assert!(page.header.contains("HP 100%"));
        assert!(!page.header.contains("MP"));
    }

    #[test]
    fn ready_dots_follow_the_charge_rule() {
        assert_eq!(ready_text(40, 3, 90, (0, 0)), "Ready ●○○ next 0:10");
        assert_eq!(ready_text(0, 3, 90, (0, 0)), "Ready ●●●");
        assert_eq!(ready_text(40, 0, 90, (0, 0)), "Ready");
    }

    #[test]
    fn broth_is_beastmaster_ammo_only() {
        assert!(is_bst_ammo(1 << 3, 1 << 9));
        assert!(!is_bst_ammo(1 << 3, (1 << 9) | (1 << 1)), "a jug another job can use is not pet food");
        assert!(!is_bst_ammo(1 << 0, 1 << 9), "a main-hand item is not ammo");
        assert!(food_bag(0) && food_bag(5) && food_bag(8) && food_bag(16));
        assert!(!food_bag(1), "Mog Safe");
        assert!(!food_bag(9), "Mog Safe 2");
        assert!(!food_bag(2), "Storage");
        assert!(!food_bag(4), "Locker");
        assert!(!food_bag(17), "recycle bin");
    }

    #[test]
    fn maneuvers_group_by_element_and_ignore_a_wrong_id() {
        let statuses = vec![
            Status { id: 300, name: "Fire Maneuver".into(), rem: None },
            Status { id: 300, name: "Haste".into(), rem: None },
            Status { id: 306, name: String::new(), rem: None },
            Status { id: 299, name: String::new(), rem: None },
        ];
        assert_eq!(maneuver_order(&statuses), vec![0, 6]);
        let page = page_from(&Facts {
            main: 18,
            maneuvers: vec![0, 0, 6],
            auto: Some(Auto {
                name: "Valoredge".into(),
                hp: (800, 900),
                mp: (100, 100),
                skills: [(1, 2), (3, 4), (5, 6)],
                stats: [(61, 5), (1, 0), (1, 0), (1, 0), (1, 0), (1, 0), (1, -2)],
                head: "Harlequin Head".into(),
                frame: "Valoredge Frame".into(),
                attachments: 2,
                used: [5, 0, 0, 0, 0, 0, 1, 0],
                cap: [6, 0, 0, 0, 0, 0, 3, 0],
                parts: vec![
                    Part { element: 0, desc: "Adds fire\nmore".into() },
                    Part { element: 0, desc: "Adds more fire".into() },
                ],
            }),
            ..Facts::default()
        });
        assert!(page.job.iter().any(|l| l.text == "F F L"));
        let fire = page.job.iter().position(|l| l.text.starts_with("Fire 5/6")).unwrap();
        assert!(page.job[fire].text.contains("maneuvers 2"));
        assert_eq!(page.job[fire + 1].text, "Adds fire more");
        assert_eq!(page.job[fire + 2].text, "Adds more fire");
        assert!(page.job.iter().any(|l| l.text.contains("Harlequin Head")));
        assert!(page.job.iter().any(|l| l.text.starts_with("STR 61 +5")));
        assert!(page.job.iter().any(|l| l.text.starts_with("CHR 1 -2")));
        assert!(page.job.iter().all(|l| l.text != "Totals"), "no file, no totals block");
    }

    #[test]
    fn attachment_totals_sit_above_the_descriptions() {
        let mut facts = Facts {
            auto: Some(Auto {
                name: String::new(),
                hp: (1, 1),
                mp: (1, 1),
                skills: [(0, 0); 3],
                stats: [(0, 0); 7],
                head: "Head".into(),
                frame: "Frame".into(),
                attachments: 1,
                used: [0; 8],
                cap: [0; 8],
                parts: vec![Part { element: 0, desc: "Adds fire".into() }],
            }),
            totals: vec!["Totals".into(), "ATTP +9".into()],
            ..Facts::default()
        };
        let page = page_from(&facts);
        let head = page.job.iter().position(|l| l.text.contains("Head")).unwrap();
        assert_eq!(page.job[head + 1].text, "Totals");
        assert_eq!(page.job[head + 2].text, "ATTP +9");
        assert!(page.job.iter().any(|l| l.text == "Adds fire"));
        facts.totals.clear();
        let bare = page_from(&facts);
        assert!(bare.job.iter().all(|l| l.text != "Totals"));
        assert!(bare.job.iter().any(|l| l.text == "Adds fire"));
    }

    #[test]
    fn tap_needs_the_setting_and_a_hold_for_a_two_hour() {
        assert!(!tap_runs(false, true, false, 12));
        assert!(!tap_runs(true, false, false, 0));
        assert!(tap_runs(true, true, false, 0));
        assert!(!tap_runs(true, true, true, 12));
        assert!(tap_runs(true, false, false, 900));
        assert!(tap_runs(true, false, false, 12));
    }

    #[test]
    fn the_hash_moves_with_tp_only_while_the_tab_is_open() {
        let mut wake = Wake {
            pet: 4,
            hpp: 80,
            mpp: 10,
            tp: 100,
            target: 0,
            ext: 1,
            buffs: 2,
            known: 3,
            recast_running: false,
            sec: 10,
            yalm: 4,
            mp: 200,
            slots: 1,
            equip: 0,
            status_tick: false,
        };
        let open = wake_hash(true, &wake);
        wake.tp = 200;
        assert_ne!(wake_hash(true, &wake), open);
        assert_eq!(wake_hash(false, &wake), wake_hash(false, &Wake { tp: 0, ..wake }));
        wake.recast_running = true;
        let ticking = wake_hash(true, &wake);
        wake.sec += 1;
        assert_ne!(wake_hash(true, &wake), ticking);
        let mut closed = wake;
        closed.sec += 5;
        assert_eq!(wake_hash(false, &wake), wake_hash(false, &closed));
        wake.recast_running = false;
        let still = wake_hash(true, &wake);
        wake.sec += 1;
        assert_eq!(wake_hash(true, &wake), still, "a second with nothing running does not repaint");
        wake.sec = 10;
        let placed = wake_hash(true, &wake);
        wake.yalm += 1;
        assert_ne!(wake_hash(true, &wake), placed, "distance");
        wake.yalm -= 1;
        wake.mp += 1;
        assert_ne!(wake_hash(true, &wake), placed, "mp");
        wake.mp -= 1;
        wake.slots += 1;
        assert_ne!(wake_hash(true, &wake), placed, "bags");
        wake.slots -= 1;
        wake.status_tick = true;
        let ticking = wake_hash(true, &wake);
        wake.sec += 1;
        assert_ne!(wake_hash(true, &wake), ticking, "a status countdown repaints once a second");
    }

    #[test]
    fn command_lines_quote_the_name_and_aim() {
        assert_eq!(action_line("pet", "Predator Claws", thor_cross::aim(0x20)), "/pet \"Predator Claws\" <t>");
        assert_eq!(action_line("ja", "Astral Flow", thor_cross::aim(0x01)), "/ja \"Astral Flow\" <me>");
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[2] > 1.0
            && a[3] > 1.0
            && b[2] > 1.0
            && b[3] > 1.0
            && a[0] < b[0] + b[2]
            && b[0] < a[0] + a[2]
            && a[1] < b[1] + b[3]
            && b[1] < a[1] + a[3]
    }

    #[test]
    fn the_six_panels_keep_a_7mm_row_and_one_shape_each() {
        let sizes = [[1240u32, 1080], [1080, 1240], [1920, 1080], [1080, 1920], [800, 480], [720, 720]];
        for density in [2.0_f32, 2.5, 3.0] {
            for px in sizes {
                let l = thor_logic::screen_layout(px, density);
                let g = layout(l.body, l.target, l.gap, l.size, 4, 6, 0, 0.0, 0.0);
                let expect = if px[1] > px[0] {
                    PageMode::Column
                } else if px == [800, 480] || px == [720, 720] {
                    PageMode::Chips
                } else {
                    PageMode::Split
                };
                assert_eq!(g.mode, expect, "{px:?} d={density} size={:?}", l.size);
                let touch = l.scale * g.header[3];
                assert!(touch + 0.6 >= thor_logic::mm_to_px(7.0, density), "header {px:?} {touch}");
                assert!(g.header[3] + 0.6 >= l.target);
                if expect == PageMode::Chips {
                    assert!(g.detail[3] < 0.6, "one header line on the short page {px:?}");
                    assert_eq!(g.chip_n, 2);
                    assert!(g.job.is_empty(), "the job list is behind the other chip");
                }
                if expect == PageMode::Column {
                    assert_eq!(g.chip_n, 0);
                }
                let mut rects = vec![g.header];
                if g.detail[3] > 1.0 {
                    rects.push(g.detail);
                }
                rects.extend(g.chips.into_iter().take(g.chip_n as usize));
                rects.extend(g.commands.iter().map(|p| p.rect));
                rects.extend(g.job.iter().map(|p| p.rect));
                for r in &rects {
                    assert!(
                        r[0] >= l.body[0] - 0.6
                            && r[1] >= l.body[1] - 0.6
                            && r[0] + r[2] <= l.body[0] + l.body[2] + 0.6
                            && r[1] + r[3] <= l.body[1] + l.body[3] + 0.6,
                        "row outside {r:?} {px:?}"
                    );
                }
                for (i, a) in rects.iter().enumerate() {
                    for b in rects.iter().skip(i + 1) {
                        assert!(!overlaps(*a, *b), "overlap {a:?} {b:?} {px:?} d={density}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_scrolled_row_keeps_its_glyph_line_and_clips_the_hit() {
        let l = thor_logic::screen_layout([1240, 1080], 2.5);
        let g = layout(l.body, l.target, l.gap, l.size, 6, 0, 0, 30.0, 0.0);
        let row = g.commands.iter().find(|p| p.index == 0).expect("the first row is still partly in view");
        assert!(row.text_y < g.list[1], "the glyph stays on the scrolled row, not on the clip edge");
        assert!(row.rect[1] + 0.6 >= g.list[1]);
        assert!(row.rect[1] + row.rect[3] <= g.list[1] + g.list[3] + 0.6);
        let next = g.commands.iter().find(|p| p.index == 1).unwrap();
        assert!(next.text_y >= row.text_y + 8.0, "the two glyph lines do not share a row");
    }

    fn cost_of(id: u16) -> Option<u32> {
        Some(match id {
            // Head, 6 of every element. Frame adds nothing. A big attachment is 6 Fire; small ones are 2.
            0x2001 => 0x6666_6666,
            0x2002 => 0x1111_1111,
            0x2020 => 0,
            0x2101 => 0x6,
            0x2102 | 0x2103 | 0x2104 => 0x2,
            0x2106 => 0x4,
            0x2107 => 0x1,
            _ => return None,
        })
    }

    fn totals_hold(slots: &[u8; 14]) -> bool {
        within_capacity(slots, 0, &cost_of)
    }

    /// Head of 6, one attachment of 6. Three attachments of 2 replace it, and the other way round.
    fn big() -> [u8; 14] {
        let mut s = [0u8; 14];
        s[0] = 1;
        s[2] = 1;
        s
    }

    fn smalls() -> [u8; 14] {
        let mut s = [0u8; 14];
        s[0] = 1;
        s[2] = 2;
        s[3] = 3;
        s[4] = 4;
        s
    }

    fn assert_plan_holds(current: [u8; 14], desired: [u8; 14]) -> Plan {
        let plan = plan(current, desired, 0, cost_of);
        assert_eq!(plan.steps.len(), plan.after.len());
        assert!(plan.steps.len() <= 15, "at most Remove All plus the 14 slots");
        let mut prev = current;
        for (step, after) in plan.steps.iter().zip(&plan.after) {
            assert!(totals_hold(after), "step {step:?} from {prev:?} landed on {after:?}");
            prev = *after;
        }
        plan
    }

    #[test]
    fn swapping_a_big_attachment_for_small_ones_never_exceeds_capacity() {
        let plan = assert_plan_holds(big(), smalls());
        assert_eq!(plan.steps[0], Step::RemoveAll, "the big part comes off before the small ones go on");
        assert!(plan.steps.iter().any(|s| matches!(s, Step::Set { slot: 2, value: 2 })));
        // Putting one small attachment on while the big one is still fitted does exceed.
        let mut rushed = big();
        rushed[3] = 2;
        assert!(!totals_hold(&rushed));
        // A smaller head is set only after the old attachments are cleared.
        let mut worn = [0u8; 14];
        worn[0] = 1;
        worn[2] = 6;
        let mut next = [0u8; 14];
        next[0] = 2;
        next[2] = 7;
        let shrunk = assert_plan_holds(worn, next);
        assert_eq!(shrunk.steps[0], Step::RemoveAll);
        assert!(matches!(shrunk.steps[1], Step::Set { slot: 0, value: 2 }));
        let mut head_first = worn;
        head_first[0] = 2;
        assert!(!totals_hold(&head_first), "the old attachment does not fit the smaller head");
    }

    #[test]
    fn swapping_small_attachments_for_a_big_one_never_exceeds_capacity() {
        let plan = assert_plan_holds(smalls(), big());
        assert_eq!(plan.steps[0], Step::RemoveAll);
        assert!(plan.steps.iter().any(|s| matches!(s, Step::Set { slot: 2, value: 1 })));
        let mut rushed = smalls();
        rushed[5] = 1;
        assert!(!totals_hold(&rushed), "the big part on top of the small ones does not fit");
    }

    #[test]
    fn a_full_swap_is_at_most_fifteen_steps() {
        let generous = |id: u16| if id < 0x2100 { Some(0xcccc_cccc) } else { Some(1) };
        let plan = plan([1; 14], [2; 14], 0, generous);
        assert_eq!(plan.steps.len(), 15, "Remove All plus the 14 slots");
        assert!(plan.after.iter().all(totals_hold_generous));
        fn totals_hold_generous(slots: &[u8; 14]) -> bool {
            within_capacity(slots, 0, &|id: u16| if id < 0x2100 { Some(0xcccc_cccc) } else { Some(1) })
        }
    }

    fn live(now: Instant, slots: [u8; 14]) -> Live {
        Live {
            now,
            zone: 100,
            zone_gen: 0,
            zoning: false,
            house: false,
            main: 18,
            sub: 0,
            activated: false,
            retail_locked: false,
            cancel: false,
            slots: Some(slots),
            bonus: 0,
            throttle_ready: true,
            panel: true,
        }
    }

    fn queue() -> (Apply, Instant, [u8; 14]) {
        let now = Instant::now();
        let apply = begin(big(), smalls(), 0, cost_of, 100, 18, 0, 0).unwrap();
        (apply, now, big())
    }

    #[test]
    fn the_queue_walks_each_step_and_then_stops_clean() {
        let (mut apply, mut now, mut slots) = queue();
        for _ in 0..20 {
            match advance(&mut apply, &live(now, slots), cost_of) {
                Decision::Send(step) => {
                    let next = apply_step(slots, step);
                    assert!(totals_hold(&next));
                    note_sent(&mut apply, now, slots, step);
                    slots = next;
                    now += Duration::from_millis(50);
                    let mut waiting = live(now, slots);
                    waiting.throttle_ready = false;
                    match advance(&mut apply, &waiting, cost_of) {
                        Decision::Wait => now += Duration::from_secs(1),
                        Decision::Done => {
                            assert_eq!(slots, smalls());
                            return;
                        }
                        other => panic!("after the echo: {other:?}"),
                    }
                }
                Decision::Done => {
                    assert_eq!(slots, smalls());
                    return;
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        panic!("the queue did not finish");
    }

    #[test]
    fn the_queue_stops_on_every_listed_case() {
        let (mut apply, now, slots) = queue();
        let mut zoned = live(now, slots);
        zoned.zone = 101;
        assert_eq!(advance(&mut apply, &zoned, cost_of), Decision::Stop(Stop::Zone));

        let (mut apply, now, slots) = queue();
        let mut job = live(now, slots);
        job.sub = 18;
        assert_eq!(advance(&mut apply, &job, cost_of), Decision::Stop(Stop::Job));

        let (mut apply, now, slots) = queue();
        let mut out = live(now, slots);
        out.activated = true;
        assert_eq!(advance(&mut apply, &out, cost_of), Decision::Stop(Stop::Activated));

        let (mut apply, now, slots) = queue();
        let mut locked = live(now, slots);
        locked.retail_locked = true;
        assert_eq!(advance(&mut apply, &locked, cost_of), Decision::Stop(Stop::Retail));

        let (mut apply, now, slots) = queue();
        let mut cancel = live(now, slots);
        cancel.cancel = true;
        assert_eq!(advance(&mut apply, &cancel, cost_of), Decision::Stop(Stop::Cancel));

        let (mut apply, now, slots) = queue();
        let mut gone = live(now, slots);
        gone.slots = None;
        assert_eq!(advance(&mut apply, &gone, cost_of), Decision::Stop(Stop::NoBlock));

        // The next attachment costs more than the head allows, so it is not sent.
        let mut current = [0u8; 14];
        current[0] = 1;
        let mut desired = current;
        desired[2] = 2;
        let mut apply = begin(current, desired, 0, cost_of, 100, 18, 0, 0).unwrap();
        let tight = |id: u16| match id {
            0x2001 => Some(0x1111_1111),
            0x2102 => Some(0x2),
            other => cost_of(other),
        };
        assert_eq!(advance(&mut apply, &live(now, current), tight), Decision::Stop(Stop::Capacity));

        // After a send: a different echo, then a silence of five seconds.
        let (mut apply, now, slots) = queue();
        let Decision::Send(step) = advance(&mut apply, &live(now, slots), cost_of) else { panic!("no send") };
        note_sent(&mut apply, now, slots, step);
        let mut other = slots;
        other[0] = 9;
        assert_eq!(advance(&mut apply, &live(now, other), cost_of), Decision::Stop(Stop::Echo));

        let (mut apply, now, slots) = queue();
        let Decision::Send(step) = advance(&mut apply, &live(now, slots), cost_of) else { panic!("no send") };
        note_sent(&mut apply, now, slots, step);
        let early = live(now + Duration::from_millis(4999), slots);
        assert_eq!(advance(&mut apply, &early, cost_of), Decision::Wait);
        let late = live(now + Duration::from_millis(5000), slots);
        assert_eq!(advance(&mut apply, &late, cost_of), Decision::Stop(Stop::Timeout));
    }

    #[test]
    fn a_part_that_does_not_fit_drops_the_whole_plan() {
        let mut current = [0u8; 14];
        current[0] = 1;
        current[2] = 1;
        let mut desired = [0u8; 14];
        desired[0] = 1;
        desired[2] = 2;
        let tight = |id: u16| match id {
            0x2001 => Some(0x6666_6666),
            0x2102 => Some(0x7),
            _ => None,
        };
        let planned = plan(current, desired, 0, tight);
        assert!(planned.steps.is_empty(), "Remove All is not kept when the new part does not fit");
        assert!(begin(current, desired, 0, tight, 100, 18, 0, 0).is_none());
        let rec = |id: u16| match id {
            0x2001 => Some((0u16, 0x6666_6666u32)),
            0x2102 => Some((2, 0x7)),
            _ => None,
        };
        let line = reject_set(desired, 0, rec, |slot, _| if slot >= 2 { "Strobe".into() } else { "Head".into() });
        assert_eq!(line.as_deref(), Some("Doesn't fit: Strobe"));
    }

    #[test]
    fn an_unknown_or_repeated_part_is_refused_before_a_plan() {
        let mut desired = [0u8; 14];
        desired[0] = 1;
        desired[2] = 4;
        let rec = |id: u16| (id == 0x2001).then_some((0u16, 0x6666_6666u32));
        assert_eq!(reject_set(desired, 0, rec, |_, _| "x".into()).as_deref(), Some("Unknown part in this loadout"));
        desired[2] = 5;
        let wrong = |id: u16| match id {
            0x2001 => Some((0u16, 0u32)),
            0x2105 => Some((0, 0)),
            _ => None,
        };
        assert_eq!(reject_set(desired, 0, wrong, |_, _| "x".into()).as_deref(), Some("Unknown part in this loadout"));
        desired[2] = 3;
        desired[3] = 3;
        let dup = |id: u16| match id {
            0x2001 => Some((0u16, 0x6666_6666u32)),
            0x2103 => Some((2, 1)),
            _ => None,
        };
        assert_eq!(
            reject_set(desired, 0, dup, |_, byte| if byte == 3 { "Coiler".into() } else { "Head".into() }).as_deref(),
            Some("Doesn't fit: Coiler")
        );
    }

    #[test]
    fn a_mog_house_or_a_long_gap_stops_before_a_send() {
        let (mut apply, now, slots) = queue();
        apply.arm(now, 4, false, "Storm".into());
        let mut house = live(now, slots);
        house.zone_gen = 4;
        house.house = true;
        assert_eq!(advance(&mut apply, &house, cost_of), Decision::Stop(Stop::Zone));

        let (mut apply, now, slots) = queue();
        apply.arm(now, 4, false, "Storm".into());
        let mut same = live(now, slots);
        same.zone_gen = 4;
        same.throttle_ready = false;
        assert_eq!(advance(&mut apply, &same, cost_of), Decision::Wait, "the same zone-in does not stop");
        let mut next = live(now, slots);
        next.zone_gen = 5;
        assert_eq!(advance(&mut apply, &next, cost_of), Decision::Stop(Stop::Zone));

        let (mut apply, now, slots) = queue();
        apply.arm(now, 0, false, "Storm".into());
        let mut zoning = live(now, slots);
        zoning.zoning = true;
        assert_eq!(advance(&mut apply, &zoning, cost_of), Decision::Stop(Stop::Zone));

        let (mut apply, now, slots) = queue();
        apply.arm(now, 0, false, "Storm".into());
        let stalled = live(now + STEP_GAP + Duration::from_millis(1), slots);
        assert_eq!(advance(&mut apply, &stalled, cost_of), Decision::Stop(Stop::Stall));
        assert_eq!(Stop::Stall.text(), "Stopped: timed out");
    }

    #[test]
    fn a_missing_part_is_red_and_apply_asks() {
        let saved = big();
        let owned = |slot: usize, byte: u8| !(slot == 2 && byte == 1);
        let name = |slot: usize, byte: u8| if slot == 2 { "Strobe".into() } else { format!("part {byte}") };
        let missing = missing_parts(saved, &owned, &name);
        assert_eq!(missing, vec!["Strobe".to_string()]);
        let desired = desired_slots(big(), saved, &owned);
        assert_eq!(desired[0], 1, "the owned head stays");
        assert_eq!(desired[2], 0, "an unowned attachment is left off");
        let mut worn = [0u8; 14];
        worn[0] = 2;
        let mut saved_head = [0u8; 14];
        saved_head[0] = 1;
        let desired = desired_slots(worn, saved_head, |slot, byte| !(slot == 0 && byte == 1));
        assert_eq!(desired[0], 2, "a missing head stays on the automaton");
        let mut panel = Panel::default();
        panel.ask = ask_line(&missing);
        panel.loadouts.push(LoadoutView {
            name: "Storm".into(),
            parts: vec![
                PartLine { text: "Valoredge".into(), missing: false },
                PartLine { text: "Strobe".into(), missing: true },
            ],
        });
        let lines = panel_lines(&panel);
        assert!(lines.iter().any(|l| l.red && l.text == "Strobe"));
        assert!(lines.iter().any(|l| !l.red && l.text == "Valoredge"));
        assert!(lines.iter().any(|l| l.text == "Go on without Strobe?"));
        assert!(lines.iter().any(|l| l.act == Act::AskYes));
        assert!(lines.iter().any(|l| l.act == Act::AskNo));
        assert!(lines.iter().all(|l| l.command.is_empty()));
    }

    #[test]
    fn the_rename_pad_shows_a_failure_and_keeps_ok_above_the_letters() {
        let mut panel = Panel::default();
        panel.draft = Some("Loadout 1".into());
        panel.note = "that name is in use".into();
        let lines = panel_lines(&panel);
        let ok = lines.iter().position(|l| l.act == Act::TypeOk).unwrap();
        let cancel = lines.iter().position(|l| l.act == Act::DraftCancel).unwrap();
        let first_letter = lines.iter().position(|l| l.act == Act::Type('a')).unwrap();
        assert!(ok < first_letter && cancel < first_letter, "OK and Cancel are not under the letter list");
        assert!(lines.iter().any(|l| l.text == "that name is in use"));
        assert!(lines.iter().any(|l| l.act == Act::Type('1')));
        assert!(lines.iter().any(|l| l.act == Act::Type('0')));
        assert!(lines.iter().all(|l| l.command.is_empty()));
    }

    #[test]
    fn an_automaton_that_is_out_dims_apply_and_shows_the_refusal() {
        let mut panel = Panel::default();
        panel.dim_apply = true;
        panel.refusal = "Your automaton is currently activated.".into();
        panel.loadouts.push(LoadoutView { name: "Storm".into(), parts: Vec::new() });
        let lines = panel_lines(&panel);
        let apply = lines.iter().find(|l| l.act == Act::Apply(0)).unwrap();
        assert!(apply.dim);
        assert!(lines.iter().any(|l| l.text == panel.refusal));
        assert!(lines.iter().all(|l| l.command.is_empty()));
    }

    #[test]
    fn opening_the_panel_sends_nothing() {
        let mut panel = Panel::default();
        panel.loadouts.push(LoadoutView { name: "Storm".into(), parts: Vec::new() });
        let lines = panel_lines(&panel);
        assert!(lines.iter().any(|l| matches!(l.act, Act::Apply(_))));
        assert!(lines.iter().any(|l| l.act == Act::Save));
        assert!(lines.iter().all(|l| l.command.is_empty()), "a drawn row is not a chat line");
        let now = Instant::now();
        assert_eq!(pump(None, &live(now, big()), cost_of), Decision::Wait);
    }

    #[test]
    fn names_are_one_to_sixteen_characters() {
        assert_eq!(clean_name("  Storm\n").as_deref(), Some("Storm"));
        assert_eq!(clean_name("A\tB").as_deref(), Some("AB"));
        assert!(clean_name("   ").is_none());
        assert!(clean_name("\u{0001}").is_none());
        let long = clean_name("ABCDEFGHIJKLMNOPQRSTUVWXYZ").unwrap();
        assert_eq!(long.chars().count(), 16);
        assert_eq!(long, "ABCDEFGHIJKLMNOP");
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("thor-pup-{}-{}-{tag}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_loadout_file_round_trips_and_flushes_on_a_pace() {
        let dir = temp_dir("trip");
        let path = dir.join("A-B.txt");
        let mut book = Book::default();
        let mut slots = [0u8; 14];
        slots[0] = 2;
        slots[2] = 0x2a;
        assert_eq!(insert_current(&mut book, slots).unwrap(), 0);
        assert!(rename_at(&mut book, 0, "Storm").is_ok());
        let now = Instant::now();
        flush(&mut book, &path, now, true);
        assert!(!book.dirty);
        let loaded = load_at(&path);
        assert!(!loaded.bad);
        assert_eq!(loaded.rows.len(), 1);
        assert_eq!(loaded.rows[0].name, "Storm");
        assert_eq!(loaded.rows[0].slots, slots);
        book.rows[0].slots[1] = 3;
        book.dirty = true;
        flush(&mut book, &path, now, false);
        let held = load_at(&path);
        assert_eq!(held.rows[0].slots[1], 0, "a second save inside the gap does not land");
        flush(&mut book, &path, now + Duration::from_secs(2), false);
        let later = load_at(&path);
        assert_eq!(later.rows[0].slots[1], 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_loadout_file_caps_at_thirty_two() {
        let dir = temp_dir("cap");
        let path = dir.join("A-B.txt");
        let mut text = String::from("V1\n");
        for i in 0..33 {
            text.push_str(&format!("L\tSet{i:02}\t{}\n", "00".repeat(14)));
        }
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, text).unwrap();
        let loaded = load_at(&path);
        assert!(!loaded.bad);
        assert_eq!(loaded.rows.len(), 32);
        assert!(path.is_file(), "a long file is capped, not set aside");
        let mut book = Book::default();
        for _ in 0..32 {
            insert_current(&mut book, [1; 14]).unwrap();
        }
        assert!(insert_current(&mut book, [1; 14]).is_err());
        assert_eq!(book.rows.len(), 32);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_loadout_file_is_set_aside() {
        let dir = temp_dir("bad");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("A-B.txt");
        std::fs::write(&path, b"nope\nL\tStorm\t0000000000000000000000000000\n").unwrap();
        let bad = load_at(&path);
        assert!(bad.bad);
        assert!(bad.rows.is_empty());
        assert!(!bad.hold);
        let mut aside_name = path.as_os_str().to_owned();
        aside_name.push(".bad");
        let aside = std::path::PathBuf::from(aside_name);
        assert!(aside.is_file());
        assert!(!path.exists());
        std::fs::write(&path, b"V1\nL\tStorm\tzz\n").unwrap();
        let bad = load_at(&path);
        assert!(bad.bad);
        assert!(aside.is_file());
        let huge = vec![b'x'; FILE_CAP as usize + 8];
        std::fs::write(&path, huge).unwrap();
        let bad = load_at(&path);
        assert!(bad.bad);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_set_aside_file_can_be_saved_again() {
        let dir = temp_dir("fresh");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("A-B.txt");
        std::fs::write(&path, b"nope\n").unwrap();
        let mut book = load_at(&path);
        assert!(book.bad && !book.hold);
        assert!(book.rows.is_empty());
        assert!(insert_current(&mut book, [1; 14]).is_ok());
        assert!(rename_at(&mut book, 0, "Storm").is_ok());
        assert!(book.dirty);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_set_aside_keeps_saving_off() {
        let dir = temp_dir("hold");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("A-B.txt");
        std::fs::write(&path, b"nope\n").unwrap();
        let mut aside_name = path.as_os_str().to_owned();
        aside_name.push(".bad");
        std::fs::create_dir(PathBuf::from(aside_name)).unwrap();
        let mut book = load_at(&path);
        assert!(book.bad && book.hold);
        assert!(insert_current(&mut book, [1; 14]).is_err());
        assert!(rename_at(&mut book, 0, "Storm").is_err());
        assert!(!delete_at(&mut book, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_save_waits_for_the_gap() {
        let dir = temp_dir("retry");
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("not-a-dir");
        std::fs::write(&blocker, b"x").unwrap();
        let path = blocker.join("A-B.txt");
        let mut book = Book::default();
        insert_current(&mut book, [1; 14]).unwrap();
        let now = Instant::now();
        flush(&mut book, &path, now, false);
        assert!(book.dirty, "the write failed");
        let stamped = book.saved_at.expect("the attempt is recorded");
        flush(&mut book, &path, now + Duration::from_millis(10), false);
        assert_eq!(book.saved_at, Some(stamped), "the next frame does not try again");
        flush(&mut book, &path, now + Duration::from_secs(2), false);
        assert!(book.saved_at.is_some_and(|t| t > stamped));
        assert!(book.dirty);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_name_clips_on_the_small_panel() {
        let samples = [([1240u32, 1080], 2.5), ([1080, 1920], 3.0), ([800, 480], 2.0)];
        let mut widths = Vec::new();
        for (px, density) in samples {
            let l = thor_logic::screen_layout(px, density);
            let g = layout(l.body, l.target, l.gap, l.size, 2, 8, 1, 0.0, 0.0);
            let row = g.job.first().expect("a job row");
            let name_w = (row.rect[2] - 8.0).max(1.0);
            let long = "A".repeat(80);
            let shown = clip_glyphs(&long, name_w, 8.0);
            assert!(shown.chars().count() as f32 * 8.0 <= name_w + 0.1, "{px:?} {shown}");
            assert!(shown.chars().count() < long.chars().count(), "the name is cut to the row on {px:?}");
            widths.push(shown.chars().count());
        }
        assert!(widths.iter().all(|n| *n < 80), "each panel clips the name: {widths:?}");
    }
}
