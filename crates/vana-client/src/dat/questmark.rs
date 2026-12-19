//! `vana-client questmark-gen`: Quest Indicator mod NPC↔quest edges from a LandSandBoat checkout.

use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
struct Edge {
    npc: String,
    area: u8,
    number: u32,
    role: &'static str,
    zone: Option<u16>,
}

pub fn generate(lsb: &Path, out: &Path) -> Result<()> {
    let quests_lua = lsb.join("scripts/globals/quests.lua");
    let quest_ids = parse_quest_ids(&std::fs::read_to_string(&quests_lua).with_context(|| quests_lua.display().to_string())?);
    let zone_ids = load_zone_ids(lsb)?;
    let mut edges = BTreeSet::new();

    let quests_dir = lsb.join("scripts/quests");
    if quests_dir.is_dir() {
        walk_lua(&quests_dir, &mut |_path, text| {
            if let Some((area, number)) = parse_quest_new(text, &quest_ids) {
                collect_if_npcs(text, area, number, &zone_ids, &mut edges);
            }
        })?;
    }

    let zones_dir = lsb.join("scripts/zones");
    if zones_dir.is_dir() {
        walk_npc_scripts(&zones_dir, &quest_ids, &zone_ids, &mut edges)?;
    }

    write_lua(out, &edges)?;
    println!(
        "wrote {} ({} NPCs, {} edges) from {}",
        out.display(),
        edges.iter().map(|e| &e.npc).collect::<BTreeSet<_>>().len(),
        edges.len(),
        lsb.display()
    );
    Ok(())
}

fn quest_log_area(log: &str) -> Option<u8> {
    Some(match log {
        "SANDORIA" => 0,
        "BASTOK" => 1,
        "WINDURST" => 2,
        "JEUNO" => 3,
        "OTHER_AREAS" => 4,
        "OUTLANDS" => 5,
        "AHT_URHGAN" => 6,
        "CRYSTAL_WAR" => 7,
        "ABYSSEA" => 8,
        "ADOULIN" => 9,
        "COALITION" => 10,
        _ => return None,
    })
}

fn catalog_to_log(catalog: &str) -> String {
    match catalog {
        "sandoria" => "SANDORIA".into(),
        "bastok" => "BASTOK".into(),
        "windurst" => "WINDURST".into(),
        "jeuno" => "JEUNO".into(),
        "otherAreas" => "OTHER_AREAS".into(),
        "outlands" => "OUTLANDS".into(),
        "ahtUrhgan" => "AHT_URHGAN".into(),
        "crystalWar" => "CRYSTAL_WAR".into(),
        "abyssea" => "ABYSSEA".into(),
        "adoulin" => "ADOULIN".into(),
        "coalition" => "COALITION".into(),
        other => other.to_ascii_uppercase(),
    }
}

fn ambiguous_npc(name: &str) -> bool {
    matches!(
        name,
        "Moogle"
            | "Monument"
            | "Nomad Moogle"
            | "???"
            | "Home Point"
            | "Waypoint"
            | "Cavernous Maw"
            | "Cavernous Maw 2"
            | "Treasure Chest"
            | "Treasure Coffer"
            | "Treasure Casket"
    )
}

fn load_zone_ids(lsb: &Path) -> Result<HashMap<String, u16>> {
    let path = lsb.join("data/enums/zone.yaml");
    let text = std::fs::read_to_string(&path).with_context(|| path.display().to_string())?;
    let mut out = HashMap::new();
    let mut in_values = false;
    for line in text.lines() {
        if line.starts_with("values:") {
            in_values = true;
            continue;
        }
        if !in_values {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            let Some((k, v)) = line.trim().split_once(':') else { continue };
            if let Ok(id) = v.trim().parse::<u16>() {
                out.insert(k.trim().to_string(), id);
            }
        } else if !line.trim().is_empty() {
            break;
        }
    }
    anyhow::ensure!(!out.is_empty(), "no zones in {}", path.display());
    Ok(out)
}

fn zone_key_from_folder(name: &str) -> String {
    name.to_ascii_uppercase()
}

fn zone_from_bracket(line: &str, zone_ids: &HashMap<String, u16>) -> Option<u16> {
    let line = line.trim();
    let rest = line.strip_prefix("[xi.zone.")?;
    let key = rest.split(']').next()?.trim();
    zone_ids.get(key).copied()
}

fn looks_like_npc_name(name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || name.len() > 48 {
        return false;
    }
    name.contains('_') || name.contains('-') || name.starts_with(|c: char| c.is_ascii_uppercase())
}

fn npc_lua_name(stem: &str) -> Option<String> {
    let name = stem.replace('_', " ");
    looks_like_npc_name(&name).then(|| name.trim().to_string())
}

fn lua_npc_key_bytes(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let (rest, quote) = trimmed.strip_prefix("['").map(|r| (r, '\'')).or_else(|| trimmed.strip_prefix("[\"").map(|r| (r, '"')))?;
    let end = rest.find(quote)?;
    let key = rest[..end].trim();
    if key.is_empty() || key.len() > 48 || key.chars().any(|c| c.is_ascii_control()) {
        return None;
    }
  // Real NPC keys look like Gulldago, Illu_Bohjaa, Naiko-Paneiko — not zone four-cc tokens.
    if !looks_like_npc_name(key) {
        return None;
    }
    Some(key.replace('_', " "))
}

fn parse_quest_ids(text: &str) -> HashMap<(String, String), u32> {
    let mut out = HashMap::new();
    let mut log = None;
    for line in text.lines() {
        if let Some(i) = line.find("xi.questLog.") {
            let rest = &line[i + "xi.questLog.".len()..];
            if let Some(end) = rest.find(']') {
                log = Some(rest[..end].to_string());
            }
        }
        let Some(ref cur) = log else { continue };
        let Some((name, num)) = parse_name_eq_num(line.trim()) else { continue };
        if !name.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) {
            continue;
        }
        out.insert((cur.clone(), name), num);
    }
    out
}

fn parse_name_eq_num(line: &str) -> Option<(String, u32)> {
    let line = line.trim().trim_start_matches('{').trim();
    let (name, rest) = line.split_once('=')?;
    let name = name.trim().trim_end_matches(',');
    if name.is_empty() || name.starts_with('[') || name.starts_with("--") {
        return None;
    }
    let num: u32 = rest.split(['-', '/']).next()?.trim().trim_end_matches(',').parse().ok()?;
    Some((name.to_string(), num))
}

fn token_after<'a>(hay: &'a str, prefix: &str) -> Option<&'a str> {
    let i = hay.find(prefix)?;
    let rest = &hay[i + prefix.len()..];
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_')?;
    Some(&rest[..end])
}

fn parse_quest_ref(hay: &str) -> Option<(String, String)> {
    let catalog = token_after(hay, "xi.quest.id.")?;
    let const_name = token_after(hay, &format!("xi.quest.id.{catalog}."))?;
    Some((catalog_to_log(catalog), const_name.to_string()))
}

fn resolve_quest(hay: &str, ids: &HashMap<(String, String), u32>) -> Option<(u8, u32)> {
    let log = token_after(hay, "xi.questLog.")?;
    let area = quest_log_area(log)?;
    let (log2, qname) = parse_quest_ref(hay)?;
    let number = *ids.get(&(log2, qname))?;
    let _ = log;
    Some((area, number))
}

fn parse_quest_new(text: &str, ids: &HashMap<(String, String), u32>) -> Option<(u8, u32)> {
    let i = text.find("Quest:new(")?;
    resolve_quest(&text[i..], ids)
}

fn section_status_before(text: &str, pos: usize) -> Option<&'static str> {
    let start = pos.saturating_sub(1200);
    let window = &text[start..pos];
    if window.contains("QUEST_COMPLETED") {
        return None;
    }
    if window.contains("QUEST_ACCEPTED") || window.contains("status == xi.questStatus.QUEST_ACCEPTED") {
        return Some("progress");
    }
    if window.contains("QUEST_AVAILABLE") || window.contains("status == xi.questStatus.QUEST_AVAILABLE") {
        return Some("offer");
    }
    None
}

fn npc_block_has_trade(text: &str, start: usize) -> bool {
    text[start..].lines().take(48).any(|l| l.contains("onTrade"))
}

fn push_edge(edges: &mut BTreeSet<Edge>, npc: String, area: u8, number: u32, role: &'static str, zone: Option<u16>) {
    if ambiguous_npc(&npc) && zone.is_none() {
        return;
    }
    edges.insert(Edge { npc, area, number, role, zone });
}

fn collect_if_npcs(text: &str, area: u8, number: u32, zone_ids: &HashMap<String, u16>, edges: &mut BTreeSet<Edge>) {
    let mut byte = 0usize;
    let mut cur_zone = None;
    for line in text.lines() {
        if let Some(z) = zone_from_bracket(line, zone_ids) {
            cur_zone = Some(z);
        }
        if let Some(npc) = lua_npc_key_bytes(line) {
            if let Some(role) = section_status_before(text, byte) {
                push_edge(edges, npc.clone(), area, number, role, cur_zone);
                if role == "progress" && npc_block_has_trade(text, byte) {
                    push_edge(edges, npc, area, number, "turnin", cur_zone);
                }
            }
        }
        byte += line.len() + 1;
    }
}

fn collect_legacy_npc(
    path: &Path,
    text: &str,
    ids: &HashMap<(String, String), u32>,
    zone: Option<u16>,
    edges: &mut BTreeSet<Edge>,
) {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let Some(npc) = npc_lua_name(stem) else { return };
    let mut offers = BTreeSet::new();
    let mut completes = BTreeSet::new();
    for line in text.lines() {
        if line.contains("addQuest(") {
            if let Some((area, num)) = resolve_quest(line, ids) {
                offers.insert((area, num));
            }
        }
        if line.contains("completeQuest(") {
            if let Some((area, num)) = resolve_quest(line, ids) {
                completes.insert((area, num));
            }
        }
    }
    for (area, number) in offers {
        push_edge(edges, npc.clone(), area, number, "offer", zone);
    }
    for (area, number) in completes {
        push_edge(edges, npc.clone(), area, number, "turnin", zone);
    }
}

fn walk_lua(dir: &Path, f: &mut dyn FnMut(&Path, &str)) -> Result<()> {
    for e in std::fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let e = e?;
        let p = e.path();
        if p.is_dir() {
            walk_lua(&p, f)?;
        } else if p.extension().is_some_and(|x| x == "lua") {
            let text = std::fs::read_to_string(&p)?;
            f(&p, &text);
        }
    }
    Ok(())
}

fn walk_npc_scripts(
    zones: &Path,
    ids: &HashMap<(String, String), u32>,
    zone_ids: &HashMap<String, u16>,
    edges: &mut BTreeSet<Edge>,
) -> Result<()> {
    for zone in std::fs::read_dir(zones).with_context(|| zones.display().to_string())? {
        let zone = zone?;
        let key = zone.file_name().to_string_lossy().into_owned();
        let zid = zone_ids.get(&zone_key_from_folder(&key)).copied();
        let npcs = zone.path().join("npcs");
        if !npcs.is_dir() {
            continue;
        }
        for e in std::fs::read_dir(&npcs)? {
            let e = e?;
            let p = e.path();
            if p.extension().is_some_and(|x| x == "lua") {
                let text = std::fs::read_to_string(&p)?;
                collect_legacy_npc(&p, &text, ids, zid, edges);
            }
        }
    }
    Ok(())
}

fn write_lua(out: &Path, edges: &BTreeSet<Edge>) -> Result<()> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut by_npc: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
    for e in edges {
        by_npc.entry(e.npc.clone()).or_default().push(e.clone());
    }
    let mut w = String::from(
        "-- Generated by `vana-client questmark-gen` from LandSandBoat. Do not edit.\n\
         -- Regenerate after LSB quest work; load with require(\"npc_quest.generated\").\n\n\
         return {\n",
    );
    for (npc, mut list) in by_npc {
        list.sort_by(|a, b| (a.area, a.number, a.role).cmp(&(b.area, b.number, b.role)));
        let esc = npc.replace('\\', "\\\\").replace('"', "\\\"");
        w.push_str(&format!("  [\"{esc}\"] = {{\n"));
        for e in list {
            if let Some(z) = e.zone {
                w.push_str(&format!(
                    "    {{ area = {}, number = {}, role = {:?}, zone = {z} }},\n",
                    e.area, e.number, e.role
                ));
            } else {
                w.push_str(&format!("    {{ area = {}, number = {}, role = {:?} }},\n", e.area, e.number, e.role));
            }
        }
        w.push_str("  },\n");
    }
    w.push_str("}\n");
    std::fs::write(out, w).with_context(|| format!("writing {}", out.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn illu_legacy() {
        let ids = parse_quest_ids(
            "[xi.quest.area[xi.questLog.WINDURST]] =\n    { CREEPY_CRAWLIES = 39, }\n",
        );
        let text = "player:addQuest(xi.questLog.WINDURST, xi.quest.id.windurst.CREEPY_CRAWLIES)\n\
                    player:completeQuest(xi.questLog.WINDURST, xi.quest.id.windurst.CREEPY_CRAWLIES)";
        let mut edges = BTreeSet::new();
        collect_legacy_npc(Path::new("Illu_Bohjaa.lua"), text, &ids, Some(230), &mut edges);
        assert!(edges.contains(&Edge {
            npc: "Illu Bohjaa".into(),
            area: 2,
            number: 39,
            role: "offer",
            zone: Some(230),
        }));
        assert!(edges.contains(&Edge {
            npc: "Illu Bohjaa".into(),
            area: 2,
            number: 39,
            role: "turnin",
            zone: Some(230),
        }));
    }
}