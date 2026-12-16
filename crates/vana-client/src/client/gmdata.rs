//! Zone and monster lists for the GM tab.
//!
//! `tools/gen_gmdata.py` reads a LandSandBoat checkout and writes `gm-data.txt`. That file is server
//! data, so it is not committed. The client reads it from its data folder (and, on Android, from
//! Download). A missing file is tried again later: adding one is picked up without a restart.
//! Without it the pickers say so and the id fields stay.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub id: u16,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mob {
    pub zone: u16,
    pub nm: bool,
    pub lo: u16,
    pub hi: u16,
    pub ids: Vec<u32>,
    pub name: String,
    /// Species from the generator, when the file has that column. Empty on a file written before it.
    pub family: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    zones: Vec<Zone>,
    mobs: Vec<Mob>,
}

impl Catalog {
    pub fn zones_matching(&self, query: &str) -> Vec<&Zone> {
        self.zones.iter().filter(|z| hit(&z.name, query)).collect()
    }

    pub fn zone_name(&self, id: u16) -> Option<&str> {
        self.zones.iter().find(|z| z.id == id).map(|z| z.name.as_str())
    }

    /// Level range for a monster name in this zone. `None` when the file has no row, or the range is unknown (`?`).
    pub fn levels(&self, zone: u16, name: &str) -> Option<(u16, u16)> {
        let mob = self.mobs.iter().find(|m| m.zone == zone && m.name.eq_ignore_ascii_case(name))?;
        (mob.lo != 0).then_some((mob.lo, mob.hi))
    }

    pub fn all_mobs(&self) -> &[Mob] {
        &self.mobs
    }

    /// NMs first, then name. Several spawn ids of one name are already one row.
    pub fn mobs_in(&self, zone: u16, query: &str) -> Vec<&Mob> {
        let mut rows: Vec<&Mob> = self.mobs.iter().filter(|m| m.zone == zone && hit(&m.name, query)).collect();
        rows.sort_by(|a, b| {
            b.nm.cmp(&a.nm).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        rows
    }
}

/// The first id that is not already up, or the first id when every one is (or none can be told apart).
pub fn pick_id(ids: &[u32], up: impl Fn(u32) -> bool) -> Option<u32> {
    if ids.is_empty() {
        return None;
    }
    ids.iter().copied().find(|id| !up(*id)).or_else(|| ids.first().copied())
}

pub fn filter_names(names: &[String], query: &str) -> Vec<String> {
    names.iter().filter(|n| hit(n, query)).cloned().collect()
}

/// `lo-hi` with an ASCII hyphen. The companion font has no en dash, which used to draw as `?`.
/// `0-0` is a spawn whose level the generator did not know.
pub fn level_span(lo: u16, hi: u16) -> String {
    if lo == 0 && hi == 0 { "?".to_string() } else { format!("{lo}-{hi}") }
}

fn hit(name: &str, query: &str) -> bool {
    let q = query.trim();
    q.is_empty() || name.to_ascii_lowercase().contains(&q.to_ascii_lowercase())
}

/// A level column. `?` is an unknown range (stored as 0). Anything else that is not a `u16` is a bad line.
fn level_col(text: &str) -> Option<u16> {
    if text == "?" {
        return Some(0);
    }
    text.parse().ok()
}

/// One data row. A malformed line is `None` and the caller skips it.
fn parse_row(line: &str) -> Option<Result<Zone, Mob>> {
    let mut cols = line.split('\t');
    match cols.next() {
        Some("Z") => {
            let id: u16 = cols.next()?.parse().ok()?;
            let name = cols.next()?;
            if cols.next().is_some() || name.is_empty() {
                return None;
            }
            Some(Ok(Zone { id, name: name.to_string() }))
        }
        Some("M") => {
            let zone: u16 = cols.next()?.parse().ok()?;
            let nm = match cols.next() {
                Some("1") => true,
                Some("0") => false,
                _ => return None,
            };
            let lo = level_col(cols.next()?)?;
            let hi = level_col(cols.next()?)?;
            if lo > hi || (lo == 0) != (hi == 0) {
                return None;
            }
            let ids_raw = cols.next()?;
            let name = cols.next()?;
            let family = cols.next().unwrap_or("");
            if cols.next().is_some() || name.is_empty() || ids_raw.is_empty() || family.contains('\t') {
                return None;
            }
            let mut ids = Vec::new();
            for part in ids_raw.split(',') {
                let id: u32 = part.parse().ok()?;
                if id == 0 {
                    return None;
                }
                ids.push(id);
            }
            ids.sort_unstable();
            ids.dedup();
            if ids.is_empty() {
                return None;
            }
            Some(Err(Mob { zone, nm, lo, hi, ids, name: name.to_string(), family: family.to_string() }))
        }
        _ => None,
    }
}

pub fn parse(text: &str) -> Result<Catalog, String> {
    let mut zones = Vec::new();
    let mut mobs = Vec::new();
    let mut saw_version = false;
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
        // A bad line is skipped. The rest of the file still loads.
        match parse_row(line) {
            Some(Ok(zone)) => zones.push(zone),
            Some(Err(mob)) => mobs.push(mob),
            None => {}
        }
    }
    if !saw_version {
        return Err("empty gm-data".into());
    }
    zones.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(a.id.cmp(&b.id)));
    Ok(Catalog { zones, mobs })
}

/// A few megabytes. Larger than a full zone and monster list, small enough that a planted file
/// cannot allocate without bound on the thread that opens a picker.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// How often a picker looks again to see whether `gm-data.txt` was added or replaced.
const RECHECK: Duration = Duration::from_secs(60);

fn data_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "android")]
    {
        vec![
            crate::config::data_dir().join("gm-data.txt"),
            PathBuf::from("/storage/emulated/0/Download/gm-data.txt"),
            PathBuf::from("/storage/emulated/0/vana-thor/gm-data.txt"),
        ]
    }
    #[cfg(not(target_os = "android"))]
    {
        vec![crate::config::data_dir().join("gm-data.txt")]
    }
}

/// A regular file no larger than `max` bytes. A directory, a pipe, or a bigger file is skipped.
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

/// The first path that is a regular file under the cap and parses. A bad line inside it is skipped
/// by `parse`; a file that is not gm-data at all is not this one.
fn load_first(paths: &[PathBuf]) -> Option<(Source, Catalog)> {
    for path in paths {
        let Some(source) = source_of(path) else { continue };
        let Some(text) = read_bounded(path, MAX_BYTES) else { continue };
        if let Ok(cat) = parse(&text) {
            return Some((source, cat));
        }
    }
    None
}

struct Cache {
    /// None means a check is due. Do not compute `now - RECHECK`: subtracting a Duration from an
    /// Instant panics when the clock cannot go back that far.
    checked: Option<Instant>,
    source: Option<Source>,
    catalog: Option<Arc<Catalog>>,
}

fn refresh(cache: &mut Cache, now: Instant, paths: &[PathBuf]) -> Option<Arc<Catalog>> {
    if cache.checked.is_some_and(|t| now.saturating_duration_since(t) < RECHECK) {
        return cache.catalog.clone();
    }
    cache.checked = Some(now);
    match load_first(paths) {
        Some((source, _)) if cache.source.as_ref().is_some_and(|prev| same_source(prev, &source)) => {
            cache.catalog.clone()
        }
        Some((source, cat)) => {
            let cat = Arc::new(cat);
            cache.source = Some(source);
            cache.catalog = Some(cat.clone());
            Some(cat)
        }
        None => {
            cache.source = None;
            cache.catalog = None;
            None
        }
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// The file from the first place that has one. Looked up again at most once a minute, and re-read
/// when that file's modified time or size changed, so copying it in later does not need a restart.
pub fn catalog() -> Option<Arc<Catalog>> {
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if guard.is_none() {
        let mut cache = Cache { checked: None, source: None, catalog: None };
        let cat = refresh(&mut cache, now, &data_paths());
        *guard = Some(cache);
        return cat;
    }
    refresh(guard.as_mut().unwrap(), now, &data_paths())
}

/// Modified time and size of the file [`catalog`] last loaded. A regenerated file with the same
/// row count still changes this, so the Bestiary tab rebuilds.
pub fn catalog_stamp() -> u64 {
    let _ = catalog();
    let guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(source) = guard.as_ref().and_then(|c| c.source.as_ref()) else { return 0 };
    let secs = source.modified.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    secs.wrapping_shl(32) | (source.len & 0xffff_ffff)
}

pub const MISSING: &str = "Pickers need gm-data, see README.";

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# fixture
V1
Z\t101\tEast Ronfaure
Z\t100\tWest Ronfaure
M\t100\t0\t2\t4\t2,1\tWild Rabbit
M\t100\t1\t3\t5\t9\tJaggedy-Eared Jack
M\t100\t0\t1\t1\t4\tForest Hare\tRabbit
M\t101\t1\t8\t10\t20\tFungus Beetle
";

    #[test]
    fn parse_orders_zones_and_keeps_spawn_ids_sorted() {
        let cat = parse(SAMPLE).unwrap();
        assert_eq!(
            cat.zones_matching("").iter().map(|z| z.name.as_str()).collect::<Vec<_>>(),
            ["East Ronfaure", "West Ronfaure"]
        );
        assert_eq!(cat.zone_name(100), Some("West Ronfaure"));
        assert!(MISSING.contains("gm-data"));
        let rabbit = cat.mobs_in(100, "rabbit");
        assert_eq!(rabbit.len(), 1);
        assert_eq!(rabbit[0].ids, vec![1, 2]);
        assert_eq!(parse("nope").unwrap_err(), "expected V1");
        assert!(parse("").is_err());
        // A malformed line is skipped. The rabbit on the next line still loads.
        let skipped = parse("V1\nM\tbad line\nM\t100\t0\t2\t4\t2\tWild Rabbit\n").unwrap();
        assert_eq!(skipped.mobs_in(100, "rabbit").len(), 1);
        assert!(skipped.mobs_in(100, "bad").is_empty());
        let unknown = parse("V1\nM\t100\t0\t?\t?\t4\tGhost\n").unwrap();
        assert_eq!(level_span(unknown.mobs_in(100, "")[0].lo, unknown.mobs_in(100, "")[0].hi), "?");
        assert_eq!(cat.levels(100, "wild rabbit"), Some((2, 4)));
        assert_eq!(unknown.levels(100, "Ghost"), None);
    }

    #[test]
    fn mobs_are_nms_first_then_name_and_the_query_is_case_insensitive() {
        let cat = parse(SAMPLE).unwrap();
        let names: Vec<_> = cat.mobs_in(100, "").iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Jaggedy-Eared Jack", "Forest Hare", "Wild Rabbit"]);
        assert!(cat.mobs_in(100, "")[0].nm);
        assert_eq!(cat.mobs_in(100, "HARE")[0].name, "Forest Hare");
        assert_eq!(cat.mobs_in(100, "HARE")[0].family, "Rabbit");
        assert_eq!(cat.mobs_in(100, "rabbit")[0].family, "");
        assert!(cat.mobs_in(100, "beetle").is_empty());
        assert_eq!(cat.zones_matching("ron").len(), 2);
        assert_eq!(cat.zones_matching("east").len(), 1);
        assert_eq!(level_span(37, 41), "37-41");
        assert_eq!(level_span(0, 0), "?");
    }

    #[test]
    fn a_huge_or_non_file_is_not_read_and_a_new_file_waits_out_the_minute() {
        let dir = std::env::temp_dir().join(format!("gmdata-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gm-data.txt");
        assert!(read_bounded(&path, 16).is_none(), "a missing file");
        std::fs::write(&path, "V1\n").unwrap();
        assert_eq!(read_bounded(&path, 16).as_deref(), Some("V1\n"));
        assert!(read_bounded(&path, 1).is_none(), "over the cap");
        assert!(read_bounded(&dir, 16).is_none(), "a directory");

        let paths = vec![path.clone()];
        let mut cache = Cache { checked: None, source: None, catalog: None };
        let now = Instant::now();
        let first = refresh(&mut cache, now, &paths).expect("the file loads");
        assert!(first.zones_matching("").is_empty());
        std::fs::write(&path, "V1\nZ\t1\tAdded\n").unwrap();
        // Inside the minute the replacement is not read.
        let held = refresh(&mut cache, now + Duration::from_secs(30), &paths).unwrap();
        assert!(held.zone_name(1).is_none());
        let later = refresh(&mut cache, now + RECHECK, &paths).unwrap();
        assert_eq!(later.zone_name(1), Some("Added"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pick_id_skips_one_that_is_already_up() {
        assert_eq!(pick_id(&[10, 11, 12], |n| n == 10), Some(11));
        assert_eq!(pick_id(&[10, 11], |n| n == 10 || n == 11), Some(10));
        assert_eq!(pick_id(&[], |_| false), None);
        let names = ["Bob".into(), "alice".into(), "Cara".into()];
        assert_eq!(filter_names(&names, "A"), vec!["alice".to_string(), "Cara".to_string()]);
        assert_eq!(filter_names(&names, "").len(), 3);
    }
}
