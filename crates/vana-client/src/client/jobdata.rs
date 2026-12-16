//! Blue teachers, the learn rule, fishing spots, attachment modifiers and upgrade steps.
//!
//! `tools/gen_jobdata.py` reads a LandSandBoat checkout and writes `job-data.txt`. That file is the
//! user's own server data, so it is not committed and it is not in the APK. The client looks in the
//! data folder first, then Android Download. A missing file is tried again later. A file that is
//! present but refused is not replaced by an older copy in another folder. Without it the Pets
//! attachment totals stay off and nothing else on that page changes.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// One mob that can teach a blue spell. Family and pool are ids from the checkout.
/// `name` is the monster as the server spells it. Matching uses [`kind_key`], not `pool`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teacher {
    pub spell: u32,
    pub skill: u32,
    pub family: u32,
    pub pool: u32,
    pub zone: u16,
    pub lo: u16,
    pub hi: u16,
    pub name: String,
}

/// Zone-list key the Blue tab shares with a DAT name.
///
/// A server name and a DAT name both go through here. Case is folded. Underscores and hyphens,
/// including the DAT's dashes, become spaces. Apostrophes, including the DAT's, are dropped.
pub fn kind_key(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut gap = false;
    for c in name.trim().chars() {
        match c {
            '_' | '-' | '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2212}' => {
                if !gap && !out.is_empty() {
                    out.push(' ');
                    gap = true;
                }
            }
            '\'' | '\u{2018}' | '\u{2019}' | '\u{201B}' | '\u{02BC}' => {}
            other => {
                for low in other.to_lowercase() {
                    out.push(low);
                }
                gap = false;
            }
        }
    }
    out
}

/// The numbers the server's "can learn" check uses. Spell level stays in the DAT; this is the cap column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnRule {
    pub window: i32,
    pub rank: u16,
    caps: [i32; 100],
    /// Which levels the file actually listed. A hole is unknown, not a cap of 0.
    have: [bool; 100],
}

impl LearnRule {
    /// Skill cap for a blue spell of this level. None when that level has no CAP row.
    /// Level 0 and anything past 99 use the ends of the table when those rows exist.
    pub fn cap_at(&self, level: u16) -> Option<i32> {
        let i = (level as usize).min(99);
        self.have[i].then_some(self.caps[i])
    }

    /// Whether the player's blue magic skill meets the server's window under the cap.
    /// None when the cap row is missing or the subtraction does not fit in `i32`.
    pub fn can_learn(&self, level: u16, skill: i32) -> Option<bool> {
        let need = self.cap_at(level)?.checked_sub(self.window)?;
        Some(skill >= need)
    }
}

/// One place an item can be caught. Kind 0 is a fish, 1 an item, 2 a monster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catch {
    pub item: u32,
    pub zone: u16,
    pub area: u16,
    pub skill: u16,
    pub kind: u8,
    pub rods: Vec<u32>,
    pub baits: Vec<u32>,
    pub area_name: String,
}

/// One modifier row at a maneuver count, before the light boost and the HP or MP scale.
///
/// `optic` 0 is plain, 1 is multiplied by the light performance boost, 2 is that boost.
/// `scale` 0 is none, 1 adds `max HP * milli / 100_000`, 2 does the same with max MP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModAt {
    pub id: u16,
    pub name: String,
    pub value: i32,
    pub optic: u8,
    pub scale: u8,
    pub milli: i32,
}

#[derive(Clone, Debug)]
struct Attach {
    element: u8,
    id: u16,
    name: String,
    values: [i32; 4],
    optic: u8,
    scale: u8,
    milli: [i32; 4],
}

/// One upgrade the checkout's scripts actually perform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upgrade {
    pub from: u32,
    pub to: u32,
    pub npc: u32,
    pub zone: u16,
    pub currency: String,
    pub amount: u32,
    pub items: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    teachers: HashMap<u32, Vec<Teacher>>,
    /// `(zone, kind key)` built once when the file is parsed.
    by_kind: HashMap<(u16, String), Vec<Teacher>>,
    rule: Option<LearnRule>,
    fish: HashMap<u32, Vec<Catch>>,
    attach: HashMap<u32, Vec<Attach>>,
    upgrades: HashMap<u32, Vec<Upgrade>>,
    skipped: u32,
    /// The file's `V1` line. Empty until a file has been parsed.
    version: String,
}

impl Book {
    pub fn blue_teachers(&self, spell: u32) -> &[Teacher] {
        self.teachers.get(&spell).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Teachers of this kind in this zone. The key folds case, underscores, hyphens and apostrophes.
    pub fn blue_at(&self, zone: u16, name: &str) -> &[Teacher] {
        let key = kind_key(name);
        if key.is_empty() {
            return &[];
        }
        self.by_kind.get(&(zone, key)).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn blue_learn_rule(&self) -> Option<&LearnRule> {
        self.rule.as_ref()
    }

    pub fn fish(&self, item: u32) -> &[Catch] {
        self.fish.get(&item).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Modifier rows for this attachment at `maneuvers` (0 to 3) of its own element.
    pub fn attachment_mods(&self, item: u32, maneuvers: u8) -> Vec<ModAt> {
        let n = (maneuvers as usize).min(3);
        self.attach
            .get(&item)
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .map(|row| ModAt {
                id: row.id,
                name: row.name.clone(),
                value: row.values[n],
                optic: row.optic,
                scale: row.scale,
                milli: row.milli[n],
            })
            .collect()
    }

    pub fn upgrade_from(&self, item: u32) -> &[Upgrade] {
        self.upgrades.get(&item).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn skipped(&self) -> u32 {
        self.skipped
    }

    /// The version line of the file this book was parsed from. Empty for a book that was not loaded.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// BLUE has rows and every name is empty. An older file, from before the name column, reads this way.
    pub fn blue_nameless(&self) -> bool {
        let mut any = false;
        for list in self.teachers.values() {
            for teacher in list {
                any = true;
                if !teacher.name.trim().is_empty() {
                    return false;
                }
            }
        }
        any
    }
}

/// Light is element 6. A count above 0 becomes 3 while Overdrive is up, matching the server.
fn maneuver_counts(maneuvers: &[u8], overdrive: bool) -> [u8; 8] {
    let mut counts = [0u8; 8];
    for &m in maneuvers {
        if (m as usize) < 8 {
            counts[m as usize] = counts[m as usize].saturating_add(1).min(3);
        }
    }
    if overdrive {
        for c in &mut counts {
            if *c > 0 {
                *c = 3;
            }
        }
    }
    counts
}

/// Integer division that rounds toward negative infinity. The optic multiply uses this, not truncation toward zero.
fn floor_div(a: i32, b: i32) -> i32 {
    let q = a / b;
    let r = a % b;
    if r != 0 && a < 0 { q - 1 } else { q }
}

fn apply_row(row: &Attach, n: usize, boost: i32, max_hp: i32, max_mp: i32) -> i32 {
    let mut v = row.values[n];
    let milli = row.milli[n];
    if row.scale == 1 {
        v = v.saturating_add(max_hp.saturating_mul(milli) / 100_000);
    } else if row.scale == 2 {
        v = v.saturating_add(max_mp.saturating_mul(milli) / 100_000);
    }
    if row.optic == 1 {
        v = floor_div(v.saturating_mul(100i32.saturating_add(boost)), 100);
    }
    v
}

/// One compact block: "Totals", then each modifier summed across the equipped attachments.
/// Zeros are left out. An empty result means there is nothing to draw.
pub fn attachment_totals(
    book: &Book,
    items: &[u32],
    maneuvers: &[u8],
    overdrive: bool,
    max_hp: i32,
    max_mp: i32,
) -> Vec<String> {
    let counts = maneuver_counts(maneuvers, overdrive);
    let light = counts[6] as usize;
    let mut boost = 0i32;
    for &item in items {
        for row in book.attach.get(&item).map(Vec::as_slice).unwrap_or(&[]) {
            if row.optic == 2 {
                boost = boost.saturating_add(row.values[light]);
            }
        }
    }
    let mut sums: Vec<(u16, String, i32)> = Vec::new();
    for &item in items {
        for row in book.attach.get(&item).map(Vec::as_slice).unwrap_or(&[]) {
            let n = counts.get(row.element as usize).copied().unwrap_or(0) as usize;
            let v = apply_row(row, n.min(3), boost, max_hp, max_mp);
            if v == 0 {
                continue;
            }
            if let Some(slot) = sums.iter_mut().find(|s| s.0 == row.id) {
                slot.2 = slot.2.saturating_add(v);
            } else {
                sums.push((row.id, row.name.clone(), v));
            }
        }
    }
    sums.retain(|s| s.2 != 0);
    sums.sort_by_key(|s| s.0);
    if sums.is_empty() {
        return Vec::new();
    }
    let parts: Vec<String> = sums
        .iter()
        .map(|(_, name, v)| {
            let name = name.to_ascii_uppercase();
            if *v > 0 { format!("{name} +{v}") } else { format!("{name} {v}") }
        })
        .collect();
    let mut lines = vec!["Totals".to_string()];
    let mut cur = String::new();
    for part in parts {
        if cur.is_empty() {
            cur = part;
        } else if cur.len() + 2 + part.len() <= 42 {
            cur.push_str("  ");
            cur.push_str(&part);
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = part;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sec {
    None,
    Blue,
    Rule,
    Cap,
    Fish,
    Attach,
    Upgrade,
    Skip,
}

fn header(line: &str) -> Option<Sec> {
    if line.contains('\t') || line.is_empty() {
        return None;
    }
    Some(match line {
        "BLUE" => Sec::Blue,
        "RULE" => Sec::Rule,
        "CAP" => Sec::Cap,
        "FISH" => Sec::Fish,
        "ATTACH" => Sec::Attach,
        "UPGRADE" => Sec::Upgrade,
        _ if line.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            && line.as_bytes()[0].is_ascii_uppercase() =>
        {
            Sec::Skip
        }
        _ => return None,
    })
}

fn u32_col(text: &str) -> Option<u32> {
    text.parse().ok()
}

fn i32_col(text: &str) -> Option<i32> {
    text.parse().ok()
}

fn id_list(text: &str) -> Option<Vec<u32>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for part in text.split(',') {
        if part.is_empty() {
            return None;
        }
        out.push(part.parse().ok()?);
    }
    Some(out)
}

fn item_counts(text: &str) -> Option<Vec<(u32, u32)>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for part in text.split(',') {
        let (id, count) = part.split_once(':')?;
        let count: u32 = count.parse().ok()?;
        if count == 0 {
            return None;
        }
        out.push((id.parse().ok()?, count));
    }
    Some(out)
}

fn take_cols<'a>(line: &'a str, n: usize) -> Option<Vec<&'a str>> {
    let cols: Vec<&str> = line.split('\t').collect();
    if cols.len() != n { None } else { Some(cols) }
}

/// A few megabytes. A planted file cannot allocate without bound on the thread that opens the tab.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const RECHECK: Duration = Duration::from_secs(60);

/// `Err` when the file is not job data or is over the cap. A bad line inside a known section is counted and skipped.
pub fn parse(text: &str) -> Result<Book, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err("too big".into());
    }
    let mut book = Book::default();
    let mut saw_version = false;
    let mut sec = Sec::None;
    let mut caps = [0i32; 100];
    let mut have = [false; 100];
    let mut saw_cap = false;
    for raw in text.lines() {
        // `lines` already dropped the `\n` or `\r\n`. Do not trim: a trailing tab is an empty column.
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !saw_version {
            if line != "V1" {
                return Err("expected V1".into());
            }
            saw_version = true;
            continue;
        }
        if let Some(next) = header(line) {
            sec = next;
            continue;
        }
        let ok = match sec {
            Sec::None | Sec::Skip => true,
            Sec::Blue => parse_blue(&mut book, line),
            Sec::Rule => parse_rule(&mut book, line),
            Sec::Cap => parse_cap(&mut caps, &mut have, &mut saw_cap, line),
            Sec::Fish => parse_fish(&mut book, line),
            Sec::Attach => parse_attach(&mut book, line),
            Sec::Upgrade => parse_upgrade(&mut book, line),
        };
        if !ok && !matches!(sec, Sec::None | Sec::Skip) {
            book.skipped = book.skipped.saturating_add(1);
        }
    }
    if !saw_version {
        return Err("empty job-data".into());
    }
    if saw_cap && let Some(rule) = book.rule.as_mut() {
        rule.caps = caps;
        rule.have = have;
    }
    book.version = "V1".into();
    index_blue(&mut book);
    Ok(book)
}

fn index_blue(book: &mut Book) {
    book.by_kind.clear();
    for list in book.teachers.values() {
        for t in list {
            let key = kind_key(&t.name);
            if key.is_empty() {
                continue;
            }
            book.by_kind.entry((t.zone, key)).or_default().push(t.clone());
        }
    }
}

fn parse_blue(book: &mut Book, line: &str) -> bool {
    let mut c = if let Some(c) = take_cols(line, 8) {
        c
    } else if let Some(mut c) = take_cols(line, 7) {
        c.push("");
        c
    } else {
        return false;
    };
    let name = c.pop().unwrap_or("").trim().to_string();
    let Some(spell) = u32_col(c[0]) else { return false };
    let Some(skill) = u32_col(c[1]) else { return false };
    let Some(family) = u32_col(c[2]) else { return false };
    let Some(pool) = u32_col(c[3]) else { return false };
    let Ok(zone) = c[4].parse::<u16>() else { return false };
    let Ok(lo) = c[5].parse::<u16>() else { return false };
    let Ok(hi) = c[6].parse::<u16>() else { return false };
    book.teachers.entry(spell).or_default().push(Teacher { spell, skill, family, pool, zone, lo, hi, name });
    true
}

fn parse_rule(book: &mut Book, line: &str) -> bool {
    let Some(c) = take_cols(line, 2) else { return false };
    let Some(window) = i32_col(c[0]) else { return false };
    let Ok(rank) = c[1].parse::<u16>() else { return false };
    let caps = book.rule.as_ref().map(|r| r.caps).unwrap_or([0; 100]);
    let have = book.rule.as_ref().map(|r| r.have).unwrap_or([false; 100]);
    book.rule = Some(LearnRule { window, rank, caps, have });
    true
}

fn parse_cap(caps: &mut [i32; 100], have: &mut [bool; 100], saw: &mut bool, line: &str) -> bool {
    let Some(c) = take_cols(line, 2) else { return false };
    let Ok(level) = c[0].parse::<usize>() else { return false };
    let Some(cap) = i32_col(c[1]) else { return false };
    if level > 99 {
        return false;
    }
    caps[level] = cap;
    have[level] = true;
    *saw = true;
    true
}

fn parse_fish(book: &mut Book, line: &str) -> bool {
    let Some(c) = take_cols(line, 8) else { return false };
    let Some(item) = u32_col(c[0]) else { return false };
    let Ok(zone) = c[1].parse::<u16>() else { return false };
    let Ok(area) = c[2].parse::<u16>() else { return false };
    let Ok(skill) = c[3].parse::<u16>() else { return false };
    let Ok(kind) = c[4].parse::<u8>() else { return false };
    let Some(rods) = id_list(c[5]) else { return false };
    let Some(baits) = id_list(c[6]) else { return false };
    book.fish.entry(item).or_default().push(Catch {
        item,
        zone,
        area,
        skill,
        kind,
        rods,
        baits,
        area_name: c[7].to_string(),
    });
    true
}

fn parse_attach(book: &mut Book, line: &str) -> bool {
    let Some(c) = take_cols(line, 14) else { return false };
    let Some(item) = u32_col(c[0]) else { return false };
    let Ok(element) = c[1].parse::<u8>() else { return false };
    if element > 7 {
        return false;
    }
    let Ok(id) = c[2].parse::<u16>() else { return false };
    if c[3].is_empty() {
        return false;
    }
    let mut values = [0i32; 4];
    let mut milli = [0i32; 4];
    for i in 0..4 {
        values[i] = match i32_col(c[4 + i]) {
            Some(v) => v,
            None => return false,
        };
        milli[i] = match i32_col(c[10 + i]) {
            Some(v) => v,
            None => return false,
        };
    }
    let Ok(optic) = c[8].parse::<u8>() else { return false };
    let Ok(scale) = c[9].parse::<u8>() else { return false };
    if optic > 2 || scale > 2 {
        return false;
    }
    book.attach.entry(item).or_default().push(Attach {
        element,
        id,
        name: c[3].to_string(),
        values,
        optic,
        scale,
        milli,
    });
    true
}

fn parse_upgrade(book: &mut Book, line: &str) -> bool {
    let Some(c) = take_cols(line, 7) else { return false };
    let Some(from) = u32_col(c[0]) else { return false };
    let Some(to) = u32_col(c[1]) else { return false };
    let Some(npc) = u32_col(c[2]) else { return false };
    let Ok(zone) = c[3].parse::<u16>() else { return false };
    if c[4].is_empty() {
        return false;
    }
    let Some(amount) = u32_col(c[5]) else { return false };
    let Some(items) = item_counts(c[6]) else { return false };
    book.upgrades.entry(from).or_default().push(Upgrade {
        from,
        to,
        npc,
        zone,
        currency: c[4].to_string(),
        amount,
        items,
    });
    true
}

fn data_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "android")]
    {
        vec![
            crate::config::data_dir().join("job-data.txt"),
            PathBuf::from("/storage/emulated/0/Download/job-data.txt"),
            PathBuf::from("/storage/emulated/0/vana-thor/job-data.txt"),
        ]
    }
    #[cfg(not(target_os = "android"))]
    {
        vec![crate::config::data_dir().join("job-data.txt")]
    }
}

struct Source {
    path: PathBuf,
    modified: SystemTime,
    len: u64,
}

fn same_source(a: &Source, b: &Source) -> bool {
    a.path == b.path && a.modified == b.modified && a.len == b.len
}

enum Class {
    /// No candidate file. A later path may still be tried.
    Missing,
    /// A regular file at or under the cap. The bytes have not been read.
    Ready(Source),
    /// The first file that exists was refused. Do not try a later path.
    Refuse(String),
}

/// Stat only. A missing path is skipped. The first file that is too big, or whose metadata cannot
/// be read, stops the search.
fn classify(paths: &[PathBuf]) -> Class {
    for path in paths {
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Class::Refuse(format!("refused {}: could not stat ({e})", path.display())),
        };
        if !meta.is_file() {
            continue;
        }
        if meta.len() > MAX_BYTES {
            return Class::Refuse(format!("refused {}: too big", path.display()));
        }
        return Class::Ready(Source {
            path: path.clone(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            len: meta.len(),
        });
    }
    Class::Missing
}

#[cfg(test)]
thread_local! {
    static READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn read_text(path: &Path) -> Result<String, String> {
    #[cfg(test)]
    READS.with(|c| c.set(c.get().saturating_add(1)));
    let file = std::fs::File::open(path).map_err(|e| format!("could not read ({e})"))?;
    let mut buf = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut buf).map_err(|e| format!("could not read ({e})"))?;
    if buf.len() as u64 > MAX_BYTES {
        return Err("too big".into());
    }
    String::from_utf8(buf).map_err(|_| "not UTF-8".into())
}

fn read_parse(source: &Source) -> Result<Book, String> {
    match read_text(&source.path) {
        Ok(text) => parse(&text).map_err(|why| format!("refused {}: {why}", source.path.display())),
        Err(why) => Err(format!("refused {}: {why}", source.path.display())),
    }
}

struct Cache {
    /// None means a check is due. Do not compute `now - RECHECK`: subtracting a Duration from an
    /// Instant panics when the clock cannot go back that far.
    checked: Option<Instant>,
    source: Option<Source>,
    book: Option<Arc<Book>>,
    /// The refusal already logged, so the same bad file does not warn on every minute.
    noted: Option<String>,
}

impl Cache {
    fn due() -> Self {
        Self { checked: None, source: None, book: None, noted: None }
    }
}

fn warn_once(cache: &mut Cache, why: &str) {
    if cache.noted.as_deref() == Some(why) {
        return;
    }
    log::warn!("job-data: {why}");
    cache.noted = Some(why.to_string());
}

enum Decision {
    Stay(Option<Arc<Book>>),
    Load(Source),
}

fn decide(cache: &mut Cache, paths: &[PathBuf]) -> Decision {
    match classify(paths) {
        Class::Ready(source) if cache.source.as_ref().is_some_and(|prev| same_source(prev, &source)) => {
            Decision::Stay(cache.book.clone())
        }
        Class::Ready(source) => Decision::Load(source),
        Class::Missing => {
            cache.source = None;
            cache.book = None;
            cache.noted = None;
            Decision::Stay(None)
        }
        Class::Refuse(why) => {
            warn_once(cache, &why);
            cache.source = None;
            cache.book = None;
            Decision::Stay(None)
        }
    }
}

fn open_if_due(cache: &mut Cache, now: Instant, paths: &[PathBuf]) -> Decision {
    if cache.checked.is_some_and(|t| now.saturating_duration_since(t) < RECHECK) {
        return Decision::Stay(cache.book.clone());
    }
    cache.checked = Some(now);
    decide(cache, paths)
}

fn store(cache: &mut Cache, source: Source, parsed: Result<Book, String>) -> Option<Arc<Book>> {
    match parsed {
        Ok(book) => {
            // One line at load. The format stays V1; a file from before the name column is still V1.
            log::info!("job-data: {}", book.version);
            let book = Arc::new(book);
            cache.source = Some(source);
            cache.book = Some(book.clone());
            cache.noted = None;
            Some(book)
        }
        Err(why) => {
            warn_once(cache, &why);
            // Keep the stat. The next look stays on this result until mtime or size changes,
            // instead of opening the same refused file again every minute.
            cache.source = Some(source);
            cache.book = None;
            None
        }
    }
}

#[cfg(test)]
thread_local! {
    static LOCK_FREE_BEFORE_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn load_cached(slot: &Mutex<Option<Cache>>, now: Instant, paths: &[PathBuf]) -> Option<Arc<Book>> {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Cache::due());
    }
    match open_if_due(guard.as_mut().unwrap(), now, paths) {
        Decision::Stay(book) => book,
        Decision::Load(source) => {
            drop(guard);
            // The frame thread parses here, after the cache lock is released, and only when the stat changed.
            #[cfg(test)]
            {
                let free = slot.try_lock().is_ok();
                LOCK_FREE_BEFORE_READ.with(|c| c.set(free));
            }
            let parsed = read_parse(&source);
            let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
            store(guard.as_mut().unwrap(), source, parsed)
        }
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// The file from the first place that has one.
///
/// The companion frame calls this, through [`stamp`], on the Pets and Blue tabs. Until a minute
/// has passed it returns the book it already holds. Once a minute it stats the file (modified
/// time and size) and reads it only when that stat changed. The cache lock is not held across
/// the read or the parse. A file that is present but refused leaves the book absent.
pub fn book() -> Option<Arc<Book>> {
    load_cached(&CACHE, Instant::now(), &data_paths())
}

/// Modified time and size of the file [`book`] last loaded. A new file changes the Pets and Blue tab hash.
pub fn stamp() -> u64 {
    let _ = book();
    let guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(source) = guard.as_ref().and_then(|c| c.source.as_ref()) else { return 0 };
    let secs = source.modified.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    secs.wrapping_shl(32) | (source.len & 0xffff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "\
# fixture
V1
BLUE
# spell	skill	family	pool	zone	lo	hi
9001	4242	12	50	100	2	9
RULE
# window	rank
29	1
CAP
# level	cap
1	6
99	400
FISH
# item	zone	area	skill	kind	rods	baits	area_name
7001	100	3	10	0	8101,8102	8201	North
ATTACH
# item	element	mod	name	v0	v1	v2	v3	optic	scale	m0	m1	m2	m3
1	0	62	attp	3	6	9	12	1	0	0	0	0	0
2	6	80	perf	0	50	0	0	2	0	0	0	0	0
3	6	370	regen	0	1	2	3	1	1	0	125	225	375
4	0	68	eva	-1	-3	-3	-3	1	0	0	0	0	0
UPGRADE
# from	to	npc	zone	currency	amount	items
6101	6102	42	77	ancient_beastcoin	20	6301:1
FUTURE
not a row and not counted
";

    #[test]
    fn a_good_file_answers_each_lookup() {
        let book = parse(GOOD).unwrap();
        assert_eq!(book.skipped(), 0);
        let t = book.blue_teachers(9001);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].zone, 100);
        assert_eq!(t[0].lo, 2);
        assert!(book.blue_teachers(1).is_empty());
        let rule = book.blue_learn_rule().unwrap();
        assert_eq!(rule.window, 29);
        assert_eq!(rule.rank, 1);
        assert_eq!(rule.cap_at(1), Some(6));
        assert_eq!(rule.cap_at(99), Some(400));
        assert_eq!(rule.cap_at(2), None, "a level with no CAP row is unknown");
        assert_eq!(rule.can_learn(1, 6 - 29), Some(true));
        assert_eq!(rule.can_learn(1, 6 - 30), Some(false));
        assert_eq!(rule.can_learn(2, 0), None, "no cap row, so the check is not a free pass");
        let named = parse("V1\nBLUE\n9001\t4242\t12\t50\t100\t2\t9\tInvented_Hare\n").unwrap();
        assert_eq!(named.blue_teachers(9001)[0].name, "Invented_Hare");
        assert_eq!(named.blue_teachers(9001)[0].pool, 50);
        assert_eq!(named.blue_at(100, "invented hare").len(), 1);
        assert!(named.blue_at(100, "50").is_empty(), "the pool id is not a name");
        assert!(book.blue_at(100, "anything").is_empty(), "a seven-column row has no name to match");
        let overflow = parse("V1\nRULE\n-2147483648\t1\nCAP\n1\t1\n").unwrap();
        assert_eq!(overflow.blue_learn_rule().unwrap().can_learn(1, 0), None, "the window subtraction must not wrap");
        let fish = book.fish(7001);
        assert_eq!(fish.len(), 1);
        assert_eq!(fish[0].rods, vec![8101, 8102]);
        assert_eq!(fish[0].area_name, "North");
        let mods = book.attachment_mods(1, 1);
        assert_eq!(mods[0].id, 62);
        assert_eq!(mods[0].value, 6);
        let up = book.upgrade_from(6101);
        assert_eq!(up[0].to, 6102);
        assert_eq!(up[0].currency, "ancient_beastcoin");
        assert_eq!(up[0].items, vec![(6301, 1)]);
        assert!(book.upgrade_from(1).is_empty());
    }

    #[test]
    fn a_damaged_line_is_counted_and_the_next_row_stays() {
        let book = parse("V1\nBLUE\nnot-a-row\n9001\t1\t2\t3\t4\t5\t6\n").unwrap();
        assert_eq!(book.skipped(), 1);
        assert_eq!(book.blue_teachers(9001).len(), 1);
    }

    #[test]
    fn an_unknown_section_is_skipped_and_not_counted() {
        let book = parse(GOOD).unwrap();
        assert_eq!(book.skipped(), 0);
        assert_eq!(book.attachment_mods(1, 0)[0].value, 3);
    }

    #[test]
    fn the_version_is_logged_from_the_file_and_a_nameless_blue_section_is_marked() {
        let old = parse("V1\nBLUE\n9001\t1\t2\t3\t4\t5\t6\n").unwrap();
        assert_eq!(old.version(), "V1");
        assert!(old.blue_nameless(), "seven columns are the file from before the name column");
        let named = parse("V1\nBLUE\n9001\t1\t2\t3\t4\t5\t6\tHare\n").unwrap();
        assert!(!named.blue_nameless());
        let quiet = parse("V1\nRULE\n29\t1\n").unwrap();
        assert!(!quiet.blue_nameless(), "a file with no BLUE rows is not a nameless teacher list");
        assert_eq!(kind_key("Jaggedy-Eared_Jack"), kind_key("Jaggedy\u{2013}Eared Jack"));
        assert_eq!(kind_key("Do'Bho Venomtail"), kind_key("Do\u{2019}Bho Venomtail"));
        assert_eq!(kind_key("Mouse_Bat"), "mouse bat");
        assert!(kind_key("---").is_empty());
    }

    #[test]
    fn the_wrong_version_and_an_oversized_file_are_refused() {
        assert_eq!(parse("V2\nBLUE\n").unwrap_err(), "expected V1");
        assert!(parse("").is_err());
        let huge = format!("V1\n{}", "x".repeat(MAX_BYTES as usize));
        assert_eq!(parse(&huge).unwrap_err(), "too big");
    }

    #[test]
    fn totals_apply_the_light_boost_the_hp_scale_and_overdrive() {
        let book = parse(GOOD).unwrap();
        // Fire 1, light 1. Boost is 50. ATTP 6 becomes 9. Regen is 1 + 80000 * 125 / 100000 = 101, then 151.
        // EVA -3 becomes floor(-3 * 150 / 100) = -5.
        let lines = attachment_totals(&book, &[1, 2, 3, 4], &[0, 6], false, 80_000, 0);
        assert_eq!(lines[0], "Totals");
        let body = lines[1..].join(" ");
        assert!(body.contains("ATTP +9"), "{body}");
        assert!(body.contains("REGEN +151"), "{body}");
        assert!(body.contains("PERF +50"), "{body}");
        assert!(body.contains("EVA -5"), "{body}");
        // Overdrive lifts the one fire maneuver to 3. No light maneuver, so the boost is the 0-count row.
        let over = attachment_totals(&book, &[1], &[0], true, 0, 0);
        let body = over[1..].join(" ");
        assert!(body.contains("ATTP +12"), "{body}");
        let quiet = attachment_totals(&book, &[1], &[], false, 0, 0);
        // At zero maneuvers the fire row is still 3, and a boost of 0 leaves it there.
        assert!(quiet.iter().any(|l| l.contains("ATTP +3")));
    }

    #[test]
    fn an_empty_last_column_round_trips() {
        // The generator writes a trailing tab when a fishing area has no name, and when an
        // upgrade has no trade items. `trim` used to eat that tab and drop the row.
        let text = "\
V1\r
FISH\r
7001\t100\t3\t10\t0\t8101\t8201\t\r
UPGRADE\r
6101\t6102\t42\t77\tnone\t0\t\r
";
        let book = parse(text).unwrap();
        assert_eq!(book.skipped(), 0);
        let fish = &book.fish(7001)[0];
        assert_eq!(fish.area_name, "");
        assert_eq!(fish.zone, 100);
        assert_eq!(fish.rods, vec![8101]);
        assert_eq!(fish.baits, vec![8201]);
        let up = &book.upgrade_from(6101)[0];
        assert!(up.items.is_empty());
        assert_eq!(up.currency, "none");
        assert_eq!(up.amount, 0);
        assert_eq!(up.to, 6102);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jobdata-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn noted(slot: &Mutex<Option<Cache>>) -> Option<String> {
        slot.lock().unwrap().as_ref().and_then(|c| c.noted.clone())
    }

    /// The earliest Instant this std can name. Subtracting the recheck from it panics.
    /// A clock anchored at boot has that floor in the first minute after power-on.
    fn clock_just_started() -> Instant {
        let now = Instant::now();
        let mut lo = Duration::ZERO;
        let mut hi = Duration::MAX;
        while hi.saturating_sub(lo) > Duration::from_millis(1) {
            let Some(mid) = lo.checked_add(hi.saturating_sub(lo) / 2) else { break };
            if mid == lo || mid == hi {
                break;
            }
            if now.checked_sub(mid).is_some() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        now.checked_sub(lo).expect("the low end still subtracts from now")
    }

    const ONE: &str = "V1\nBLUE\n9001\t1\t2\t3\t4\t5\t6\n";
    const TWO: &str = "V1\nBLUE\n9002\t1\t2\t3\t4\t5\t6\n";

    #[test]
    fn a_clock_that_just_started_still_loads() {
        let origin = clock_just_started();
        assert!(origin.checked_sub(RECHECK).is_none(), "subtracting the recheck would panic");
        let dir = scratch("origin");
        let path = dir.join("job-data.txt");
        std::fs::write(&path, ONE).unwrap();
        let slot = Mutex::new(None);
        let book = load_cached(&slot, origin, &[path]).unwrap();
        assert_eq!(book.blue_teachers(9001).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_minute_later_an_unchanged_file_is_not_read_again() {
        let dir = scratch("stat");
        let path = dir.join("job-data.txt");
        std::fs::write(&path, ONE).unwrap();
        let slot = Mutex::new(None);
        let now = Instant::now();
        assert!(load_cached(&slot, now, &[path.clone()]).is_some());
        let modified = slot.lock().unwrap().as_ref().unwrap().source.as_ref().unwrap().modified;
        // Same length, same modified time, bytes that would be refused if they were parsed.
        let mut smashed = vec![b'x'; ONE.len()];
        smashed[..2].copy_from_slice(b"V2");
        let mut file = std::fs::OpenOptions::new().write(true).truncate(true).open(&path).unwrap();
        std::io::Write::write_all(&mut file, &smashed).unwrap();
        file.set_modified(modified).unwrap();
        drop(file);
        let still = load_cached(&slot, now + RECHECK, &[path.clone()]).unwrap();
        assert_eq!(still.blue_teachers(9001).len(), 1, "an unchanged stat must not open the file");
        std::fs::write(&path, format!("{ONE}{TWO}")).unwrap();
        let later = load_cached(&slot, now + RECHECK + RECHECK, &[path]).unwrap();
        assert_eq!(later.blue_teachers(9002).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_mtime_with_the_same_size_is_read() {
        assert_eq!(ONE.len(), TWO.len());
        let dir = scratch("mtime");
        let path = dir.join("job-data.txt");
        std::fs::write(&path, ONE).unwrap();
        let slot = Mutex::new(None);
        let now = Instant::now();
        assert_eq!(load_cached(&slot, now, &[path.clone()]).unwrap().blue_teachers(9001).len(), 1);
        let mut file = std::fs::OpenOptions::new().write(true).truncate(true).open(&path).unwrap();
        std::io::Write::write_all(&mut file, TWO.as_bytes()).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
        drop(file);
        let book = load_cached(&slot, now + RECHECK, &[path]).unwrap();
        assert!(book.blue_teachers(9001).is_empty());
        assert_eq!(book.blue_teachers(9002).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inside_the_minute_a_replacement_waits_and_a_new_file_shows_up_later() {
        let dir = scratch("wait");
        let path = dir.join("job-data.txt");
        let slot = Mutex::new(None);
        let now = Instant::now();
        assert!(load_cached(&slot, now, &[path.clone()]).is_none());
        std::fs::write(&path, ONE).unwrap();
        assert!(load_cached(&slot, now + Duration::from_secs(30), &[path.clone()]).is_none());
        let book = load_cached(&slot, now + RECHECK, &[path.clone()]).unwrap();
        assert_eq!(book.blue_teachers(9001).len(), 1);
        std::fs::write(&path, TWO).unwrap();
        let held = load_cached(&slot, now + RECHECK + Duration::from_secs(30), &[path.clone()]).unwrap();
        assert_eq!(held.blue_teachers(9001).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_file_does_not_fall_through() {
        let dir = scratch("refuse");
        let bad = dir.join("first.txt");
        let good = dir.join("second.txt");
        std::fs::write(&good, ONE).unwrap();
        let now = Instant::now();

        std::fs::write(&bad, "V2\n").unwrap();
        let slot = Mutex::new(None);
        let before = READS.with(|c| c.get());
        assert!(load_cached(&slot, now, &[bad.clone(), good.clone()]).is_none());
        let once = READS.with(|c| c.get());
        assert!(once > before, "the refused file is opened");
        let why = noted(&slot).unwrap();
        assert!(why.contains("expected V1"), "{why}");
        assert!(why.contains("first.txt"), "{why}");
        let again = noted(&slot);
        assert!(load_cached(&slot, now + RECHECK, &[bad.clone(), good.clone()]).is_none());
        assert_eq!(READS.with(|c| c.get()), once, "an unchanged refused file is not opened again");
        assert_eq!(noted(&slot), again, "the same refusal is one log line");

        let missing = dir.join("absent.txt");
        let slot = Mutex::new(None);
        let book = load_cached(&slot, now, &[missing, good.clone()]).unwrap();
        assert_eq!(book.blue_teachers(9001).len(), 1);

        let big = dir.join("big.txt");
        std::fs::File::create(&big).unwrap().set_len(MAX_BYTES + 1).unwrap();
        let slot = Mutex::new(None);
        assert!(load_cached(&slot, now, &[big, good.clone()]).is_none());
        let why = noted(&slot).unwrap();
        assert!(why.contains("too big"), "{why}");

        std::fs::write(&bad, [0xff, 0xfe, b'\n']).unwrap();
        let slot = Mutex::new(None);
        assert!(load_cached(&slot, now, &[bad, good]).is_none());
        let why = noted(&slot).unwrap();
        assert!(why.contains("not UTF-8"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_file_is_refused() {
        let dir = scratch("unread");
        let bad = dir.join("first.txt");
        let good = dir.join("second.txt");
        std::fs::write(&bad, "V1\n").unwrap();
        std::fs::write(&good, ONE).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o000)).unwrap();
        let slot = Mutex::new(None);
        assert!(load_cached(&slot, Instant::now(), &[bad.clone(), good]).is_none());
        let why = noted(&slot).unwrap();
        assert!(why.contains("could not read"), "{why}");
        std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_cache_lock_is_free_before_the_file_is_read() {
        let dir = scratch("lock");
        let path = dir.join("job-data.txt");
        std::fs::write(&path, ONE).unwrap();
        let slot = Mutex::new(None);
        LOCK_FREE_BEFORE_READ.with(|c| c.set(false));
        assert!(load_cached(&slot, Instant::now(), &[path]).is_some());
        assert!(LOCK_FREE_BEFORE_READ.with(|c| c.get()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
