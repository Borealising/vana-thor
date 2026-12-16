//! Blue teachers, the learn rule, fishing spots, attachment modifiers and upgrade steps.
//!
//! `tools/gen_jobdata.py` reads a LandSandBoat checkout and writes `job-data.txt`. That file is the
//! user's own server data, so it is not committed and it is not in the APK. The client reads it the
//! same way as `gm-data.txt`: data folder first, then Android Download. A missing file is tried again
//! later. Without it the Pets attachment totals stay off and nothing else on that page changes.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// One mob that can teach a blue spell. Family and pool are ids from the checkout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teacher {
    pub spell: u32,
    pub skill: u32,
    pub family: u32,
    pub pool: u32,
    pub zone: u16,
    pub lo: u16,
    pub hi: u16,
}

/// The numbers the server's "can learn" check uses. Spell level stays in the DAT; this is the cap column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnRule {
    pub window: i32,
    pub rank: u16,
    caps: [i32; 100],
}

impl LearnRule {
    /// Skill cap for a blue spell of this level. Level 0 and anything past 99 use the ends of the table.
    pub fn cap_at(&self, level: u16) -> i32 {
        self.caps[(level as usize).min(99)]
    }

    /// True when the player's blue magic skill meets the server's window under the cap.
    pub fn can_learn(&self, level: u16, skill: i32) -> bool {
        skill >= self.cap_at(level) - self.window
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
    rule: Option<LearnRule>,
    fish: HashMap<u32, Vec<Catch>>,
    attach: HashMap<u32, Vec<Attach>>,
    upgrades: HashMap<u32, Vec<Upgrade>>,
    skipped: u32,
}

impl Book {
    pub fn blue_teachers(&self, spell: u32) -> &[Teacher] {
        self.teachers.get(&spell).map(Vec::as_slice).unwrap_or(&[])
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
        self.attach.get(&item).map(Vec::as_slice).unwrap_or(&[]).iter().map(|row| ModAt {
            id: row.id,
            name: row.name.clone(),
            value: row.values[n],
            optic: row.optic,
            scale: row.scale,
            milli: row.milli[n],
        }).collect()
    }

    pub fn upgrade_from(&self, item: u32) -> &[Upgrade] {
        self.upgrades.get(&item).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn skipped(&self) -> u32 {
        self.skipped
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
    let parts: Vec<String> = sums.iter().map(|(_, name, v)| {
        let name = name.to_ascii_uppercase();
        if *v > 0 { format!("{name} +{v}") } else { format!("{name} {v}") }
    }).collect();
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
    let mut saw_cap = false;
    for raw in text.lines() {
        let line = raw.trim();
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
            Sec::Cap => parse_cap(&mut caps, &mut saw_cap, line),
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
    }
    Ok(book)
}

fn parse_blue(book: &mut Book, line: &str) -> bool {
    let Some(c) = take_cols(line, 7) else { return false };
    let Some(spell) = u32_col(c[0]) else { return false };
    let Some(skill) = u32_col(c[1]) else { return false };
    let Some(family) = u32_col(c[2]) else { return false };
    let Some(pool) = u32_col(c[3]) else { return false };
    let Ok(zone) = c[4].parse::<u16>() else { return false };
    let Ok(lo) = c[5].parse::<u16>() else { return false };
    let Ok(hi) = c[6].parse::<u16>() else { return false };
    book.teachers.entry(spell).or_default().push(Teacher { spell, skill, family, pool, zone, lo, hi });
    true
}

fn parse_rule(book: &mut Book, line: &str) -> bool {
    let Some(c) = take_cols(line, 2) else { return false };
    let Some(window) = i32_col(c[0]) else { return false };
    let Ok(rank) = c[1].parse::<u16>() else { return false };
    let caps = book.rule.as_ref().map(|r| r.caps).unwrap_or([0; 100]);
    book.rule = Some(LearnRule { window, rank, caps });
    true
}

fn parse_cap(caps: &mut [i32; 100], saw: &mut bool, line: &str) -> bool {
    let Some(c) = take_cols(line, 2) else { return false };
    let Ok(level) = c[0].parse::<usize>() else { return false };
    let Some(cap) = i32_col(c[1]) else { return false };
    if level > 99 {
        return false;
    }
    caps[level] = cap;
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

fn read_bounded(path: &Path, max: u64) -> Option<String> {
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

struct Source {
    path: PathBuf,
    modified: SystemTime,
    len: u64,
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

fn same_source(a: &Source, b: &Source) -> bool {
    a.path == b.path && a.modified == b.modified && a.len == b.len
}

fn load_first(paths: &[PathBuf]) -> Option<(Source, Book)> {
    for path in paths {
        let Some(source) = source_of(path) else { continue };
        let Some(text) = read_bounded(path, MAX_BYTES) else { continue };
        if let Ok(book) = parse(&text) {
            return Some((source, book));
        }
    }
    None
}

struct Cache {
    checked: Instant,
    source: Option<Source>,
    book: Option<Arc<Book>>,
}

fn refresh(cache: &mut Cache, now: Instant, paths: &[PathBuf]) -> Option<Arc<Book>> {
    if now.saturating_duration_since(cache.checked) < RECHECK {
        return cache.book.clone();
    }
    cache.checked = now;
    match load_first(paths) {
        Some((source, _)) if cache.source.as_ref().is_some_and(|prev| same_source(prev, &source)) => cache.book.clone(),
        Some((source, book)) => {
            let book = Arc::new(book);
            cache.source = Some(source);
            cache.book = Some(book.clone());
            Some(book)
        }
        None => {
            cache.source = None;
            cache.book = None;
            None
        }
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// The file from the first place that has one. Looked up again at most once a minute, and re-read
/// when that file's modified time or size changed.
pub fn book() -> Option<Arc<Book>> {
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if guard.is_none() {
        let mut cache = Cache { checked: now - RECHECK, source: None, book: None };
        let book = refresh(&mut cache, now, &data_paths());
        *guard = Some(cache);
        return book;
    }
    refresh(guard.as_mut().unwrap(), now, &data_paths())
}

/// Modified time and size of the file [`book`] last loaded. A new file changes the Pets tab hash.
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
        assert_eq!(rule.cap_at(1), 6);
        assert_eq!(rule.cap_at(99), 400);
        assert!(rule.can_learn(1, 6 - 29));
        assert!(!rule.can_learn(1, 6 - 30));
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
}
