//! Home points and survival guides on the Progress tab. Unlocked bits come from the teleport masks
//! the client already has. A favourite is a star in the config folder. Travel is not decided here:
//! the open menu's own option is the only thing that may be sent, and only when that option's kind
//! matches the list on screen.

use crate::dat::tpoints::{self, Point};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Kind 0 in the teleport table: a Home Point.
pub const KIND_HOME: u16 = 0;
/// Kind 1 in the teleport table: a crag telepoint.
pub const KIND_TELE: u16 = 1;
/// Kind 2 in the teleport table: a survival guide.
pub const KIND: u16 = 2;
/// Kind 3 in the teleport table: an Adoulin waypoint.
pub const KIND_WAY: u16 = 3;
/// Stars kept in the file. A longer file is read only up to this many ids.
pub const FAV_CAP: usize = 256;
const FILE_CAP: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub id: u16,
    pub zone: u16,
    pub bit: u8,
    pub x: f32,
    pub z: f32,
}

pub fn from_points(points: &[Point]) -> Vec<Guide> {
    from_kind(points, KIND)
}

/// Points of one teleport kind, zone then id.
pub fn from_kind(points: &[Point], kind: u16) -> Vec<Guide> {
    let mut out: Vec<Guide> = points
        .iter()
        .filter(|p| p.kind == kind)
        .map(|p| Guide { id: p.id, zone: p.zone, bit: p.bit, x: p.x, z: p.z })
        .collect();
    out.sort_by_key(|g| (g.zone, g.id));
    out
}

/// `None` until the client has the mask packet. Then the bit, the same test the map uses.
pub fn unlocked(masks: Option<&[u8; 64]>, kind: u16, bit: u8) -> Option<bool> {
    masks.map(|m| tpoints::registered(m, kind, bit))
}

/// The closest unlocked guide in `zone`. Another zone is not "near": the client has no path between them.
pub fn nearest(zone: u16, x: f32, z: f32, guides: &[Guide], open: impl Fn(&Guide) -> bool) -> Option<u16> {
    let mut best: Option<(u32, u16)> = None;
    for g in guides.iter().filter(|g| g.zone == zone && open(g)) {
        let dx = g.x - x;
        let dz = g.z - z;
        if !dx.is_finite() || !dz.is_finite() {
            continue;
        }
        let d = (dx * dx + dz * dz) as u32;
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, g.id));
        }
    }
    best.map(|(_, id)| id)
}

/// The message index the game's menu would send for this point. `None` when this menu did not offer
/// it, or offered a different kind. Options past 0x1f are ignored, matching the game's own point lookup.
pub fn travel_option(points: &[(u32, u16, u16)], kind: u16, id: u16) -> Option<u32> {
    points.iter().find(|(pos, k, pid)| *pos < 0x20 && *k == kind && *pid == id).map(|(pos, _, _)| *pos)
}

/// Order-independent. The nearest guide is part of it, so walking inside one guide's area does not
/// change it. Seconds and raw coordinates are not part of it.
pub fn world_key(
    zone: u16,
    x: f32,
    z: f32,
    guides: &[Guide],
    masks: Option<&[u8; 64]>,
    offers: Option<&HashMap<u32, (u16, u16)>>,
    fav_key: u64,
    kind: u16,
) -> u64 {
    let mut h = (zone as u64) << 48 ^ fav_key ^ (kind as u64) << 32;
    let open = |g: &Guide| unlocked(masks, kind, g.bit) == Some(true);
    h ^= nearest(zone, x, z, guides, open).unwrap_or(0xffff) as u64;
    if let Some(m) = masks {
        h ^= 1 << 63;
        for (i, b) in m.iter().enumerate() {
            h ^= (*b as u64) << ((i % 8) * 8);
        }
    }
    if let Some(points) = offers {
        for (pos, (k, id)) in points {
            if *k == kind {
                h ^= (*pos as u64).wrapping_mul(0x9E37) ^ (*id as u64) << 16;
            }
        }
    }
    h
}

pub fn fav_key(favs: &BTreeSet<u16>) -> u64 {
    let mut h = favs.len() as u64;
    for id in favs {
        h ^= (*id as u64).wrapping_mul(0x9E37_79B9);
    }
    h
}

pub fn fav_path() -> PathBuf {
    fav_file("thor-guides.txt")
}

/// Home Point stars. A different file from the guides, so the two lists do not share a star.
pub fn home_fav_path() -> PathBuf {
    fav_file("thor-homepoints.txt")
}

fn fav_file(name: &str) -> PathBuf {
    crate::config::config_path().parent().map(|p| p.join(name)).unwrap_or_else(|| PathBuf::from(name))
}

/// A missing file is empty. A file that is not UTF-8 is empty. A bad line is skipped.
pub fn load_favs(path: &Path) -> BTreeSet<u16> {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else { return BTreeSet::new() };
    let mut buf = Vec::new();
    if file.take(FILE_CAP).read_to_end(&mut buf).is_err() {
        return BTreeSet::new();
    }
    let Ok(text) = String::from_utf8(buf) else { return BTreeSet::new() };
    let mut out = BTreeSet::new();
    for line in text.lines() {
        if out.len() >= FAV_CAP {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(id) = line.parse::<u16>() {
            out.insert(id);
        }
    }
    out
}

/// One id per line, temp file then rename. At most [`FAV_CAP`] ids.
/// A bare filename has an empty parent. Creating that directory fails, so it is skipped.
pub fn save_favs(path: &Path, favs: &BTreeSet<u16>) -> bool {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let mut text = String::new();
    for id in favs.iter().take(FAV_CAP) {
        text.push_str(&format!("{id}\n"));
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn g(id: u16, zone: u16, x: f32, z: f32) -> Guide {
        Guide { id, zone, bit: id as u8, x, z }
    }

    #[test]
    fn nearest_unlocked_guide_is_in_this_zone() {
        let guides = [g(1, 100, 0.0, 0.0), g(2, 100, 10.0, 0.0), g(3, 101, 1.0, 0.0)];
        let open = |g: &Guide| g.id != 1;
        assert_eq!(nearest(100, 1.0, 0.0, &guides, open), Some(2));
        assert_eq!(nearest(101, 0.0, 0.0, &guides, |_| true), Some(3));
        assert_eq!(nearest(100, 0.0, 0.0, &guides, |_| false), None);
    }

    #[test]
    fn travel_uses_only_the_matching_menu_kind() {
        // Option 0 is a home point, option 1 a survival guide, option 2 a telepoint.
        // An option past 0x1f is the game's own cutoff.
        let menu = [(0u32, 0u16, 7u16), (1, 2, 9), (2, 1, 4), (0x20, 2, 11)];
        assert_eq!(travel_option(&menu, KIND, 9), Some(1));
        assert_eq!(travel_option(&menu, KIND, 7), None, "a home point option is not a guide");
        assert_eq!(travel_option(&menu, KIND, 4), None, "a telepoint option is not a guide");
        assert_eq!(travel_option(&menu, KIND, 11), None, "an option past 0x1f is not sent");
        assert_eq!(travel_option(&menu, KIND, 3), None);
        assert_eq!(travel_option(&menu, KIND_HOME, 7), Some(0));
        assert_eq!(travel_option(&menu, KIND_HOME, 9), None, "a guide option is not a home point");
        assert_eq!(travel_option(&menu, KIND_HOME, 4), None, "a telepoint option is not a home point");
        // Kind 1 is a telepoint crystal, not a conquest outpost. Outpost warps are not this menu.
        assert_eq!(travel_option(&menu, 1, 4), Some(2));
        assert_eq!(travel_option(&menu, 1, 7), None);
    }

    #[test]
    fn favourites_round_trip_and_a_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("thor-guides-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("thor-guides.txt");
        let mut favs = BTreeSet::new();
        favs.insert(12);
        favs.insert(400);
        favs.insert(7);
        assert!(save_favs(&path, &favs));
        assert!(!path.with_extension("txt.tmp").exists() && !dir.join("thor-guides.txt.tmp").exists());
        assert_eq!(load_favs(&path), favs);
        std::fs::write(&path, "nope\n12\n\n400\n").unwrap();
        let kept = load_favs(&path);
        assert!(kept.contains(&12) && kept.contains(&400) && kept.len() == 2);
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(load_favs(&path).is_empty(), "a non-UTF8 file is empty");
        assert!(load_favs(&dir.join("missing.txt")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        let bare = PathBuf::from(format!("thor-guides-bare-{}.txt", std::process::id()));
        let mut one = BTreeSet::new();
        one.insert(12);
        assert!(save_favs(&bare, &one), "a bare filename still saves");
        assert!(load_favs(&bare).contains(&12));
        let _ = std::fs::remove_file(&bare);
    }
}
