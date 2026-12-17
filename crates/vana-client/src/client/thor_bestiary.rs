//! What this character has seen and defeated, per monster kind, and what those kills dropped.
//!
//! A kind is a name in a zone. Seen means it was in the entity list or on Wide Scan. Defeated
//! follows LandSandBoat's battle messages (`data/enums/msg_basic.yaml`, `CMobEntity::Die`,
//! `CCharEntity::Die`): 6 is "<actor> defeats <target>" with the actor the last attacker and the
//! target the mob; 20 is "<target> falls to the ground" with the actor the dying entity itself
//! (no last attacker, which is how a damage-over-time tick kills); 97 is "<target> was defeated
//! by <actor>" and the target is the player. A drop is one new treasure-pool add (s2c 0x0D2)
//! from a mob this client counted a defeat for, within about ten seconds of that defeat. The
//! record sits beside the config, one file per character.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::World;
use super::gmdata::{self, Catalog};

const KIND_CAP: usize = 4096;
const NAME_CAP: usize = 48;
/// Item ids remembered per monster. A new id past this is ignored; one already stored still counts.
const DROP_CAP: usize = 32;
/// Gil in the pool is item 65535. The Gold field of s2c 0x0D2 is the same drop.
pub const GIL: u16 = 65535;
/// One saved line: `S`, a zone, a name of `NAME_CAP` chars (four bytes each), a defeat count,
/// the first defeat, the last defeat and the first time it was seen. The last two dates are
/// optional, so a file written before them still loads. `D` lines after it are item id and count.
const LINE_CAP: usize = 2 + 1 + 5 + 1 + NAME_CAP * 4 + 1 + 10 + 1 + 10 + 1 + 10 + 1 + 10 + 1;
const DROP_LINE: usize = 2 + 1 + 5 + 1 + 10 + 1;
const FILE_CAP: u64 = 16 + (KIND_CAP * (LINE_CAP + DROP_CAP * DROP_LINE)) as u64;
const SAVE_GAP: Duration = Duration::from_secs(1);
const OBSERVE_GAP: Duration = Duration::from_secs(1);
const FALLEN_CAP: usize = 64;
const PENDING_CAP: usize = 128;
const GOLD_CAP: usize = 64;
/// How long a defeat and its 0x0D2 may arrive apart. Past this the entity id is a respawn, and a
/// gil packet is a later kill rather than a resend. LandSandBoat emits both from `CMobEntity::Die`.
const DROP_WINDOW: Duration = Duration::from_secs(10);

/// Whether this message is a defeat we record.
///
/// `actor_ours` is message 6's last attacker (you, your party, or your pet). `claim_ours` is
/// message 20's claim (you or your party). Message 97 is the player's own death and never counts.
/// `actor_is_target` is the layout LSB uses for message 20 (the mob, or the player, is both).
pub fn counts_defeat(
    message: u16,
    actor_ours: bool,
    target_is_mob: bool,
    actor_is_target: bool,
    claim_ours: bool,
) -> bool {
    match message {
        6 => actor_ours && target_is_mob,
        20 => target_is_mob && actor_is_target && claim_ours,
        _ => false,
    }
}

/// A monster in the entity list counts as seen. A player or NPC does not.
pub fn from_entity(mob: bool) -> bool {
    mob
}

/// Wide Scan kind 2 is a monster.
pub fn from_scan(kind: u8) -> bool {
    kind == 2
}

#[derive(Clone, Debug, PartialEq)]
struct Kind {
    zone: u16,
    name: String,
    defeats: u32,
    /// First defeat, `YYYY-MM-DD`. Empty until the first one.
    first: String,
    /// Last defeat. Empty on a file saved before this field existed.
    last: String,
    /// First time this kind was seen. Empty on a file saved before this field existed.
    seen: String,
    /// Item id to how many pool adds this client counted. At most [`DROP_CAP`] ids.
    drops: Vec<(u16, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    kinds: Vec<Kind>,
    /// `(zone, ascii-lowercase name)` to the row in `kinds`.
    index: HashMap<(u16, String), usize>,
    dirty: bool,
    seq: u64,
    who: String,
    path: PathBuf,
    saved_at: Option<Instant>,
    looked: Option<Instant>,
    /// The file on disk could not be read and was renamed aside. The tab says so.
    bad: bool,
    /// Do not write: a read failed and the old file is still at `path`.
    hold: bool,
    /// A mob this client just counted a defeat for. Not saved. The pool packet often arrives after
    /// the defeat line, and sometimes before it. Older than [`DROP_WINDOW`] it is ignored.
    fallen: Vec<Fallen>,
    /// Pool adds seen before that mob's defeat line. Not saved. Same window as `fallen`.
    pending: Vec<Pending>,
    /// A gil-only Gold field already counted for one dropper. A resend of that packet does not
    /// add it twice. Another kill, or another mob in the same second, does.
    gold_seen: Vec<GoldSeen>,
    /// Zone the waiting defeats belong to. A change drops them: entity ids start again.
    live_zone: u16,
    /// Next death id for gil dedup. A counter, not a clock, so two notes in one instant differ.
    episode: u64,
    /// When set, drop timing uses this instead of [`Instant::now`]. Tests move it.
    clock: Option<Instant>,
    /// Levels from `/check`. Not saved. A newer check replaces the row for that id.
    checks: Vec<MobCheck>,
    check_seq: u64,
}

#[derive(Clone, Debug)]
struct MobCheck {
    id: u32,
    index: u16,
    level: u8,
    seq: u64,
}

#[derive(Clone, Debug)]
struct Fallen {
    id: u32,
    zone: u16,
    name: String,
    /// Last time this id was noted. A repeat note refreshes the window.
    at: Instant,
    /// Which death the gil key belongs to. A further kill replaces it; a repeat note does not,
    /// until that death has already taken a drop.
    born: u64,
    /// A pool add was stored for this death, so the next note is another kill.
    credited: bool,
}

#[derive(Clone, Debug)]
struct Pending {
    id: u32,
    zone: u16,
    item: u16,
    at: Instant,
}

#[derive(Clone, Debug)]
struct GoldSeen {
    dropper: u32,
    slot: u8,
    start: u32,
    gold: u16,
    at: Instant,
    /// [`Fallen::born`] this amount was counted for. None until the defeat line arrives.
    episode: Option<u64>,
}

impl Book {
    pub fn generation(&self) -> u64 {
        self.seq
    }

    /// Mixed into the page key so a file kept aside redraws the note.
    pub fn mark(&self) -> u64 {
        u64::from(self.bad) | u64::from(self.hold) << 1
    }

    pub fn seen(&self, zone: u16, name: &str) -> bool {
        self.find(zone, name).is_some()
    }

    pub fn defeats(&self, zone: u16, name: &str) -> u32 {
        self.find(zone, name).map(|k| k.defeats).unwrap_or(0)
    }

    /// Drops for this kind, most frequent first. Empty when it has not been seen.
    pub fn drop_rows(&self, zone: u16, name: &str) -> Vec<(u16, u32)> {
        self.find(zone, name).map(|k| sorted_drops(&k.drops)).unwrap_or_default()
    }

    pub fn seen_count(&self) -> usize {
        self.kinds.len()
    }

    pub fn defeated_count(&self) -> usize {
        self.kinds.iter().filter(|k| k.defeats > 0).count()
    }

    /// Remember a `/check` level for this mob. Not written to the record. A later check replaces it.
    pub fn note_check(&mut self, id: u32, index: u16, level: u8) {
        if level == 0 {
            return;
        }
        self.check_seq = self.check_seq.wrapping_add(1).max(1);
        self.checks.retain(|c| c.id != id);
        if self.checks.len() >= 8 {
            self.checks.remove(0);
        }
        self.checks.push(MobCheck { id, index, level, seq: self.check_seq });
    }

    /// `(level, seq)` for the last check of this id and index. `seq` moves when a new check arrives.
    pub fn check_of(&self, id: u32, index: u16) -> Option<(u8, u64)> {
        self.checks.iter().rev().find(|c| c.id == id && c.index == index && c.level > 0).map(|c| (c.level, c.seq))
    }

    fn find(&self, zone: u16, name: &str) -> Option<&Kind> {
        let at = *self.index.get(&index_key(zone, name))?;
        self.kinds.get(at)
    }

    fn find_mut(&mut self, zone: u16, name: &str) -> Option<&mut Kind> {
        let at = *self.index.get(&index_key(zone, name))?;
        self.kinds.get_mut(at)
    }

    /// Records a kind that was on screen or on Wide Scan. A bad name is ignored.
    /// A kind already recorded does not allocate a row (the lookup key is the only new string).
    pub fn see(&mut self, zone: u16, name: &str) {
        self.note_seen(zone, name, "");
    }

    /// Like [`Self::see`], and keeps `when` as the first-seen date when that date is still empty
    /// and this kind has not already been defeated.
    fn note_seen(&mut self, zone: u16, name: &str, when: &str) {
        let when = clean_date(when);
        let name = name.trim();
        if !name_ok(name) {
            return;
        }
        let key = index_key(zone, name);
        if let Some(&at) = self.index.get(&key) {
            if when.is_empty() {
                return;
            }
            // An older line already has a defeat and a blank seen date. Filling it now would
            // put First seen after First defeated. The card shows "-" instead.
            if let Some(kind) = self.kinds.get_mut(at)
                && seen_is_open(kind)
            {
                kind.seen = when;
                self.dirty = true;
                self.seq = self.seq.wrapping_add(1);
            }
            return;
        }
        if self.kinds.len() >= KIND_CAP {
            return;
        }
        let at = self.kinds.len();
        self.kinds.push(Kind {
            zone,
            name: name.to_string(),
            defeats: 0,
            first: String::new(),
            last: String::new(),
            seen: when,
            drops: Vec::new(),
        });
        self.index.insert(key, at);
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1);
    }

    /// A kill of a kind we accept. The first one keeps its date. Each one updates the last date.
    pub fn defeat(&mut self, zone: u16, name: &str, date: &str) {
        let name = name.trim();
        if !name_ok(name) {
            return;
        }
        if self.find(zone, name).is_none() {
            self.see(zone, name);
        }
        let Some(kind) = self.find_mut(zone, name) else { return };
        let date = clean_date(date);
        // Read this before the count moves. A new kind takes the defeat date as first seen.
        // An older line that already has defeats keeps a blank seen date.
        let open = seen_is_open(kind);
        kind.defeats = kind.defeats.saturating_add(1);
        if kind.first.is_empty() {
            kind.first = date.clone();
        }
        if !date.is_empty() {
            kind.last = date.clone();
        }
        if open {
            kind.seen = date;
        }
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1);
    }

    /// One made-up battle event, in LSB's actor and target roles. See [`counts_defeat`].
    pub fn apply(
        &mut self,
        zone: u16,
        name: &str,
        message: u16,
        actor_ours: bool,
        target_is_mob: bool,
        actor_is_target: bool,
        claim_ours: bool,
        date: &str,
    ) {
        if counts_defeat(message, actor_ours, target_is_mob && !name.is_empty(), actor_is_target, claim_ours) {
            self.defeat(zone, name, date);
        }
    }

    /// The mob `id` just died in `zone`. A pool add that arrived first is counted now.
    /// A repeat for the same id refreshes the window. Once that death has taken a drop, the
    /// repeat is another kill, so a gil packet with the same slot and amount counts again.
    fn note_fallen(&mut self, id: u32, zone: u16, name: &str) {
        let name = name.trim();
        if id == 0 || zone == 0 || !name_ok(name) {
            return;
        }
        let now = self.now();
        self.prune(now);
        let renew = self.fallen.iter().find(|row| row.id == id).is_some_and(|row| row.credited);
        let renewed = renew.then(|| self.bump_episode());
        if let Some(row) = self.fallen.iter_mut().find(|row| row.id == id) {
            if let Some(born) = renewed {
                row.born = born;
                row.credited = false;
            }
            row.at = now;
            row.zone = zone;
            row.name = name.to_string();
        } else {
            if self.fallen.len() >= FALLEN_CAP {
                self.fallen.remove(0);
            }
            let born = self.bump_episode();
            self.fallen.push(Fallen { id, zone, name: name.to_string(), at: now, born, credited: false });
        }
        let born = self.fallen.iter().find(|row| row.id == id).map(|row| row.born);
        if let Some(born) = born {
            for row in &mut self.gold_seen {
                if row.dropper == id && row.episode.is_none() {
                    row.episode = Some(born);
                }
            }
        }
        self.take_pending(id, zone, name, now);
    }

    /// One new pool add, or a gil amount in the Gold field. A chest, or a dropper this client
    /// did not see die, is not counted. A drop that arrives before the defeat line is held.
    /// Past [`DROP_WINDOW`] neither the death nor the held add still counts.
    fn offer_drop(
        &mut self,
        zone_now: u16,
        dropper: u32,
        container: bool,
        item: u16,
        gold: u16,
        slot: u8,
        start: u32,
        new_slot: bool,
    ) -> bool {
        if container || dropper == 0 || zone_now == 0 {
            return false;
        }
        let now = self.now();
        self.prune(now);
        // Resolve the dropper before any gil key is stored. A packet we reject never takes one,
        // and another mob's packet cannot match this dropper's key.
        let fallen = self.fallen_name(dropper, zone_now, now);
        let mut add = Vec::new();
        if new_slot && item != 0 {
            add.push(item);
        }
        let gil_only = item == 0 && gold > 0;
        if gold > 0 && item != GIL {
            let fresh = if gil_only { self.gold_fresh(dropper, slot, start, gold, zone_now, now) } else { new_slot };
            if fresh {
                add.push(GIL);
            }
        }
        if add.is_empty() {
            return false;
        }
        if gil_only {
            self.remember_gold(dropper, slot, start, gold, zone_now, now);
        }
        if let Some(name) = fallen {
            let mut stored = false;
            for item in add {
                stored |= self.add_drop(zone_now, &name, item);
            }
            if stored {
                self.mark_credited(dropper);
            }
            return stored;
        }
        for item in add {
            self.hold_drop(dropper, zone_now, item, now);
        }
        false
    }

    /// The zone the player is in now. Leaving one drops defeats and pool adds that were waiting.
    fn entered(&mut self, zone: u16) {
        if zone == 0 {
            return;
        }
        self.prune(self.now());
        if self.live_zone != 0 && self.live_zone != zone {
            self.fallen.clear();
            self.pending.clear();
            self.gold_seen.clear();
        }
        self.live_zone = zone;
    }

    fn now(&self) -> Instant {
        self.clock.unwrap_or_else(Instant::now)
    }

    #[cfg(test)]
    fn set_clock(&mut self, now: Instant) {
        self.clock = Some(now);
    }

    fn prune(&mut self, now: Instant) {
        self.fallen.retain(|row| within_window(row.at, now));
        self.pending.retain(|row| within_window(row.at, now));
        self.gold_seen.retain(|row| within_window(row.at, now));
    }

    fn fallen_name(&self, id: u32, zone: u16, now: Instant) -> Option<String> {
        self.fallen
            .iter()
            .find(|row| row.id == id && row.zone == zone && within_window(row.at, now))
            .map(|row| row.name.clone())
    }

    fn hold_drop(&mut self, id: u32, zone: u16, item: u16, now: Instant) {
        if self.pending.len() >= PENDING_CAP {
            self.pending.remove(0);
        }
        self.pending.push(Pending { id, zone, item, at: now });
    }

    fn take_pending(&mut self, id: u32, zone: u16, name: &str, now: Instant) {
        let mut left = Vec::new();
        let mut add = Vec::new();
        for row in self.pending.drain(..) {
            if !within_window(row.at, now) {
                continue;
            }
            if row.id == id && row.zone == zone {
                add.push(row.item);
            } else {
                left.push(row);
            }
        }
        self.pending = left;
        let mut stored = false;
        for item in add {
            stored |= self.add_drop(zone, name, item);
        }
        if stored {
            self.mark_credited(id);
        }
    }

    fn mark_credited(&mut self, id: u32) {
        if let Some(row) = self.fallen.iter_mut().find(|row| row.id == id) {
            row.credited = true;
        }
    }

    fn bump_episode(&mut self) -> u64 {
        self.episode = self.episode.wrapping_add(1);
        self.episode
    }

    fn episode_of(&self, id: u32, zone: u16, now: Instant) -> Option<u64> {
        self.fallen
            .iter()
            .find(|row| row.id == id && row.zone == zone && within_window(row.at, now))
            .map(|row| row.born)
    }

    fn gold_fresh(&self, dropper: u32, slot: u8, start: u32, gold: u16, zone: u16, now: Instant) -> bool {
        let episode = self.episode_of(dropper, zone, now);
        !self.gold_seen.iter().any(|row| {
            row.dropper == dropper
                && row.slot == slot
                && row.start == start
                && row.gold == gold
                && row.episode == episode
                && within_window(row.at, now)
        })
    }

    fn remember_gold(&mut self, dropper: u32, slot: u8, start: u32, gold: u16, zone: u16, now: Instant) {
        if !self.gold_fresh(dropper, slot, start, gold, zone, now) {
            return;
        }
        self.gold_seen.retain(|row| within_window(row.at, now));
        if self.gold_seen.len() >= GOLD_CAP {
            self.gold_seen.remove(0);
        }
        let episode = self.episode_of(dropper, zone, now);
        self.gold_seen.push(GoldSeen { dropper, slot, start, gold, at: now, episode });
    }

    fn add_drop(&mut self, zone: u16, name: &str, item: u16) -> bool {
        let Some(at) = self.index.get(&index_key(zone, name)).copied() else { return false };
        let stored = self.kinds.get_mut(at).is_some_and(|kind| store_drop(&mut kind.drops, item, 1));
        if !stored {
            return false;
        }
        self.dirty = true;
        self.seq = self.seq.wrapping_add(1);
        true
    }
}

fn within_window(at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(at) < DROP_WINDOW
}

fn index_key(zone: u16, name: &str) -> (u16, String) {
    (zone, name.trim().to_ascii_lowercase())
}

fn name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= NAME_CAP && !name.chars().any(|c| c.is_control() || c == '\t')
}

/// Adds `count` to `item`, or stores a new id until [`DROP_CAP`].
fn store_drop(drops: &mut Vec<(u16, u32)>, item: u16, count: u32) -> bool {
    if item == 0 || count == 0 {
        return false;
    }
    if let Some(row) = drops.iter_mut().find(|row| row.0 == item) {
        row.1 = row.1.saturating_add(count);
        return true;
    }
    if drops.len() >= DROP_CAP {
        return false;
    }
    drops.push((item, count));
    true
}

fn parse_drop(rest: &str) -> Option<(u16, u32)> {
    let mut cols = rest.split('\t');
    let item = cols.next()?.parse().ok()?;
    let count = cols.next()?.parse().ok()?;
    if cols.next().is_some() {
        return None;
    }
    Some((item, count))
}

fn clean_date(date: &str) -> String {
    date.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect()
}

/// A first-seen date may be written only while the kind has none, and no defeat yet.
fn seen_is_open(kind: &Kind) -> bool {
    kind.seen.is_empty() && kind.first.is_empty() && kind.defeats == 0
}

/// `who` is `clean(world)-clean(name)`. Compared without building a new string.
fn who_matches(who: &str, world: &str, name: &str) -> bool {
    let Some(rest) = eat_alnum(who, world) else { return false };
    let Some(rest) = rest.strip_prefix('-') else { return false };
    eat_alnum(rest, name) == Some("")
}

fn eat_alnum<'a>(mut rest: &'a str, raw: &str) -> Option<&'a str> {
    for c in raw.chars().filter(|c| c.is_ascii_alphanumeric()) {
        let mut chars = rest.chars();
        if chars.next() != Some(c) {
            return None;
        }
        rest = chars.as_str();
    }
    Some(rest)
}

fn clean_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// `thor-bestiary/{world}-{character}.txt` beside the config file.
pub fn record_path(world: &str, name: &str) -> PathBuf {
    let parent = crate::config::config_path().parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    parent.join("thor-bestiary").join(format!("{}-{}.txt", clean_key(world), clean_key(name)))
}

fn header_ok(text: &str) -> bool {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).is_some_and(|l| l == "V1")
}

/// Moves `path` to `path.bad` so a later save cannot replace it. False when the rename failed.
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
    // The monster the following `D` lines belong to. A bad `S` line clears it.
    let mut attach: Option<usize> = None;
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
        if let Some(rest) = line.strip_prefix("D\t") {
            if let Some(at) = attach
                && let Some((item, count)) = parse_drop(rest)
                && let Some(kind) = book.kinds.get_mut(at)
            {
                store_drop(&mut kind.drops, item, count);
            }
            continue;
        }
        let mut cols = line.split('\t');
        if cols.next() != Some("S") {
            continue;
        }
        let Ok(zone) = cols.next().unwrap_or("").parse::<u16>() else {
            attach = None;
            continue;
        };
        let name = cols.next().unwrap_or("");
        let defeats: u32 = cols.next().unwrap_or("0").parse().unwrap_or(0);
        let first = cols.next().unwrap_or("");
        // Missing columns are an older file. A column past first-seen is not this format.
        let last = cols.next().unwrap_or("");
        let seen_on = cols.next().unwrap_or("");
        if cols.next().is_some() {
            attach = None;
            continue;
        }
        book.see(zone, name);
        let at = book.index.get(&index_key(zone, name)).copied();
        if let Some(at) = at
            && let Some(kind) = book.kinds.get_mut(at)
        {
            if defeats > 0 {
                kind.defeats = defeats;
                kind.first = clean_date(first);
                kind.last = clean_date(last);
            }
            kind.seen = clean_date(seen_on);
            attach = Some(at);
        } else {
            attach = None;
        }
    }
    book.dirty = false;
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
    for kind in &book.kinds {
        text.push_str(&format!(
            "S\t{}\t{}\t{}\t{}\t{}\t{}\n",
            kind.zone, kind.name, kind.defeats, kind.first, kind.last, kind.seen
        ));
        for &(item, count) in kind.drops.iter().take(DROP_CAP) {
            if item != 0 && count > 0 {
                text.push_str(&format!("D\t{item}\t{count}\n"));
            }
        }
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

fn today() -> String {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    match crate::dat::msgfmt::earth_parts(unix) {
        Some(p) => format!("{:04}-{:02}-{:02}", p[0], p[1], p[2]),
        None => String::new(),
    }
}

fn ours(w: &World, actor: u32, actor_index: u16) -> bool {
    if actor == w.my_id {
        return true;
    }
    if w.my_pet != 0 && actor_index == w.my_pet {
        return true;
    }
    w.party.party().any(|m| m.id == actor)
}

/// Loads this character's file once. A kill that arrives before the first look must not write an
/// empty book over the saved record.
fn ensure_loaded(w: &mut World) {
    if w.name.is_empty() || who_matches(&w.bestiary.who, &w.world_name, &w.name) {
        return;
    }
    if w.bestiary.dirty && !w.bestiary.path.as_os_str().is_empty() {
        let path = w.bestiary.path.clone();
        let _ = save_at(&path, &w.bestiary);
    }
    let path = record_path(&w.world_name, &w.name);
    let mut loaded = load_at(&path);
    loaded.who = format!("{}-{}", clean_key(&w.world_name), clean_key(&w.name));
    loaded.path = path;
    w.bestiary = loaded;
}

/// Seen mobs in this zone, from the entity list and Wide Scan. At most once a second, and not
/// when the Bestiary tab is hidden. A kind already in the book does not add a row.
/// Desktop play does not write the record; the companion is the handheld build.
pub fn observe(w: &mut World, tab_on: bool) {
    #[cfg(not(any(test, target_os = "android")))]
    {
        let _ = (w, tab_on);
        return;
    }
    #[cfg(any(test, target_os = "android"))]
    {
        if w.name.is_empty() {
            return;
        }
        ensure_loaded(w);
        w.bestiary.entered(w.pos_zone);
        if !tab_on || w.pos_zone == 0 {
            return;
        }
        let now = Instant::now();
        if w.bestiary.looked.is_some_and(|t| now.saturating_duration_since(t) < OBSERVE_GAP) {
            return;
        }
        w.bestiary.looked = Some(now);
        let zone = w.pos_zone;
        let date = today();
        let mut book = std::mem::take(&mut w.bestiary);
        for e in w.entities.values() {
            if from_entity(e.mob) {
                book.note_seen(zone, &e.name, &date);
            }
        }
        for e in w.scan.entries.values() {
            if from_scan(e.kind) {
                book.note_seen(zone, &e.name, &date);
            }
        }
        if book.dirty {
            let path = book.path.clone();
            flush(&mut book, &path, now, false);
        }
        w.bestiary = book;
    }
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

fn claim_ours(w: &World, claim: u32) -> bool {
    claim != 0 && (claim == w.my_id || w.party.party().any(|m| m.id == claim))
}

/// A defeat message. Message 6 counts when the actor is us and the target is still that mob.
/// Message 20 counts when the mob itself is the actor and the target, and the claim is ours.
/// Message 97 is our death and does not count. A `/check` (messages 170..=178) stores `param`
/// as that mob's level. It is not a defeat.
pub fn on_battle(
    w: &mut World,
    actor: u32,
    actor_index: u16,
    target: u32,
    target_index: u16,
    message: u16,
    param: i32,
) {
    // The same defeat the record below counts. Blue confirms a teacher from it on every build;
    // this function's own write stays on Android.
    super::thor_blue::on_fell(w, actor, actor_index, target, message);
    #[cfg(not(any(test, target_os = "android")))]
    {
        let _ = (w, actor, actor_index, target, target_index, message, param);
        return;
    }
    #[cfg(any(test, target_os = "android"))]
    {
        if let Some(level) = check_level(message, param) {
            let ent = w.entities.get(&target);
            let mob = ent.is_none_or(|e| e.mob);
            if mob {
                let index = ent.map(|e| e.index).unwrap_or(target_index);
                w.bestiary.note_check(target, index, level);
            }
        }
        if !matches!(message, 6 | 20) || w.name.is_empty() || w.pos_zone == 0 {
            return;
        }
        let Some(ent) = w.entities.get(&target) else { return };
        if !ent.mob || ent.name.is_empty() {
            return;
        }
        let name = ent.name.clone();
        let claim = ent.claim;
        let actor_ours = ours(w, actor, actor_index);
        let ours_claim = claim_ours(w, claim);
        if !counts_defeat(message, actor_ours, true, actor == target, ours_claim) {
            return;
        }
        ensure_loaded(w);
        w.bestiary.entered(w.pos_zone);
        let date = today();
        w.bestiary.defeat(w.pos_zone, &name, &date);
        // After the row exists, so a pool packet that arrived first can be stored.
        w.bestiary.note_fallen(target, w.pos_zone, &name);
        let path = w.bestiary.path.clone();
        flush(&mut w.bestiary, &path, Instant::now(), true);
    }
}

/// A treasure-pool packet. Counts a new add from a mob this client defeated in the last few
/// seconds. A resend of the same slot, a chest or coffer, and a dropper we never saw die do not
/// count. Gil in the Gold field counts as [`GIL`]. Saved on the same path as a defeat, not every frame.
pub fn on_pool(
    w: &mut World,
    dropper: u32,
    container: bool,
    item: u16,
    gold: u16,
    slot: u8,
    start: u32,
    new_slot: bool,
) {
    #[cfg(not(any(test, target_os = "android")))]
    {
        let _ = (w, dropper, container, item, gold, slot, start, new_slot);
    }
    #[cfg(any(test, target_os = "android"))]
    {
        if w.name.is_empty() || w.pos_zone == 0 {
            return;
        }
        ensure_loaded(w);
        w.bestiary.entered(w.pos_zone);
        if !w.bestiary.offer_drop(w.pos_zone, dropper, container, item, gold, slot, start, new_slot) {
            return;
        }
        let path = w.bestiary.path.clone();
        flush(&mut w.bestiary, &path, Instant::now(), true);
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub unseen: bool,
    /// The monster's name, or `???` when it has not been seen.
    pub name: String,
    /// `x12` when defeated, `seen` when only seen, empty when unseen.
    pub status: String,
    pub zone: u16,
}

/// The short mark on the right of a row. Family, zone and level stay on the card.
pub fn row_status(defeats: u32) -> String {
    if defeats > 0 { format!("x{defeats}") } else { "seen".into() }
}

#[derive(Clone, Debug)]
pub struct View {
    pub head: String,
    pub note: String,
    pub families: Vec<String>,
    pub rows: Vec<Row>,
}

/// The page for these filters. `family` 0 is every family. Current zone's rows come first.
pub fn view(book: &Book, cat: Option<&Catalog>, zone: u16, all_zones: bool, family: usize, nm_only: bool) -> View {
    let mut families = vec!["All".to_string()];
    if let Some(cat) = cat {
        let mut names: Vec<String> = cat
            .all_mobs()
            .iter()
            .filter(|m| all_zones || m.zone == zone)
            .filter(|m| !m.family.is_empty())
            .map(|m| m.family.clone())
            .collect();
        names.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
        names.dedup();
        families.extend(names);
    }
    let family_name = families.get(family).cloned().unwrap_or_else(|| "All".into());
    let want_family = family != 0 && family_name != "All";
    let mut rows = Vec::new();
    let mut seen_n = 0usize;
    let mut dead_n = 0usize;
    let mut zone_seen = 0usize;
    let mut zone_dead = 0usize;
    let mut total = 0usize;
    let mut zone_total = 0usize;
    // Header counts are the whole record and this zone. Family, NM and zone filters change the rows only.
    if let Some(cat) = cat {
        for m in cat.all_mobs() {
            total += 1;
            let kind = book.find(m.zone, &m.name);
            let seen = kind.is_some();
            let defeats = kind.map(|k| k.defeats).unwrap_or(0);
            if seen {
                seen_n += 1;
            }
            if defeats > 0 {
                dead_n += 1;
            }
            if m.zone == zone {
                zone_total += 1;
                if seen {
                    zone_seen += 1;
                }
                if defeats > 0 {
                    zone_dead += 1;
                }
            }
        }
        let mut mobs: Vec<&gmdata::Mob> = cat
            .all_mobs()
            .iter()
            .filter(|m| all_zones || m.zone == zone)
            .filter(|m| !nm_only || m.nm)
            .filter(|m| !want_family || m.family.eq_ignore_ascii_case(&family_name))
            .collect();
        mobs.sort_by(|a, b| {
            (a.zone != zone)
                .cmp(&(b.zone != zone))
                .then(a.zone.cmp(&b.zone))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        for m in mobs {
            let kind = book.find(m.zone, &m.name);
            if kind.is_none() {
                rows.push(Row { unseen: true, name: "???".into(), status: String::new(), zone: m.zone });
                continue;
            }
            let defeats = kind.map(|k| k.defeats).unwrap_or(0);
            rows.push(Row { unseen: false, name: m.name.clone(), status: row_status(defeats), zone: m.zone });
        }
    } else {
        for k in &book.kinds {
            total += 1;
            seen_n += 1;
            if k.defeats > 0 {
                dead_n += 1;
            }
            if k.zone == zone {
                zone_total += 1;
                zone_seen += 1;
                if k.defeats > 0 {
                    zone_dead += 1;
                }
            }
        }
        let mut kinds: Vec<&Kind> = book.kinds.iter().filter(|k| (all_zones || k.zone == zone) && !nm_only).collect();
        kinds.sort_by(|a, b| {
            (a.zone != zone)
                .cmp(&(b.zone != zone))
                .then(a.zone.cmp(&b.zone))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        for k in kinds {
            rows.push(Row { unseen: false, name: k.name.clone(), status: row_status(k.defeats), zone: k.zone });
        }
    }
    let head = if cat.is_some() {
        format!(
            "Seen {seen_n}/{total}  Defeated {dead_n}/{total}  This zone {zone_seen}/{zone_total}  Defeated {zone_dead}"
        )
    } else {
        format!("Seen {seen_n}  Defeated {dead_n}  This zone {zone_seen}  Defeated {zone_dead}")
    };
    let mut note = String::new();
    if book.bad {
        note.push_str("The old record could not be read and was kept aside. ");
    } else if book.hold {
        note.push_str("The old record could not be read, so it was left in place. ");
    }
    if cat.is_none() {
        note.push_str("Monster families need gm-data, see README.");
    }
    View { head, note, families, rows }
}

/// The filter row above the list, and the list under it.
pub fn bar(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [[f32; 4]; 3]) {
    let h = target.min((body[3] - gap).max(1.0) * 0.4).max(1.0);
    let y = body[1];
    let list_y = y + h + gap;
    let list = [body[0], list_y, body[2], (body[1] + body[3] - list_y).max(1.0)];
    let w = ((body[2] - gap * 2.0) / 3.0).max(1.0);
    let mut buttons = [[0.0; 4]; 3];
    for i in 0..3 {
        buttons[i] = [body[0] + (w + gap) * i as f32, y, w, h];
    }
    (list, buttons)
}

pub const FILTERS: [&str; 3] = ["Zone", "Family", "NMs"];

/// One list row. Matches the paint: a row that is not fully inside the list is not drawn.
pub fn row_height(target: f32) -> f32 {
    (target * 0.9).max(24.0)
}

pub fn list_content_h(slots: usize, row_h: f32) -> f32 {
    4.0 + slots as f32 * row_h
}

pub fn row_rect(list: [f32; 4], row_h: f32, scroll: f32, slot: usize) -> Option<[f32; 4]> {
    let y = list[1] + 4.0 + slot as f32 * row_h - scroll;
    if y >= list[1] - 0.4 && y + row_h <= list[1] + list[3] + 0.4 { Some([list[0], y, list[2], row_h]) } else { None }
}

/// What the detail card says. `None` when this kind has not been seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    pub title: String,
    pub family: String,
    /// This zone first, then every other zone that has the same name.
    pub zones: String,
    pub levels: String,
    pub nm: bool,
    pub defeats: u32,
    pub first: String,
    pub last: String,
    pub seen: String,
    /// Item id and how many times it dropped, most frequent first.
    pub drops: Vec<(u16, u32)>,
}

pub fn detail(book: &Book, cat: Option<&Catalog>, zone: u16, name: &str) -> Option<Detail> {
    let kind = book.find(zone, name)?;
    let title = kind.name.clone();
    let defeats = kind.defeats;
    let first = kind.first.clone();
    let last = kind.last.clone();
    let seen = kind.seen.clone();
    let drops = sorted_drops(&kind.drops);
    let mut family = String::new();
    let mut nm = false;
    let mut zone_names = Vec::new();
    let mut level_names = Vec::new();
    if let Some(cat) = cat {
        let mut mobs: Vec<&gmdata::Mob> =
            cat.all_mobs().iter().filter(|m| m.name.eq_ignore_ascii_case(&title)).collect();
        mobs.sort_by_key(|m| (m.zone != zone, m.zone));
        for m in mobs {
            if m.zone == zone {
                family.clone_from(&m.family);
                nm = m.nm;
            }
            zone_names.push(zone_label(Some(cat), m.zone));
            let span = gmdata::level_span(m.lo, m.hi);
            if !level_names.contains(&span) {
                level_names.push(span);
            }
        }
    }
    if zone_names.is_empty() {
        let mut ids: Vec<u16> =
            book.kinds.iter().filter(|k| k.name.eq_ignore_ascii_case(&title)).map(|k| k.zone).collect();
        ids.sort_by_key(|z| (*z != zone, *z));
        ids.dedup();
        for id in ids {
            zone_names.push(zone_label(None, id));
        }
    }
    Some(Detail {
        title,
        family,
        zones: zone_names.join(", "),
        levels: level_names.join(", "),
        nm,
        defeats,
        first,
        last,
        seen,
        drops,
    })
}

fn sorted_drops(drops: &[(u16, u32)]) -> Vec<(u16, u32)> {
    let mut rows: Vec<(u16, u32)> = drops.iter().copied().filter(|&(item, count)| item != 0 && count > 0).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rows
}

/// The name to print. The item table wins. Gil has no row there, so 65535 reads Gil.
pub fn drop_item_name(id: u16, table: Option<&str>) -> String {
    if let Some(name) = table.map(str::trim).filter(|s| !s.is_empty()) {
        return name.to_string();
    }
    if id == GIL { "Gil".into() } else { id.to_string() }
}

fn percent(count: u32, kills: u32) -> u32 {
    if kills == 0 {
        return 0;
    }
    ((u64::from(count) * 100) / u64::from(kills)) as u32
}

/// `Item name   k / N   (p%)`.
pub fn drop_rate(name: &str, count: u32, kills: u32) -> String {
    format!("{name}   {count} / {kills}   ({}%)", percent(count, kills))
}

/// The Drops section under the other lines. "No drops seen yet" is only when this kind has
/// defeats and nothing in the pool was counted.
pub fn drop_lines(d: &Detail, mut name_of: impl FnMut(u16) -> String) -> Vec<String> {
    let mut lines = vec![format!("Drops (from {} kills)", d.defeats)];
    if d.drops.is_empty() {
        if d.defeats > 0 {
            lines.push("No drops seen yet".into());
        }
        return lines;
    }
    for &(item, count) in &d.drops {
        lines.push(drop_rate(&name_of(item), count, d.defeats));
    }
    lines
}

fn zone_label(cat: Option<&Catalog>, id: u16) -> String {
    cat.and_then(|c| c.zone_name(id))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Zone {id}"))
}

fn date_text(date: &str) -> &str {
    if date.is_empty() { "-" } else { date }
}

/// Lines under the title. The drops band is not one of them.
pub struct CardCopy {
    pub title: String,
    pub lines: Vec<String>,
}

pub fn card_copy(d: &Detail) -> CardCopy {
    let mut lines = Vec::new();
    if !d.family.is_empty() {
        lines.push(format!("Family  {}", d.family));
    }
    if !d.zones.is_empty() {
        lines.push(format!("Zone  {}", d.zones));
    }
    if !d.levels.is_empty() {
        lines.push(format!("Level  {}", d.levels));
    }
    if d.nm {
        lines.push("NM".into());
    }
    lines.push(format!("Defeated  {}", d.defeats));
    lines.push(format!("First defeated  {}", date_text(&d.first)));
    lines.push(format!("Last defeated  {}", date_text(&d.last)));
    lines.push(format!("First seen  {}", date_text(&d.seen)));
    CardCopy { title: d.title.clone(), lines }
}

const TEXT_LINE: f32 = 16.0;

#[derive(Clone, Debug)]
pub struct CardLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    /// The width this line was wrapped to.
    pub width: f32,
}

/// The plate, in the same shape as the treasure item card. `y` on a line and on `drops` is the
/// unscrolled position. The first `title_n` lines stay put, beside the close control. The rest,
/// and the drop lines, scroll inside `body_clip`. `rows` is the count [`card_plate`] uses, so
/// the close control stays on the same plate the card draws.
#[derive(Clone, Debug)]
pub struct CardLayout {
    pub plate: [f32; 4],
    pub close: [f32; 4],
    /// Leading `lines` that are the title. They do not scroll.
    pub title_n: usize,
    /// Scrolling body and drops. Its top is under the title and under the close control.
    pub body_clip: [f32; 4],
    pub lines: Vec<CardLine>,
    pub drop_lines: Vec<CardLine>,
    /// The band the drop lines occupy. One text row when there are none yet.
    pub drops: [f32; 4],
    /// Argument for [`card_plate`]. The plate adds one row for the first drop line.
    pub rows: usize,
    pub content_h: f32,
    pub max_scroll: f32,
}

/// `text_lines` is the wrapped title and body, plus every drop row after the first. One more
/// row is kept for the first drop line.
pub fn card_plate(body: [f32; 4], target: f32, text_lines: usize) -> [f32; 4] {
    super::thor_logic::help_frame(body, target, text_lines.saturating_add(1).max(1))
}

/// The card's close control. The same square as an item card, so the painted X, a fresh
/// hit and the pad hand share one rectangle.
pub fn close_at(plate: [f32; 4], target: f32) -> [f32; 4] {
    super::thor_logic::help_close(plate, target)
}

fn wrap_rows(line: &str, width: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    let rows = super::thor_chat::wrap_text(line, width, measure);
    if rows.is_empty() { vec![String::new()] } else { rows }
}

pub fn card_layout(
    body: [f32; 4],
    target: f32,
    title: &str,
    lines: &[String],
    drops_text: &[String],
    measure: &mut dyn FnMut(&str) -> f32,
) -> CardLayout {
    let probe = card_plate(body, target, 1);
    let plate_w = probe[2];
    // The close control is never wider than the target or the plate, so the title stays clear of it.
    let close_w = target.min(plate_w);
    let title_w = (plate_w - close_w - 16.0).max(1.0);
    let body_w = (plate_w - 16.0).max(1.0);
    let wrapped_title =
        if title.is_empty() { Vec::new() } else { super::thor_chat::wrap_text(title, title_w, measure) };
    let mut wrapped_body = Vec::new();
    for line in lines {
        wrapped_body.extend(wrap_rows(line, body_w, measure));
    }
    let mut wrapped_drops = Vec::new();
    for line in drops_text {
        wrapped_drops.extend(wrap_rows(line, body_w, measure));
    }
    // card_plate keeps one row for the first drop line. Further drop rows are added here.
    let drop_rows = if wrapped_drops.is_empty() { 1 } else { wrapped_drops.len() };
    let rows = wrapped_title.len() + wrapped_body.len() + drop_rows.saturating_sub(1);
    let plate = card_plate(body, target, rows);
    let close = close_at(plate, target);
    let title_n = wrapped_title.len();
    let mut out = Vec::new();
    let mut y = 4.0_f32;
    for text in &wrapped_title {
        out.push(CardLine { text: text.clone(), x: plate[0] + 8.0, y: plate[1] + y, width: title_w });
        y += TEXT_LINE;
    }
    // The title and the close control stay in a fixed band. Body text starts under both.
    y = y.max(2.0 + close[3] + 4.0);
    let body_top = plate[1] + y;
    let body_h = (plate[1] + plate[3] - body_top).max(0.0);
    let body_clip = [plate[0], body_top, plate[2], body_h];
    for text in &wrapped_body {
        out.push(CardLine { text: text.clone(), x: plate[0] + 8.0, y: plate[1] + y, width: body_w });
        y += TEXT_LINE;
    }
    let drop_top = plate[1] + y;
    let mut drop_lines = Vec::new();
    for text in &wrapped_drops {
        drop_lines.push(CardLine { text: text.clone(), x: plate[0] + 8.0, y: plate[1] + y, width: body_w });
        y += TEXT_LINE;
    }
    let drop_h = if drop_lines.is_empty() { TEXT_LINE } else { drop_lines.len() as f32 * TEXT_LINE };
    if drop_lines.is_empty() {
        y += TEXT_LINE;
    }
    y += 4.0;
    let drops = [plate[0] + 8.0, drop_top, body_w, drop_h];
    let content_h = y;
    let max_scroll = (content_h - plate[3]).max(0.0);
    CardLayout { plate, close, title_n, body_clip, lines: out, drop_lines, drops, rows, content_h, max_scroll }
}

/// How long the compact card stays after the mob dies: the drop window, long enough to see the defeat and its
/// drop lines. Owner, Dec 17: the old five minutes (the treasure pool's time) kept it up far too long after a kill.
/// A despawn or a new target clears it sooner.
const CARD_HOLD: Duration = DROP_WINDOW;

/// The targeted actor, as the compact card needs it. Not a copy of the whole entity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MobSnap {
    pub id: u32,
    pub index: u16,
    pub name: String,
    pub mob: bool,
    pub hpp: u8,
    pub despawned: bool,
    /// Motion status (`net.rs` MotionState). 2 and 3 are dead, not despawned. The despawn
    /// flag, or the mob bit going false, is what takes the card down at once.
    pub status: u8,
}

#[derive(Clone, Debug)]
struct Hold {
    id: u32,
    index: u16,
    zone: u16,
    died: Option<Instant>,
    /// This corpse's drop window already closed. Another id or index may open a card again.
    closed: bool,
}

#[derive(Clone, Debug)]
struct Life {
    id: u32,
    index: u16,
    generation: u64,
    /// The last look saw this entity despawned. The next live look is a new life.
    down: bool,
}

#[derive(Clone, Debug)]
struct ScanTie {
    id: u32,
    index: u16,
    life: u64,
    scan_gen: u64,
    /// False once this life has despawned. A later life does not inherit the row.
    live: bool,
}

#[derive(Clone, Debug)]
struct SpentCheck {
    id: u32,
    index: u16,
    seq: u64,
}

/// Which mob the compact card is following. The key is the entity id and its index, not the name.
#[derive(Clone, Debug, Default)]
pub struct TargetWatch {
    hold: Option<Hold>,
    lives: Vec<Life>,
    ties: Vec<ScanTie>,
    spent: Vec<SpentCheck>,
}

impl TargetWatch {
    pub const fn new() -> Self {
        Self { hold: None, lives: Vec::new(), ties: Vec::new(), spent: Vec::new() }
    }

    pub fn held_key(&self) -> Option<(u32, u16)> {
        self.hold.as_ref().map(|h| (h.id, h.index))
    }

    /// Drop the card without forgetting which scan row and check belong to which life.
    pub fn clear_hold(&mut self) {
        self.hold = None;
    }

    /// `target` is the entity for the current target id. `aimed` is that id being set: an id
    /// with no entity is not the corpse the card was holding. `corpse` is the entity the card
    /// was holding, and only when nothing is targeted. `None` when the card should be hidden.
    pub fn follow(
        &mut self,
        now: Instant,
        zone: u16,
        target: Option<&MobSnap>,
        aimed: bool,
        corpse: Option<&MobSnap>,
        enabled: bool,
    ) -> Option<MobSnap> {
        if !enabled || zone == 0 {
            self.hold = None;
            return None;
        }
        if let Some(mob) = target {
            if !mob.mob {
                self.hold = None;
                return None;
            }
            return self.keep(now, zone, mob, true);
        }
        // A target id that is not in the entity list is a different actor, not this corpse.
        if aimed {
            self.hold = None;
            return None;
        }
        let held = self.hold.as_ref()?;
        let Some(body) = corpse.filter(|e| e.id == held.id && e.index == held.index && e.mob) else {
            self.hold = None;
            return None;
        };
        if body.despawned || held.zone != zone {
            self.hold = None;
            return None;
        }
        // The target is gone. Only a corpse still inside the drop window stays on screen.
        // Status 2 and 3 are both dead (net.rs MotionState).
        let dead = matches!(body.status, 2 | 3) || body.hpp == 0;
        if !dead {
            self.hold = None;
            return None;
        }
        self.keep(now, zone, body, false)
    }

    fn keep(&mut self, now: Instant, zone: u16, snap: &MobSnap, targeted: bool) -> Option<MobSnap> {
        if snap.despawned || !snap.mob {
            self.hold = None;
            return None;
        }
        let dead = matches!(snap.status, 2 | 3) || (!targeted && snap.hpp == 0);
        let same = self.hold.as_ref().is_some_and(|h| h.id == snap.id && h.index == snap.index && h.zone == zone);
        if !same {
            self.hold = Some(Hold { id: snap.id, index: snap.index, zone, died: dead.then_some(now), closed: false });
            return Some(snap.clone());
        }
        let hold = self.hold.as_mut().unwrap();
        if hold.closed && dead {
            return None;
        }
        if dead {
            let at = *hold.died.get_or_insert(now);
            if now.saturating_duration_since(at) >= CARD_HOLD {
                hold.closed = true;
                return None;
            }
        } else {
            hold.died = None;
            hold.closed = false;
        }
        Some(snap.clone())
    }

    /// The spawn generation for this id and index. It moves when a despawned entity is alive again.
    pub fn life(&mut self, id: u32, index: u16, despawned: bool) -> u64 {
        if let Some(row) = self.lives.iter_mut().find(|l| l.id == id && l.index == index) {
            if despawned {
                row.down = true;
            } else if row.down {
                row.generation = row.generation.wrapping_add(1);
                row.down = false;
            }
            return row.generation;
        }
        if self.lives.len() >= 32 {
            self.lives.remove(0);
        }
        self.lives.push(Life { id, index, generation: 1, down: despawned });
        1
    }

    /// A `/check` level, or else a Wide Scan level tied to this life. A despawn spends both.
    /// An estimate is the caller's job when this returns `None`.
    pub fn shown_level(
        &mut self,
        scan: &super::widescan::Scan,
        snap: &MobSnap,
        checked: Option<(u8, u64)>,
    ) -> Option<u8> {
        let life = self.life(snap.id, snap.index, snap.despawned);
        let from_check = checked.filter(|&(lv, seq)| lv > 0 && self.accept_check(snap, seq)).map(|(lv, _)| lv);
        from_check.or_else(|| self.scan_level(scan, snap, life))
    }

    fn accept_check(&mut self, snap: &MobSnap, seq: u64) -> bool {
        if snap.despawned || !snap.mob {
            self.spend_check(snap.id, snap.index, seq);
            return false;
        }
        !self.spent.iter().any(|s| s.id == snap.id && s.index == snap.index && s.seq == seq)
    }

    fn spend_check(&mut self, id: u32, index: u16, seq: u64) {
        if self.spent.iter().any(|s| s.id == id && s.index == index && s.seq == seq) {
            return;
        }
        if self.spent.len() >= 32 {
            self.spent.remove(0);
        }
        self.spent.push(SpentCheck { id, index, seq });
    }

    /// Wide Scan's level, only while the row is tied to this entity's life and it has not despawned.
    fn scan_level(&mut self, scan: &super::widescan::Scan, snap: &MobSnap, life: u64) -> Option<u8> {
        let row = scan_row(scan, snap.index, &snap.name)?;
        let stamp = scan.generation;
        if let Some(t) = self.ties.iter_mut().find(|t| t.scan_gen == stamp && t.index == snap.index) {
            if snap.despawned || !snap.mob {
                t.live = false;
                return None;
            }
            if t.live && t.id == snap.id && t.life == life {
                return Some(row);
            }
            return None;
        }
        if self.ties.len() >= 32 {
            self.ties.remove(0);
        }
        let live = !snap.despawned && snap.mob;
        self.ties.push(ScanTie { id: snap.id, index: snap.index, life, scan_gen: stamp, live });
        live.then_some(row)
    }
}

/// LSB `/check` on a monster. `MsgBasic::CheckDefault` is 174; defence and evasion shift it
/// through 170..=178. The first parameter is the mob's level. 249 has no level.
pub fn check_level(message: u16, param: i32) -> Option<u8> {
    if (170..=178).contains(&message) && (1..=99).contains(&param) { Some(param as u8) } else { None }
}

/// The Wide Scan row's level when the name and kind match. Tying it to one life is [`TargetWatch::shown_level`].
fn scan_row(scan: &super::widescan::Scan, index: u16, name: &str) -> Option<u8> {
    let row = scan.entries.get(&index)?;
    if row.kind != 2 || row.level == 0 || !row.name.eq_ignore_ascii_case(name) {
        return None;
    }
    Some(row.level)
}

/// A real level when the client has one. Otherwise the Bestiary range, labelled as an estimate.
/// A range with one level is `Lv ~a (est.)`, not `Lv ~a-a`.
pub fn level_text(known: Option<u8>, estimate: Option<(u16, u16)>) -> String {
    if let Some(lv) = known.filter(|n| *n > 0) {
        return format!("Lv {lv}");
    }
    if let Some((lo, hi)) = estimate.filter(|(lo, hi)| *lo > 0 || *hi > 0) {
        if lo == hi {
            return format!("Lv ~{lo} (est.)");
        }
        let span = gmdata::level_span(lo, hi);
        if span.is_empty() || span == "?" {
            return "Lv ?".into();
        }
        return format!("Lv ~{span} (est.)");
    }
    "Lv ?".into()
}

/// Seen, defeated, and the NM tag, on one line. The family stays on the full card.
pub fn stat_line(defeats: u32, nm: bool) -> String {
    let mut line = format!("Seen · Defeated {defeats}");
    if nm {
        line.push_str(" · NM");
    }
    line
}

/// One drop on the compact card. `tail` is `k / N (p%)`. It is empty when `name` is the whole line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropLine {
    pub name: String,
    pub tail: String,
}

/// At most four drops, most frequent first. The name is truncated; the rate is not.
pub fn compact_drops(defeats: u32, drops: &[(u16, u32)], mut name_of: impl FnMut(u16) -> String) -> Vec<DropLine> {
    if defeats == 0 {
        return vec![DropLine { name: "Not defeated yet".into(), tail: String::new() }];
    }
    let rows = sorted_drops(drops);
    if rows.is_empty() {
        return vec![DropLine { name: "No drops seen yet".into(), tail: String::new() }];
    }
    rows.into_iter()
        .take(4)
        .map(|(item, count)| DropLine {
            name: name_of(item),
            tail: format!("{count} / {defeats} ({}%)", percent(count, defeats)),
        })
        .collect()
}

/// Mixed into the frame stamp. A new drop, a learned level, a late name, the gm-data file, or
/// item names arriving moves it. Health does not.
pub fn card_generation(book_gen: u64, known: Option<u8>, zone: u16, name: &str, catalog: u64, items: bool) -> u64 {
    let mut h = book_gen
        .wrapping_mul(0x100000001b3)
        .wrapping_add(u64::from(known.unwrap_or(0)))
        .wrapping_mul(0x100000001b3)
        .wrapping_add(u64::from(zone));
    for b in name.bytes() {
        h = h.wrapping_mul(0x100000001b3).wrapping_add(u64::from(b));
    }
    h.wrapping_mul(0x100000001b3).wrapping_add(catalog).wrapping_mul(0x100000001b3).wrapping_add(u64::from(items))
}

pub(super) fn catalog_facts(cat: Option<&Catalog>, zone: u16, name: &str) -> (String, bool, Option<(u16, u16)>) {
    let Some(cat) = cat else { return (String::new(), false, None) };
    let Some(mob) = cat.all_mobs().iter().find(|m| m.zone == zone && m.name.eq_ignore_ascii_case(name)) else {
        return (String::new(), false, None);
    };
    (mob.family.clone(), mob.nm, cat.levels(zone, name))
}

/// The lines the compact card draws. Item names come from `name_of`.
pub struct Brief {
    pub name: String,
    pub level: String,
    pub hpp: u8,
    /// Seen, defeated, and NM, one line.
    pub stats: String,
    pub drops: Vec<DropLine>,
    pub generation: u64,
}

pub fn brief(
    snap: &MobSnap,
    zone: u16,
    book: &Book,
    nm: bool,
    estimate: Option<(u16, u16)>,
    known: Option<u8>,
    catalog: u64,
    items: bool,
    name_of: impl FnMut(u16) -> String,
) -> Brief {
    let defeats = book.defeats(zone, &snap.name);
    let drops = book.drop_rows(zone, &snap.name);
    let name = if snap.name.is_empty() { "???".into() } else { snap.name.clone() };
    Brief {
        name,
        level: level_text(known, estimate),
        hpp: snap.hpp,
        stats: stat_line(defeats, nm),
        drops: compact_drops(defeats, &drops, name_of),
        generation: card_generation(book.generation(), known, zone, &snap.name, catalog, items),
    }
}

pub fn entity_snap(w: &World, id: u32) -> Option<MobSnap> {
    let e = w.entities.get(&id)?;
    Some(MobSnap {
        id,
        index: e.index,
        name: e.name.clone(),
        mob: e.mob,
        hpp: e.hpp,
        despawned: e.despawned,
        status: e.motion.status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seen_and_defeated_from_made_up_events() {
        let mut book = Book::default();
        assert!(from_entity(true));
        assert!(!from_entity(false));
        assert!(from_scan(2));
        assert!(!from_scan(1));
        book.see(100, "Wild Rabbit");
        book.see(100, "wild rabbit");
        assert_eq!(book.seen_count(), 1);
        assert_eq!(book.defeated_count(), 0);
        // 6: actor is the last attacker, target is the mob.
        assert!(counts_defeat(6, true, true, false, false));
        assert!(!counts_defeat(6, false, true, false, true), "another party's kill");
        // 20: actor and target are the mob. Count only when the claim is ours.
        assert!(counts_defeat(20, false, true, true, true));
        assert!(!counts_defeat(20, false, true, true, false), "another party's claim");
        assert!(!counts_defeat(20, true, false, true, true), "the player fell");
        // 97: the player was defeated. Never a monster defeat.
        assert!(!counts_defeat(97, true, true, false, true));
        assert!(!counts_defeat(97, false, false, false, false));
        assert!(!counts_defeat(1, true, true, false, false));
        book.apply(100, "Wild Rabbit", 6, true, true, false, false, "2026-01-02");
        assert_eq!(book.defeats(100, "Wild Rabbit"), 1);
        book.apply(100, "Wild Rabbit", 97, false, false, false, false, "2026-01-03");
        assert_eq!(book.defeats(100, "Wild Rabbit"), 1);
        book.apply(100, "Forest Hare", 20, false, true, true, true, "2026-01-03");
        assert!(book.seen(100, "Forest Hare"));
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        book.apply(100, "Forest Hare", 20, false, true, true, false, "2026-01-03");
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        book.apply(101, "Forest Hare", 6, true, true, false, false, "2026-01-04");
        assert_eq!(book.defeats(100, "Forest Hare"), 1);
        assert_eq!(book.defeats(101, "Forest Hare"), 1);
        book.see(100, "bad\tname");
        assert!(!book.seen(100, "bad\tname"));
    }

    #[test]
    fn the_record_round_trips_and_rejects_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("thor-beast-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("A-B.txt");
        let mut book = Book::default();
        book.see(100, "Wild Rabbit");
        book.defeat(100, "Wild Rabbit", "2026-01-02");
        book.see(100, "Forest Hare");
        assert!(save_at(&path, &book));
        let loaded = load_at(&path);
        assert_eq!(loaded.defeats(100, "Wild Rabbit"), 1);
        assert!(loaded.seen(100, "Forest Hare"));
        assert_eq!(loaded.defeated_count(), 1);
        assert_eq!(detail(&loaded, None, 100, "Wild Rabbit").unwrap().seen, "2026-01-02");
        assert!(!loaded.dirty);
        std::fs::write(&path, b"nope\nS\t100\tWild Rabbit\t1\t2026-01-02\n").unwrap();
        let bad = load_at(&path);
        assert_eq!(bad.seen_count(), 0);
        assert!(bad.bad);
        assert!(!bad.hold);
        let mut aside = path.as_os_str().to_owned();
        aside.push(".bad");
        let aside = PathBuf::from(aside);
        assert!(aside.is_file());
        assert!(!path.exists());
        // A later save must not replace the file that was kept aside.
        let mut fresh = Book::default();
        fresh.see(100, "Forest Hare");
        assert!(save_at(&path, &fresh));
        assert!(aside.is_file());
        assert!(std::fs::read(&aside).unwrap().starts_with(b"nope"));
        std::fs::write(&path, b"V1\nbad line\nS\t100\tWild Rabbit\t2\t2026-02-01\nS\tnope\n").unwrap();
        let loaded = load_at(&path);
        assert_eq!(loaded.defeats(100, "Wild Rabbit"), 2);
        assert_eq!(loaded.seen_count(), 1);
        std::fs::write(&path, vec![b'x'; (FILE_CAP as usize) + 8]).unwrap();
        let huge = load_at(&path);
        assert_eq!(huge.seen_count(), 0);
        assert!(huge.bad);
        assert!(aside.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_catalog_lists_only_what_was_seen() {
        let mut book = Book::default();
        book.see(100, "Wild Rabbit");
        book.defeat(100, "Wild Rabbit", "2026-01-02");
        let page = view(&book, None, 100, false, 0, false);
        assert!(page.note.contains("gm-data"));
        assert_eq!(page.rows.len(), 1);
        assert_eq!(page.rows[0].name, "Wild Rabbit");
        assert_eq!(page.rows[0].status, "x1");
        assert!(!page.rows[0].unseen);
        let cat = gmdata::parse(
            "V1\nZ\t100\tWest Ronfaure\nM\t100\t0\t2\t4\t1\tWild Rabbit\tRabbit\nM\t100\t1\t3\t5\t9\tJack\n",
        )
        .unwrap();
        let page = view(&book, Some(&cat), 100, false, 0, false);
        assert!(page.note.is_empty());
        assert!(page.rows.iter().any(|r| r.unseen && r.name == "???" && r.status.is_empty()));
        let rabbit = page.rows.iter().find(|r| r.name == "Wild Rabbit").unwrap();
        assert_eq!(rabbit.status, "x1");
        assert!(!rabbit.status.contains("Rabbit") && !rabbit.name.contains("Ronfaure"));
        assert!(page.head.contains("Seen 1/2"));
        assert!(page.head.contains("This zone 1/2"));
        let nms = view(&book, Some(&cat), 100, false, 0, true);
        assert!(nms.rows.iter().all(|r| r.unseen));
        // Overall counts stay overall when the row list is filtered, and when another zone is in the book.
        let wide = gmdata::parse(
            "V1\nZ\t100\tWest\nZ\t101\tEast\nM\t100\t0\t1\t2\t1\tWild Rabbit\tRabbit\nM\t101\t0\t1\t2\t1\tBeetle\tBeetle\n",
        )
        .unwrap();
        let filtered = view(&book, Some(&wide), 100, false, 0, true);
        assert!(filtered.head.contains("Seen 1/2"));
        assert!(filtered.head.contains("This zone 1/1"));
        assert!(filtered.rows.is_empty());
        let zone_page = view(&book, Some(&wide), 100, false, 0, false);
        assert!(zone_page.head.contains("Seen 1/2"));
        assert!(zone_page.head.contains("This zone 1/1"));
        assert_eq!(zone_page.rows.len(), 1);
    }

    #[test]
    fn row_status_is_short_and_the_card_keeps_the_rest() {
        let mut book = Book::default();
        book.note_seen(100, "Forest Hare", "2026-01-01");
        book.defeat(100, "Forest Hare", "2026-01-03");
        book.defeat(100, "Forest Hare", "2026-01-04");
        book.see(100, "Wild Rabbit");
        let page = view(&book, None, 100, false, 0, false);
        let hare = page.rows.iter().find(|r| r.name == "Forest Hare").unwrap();
        let rabbit = page.rows.iter().find(|r| r.name == "Wild Rabbit").unwrap();
        assert_eq!(hare.status, "x2");
        assert_eq!(rabbit.status, "seen");
        assert!(page.rows.iter().all(|r| !r.name.contains("Zone") && r.status.chars().count() < 12));
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.defeats, 2);
        assert_eq!(d.first, "2026-01-03");
        assert_eq!(d.last, "2026-01-04");
        assert_eq!(d.seen, "2026-01-01");
        assert!(detail(&book, None, 100, "Nobody").is_none());
        let cat = gmdata::parse(
            "V1\nZ\t100\tWest Ronfaure\nZ\t101\tEast Ronfaure\nM\t100\t1\t4\t6\t1\tForest Funguar\tFunguar\nM\t101\t0\t8\t10\t2\tForest Funguar\tFunguar\n",
        )
        .unwrap();
        book.see(100, "Forest Funguar");
        let d = detail(&book, Some(&cat), 100, "Forest Funguar").unwrap();
        assert_eq!(d.family, "Funguar");
        assert!(d.nm);
        assert!(d.zones.starts_with("West Ronfaure"));
        assert!(d.zones.contains("East Ronfaure"));
        assert!(d.levels.contains("4-6") && d.levels.contains("8-10"));
        let copy = card_copy(&d);
        assert_eq!(copy.title, "Forest Funguar");
        assert!(copy.lines.iter().any(|l| l.contains("Funguar") && l.starts_with("Family")));
        assert!(copy.lines.iter().any(|l| l == "NM"));
        assert!(copy.lines.iter().all(|l| !l.contains("Drops")));
        let lines = drop_lines(&d, |_| "Fire Crystal".into());
        assert_eq!(lines, vec!["Drops (from 0 kills)".to_string()]);
    }

    #[test]
    fn an_older_bestiary_file_still_loads() {
        let dir = std::env::temp_dir().join(format!("thor-beast-old-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("A-B.txt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"V1\nS\t100\tWild Rabbit\t2\t2026-02-01\nS\t100\tForest Hare\t0\t\n").unwrap();
        let old = load_at(&path);
        assert_eq!(old.defeats(100, "Wild Rabbit"), 2);
        assert!(old.seen(100, "Forest Hare"));
        let rabbit = detail(&old, None, 100, "Wild Rabbit").unwrap();
        assert_eq!(rabbit.first, "2026-02-01");
        assert!(rabbit.last.is_empty(), "a file from before last-defeat has no last date");
        assert!(rabbit.seen.is_empty());
        assert!(rabbit.drops.is_empty(), "a file from before drops has none");
        assert!(drop_lines(&rabbit, |_| "Gil".into()).iter().any(|l| l == "No drops seen yet"));
        let hare = detail(&old, None, 100, "Forest Hare").unwrap();
        assert_eq!(hare.defeats, 0);
        assert!(hare.seen.is_empty());
        let mut book = old;
        book.defeat(100, "Wild Rabbit", "2026-03-01");
        book.note_seen(100, "Wild Rabbit", "2026-12-14");
        book.note_seen(100, "Forest Hare", "2026-02-11");
        assert!(save_at(&path, &book));
        let loaded = load_at(&path);
        let rabbit = detail(&loaded, None, 100, "Wild Rabbit").unwrap();
        assert_eq!(rabbit.defeats, 3);
        assert_eq!(rabbit.first, "2026-02-01");
        assert_eq!(rabbit.last, "2026-03-01");
        assert!(rabbit.seen.is_empty(), "an older defeat does not gain a later first-seen date");
        assert!(card_copy(&rabbit).lines.iter().any(|l| l == "First seen  -"));
        let hare = detail(&loaded, None, 100, "Forest Hare").unwrap();
        assert_eq!(hare.seen, "2026-02-11");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_card_wraps_on_landscape_portrait_and_narrow() {
        let title = "Forest Funguar of the Very Long Notorious Name";
        let zone = format!("Zone  {}", "West Ronfaure ".repeat(20));
        let lines = vec![
            format!("Family  {}", "Funguar ".repeat(16)),
            zone.clone(),
            "Level  4-6, 8-10, 12-14".into(),
            "NM".into(),
            "Defeated  12".into(),
            "First defeated  2026-01-02".into(),
            "Last defeated  2026-12-14".into(),
            "First seen  2026-01-01".into(),
        ];
        let screens = [([1920u32, 1080], "landscape"), ([1080, 1920], "portrait"), ([800, 480], "narrow")];
        let mut counts = Vec::new();
        for (px, name) in screens {
            let layout = super::super::thor_logic::screen_layout(px, 2.5);
            let body =
                [layout.body[0], layout.body[1], layout.body[2], (layout.body[3] - layout.target).max(layout.target)];
            let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
            let geom = card_layout(body, layout.target, title, &lines, &[], &mut measure);
            let plate = geom.plate;
            assert!(plate[0] + 0.6 >= body[0] && plate[1] + 0.6 >= body[1], "{name} origin {plate:?}");
            assert!(plate[0] + plate[2] <= body[0] + body[2] + 0.6, "{name} right");
            assert!(plate[1] + plate[3] <= body[1] + body[3] + 0.6, "{name} bottom");
            let close = geom.close;
            assert!(close[0] >= plate[0] && close[1] >= plate[1], "{name} close");
            assert!(close[0] + close[2] <= plate[0] + plate[2] + 0.6, "{name} close right");
            assert!(geom.drops[2] >= 8.0 && geom.drops[3] >= 16.0, "{name} drops room {:?}", geom.drops);
            assert!(geom.drops[0] >= plate[0] && geom.drops[0] + geom.drops[2] <= plate[0] + plate[2] + 0.6);
            let mut letters = String::new();
            for line in &geom.lines {
                let width_of = |s: &str| s.chars().count() as f32 * 8.0;
                let w = width_of(&line.text);
                assert!(w <= line.width + 0.6 || line.text.chars().count() <= 1, "{name} clipped {:?}", line.text);
                assert!(line.x + line.width <= plate[0] + plate[2] + 0.6, "{name} line past the plate");
                letters.push_str(&line.text);
            }
            let want: String =
                std::iter::once(title.to_string()).chain(lines.iter().cloned()).collect::<Vec<_>>().join("");
            let keep = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            assert_eq!(keep(&letters), keep(&want), "{name} dropped text");
            if let Some(last) = geom.lines.last() {
                assert!(geom.drops[1] + 0.6 >= last.y + 16.0, "{name} drops overlaps the text");
            }
            if geom.max_scroll == 0.0 {
                for line in &geom.lines {
                    assert!(line.y + 16.0 <= plate[1] + plate[3] + 1.0, "{name} line cut off");
                }
                assert!(geom.drops[1] + geom.drops[3] <= plate[1] + plate[3] + 1.0, "{name} drops cut off");
            } else {
                assert!(geom.content_h > plate[3], "{name} scroll without extra content");
            }
            counts.push(geom.lines.len());
        }
        assert!(counts[2] >= counts[0], "narrow {} landscape {}", counts[2], counts[0]);
        assert!(counts[1] >= counts[0], "portrait {} landscape {}", counts[1], counts[0]);
    }

    #[test]
    fn scrolled_body_stays_under_the_close_control() {
        let title = "Forest Funguar of the Very Long Notorious Name";
        let lines = vec![
            format!("Family  {}", "Funguar ".repeat(12)),
            format!("Zone  {}", "West Ronfaure ".repeat(24)),
            "Level  4-6, 8-10, 12-14, 20-22".into(),
            "NM".into(),
            "Defeated  12".into(),
            "First defeated  2026-01-02".into(),
            "Last defeated  2026-12-14".into(),
            "First seen  2026-01-01".into(),
        ];
        let screens = [([1920u32, 1080], "landscape"), ([1080, 1920], "portrait"), ([800, 480], "narrow")];
        for (px, name) in screens {
            let layout = super::super::thor_logic::screen_layout(px, 2.5);
            let body =
                [layout.body[0], layout.body[1], layout.body[2], (layout.body[3] - layout.target).max(layout.target)];
            let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
            let geom = card_layout(body, layout.target, title, &lines, &[], &mut measure);
            let plate = geom.plate;
            let close = geom.close;
            let clip = geom.body_clip;
            assert!(clip[1] + 0.6 >= close[1] + close[3], "{name} body covers the close control");
            assert!(clip[0] + 0.6 >= plate[0] && clip[1] + 0.6 >= plate[1], "{name} clip origin");
            assert!(clip[0] + clip[2] <= plate[0] + plate[2] + 0.6, "{name} clip right");
            assert!(clip[1] + clip[3] <= plate[1] + plate[3] + 0.6, "{name} clip bottom");
            assert!(geom.drops[1] + 0.6 >= clip[1], "{name} drops sit in the scrolling band");
            if let Some(last) = geom.lines.iter().take(geom.title_n).map(|line| line.y + 16.0).reduce(f32::max) {
                assert!(clip[1] + 0.6 >= last, "{name} body covers the title");
            }
            let meets = |a: [f32; 4], b: [f32; 4]| {
                a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
            };
            for line in geom.lines.iter().take(geom.title_n) {
                let box_ = [line.x, line.y, line.width, 16.0];
                assert!(!meets(box_, close), "{name} title covers the close control: {}", line.text);
            }
            let mut bare_hit = false;
            for line in geom.lines.iter().skip(geom.title_n) {
                assert!(line.y + 0.6 >= clip[1], "{name} body line starts above the clip: {}", line.text);
                // A scroll that sets this line one unit into the close control, when the card can scroll that far.
                let into = (line.y - (close[1] + close[3] - 1.0)).clamp(0.0, geom.max_scroll);
                for scroll in [0.0, into, geom.max_scroll] {
                    let ly = line.y - scroll;
                    let bare = [line.x, ly, line.width, 16.0];
                    if meets(bare, close) {
                        bare_hit = true;
                    }
                    let top = ly.max(clip[1]);
                    let bot = (ly + 16.0).min(clip[1] + clip[3]);
                    if bot > top + 0.5 {
                        let drawn = [line.x, top, line.width, bot - top];
                        assert!(!meets(drawn, close), "{name} scroll {scroll} {:?}", line.text);
                    }
                }
            }
            if name == "narrow" {
                assert!(geom.max_scroll > 4.0, "narrow card scrolls: {}", geom.max_scroll);
                assert!(bare_hit, "narrow scroll never reaches the close control");
            }
        }
    }

    #[test]
    fn a_mob_drop_is_credited_and_a_chest_or_stranger_is_not() {
        let mut book = Book::default();
        book.defeat(100, "Forest Hare", "2026-01-02");
        book.note_fallen(42, 100, "Forest Hare");
        let stamp = book.generation();
        assert!(book.offer_drop(100, 42, false, 4096, 0, 0, 10, true), "a crystal");
        assert!(book.generation() != stamp, "a recorded drop changes the bestiary frame stamp");
        assert!(book.offer_drop(100, 42, false, GIL, 80, 1, 11, true), "gil item, Gold is not a second gil");
        assert!(book.offer_drop(100, 42, false, 4350, 40, 2, 12, true), "an item and a gil amount");
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.defeats, 1);
        assert_eq!(d.drops.iter().find(|row| row.0 == 4096).map(|row| row.1), Some(1));
        assert_eq!(d.drops.iter().find(|row| row.0 == GIL).map(|row| row.1), Some(2));
        assert_eq!(d.drops.iter().find(|row| row.0 == 4350).map(|row| row.1), Some(1));
        let stamp = book.generation();
        assert!(!book.offer_drop(100, 42, true, 4096, 0, 3, 13, true), "a chest");
        assert!(!book.offer_drop(100, 99, false, 500, 0, 3, 14, true), "a dropper we have not seen die");
        assert!(!book.offer_drop(101, 42, false, 4096, 0, 4, 15, true), "another zone");
        assert_eq!(book.generation(), stamp);
        assert_eq!(
            detail(&book, None, 100, "Forest Hare").unwrap().drops.iter().find(|row| row.0 == 4096).unwrap().1,
            1
        );
        book.defeat(100, "Bee", "2026-01-02");
        book.note_fallen(8, 100, "Bee");
        assert!(detail(&book, None, 100, "Bee").unwrap().drops.is_empty(), "the stranger's drop is not the bee's");
        assert_eq!(drop_item_name(GIL, None), "Gil");
        assert_eq!(drop_item_name(GIL, Some(" Gil ")), "Gil");
        assert_eq!(drop_item_name(4096, Some("Fire Crystal")), "Fire Crystal");
        assert_eq!(drop_item_name(12, None), "12");
    }

    #[test]
    fn a_resent_slot_is_not_counted_twice_and_an_early_drop_waits() {
        let seen = std::time::Instant::now();
        assert!(super::super::thor_loot::slot_is_new(0, 0, 0, None, 4096, 10));
        assert!(!super::super::thor_loot::slot_is_new(2, 4096, 10, Some(seen), 4096, 10));
        assert!(super::super::thor_loot::slot_is_new(2, 4096, 10, Some(seen), 4100, 11));
        assert!(!super::super::thor_loot::slot_is_new(2, 4096, 10, Some(seen), 0, 10));
        let mut book = Book::default();
        assert!(!book.offer_drop(100, 42, false, 4096, 0, 0, 10, true), "the defeat line has not arrived");
        book.defeat(100, "Forest Hare", "2026-01-02");
        let stamp = book.generation();
        book.note_fallen(42, 100, "Forest Hare");
        assert!(book.generation() != stamp, "the held drop is recorded when the mob dies");
        assert_eq!(detail(&book, None, 100, "Forest Hare").unwrap().drops, vec![(4096, 1)]);
        let again = super::super::thor_loot::slot_is_new(2, 4096, 10, Some(seen), 4096, 10);
        assert!(!book.offer_drop(100, 42, false, 4096, 0, 0, 10, again));
        assert_eq!(detail(&book, None, 100, "Forest Hare").unwrap().drops, vec![(4096, 1)]);
        assert!(book.offer_drop(100, 42, false, 0, 25, 1, 8, false));
        assert!(!book.offer_drop(100, 42, false, 0, 25, 1, 8, false), "the same gil packet again");
        assert_eq!(
            detail(&book, None, 100, "Forest Hare").unwrap().drops.iter().find(|row| row.0 == GIL).unwrap().1,
            1
        );
        // A second kill with nothing in the pool still counts.
        book.defeat(100, "Forest Hare", "2026-01-03");
        book.note_fallen(42, 100, "Forest Hare");
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.defeats, 2);
        let lines = drop_lines(&d, |id| if id == GIL { "Gil".into() } else { "Fire Crystal".into() });
        assert_eq!(lines[0], "Drops (from 2 kills)");
        assert!(lines.iter().any(|l| l == "Fire Crystal   1 / 2   (50%)"));
        assert!(lines.iter().any(|l| l == "Gil   1 / 2   (50%)"));
    }

    #[test]
    fn drop_rates_list_the_most_frequent_first_and_round_trip() {
        let mut book = Book::default();
        for _ in 0..4 {
            book.defeat(100, "Forest Hare", "2026-01-04");
        }
        book.note_fallen(42, 100, "Forest Hare");
        assert!(book.offer_drop(100, 42, false, 30, 0, 0, 1, true));
        assert!(book.offer_drop(100, 42, false, 10, 0, 1, 2, true));
        assert!(book.offer_drop(100, 42, false, 20, 0, 2, 3, true));
        assert!(book.offer_drop(100, 42, false, 20, 0, 3, 4, true));
        assert!(book.offer_drop(100, 42, false, 20, 0, 4, 5, true));
        assert!(book.offer_drop(100, 42, false, 10, 0, 5, 6, true));
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.drops, vec![(20, 3), (10, 2), (30, 1)]);
        let lines = drop_lines(&d, |id| match id {
            20 => "Fire Crystal".into(),
            10 => "Hare Meat".into(),
            _ => "Rabbit Hide".into(),
        });
        assert_eq!(
            lines,
            vec![
                "Drops (from 4 kills)".to_string(),
                "Fire Crystal   3 / 4   (75%)".into(),
                "Hare Meat   2 / 4   (50%)".into(),
                "Rabbit Hide   1 / 4   (25%)".into(),
            ]
        );
        let dir = std::env::temp_dir().join(format!("thor-beast-drop-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("A-B.txt");
        assert!(save_at(&path, &book));
        let loaded = load_at(&path);
        assert_eq!(detail(&loaded, None, 100, "Forest Hare").unwrap().drops, d.drops);
        assert!(loaded.fallen.is_empty() && loaded.pending.is_empty(), "a death id is not stored");
        let text = "V1\nS\t100\tForest Hare\t4\t2026-01-04\t2026-01-04\t2026-01-01\nD\tnope\nD\t20\t3\nD\t20\t1\textra\nS\t100\tBee\t1\t2026-01-04\t\t\textra\nD\t10\t9\n";
        let parsed = parse(text);
        assert_eq!(detail(&parsed, None, 100, "Forest Hare").unwrap().drops, vec![(20, 3)]);
        assert!(detail(&parsed, None, 100, "Bee").is_none(), "a bad row does not take the next drop");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_monster_keeps_at_most_thirty_two_drop_ids() {
        let mut book = Book::default();
        book.defeat(100, "Forest Hare", "2026-01-02");
        book.note_fallen(42, 100, "Forest Hare");
        for id in 1..=32 {
            assert!(book.offer_drop(100, 42, false, id, 0, 0, u32::from(id), true), "{id}");
        }
        let stamp = book.generation();
        assert!(!book.offer_drop(100, 42, false, 33, 0, 0, 33, true), "a 33rd id");
        assert_eq!(book.generation(), stamp);
        assert!(book.offer_drop(100, 42, false, 1, 0, 0, 34, true), "an id already stored still counts");
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.drops.len(), 32);
        assert!(d.drops.iter().all(|row| row.0 != 33));
        assert_eq!(d.drops.iter().find(|row| row.0 == 1).unwrap().1, 2);
        assert_eq!(d.drops[0].0, 1, "the repeated id is the most frequent");
        let mut bare = Book::default();
        bare.defeat(100, "Wild Rabbit", "2026-01-02");
        let d = detail(&bare, None, 100, "Wild Rabbit").unwrap();
        let lines = drop_lines(&d, |_| "x".to_string());
        assert_eq!(lines, vec!["Drops (from 1 kills)".to_string(), "No drops seen yet".to_string()]);
    }

    #[test]
    fn a_respawn_after_the_window_gets_no_credit_and_old_pending_does_not_apply() {
        let t0 = std::time::Instant::now();
        let mut book = Book::default();
        book.set_clock(t0);
        book.defeat(100, "Forest Hare", "2026-01-02");
        book.note_fallen(42, 100, "Forest Hare");
        assert!(book.offer_drop(100, 42, false, 4096, 0, 0, 1, true));
        // Still this kill: a repeat note keeps the window open without a second defeat.
        book.set_clock(t0 + DROP_WINDOW - std::time::Duration::from_secs(1));
        book.note_fallen(42, 100, "Forest Hare");
        book.set_clock(t0 + DROP_WINDOW + std::time::Duration::from_secs(8));
        assert!(book.offer_drop(100, 42, false, 4100, 0, 1, 2, true), "the refreshed window");
        book.set_clock(t0 + DROP_WINDOW + std::time::Duration::from_secs(8) + DROP_WINDOW);
        assert!(!book.offer_drop(100, 42, false, 4101, 0, 2, 3, true), "a respawn we did not see die");
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.defeats, 1);
        assert_eq!(d.drops.iter().find(|row| row.0 == 4096).map(|row| row.1), Some(1));
        assert_eq!(d.drops.iter().find(|row| row.0 == 4100).map(|row| row.1), Some(1));
        assert!(d.drops.iter().all(|row| row.0 != 4101 && row.1 <= d.defeats));
        let lines = drop_lines(&d, |id| if id == 4096 { "Fire Crystal".into() } else { "Hare Meat".into() });
        assert!(lines.iter().all(|l| !l.contains("(200%)")));
        assert!(lines.iter().any(|l| l.contains("(100%)")));

        // Two pool adds buffered, then one kill after the window. That used to read 2 / 1 (200%).
        let mut late = Book::default();
        late.set_clock(t0);
        assert!(!late.offer_drop(100, 42, false, 4096, 0, 0, 1, true));
        assert!(!late.offer_drop(100, 42, false, 4096, 0, 1, 2, true));
        late.set_clock(t0 + DROP_WINDOW);
        late.defeat(100, "Forest Hare", "2026-01-02");
        late.note_fallen(42, 100, "Forest Hare");
        let d = detail(&late, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.defeats, 1);
        assert!(d.drops.is_empty(), "old pending is not this kill");
        assert_eq!(
            drop_lines(&d, |_| "Fire Crystal".into()),
            vec!["Drops (from 1 kills)".to_string(), "No drops seen yet".to_string()]
        );
        assert!(d.drops.iter().all(|row| row.1 <= d.defeats));

        // Zoning drops both lists, so a return cannot apply them either.
        let mut zoned = Book::default();
        zoned.set_clock(t0);
        zoned.entered(100);
        zoned.defeat(100, "Forest Hare", "2026-01-02");
        zoned.note_fallen(42, 100, "Forest Hare");
        assert!(zoned.offer_drop(100, 42, false, 4096, 0, 0, 1, true));
        assert!(!zoned.offer_drop(100, 7, false, 500, 0, 1, 2, true), "held for a defeat that has not arrived");
        zoned.entered(101);
        zoned.entered(100);
        zoned.note_fallen(7, 100, "Forest Hare");
        assert!(!zoned.offer_drop(100, 42, false, 4100, 0, 2, 3, true), "the old death was cleared");
        let d = detail(&zoned, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.drops, vec![(4096, 1)]);
        assert!(d.drops.iter().all(|row| row.1 <= d.defeats));
    }

    #[test]
    fn gil_only_kills_in_a_row_count_and_a_resend_or_other_mob_does_not_hide_them() {
        let t0 = std::time::Instant::now();
        let mut book = Book::default();
        book.set_clock(t0);
        book.defeat(100, "Forest Hare", "2026-01-02");
        book.note_fallen(42, 100, "Forest Hare");
        assert!(book.offer_drop(100, 42, false, 0, 25, 0, 0, false));
        assert!(!book.offer_drop(100, 42, false, 0, 25, 0, 0, false), "an immediate resend");
        book.set_clock(t0 + std::time::Duration::from_secs(1));
        book.defeat(100, "Forest Hare", "2026-01-02");
        book.note_fallen(42, 100, "Forest Hare");
        assert!(book.offer_drop(100, 42, false, 0, 25, 0, 0, false), "the next gil-only kill");
        let d = detail(&book, None, 100, "Forest Hare").unwrap();
        assert_eq!(d.defeats, 2);
        assert_eq!(d.drops, vec![(GIL, 2)]);
        assert!(d.drops.iter().all(|row| row.1 <= d.defeats));
        let lines = drop_lines(&d, |_| "Gil".into());
        assert!(lines.iter().any(|l| l == "Gil   2 / 2   (100%)"));

        // Two mobs, one second, the same empty slot and start and the same amount.
        book.set_clock(t0 + std::time::Duration::from_secs(1));
        book.defeat(100, "Bee", "2026-01-02");
        book.defeat(100, "Wasp", "2026-01-02");
        book.note_fallen(8, 100, "Bee");
        book.note_fallen(9, 100, "Wasp");
        assert!(book.offer_drop(100, 8, false, 0, 40, 0, 0, false));
        assert!(book.offer_drop(100, 9, false, 0, 40, 0, 0, false), "an AoE kill in the same second");
        assert_eq!(detail(&book, None, 100, "Bee").unwrap().drops, vec![(GIL, 1)]);
        assert_eq!(detail(&book, None, 100, "Wasp").unwrap().drops, vec![(GIL, 1)]);

        // A gil packet we have not counted must not consume another mob's key.
        let mut other = Book::default();
        other.set_clock(t0);
        assert!(!other.offer_drop(100, 99, false, 0, 25, 0, 0, false));
        assert!(!other.offer_drop(100, 42, false, 0, 25, 0, 0, false), "a different dropper");
        other.defeat(100, "Forest Hare", "2026-01-02");
        other.note_fallen(42, 100, "Forest Hare");
        assert_eq!(detail(&other, None, 100, "Forest Hare").unwrap().drops, vec![(GIL, 1)]);

        // The defeat line can arrive after the gil packet. A resend still counts once.
        let mut early = Book::default();
        early.set_clock(t0);
        assert!(!early.offer_drop(100, 42, false, 0, 15, 0, 0, false));
        assert!(!early.offer_drop(100, 42, false, 0, 15, 0, 0, false), "resend before the defeat line");
        early.defeat(100, "Forest Hare", "2026-01-02");
        early.note_fallen(42, 100, "Forest Hare");
        assert_eq!(detail(&early, None, 100, "Forest Hare").unwrap().drops, vec![(GIL, 1)]);
        assert!(!early.offer_drop(100, 42, false, 0, 15, 0, 0, false), "resend after the defeat line");
        let d = detail(&early, None, 100, "Forest Hare").unwrap();
        assert!(d.drops.iter().all(|row| row.1 <= d.defeats));
    }

    #[test]
    fn drop_lines_scroll_with_the_body_on_three_screens() {
        let title = "Forest Hare";
        let lines = vec![
            "Family  Rabbit".into(),
            "Zone  West Ronfaure".into(),
            "Level  2-4".into(),
            "Defeated  12".into(),
            "First defeated  2026-01-02".into(),
            "Last defeated  2026-12-14".into(),
            "First seen  2026-01-01".into(),
        ];
        let mut drops = vec!["Drops (from 12 kills)".into()];
        for i in 0..24 {
            drops.push(format!("Fire Crystal {i}   {i} / 12   ({}%)", i * 100 / 12));
        }
        drops.push(format!("A Very Long Drop Name That Has To Wrap {}", "Crystal ".repeat(12)));
        let screens =
            [([1240u32, 1080], 2.5_f32, "landscape"), ([1080, 1920], 3.0, "portrait"), ([800, 480], 2.0, "narrow")];
        for (px, density, name) in screens {
            let layout = super::super::thor_logic::screen_layout(px, density);
            let body =
                [layout.body[0], layout.body[1], layout.body[2], (layout.body[3] - layout.target).max(layout.target)];
            let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
            let geom = card_layout(body, layout.target, title, &lines, &drops, &mut measure);
            let plate = geom.plate;
            let close = geom.close;
            let clip = geom.body_clip;
            assert!(plate[0] + 0.6 >= body[0] && plate[1] + 0.6 >= body[1], "{name} origin");
            assert!(plate[0] + plate[2] <= body[0] + body[2] + 0.6, "{name} right");
            assert!(plate[1] + plate[3] <= body[1] + body[3] + 0.6, "{name} bottom");
            assert!(clip[1] + 0.6 >= close[1] + close[3], "{name} the X stays above the scrolling band");
            assert_eq!(geom.rows, geom.lines.len() + geom.drop_lines.len().saturating_sub(1));
            assert!(geom.drop_lines.len() >= drops.len(), "{name} wrapped");
            assert!(geom.drop_lines.iter().any(|line| line.text.contains("Drops (from 12 kills)")));
            let meets = |a: [f32; 4], b: [f32; 4]| {
                a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
            };
            for line in &geom.drop_lines {
                let width_of = |s: &str| s.chars().count() as f32 * 8.0;
                assert!(
                    width_of(&line.text) <= line.width + 0.6 || line.text.chars().count() <= 1,
                    "{name} {:?}",
                    line.text
                );
                assert!(line.y + 0.6 >= clip[1], "{name} drop starts in the title band: {}", line.text);
                assert!(line.x + line.width <= plate[0] + plate[2] + 0.6, "{name} line past the plate");
                let into = (line.y - clip[1]).clamp(0.0, geom.max_scroll);
                let ly = line.y - into;
                assert!(ly + 0.6 >= clip[1] && ly <= clip[1] + clip[3] + 0.6, "{name} cannot scroll into view");
                for scroll in [0.0, into, geom.max_scroll] {
                    let ly = line.y - scroll;
                    let top = ly.max(clip[1]);
                    let bot = (ly + 16.0).min(clip[1] + clip[3]);
                    if bot > top + 0.5 {
                        let drawn = [line.x, top, line.width, bot - top];
                        assert!(!meets(drawn, close), "{name} scroll {scroll} covers the X: {}", line.text);
                    }
                }
            }
            if name == "narrow" {
                assert!(geom.max_scroll > 4.0, "narrow card scrolls the drops: {}", geom.max_scroll);
            }
        }
    }

    fn hare(id: u32, index: u16, hpp: u8) -> MobSnap {
        MobSnap { id, index, name: "Hare".into(), mob: true, hpp, despawned: false, status: 0 }
    }

    #[test]
    fn the_target_card_shows_for_a_mob_and_not_for_a_player_an_npc_or_nothing() {
        let t0 = std::time::Instant::now();
        let mut watch = TargetWatch::new();
        let mob = hare(1, 10, 80);
        let shown = watch.follow(t0, 100, Some(&mob), true, None, true).unwrap();
        assert_eq!((shown.id, shown.index, shown.hpp), (1, 10, 80));
        let player = MobSnap { mob: false, name: "Ayame".into(), ..hare(2, 11, 100) };
        assert!(watch.follow(t0, 100, Some(&player), true, None, true).is_none(), "a player");
        let npc = MobSnap { mob: false, name: "A.M.A.N.".into(), ..hare(3, 12, 100) };
        assert!(watch.follow(t0, 100, Some(&npc), true, None, true).is_none(), "an NPC");
        assert!(watch.follow(t0, 100, None, false, None, true).is_none(), "no target");
        assert!(watch.follow(t0, 100, Some(&mob), true, None, false).is_none(), "the setting is off");
    }

    #[test]
    fn two_mobs_with_the_same_name_each_get_their_own_card() {
        let t0 = std::time::Instant::now();
        let mut watch = TargetWatch::new();
        let a = hare(1, 10, 90);
        let b = hare(2, 11, 40);
        assert_eq!(watch.follow(t0, 100, Some(&a), true, None, true).unwrap().hpp, 90);
        let shown = watch.follow(t0, 100, Some(&b), true, Some(&a), true).unwrap();
        assert_eq!((shown.id, shown.index, shown.hpp), (2, 11, 40), "the other Hare, not the first one's health");
    }

    #[test]
    fn the_card_clears_on_despawn_and_on_a_zone_change() {
        let t0 = std::time::Instant::now();
        let mut watch = TargetWatch::new();
        let mut mob = hare(1, 10, 70);
        assert!(watch.follow(t0, 100, Some(&mob), true, None, true).is_some());
        mob.despawned = true;
        assert!(watch.follow(t0, 100, Some(&mob), true, None, true).is_none(), "despawn");
        let mut watch = TargetWatch::new();
        let mob = hare(1, 10, 70);
        assert!(watch.follow(t0, 100, Some(&mob), true, None, true).is_some());
        let fading = MobSnap { status: 2, ..mob.clone() };
        assert!(watch.follow(t0, 100, Some(&fading), true, None, true).is_some(), "status 2 is dead, not a despawn");
        let unmob = MobSnap { mob: false, ..mob.clone() };
        assert!(watch.follow(t0, 100, Some(&unmob), true, None, true).is_none(), "the mob bit going false clears it");
        let mut watch = TargetWatch::new();
        assert!(watch.follow(t0, 100, Some(&mob), true, None, true).is_some());
        assert!(watch.follow(t0, 200, None, false, Some(&mob), true).is_none(), "the old zone's mob does not follow");
        let bee = MobSnap { id: 8, index: 1, name: "Bee".into(), ..hare(8, 1, 100) };
        assert_eq!(watch.follow(t0, 200, Some(&bee), true, Some(&mob), true).unwrap().id, 8);
    }

    #[test]
    fn the_card_clears_about_ten_seconds_after_the_kill() {
        // Owner, Dec 17: five minutes after the target died was far too long.
        assert_eq!(CARD_HOLD, std::time::Duration::from_secs(10));
        let t0 = std::time::Instant::now();
        let mut watch = TargetWatch::new();
        let dead = MobSnap { status: 3, hpp: 0, ..hare(2, 11, 0) };
        assert!(watch.follow(t0, 100, Some(&dead), true, None, true).is_some());
        assert!(watch.follow(t0 + std::time::Duration::from_secs(9), 100, Some(&dead), true, None, true).is_some());
        assert!(watch.follow(t0 + std::time::Duration::from_secs(10), 100, Some(&dead), true, None, true).is_none());
    }

    #[test]
    fn a_dead_mob_stays_through_the_drop_window_and_then_clears() {
        let t0 = std::time::Instant::now();
        let mut watch = TargetWatch::new();
        let dead = MobSnap { status: 3, hpp: 0, ..hare(1, 10, 0) };
        assert!(watch.follow(t0, 100, Some(&dead), true, None, true).is_some(), "the drop can still arrive");
        assert!(
            watch.follow(t0, 100, None, false, Some(&dead), true).is_some(),
            "losing the target does not hide the corpse yet"
        );
        let later = t0 + CARD_HOLD;
        assert!(watch.follow(later, 100, None, false, Some(&dead), true).is_none(), "the window has closed");
        assert!(
            watch.follow(later + std::time::Duration::from_secs(1), 100, Some(&dead), true, None, true).is_none(),
            "the same corpse stays hidden"
        );
        let mut watch = TargetWatch::new();
        assert!(watch.follow(t0, 100, Some(&dead), true, None, true).is_some());
        let gone = MobSnap { despawned: true, ..dead };
        assert!(watch.follow(t0, 100, Some(&gone), true, None, true).is_none(), "a despawn does not wait for the window");
        let mut watch = TargetWatch::new();
        let down = MobSnap { status: 2, hpp: 0, ..hare(4, 7, 0) };
        assert!(watch.follow(t0, 100, Some(&down), true, None, true).is_some(), "status 2 stays for the drop window");
        assert!(watch.follow(t0 + CARD_HOLD, 100, None, false, Some(&down), true).is_none());
        assert!(watch.follow(t0, 100, None, true, Some(&down), true).is_none(), "an id with no entity is not this corpse");
    }

    #[test]
    fn a_late_update_for_another_entity_is_ignored() {
        let t0 = std::time::Instant::now();
        let mut watch = TargetWatch::new();
        let a = hare(1, 10, 80);
        let stale = hare(9, 10, 5);
        let shown = watch.follow(t0, 100, Some(&a), true, Some(&stale), true).unwrap();
        assert_eq!((shown.id, shown.hpp), (1, 80));
        assert!(
            watch.follow(t0, 100, None, false, Some(&stale), true).is_none(),
            "that entity is not the one the card was holding"
        );
        let mut watch = TargetWatch::new();
        assert!(watch.follow(t0, 100, Some(&a), true, None, true).is_some());
        let reused = MobSnap { index: 99, ..a.clone() };
        assert!(watch.follow(t0, 100, None, false, Some(&reused), true).is_none(), "the slot's new index is not the held mob");
    }

    #[test]
    fn level_text_uses_a_known_level_and_labels_an_estimate() {
        assert_eq!(level_text(Some(25), Some((37, 41))), "Lv 25");
        assert_eq!(level_text(None, Some((37, 41))), "Lv ~37-41 (est.)");
        assert_eq!(level_text(None, Some((50, 50))), "Lv ~50 (est.)");
        assert_eq!(level_text(Some(0), Some((2, 4))), "Lv ~2-4 (est.)");
        assert_eq!(level_text(None, None), "Lv ?");
        assert_eq!(check_level(174, 12), Some(12));
        assert_eq!(check_level(170, 3), Some(3));
        assert_eq!(check_level(178, 99), Some(99));
        assert_eq!(check_level(249, 0), None, "impossible to gauge has no level");
        assert_eq!(check_level(174, 0), None);
        assert_eq!(check_level(6, 12), None, "a defeat is not a check");
        let mut scan = super::super::widescan::Scan::default();
        scan.generation = 7;
        scan.entries.insert(
            10,
            super::super::widescan::Entry { index: 10, level: 25, kind: 2, dx: 0, dz: 0, name: "Hare".into() },
        );
        let mut watch = TargetWatch::new();
        let hare = hare(1, 10, 80);
        assert_eq!(watch.shown_level(&scan, &hare, None), Some(25));
        assert_eq!(watch.shown_level(&scan, &hare, Some((12, 1))), Some(12), "a check wins over the scan");
        let other = MobSnap { name: "Bee".into(), ..hare.clone() };
        assert_eq!(watch.shown_level(&scan, &other, None), None, "this index was a different monster");
        let mut gone = hare.clone();
        gone.despawned = true;
        assert_eq!(watch.shown_level(&scan, &gone, Some((12, 1))), None, "a despawn spends the check and the scan");
        let again = hare.clone();
        assert_eq!(watch.shown_level(&scan, &again, Some((12, 1))), None, "the same life does not come back");
        assert_eq!(watch.shown_level(&scan, &again, Some((40, 2))), Some(40), "a new check is a new level");
        scan.entries.get_mut(&10).unwrap().kind = 0;
        let mut fresh = TargetWatch::new();
        assert_eq!(fresh.shown_level(&scan, &hare, None), None, "a player on that index is not a mob level");
    }

    #[test]
    fn drop_text_is_the_top_rows_or_the_empty_lines() {
        assert_eq!(
            compact_drops(0, &[], |_| "X".into()),
            vec![DropLine { name: "Not defeated yet".into(), tail: String::new() }]
        );
        assert_eq!(
            compact_drops(3, &[], |_| "X".into()),
            vec![DropLine { name: "No drops seen yet".into(), tail: String::new() }]
        );
        let rows = [(9, 1u32), (4, 8), (2, 4), (7, 2), (3, 1)];
        let lines = compact_drops(10, &rows, |id| format!("I{id}"));
        assert_eq!(lines.len(), 4, "the fifth drop stays off the compact card");
        assert_eq!(lines[0], DropLine { name: "I4".into(), tail: "8 / 10 (80%)".into() });
        assert_eq!(lines[1], DropLine { name: "I2".into(), tail: "4 / 10 (40%)".into() });
        assert_eq!(stat_line(2, true), "Seen · Defeated 2 · NM");
        assert_eq!(stat_line(0, false), "Seen · Defeated 0");
        let mut h = card_generation(1, Some(4), 100, "", 0, false);
        assert_ne!(h, card_generation(1, Some(4), 100, "Hare", 0, false), "a late name moves the stamp");
        assert_ne!(h, card_generation(1, Some(4), 100, "", 9, false), "gm-data arriving moves the stamp");
        h = card_generation(1, Some(4), 100, "Hare", 9, false);
        assert_ne!(h, card_generation(1, Some(4), 100, "Hare", 9, true), "item names arriving move the stamp");
    }
}
