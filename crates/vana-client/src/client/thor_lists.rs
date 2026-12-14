//! Checklist counts. Every number comes from bits or tables the caller already has.

/// One list's done and total. `done` is never above `total`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    pub done: usize,
    pub total: usize,
}

impl Count {
    pub fn of(done: usize, total: usize) -> Self {
        Self { done: done.min(total), total }
    }
}

pub fn bit(bits: &[u8], id: u16) -> bool {
    let i = id as usize;
    bits.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)
}

/// How many of `ids` have their bit set. Ids past the bit vector count as missing.
pub fn bits(bits: &[u8], ids: &[u16]) -> Count {
    Count::of(ids.iter().filter(|id| bit(bits, **id)).count(), ids.len())
}

/// True when some job can learn the spell. A level of -1 means that job cannot.
/// Trusts are not judged this way: their level row is a different table.
pub fn spell_learnable(levels: &[i16]) -> bool {
    levels.iter().any(|&l| l >= 0)
}

/// Spell kind 8 is a trust. A spell every job marks -1 is not one a player can learn.
/// `learnable` is ignored for trusts. Unused records (id 0) are left out.
pub fn spells_and_trusts(known: &[u8], rows: &[(u16, u16, bool)]) -> (Count, Count) {
    let mut spells = Vec::new();
    let mut trusts = Vec::new();
    for &(id, kind, learnable) in rows {
        if id == 0 {
            continue;
        }
        if kind == 8 {
            trusts.push(id);
        } else if learnable {
            spells.push(id);
        }
    }
    (bits(known, &spells), bits(known, &trusts))
}

/// A skill the checklist counts. Slot 0 is not a skill. Slots with no name, and automaton slots
/// 22–24, are not in this packet's menu. `0xffff` is absent. `0x8000` is an unused slot or a skill
/// this job cannot use (the cap bit with a level of 0). A real cap is `0x8000` plus the level.
pub fn skill_in_list(i: usize, v: u16) -> bool {
    i != 0 && i < 64 && !(22..=24).contains(&i) && skill_label(i) != "Skill" && v != 0xffff && v != 0x8000
}

/// Done means a level or rank above zero, among the slots [`skill_in_list`] keeps.
pub fn skills(base: &[u16]) -> Count {
    let mut done = 0;
    let mut total = 0;
    for (i, v) in base.iter().enumerate().take(64) {
        if !skill_in_list(i, *v) {
            continue;
        }
        total += 1;
        if v & 0x7fff != 0 {
            done += 1;
        }
    }
    Count::of(done, total)
}

/// Warp kinds in the teleport table: 0 home point, 1 outpost (telepoint), 2 survival guide, 3 waypoint.
pub fn warps(points: &[(u16, u8)], open: impl Fn(u16, u8) -> bool) -> [Count; 4] {
    let mut done = [0usize; 4];
    let mut total = [0usize; 4];
    for &(kind, bit) in points {
        if kind > 3 {
            continue;
        }
        let i = kind as usize;
        total[i] += 1;
        if open(kind, bit) {
            done[i] += 1;
        }
    }
    std::array::from_fn(|i| Count::of(done[i], total[i]))
}

/// What a map needs before it can be shown. `Nothing` and `Always` are not maps the player owns.
/// `Always` is a town with no map key item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapNeed {
    Always,
    Nothing,
    Item(u16),
}

/// One count per map key item. Floors that share an item count once. Towns with no item are left out.
pub fn maps(needs: &[MapNeed], owned: impl Fn(u16) -> bool) -> Count {
    let mut done = 0;
    let mut total = 0;
    for (i, n) in needs.iter().enumerate() {
        let MapNeed::Item(id) = n else { continue };
        if needs[..i].iter().any(|p| matches!(p, MapNeed::Item(x) if x == id)) {
            continue;
        }
        total += 1;
        if owned(*id) {
            done += 1;
        }
    }
    Count::of(done, total)
}

pub fn keys(ids: &[u16], owned: impl Fn(u16) -> bool) -> Count {
    Count::of(ids.iter().filter(|id| owned(**id)).count(), ids.len())
}

/// `missing` keeps only the ids whose bit is off.
pub fn missing<'a>(bits: &'a [u8], ids: &'a [u16]) -> impl Iterator<Item = u16> + 'a {
    ids.iter().copied().filter(move |id| !bit(bits, *id))
}

/// A dirty-hash mix of a byte table. Order matters; length is mixed in.
pub fn fold(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ bytes.len() as u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

pub fn fold_words(words: &[u32]) -> u64 {
    let mut h = 0x8422_2325_cbf2_9ce4u64 ^ words.len() as u64;
    for w in words {
        h ^= *w as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// The skill slot's name, from the server's skill enum. A slot with no name stays "Skill".
pub fn skill_label(id: usize) -> &'static str {
    match id {
        1 => "Hand-to-hand",
        2 => "Dagger",
        3 => "Sword",
        4 => "Great Sword",
        5 => "Axe",
        6 => "Great Axe",
        7 => "Scythe",
        8 => "Polearm",
        9 => "Katana",
        10 => "Great Katana",
        11 => "Club",
        12 => "Staff",
        22 => "Automaton Melee",
        23 => "Automaton Ranged",
        24 => "Automaton Magic",
        25 => "Archery",
        26 => "Marksmanship",
        27 => "Throwing",
        28 => "Guard",
        29 => "Evasion",
        30 => "Shield",
        31 => "Parrying",
        32 => "Divine Magic",
        33 => "Healing Magic",
        34 => "Enhancing Magic",
        35 => "Enfeebling Magic",
        36 => "Elemental Magic",
        37 => "Dark Magic",
        38 => "Summoning Magic",
        39 => "Ninjutsu",
        40 => "Singing",
        41 => "String Instrument",
        42 => "Wind Instrument",
        43 => "Blue Magic",
        44 => "Geomancy",
        45 => "Handbell",
        48 => "Fishing",
        49 => "Woodworking",
        50 => "Smithing",
        51 => "Goldsmithing",
        52 => "Clothcraft",
        53 => "Leathercraft",
        54 => "Bonecraft",
        55 => "Alchemy",
        56 => "Cooking",
        57 => "Synergy",
        58 => "Riding",
        59 => "Digging",
        _ => "Skill",
    }
}

pub fn count_text(name: &str, c: Count) -> String {
    format!("{name}  {}/{}", c.done, c.total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_from_a_made_up_state() {
        // Bits 0, 1 and 9 set. Spells 1 and 2 are learnable. Spell 4 is known but every level is -1.
        // Trusts are counted even when the flag is false. Unused id 0 is dropped.
        let known = {
            let mut b = vec![0u8; 4];
            b[0] = 0b0001_0111;
            b[1] = 0b0000_0010;
            b
        };
        let rows = [(0u16, 1u16, true), (1, 1, true), (2, 2, true), (4, 1, false), (9, 8, true), (10, 8, false)];
        let (spells, trusts) = spells_and_trusts(&known, &rows);
        assert_eq!(spells, Count { done: 2, total: 2 });
        assert_eq!(trusts, Count { done: 1, total: 2 });
        assert!(!spell_learnable(&[-1; 3]));
        assert!(spell_learnable(&[-1, 5, -1]));
        assert_eq!(missing(&known, &[9, 10]).collect::<Vec<_>>(), vec![10]);

        let owned = |id: u16| id == 4 || id == 8;
        assert_eq!(keys(&[1, 4, 8, 9], owned), Count { done: 2, total: 4 });
        // Always (a town) and Nothing are not maps. Two floors share item 4, so it counts once.
        let needs =
            [MapNeed::Always, MapNeed::Nothing, MapNeed::Item(4), MapNeed::Item(4), MapNeed::Item(5), MapNeed::Item(8)];
        assert_eq!(maps(&needs, owned), Count { done: 2, total: 3 });

        // Slot 0 ignored. 0xffff absent. 0 present but not done. 12 done. 0x8005 is a capped rank, done.
        // 0x8000 is unused (13), automaton (22) or a skill this job cannot use (25). A named slot with
        // a real level in the automaton range is still not this menu. An unnamed slot is not a skill.
        let mut base = [0xffffu16; 64];
        base[0] = 50;
        base[1] = 0;
        base[2] = 12;
        base[13] = 0x8000;
        base[14] = 40;
        base[22] = 50;
        base[25] = 0x8000;
        base[46] = 0x8000;
        base[48] = 0x8005;
        assert!(!skill_in_list(13, 0x8000));
        assert!(!skill_in_list(14, 40));
        assert!(!skill_in_list(22, 50));
        assert!(!skill_in_list(25, 0x8000));
        assert!(skill_in_list(2, 12));
        assert_eq!(skills(&base), Count { done: 2, total: 3 });

        let points = [(0u16, 0u8), (0, 1), (2, 0), (3, 2), (9, 0)];
        let open = |_kind: u16, bit: u8| bit == 0;
        let w = warps(&points, open);
        assert_eq!(w[0], Count { done: 1, total: 2 });
        assert_eq!(w[1], Count { done: 0, total: 0 });
        assert_eq!(w[2], Count { done: 1, total: 1 });
        assert_eq!(w[3], Count { done: 0, total: 1 });
        assert_eq!(skill_label(1), "Hand-to-hand");
        assert_eq!(skill_label(48), "Fishing");
        assert_eq!(skill_label(0), "Skill");
        assert_eq!(count_text("Spells", Count { done: 1, total: 3 }), "Spells  1/3");
        assert_ne!(fold(&[1, 0]), fold(&[0, 1]));
        assert_ne!(fold_words(&[1]), fold_words(&[2]));
    }
}
