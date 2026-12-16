#!/usr/bin/env python3
"""Write job-data.txt from a LandSandBoat checkout.

Blue-spell teachers, the server's Blue Magic learn check, fishing spots, automaton
attachment modifiers and the upgrade steps the scripts implement. LandSandBoat is
GPL-3.0 and this client is MIT, so the file is built on the user's machine. It is
not committed and it is not in the APK. The generator is code only: its self-check
uses invented rows.

    python3 tools/gen_jobdata.py /path/to/land-sandboat --out job-data.txt
    python3 tools/gen_jobdata.py --check

Standard library only. A missing source file drops that section and warns.
"""

from __future__ import annotations

import argparse
import io
import re
import sys
import tempfile
from contextlib import redirect_stderr
from pathlib import Path


def split_values(line: str) -> list[str] | None:
    """The parenthesised row of one INSERT. Quotes and hex blobs stay one field."""
    mark = line.find("VALUES")
    if mark < 0:
        return None
    start = line.find("(", mark)
    if start < 0:
        return None
    out: list[str] = []
    buf: list[str] = []
    in_str = False
    i = start + 1
    while i < len(line):
        c = line[i]
        if in_str:
            if c == "\\":
                if i + 1 < len(line):
                    buf.append(line[i + 1])
                    i += 2
                    continue
            if c == "'":
                if i + 1 < len(line) and line[i + 1] == "'":
                    buf.append("'")
                    i += 2
                    continue
                in_str = False
                i += 1
                continue
            buf.append(c)
            i += 1
            continue
        if c == "'":
            in_str = True
        elif c == ",":
            out.append("".join(buf).strip())
            buf = []
        elif c == ")":
            out.append("".join(buf).strip())
            return out
        else:
            buf.append(c)
        i += 1
    return None


def table_columns(text: str, table: str) -> list[str]:
    """Column names from the first CREATE TABLE for `table`, in order."""
    pat = re.compile(
        rf"CREATE TABLE(?:\s+IF\s+NOT\s+EXISTS)?\s+`?{re.escape(table)}`?\s*\(",
        re.I,
    )
    m = pat.search(text)
    if not m:
        return []
    depth = 1
    i = m.end()
    body: list[str] = []
    while i < len(text) and depth:
        c = text[i]
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                break
        body.append(c)
        i += 1
    defs: list[str] = []
    buf: list[str] = []
    depth = 0
    for c in "".join(body):
        if c == "(":
            depth += 1
            buf.append(c)
        elif c == ")":
            depth = max(0, depth - 1)
            buf.append(c)
        elif c == "," and depth == 0:
            defs.append("".join(buf))
            buf = []
        else:
            buf.append(c)
    if buf:
        defs.append("".join(buf))
    cols: list[str] = []
    for raw in defs:
        line = raw.strip()
        while line.startswith("--") or line.startswith("/*"):
            if line.startswith("--"):
                nl = line.find("\n")
                line = "" if nl < 0 else line[nl + 1 :].strip()
            else:
                end_c = line.find("*/")
                line = "" if end_c < 0 else line[end_c + 2 :].strip()
        if not line:
            continue
        head = line.split()[0].strip("`")
        if head.upper() in {"PRIMARY", "KEY", "UNIQUE", "CONSTRAINT", "INDEX", "FULLTEXT"}:
            continue
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", head):
            cols.append(head)
    return cols


def load_rows(path: Path, table: str) -> tuple[list[str], list[list[str]]]:
    text = path.read_text(encoding="utf-8", errors="replace")
    cols = table_columns(text, table)
    rows: list[list[str]] = []
    for line in text.splitlines():
        # A commented-out INSERT is not a row. Embalming Earth is one of those.
        if line.lstrip().startswith("--") or line.lstrip().startswith("/*"):
            continue
        if "INSERT" not in line or "VALUES" not in line or table not in line:
            continue
        vals = split_values(line)
        if vals:
            rows.append(vals)
    return cols, rows


def col(row: list[str], cols: list[str], name: str) -> str | None:
    try:
        i = cols.index(name)
    except ValueError:
        return None
    if i >= len(row):
        return None
    return row[i]


def num(text: str | None) -> int | None:
    if text is None:
        return None
    text = text.strip()
    if not text or text.upper() == "NULL":
        return None
    try:
        if text[:2].lower() == "0x":
            return int(text, 16)
        return int(text, 10)
    except ValueError:
        return None


def need(path: Path, section: str) -> bool:
    if path.is_file():
        return True
    print(f"warning: missing {path}, {section} dropped", file=sys.stderr)
    return False


def yaml_ints(text: str) -> dict[str, int]:
    """`key: number` lines. Comments after the number are ignored."""
    out: dict[str, int] = {}
    for m in re.finditer(r"^(\s*)([A-Za-z_][A-Za-z0-9_]*)\s*:\s+(-?\d+)\b", text, re.M):
        out[m.group(2)] = int(m.group(3))
    return out


def item_enum(text: str) -> dict[str, int]:
    out: dict[str, int] = {}
    for m in re.finditer(r"^\s*([A-Z][A-Z0-9_]*)\s*=\s*(\d+)\s*,", text, re.M):
        out[m.group(1)] = int(m.group(2))
    return out


def resolve_item(token: str, items: dict[str, int]) -> int | None:
    token = token.strip().rstrip(",")
    if token.startswith("xi.item."):
        return items.get(token[len("xi.item.") :])
    return num(token)


def brace_end(text: str, open_at: int) -> int | None:
    """Index just past the `}` that closes text[open_at] == '{'."""
    if open_at >= len(text) or text[open_at] != "{":
        return None
    depth = 0
    i = open_at
    quote: str | None = None
    while i < len(text):
        c = text[i]
        if quote:
            if c == "\\":
                i += 2
                continue
            if c == quote:
                quote = None
            i += 1
            continue
        if c in "'\"":
            quote = c
            i += 1
            continue
        if c == "-" and text.startswith("--", i):
            nl = text.find("\n", i)
            i = len(text) if nl < 0 else nl + 1
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return None


def top_pieces(body: str) -> list[str]:
    """Comma-separated pieces of a `{ ... }` body, not splitting nested braces."""
    if not body or body[0] != "{":
        return []
    end = brace_end(body, 0)
    if end is None:
        return []
    inner = body[1 : end - 1]
    parts: list[str] = []
    buf: list[str] = []
    depth = 0
    quote: str | None = None
    i = 0
    while i < len(inner):
        c = inner[i]
        if quote:
            buf.append(c)
            if c == "\\":
                if i + 1 < len(inner):
                    buf.append(inner[i + 1])
                    i += 2
                    continue
            if c == quote:
                quote = None
            i += 1
            continue
        if c in "'\"":
            quote = c
            buf.append(c)
        elif c == "-" and inner.startswith("--", i):
            nl = inner.find("\n", i)
            i = len(inner) if nl < 0 else nl + 1
            continue
        elif c == "{":
            depth += 1
            buf.append(c)
        elif c == "}":
            depth -= 1
            buf.append(c)
        elif c == "," and depth == 0:
            parts.append("".join(buf).strip())
            buf = []
        else:
            buf.append(c)
        i += 1
    tail = "".join(buf).strip()
    if tail:
        parts.append(tail)
    return [p for p in parts if p]


def merge_span(
    families: dict[tuple[int, int, int], tuple[int, int] | None],
    key: tuple[int, int, int],
    span: tuple[int, int] | None,
) -> dict[tuple[int, int, int], tuple[int, int] | None]:
    if key not in families:
        families[key] = span
        return families
    cur = families[key]
    if span is None:
        return families
    if cur is None:
        families[key] = span
    else:
        families[key] = (min(cur[0], span[0]), max(cur[1], span[1]))
    return families


def skill_list_ids(text: str) -> set[int]:
    found: set[int] = set()
    for n in re.findall(r"SKILL_LIST\s*,\s*(\d+)", text):
        if int(n):
            found.add(int(n))
    for n in re.findall(r"[Ss]killList(?:'\s*,|\s*=)\s*(\d+)", text):
        if int(n):
            found.add(int(n))
    return found


def script_skill_lists(root: Path, group_rows: list[list[str]], group_cols: list[str]) -> dict[tuple[int, int], set[int]]:
    """Skill lists a mob script turns on, keyed by zone and pool. The pool row often stays on another list."""
    zone_path = root / "data" / "enums" / "zone.yaml"
    mobs = root / "scripts" / "zones"
    if not zone_path.is_file() or not mobs.is_dir():
        return {}
    zones = yaml_ints(zone_path.read_text(encoding="utf-8", errors="replace"))
    by_name: dict[tuple[int, str], set[int]] = {}
    for row in group_rows:
        zone = num(col(row, group_cols, "zoneid"))
        pool = num(col(row, group_cols, "poolid"))
        name = (col(row, group_cols, "name") or "").strip().lower()
        if zone is None or pool is None or not name:
            continue
        by_name.setdefault((zone, name), set()).add(pool)
    out: dict[tuple[int, int], set[int]] = {}
    cache: dict[Path, set[int]] = {}
    require_re = re.compile(r"mixins/families/([A-Za-z0-9_]+)")
    for script in mobs.glob("*/mobs/*.lua"):
        text = script.read_text(encoding="utf-8", errors="replace")
        ids = skill_list_ids(text)
        for mix in require_re.findall(text):
            path = root / "scripts" / "mixins" / "families" / f"{mix}.lua"
            if path not in cache:
                cache[path] = skill_list_ids(path.read_text(encoding="utf-8", errors="replace")) if path.is_file() else set()
            ids |= cache[path]
        if not ids:
            continue
        zone = zones.get(script.parent.parent.name.lower())
        if zone is None:
            continue
        for pool in by_name.get((zone, script.stem.lower()), ()):
            out.setdefault((zone, pool), set()).update(ids)
    return out


def element_index(bits: int) -> int | None:
    """The element whose 4-bit nibble is set. Fire is 0, the same order the client uses."""
    for i in range(8):
        if (bits >> (4 * i)) & 0xF:
            return i
    return None


def clean_cell(text: str) -> str:
    return " ".join(text.replace("\t", " ").replace("\r", " ").replace("\n", " ").split())


def server_name(packet: str, internal: str) -> str:
    """The monster as the server spells it. Underscores in the script name are spaces."""
    raw = packet.strip() or internal.strip()
    return clean_cell(raw.replace("_", " "))


# --- sections -----------------------------------------------------------------


def unquote(text: str) -> str:
    """A quoted yaml scalar, or the text itself. These files quote a key only sometimes."""
    text = text.strip()
    if len(text) >= 2 and text[0] == text[-1] and text[0] in "'\"":
        return text[1:-1]
    return text


def strip_comment(text: str) -> str:
    mark = text.find(" #")
    if mark >= 0:
        text = text[:mark]
    return text.strip()


def mapping_key(line: str, indent: int) -> str | None:
    """A mapping key at exactly `indent` spaces. A deeper line is a field of the current key, not a new one.

    Any key at this indent ends the previous block. The key may be quoted, and it may contain every
    character these files use: letters, digits, spaces, hyphens, brackets and underscores.
    """
    pad = " " * indent
    if not line.startswith(pad):
        return None
    if len(line) > indent and line[indent] == " ":
        return None
    body = line[indent:]
    if not body or body[0] == "#":
        return None
    if body[0] in "'\"":
        quote = body[0]
        end = body.find(quote, 1)
        if end < 1:
            return None
        tail = body[end + 1 :].lstrip()
        if not tail.startswith(":"):
            return None
        return body[1:end]
    colon = body.find(":")
    if colon <= 0:
        return None
    key = body[:colon].rstrip()
    return key or None


def mobs_yaml(text: str) -> tuple[dict[str, dict[str, str]], list[dict[str, object]]]:
    """Templates and spawns from one zone's mobs.yaml. Stdlib only, so this reads the keys it needs."""
    templates: dict[str, dict[str, str]] = {}
    spawns: list[dict[str, object]] = []
    section = ""
    current = ""
    for line in text.splitlines():
        if line.startswith("templates:"):
            section, current = "t", ""
            continue
        if line.startswith("spawns:"):
            section, current = "s", ""
            continue
        if section == "t":
            name = mapping_key(line, 2)
            if name is not None:
                current = name
                templates[current] = {}
                continue
            field = re.match(r"^    (id|species|skill_list_id|display_name):\s*(.*)$", line)
            if field and current:
                templates[current][field.group(1)] = unquote(strip_comment(field.group(2)))
        elif section == "s":
            spawn = mapping_key(line, 2)
            if spawn is not None:
                current = spawn
                entry: dict[str, object] = {}
                if spawn.isdigit():
                    entry["id"] = int(spawn)
                spawns.append(entry)
                continue
            if not spawns:
                continue
            tmpl = re.match(r"^    template:\s*(.*)$", line)
            if tmpl:
                spawns[-1]["template"] = unquote(strip_comment(tmpl.group(1)))
            level = re.match(r"^    level:\s*\[(\d+)\s*,\s*(\d+)\]", line)
            if level:
                spawns[-1]["lo"], spawns[-1]["hi"] = int(level.group(1)), int(level.group(2))
            else:
                one = re.match(r"^    level:\s*(\d+)\s*$", line)
                if one:
                    spawns[-1]["lo"] = spawns[-1]["hi"] = int(one.group(1))
    return templates, spawns


def ecosystem_species(text: str) -> dict[str, int]:
    """Species name to the id under ecosystems.yaml `species:`. That is mob_pools.speciesid."""
    out: dict[str, int] = {}
    pending = ""
    in_species = False
    for line in text.splitlines():
        if line == "        species:":
            in_species = True
            pending = ""
            continue
        if not in_species:
            continue
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        # A shallower line is the next family field. Blank lines sit between species.
        if not line.startswith("          "):
            in_species = False
            pending = ""
            continue
        name = re.match(r"^          ([A-Za-z0-9_-]+):\s*$", line)
        if name:
            pending = name.group(1).lower()
            continue
        ident = re.match(r"^            id:\s*(\d+)\s*$", line)
        if ident and pending:
            out[pending] = int(ident.group(1))
            pending = ""
    return out


def zone_script_lists(root: Path) -> dict[str, dict[str, set[int]]]:
    """Folder name, lower case, to the skill lists each mob script turns on."""
    zones = root / "scripts" / "zones"
    if not zones.is_dir():
        return {}
    require_re = re.compile(r"mixins/families/([A-Za-z0-9_]+)")
    mixins: dict[Path, set[int]] = {}
    out: dict[str, dict[str, set[int]]] = {}
    for script in zones.glob("*/mobs/*.lua"):
        text = script.read_text(encoding="utf-8", errors="replace")
        ids = skill_list_ids(text)
        # A number in the mob file replaces the mixin default. Nightmare Uragnite sets 2112, not the family's 250.
        if not ids:
            for mix in require_re.findall(text):
                path = root / "scripts" / "mixins" / "families" / f"{mix}.lua"
                if path not in mixins:
                    mixins[path] = skill_list_ids(path.read_text(encoding="utf-8", errors="replace")) if path.is_file() else set()
                ids |= mixins[path]
        if ids:
            out.setdefault(script.parent.parent.name.lower(), {})[script.stem.lower()] = ids
    return out


def section_blue_yaml(root: Path, spell_path: Path, list_path: Path) -> tuple[list[str], list[str]] | None:
    """Teachers from the zone mob yaml. A script or family mixin can add a skill list the template does not list."""
    spell_cols, spell_rows = load_rows(spell_path, "blue_spell_list")
    list_cols, list_rows = load_rows(list_path, "mob_skill_lists")
    if spell_cols is None or list_cols is None:
        return None
    skills_for: dict[int, set[int]] = {}
    for row in spell_rows:
        spell = num(col(row, spell_cols, "spellid"))
        skill = num(col(row, spell_cols, "mob_skill_id"))
        if spell is not None and skill is not None:
            skills_for.setdefault(spell, set()).add(skill)
    lists_for: dict[int, set[int]] = {}
    for row in list_rows:
        list_id = num(col(row, list_cols, "skill_list_id"))
        skill = num(col(row, list_cols, "mob_skill_id"))
        if list_id and skill is not None:
            lists_for.setdefault(skill, set()).add(list_id)
    species_path = root / "data" / "ecosystems.yaml"
    zone_path = root / "data" / "enums" / "zone.yaml"
    # Both files are required on this path. An empty map would skip every spawn and write BLUE with no rows.
    species = ecosystem_species(species_path.read_text(encoding="utf-8", errors="replace"))
    zones = yaml_ints(zone_path.read_text(encoding="utf-8", errors="replace"))
    scripts = zone_script_lists(root)
    spans: dict[tuple[int, int, int], tuple[int, int] | None] = {}
    lists_at: dict[tuple[int, int, int], set[int]] = {}
    labels: dict[tuple[int, int, int], str] = {}
    for path in sorted((root / "data" / "zones").glob("*/mobs.yaml")):
        zone = zones.get(path.parent.name.lower())
        if zone is None:
            continue
        templates, spawns = mobs_yaml(path.read_text(encoding="utf-8", errors="replace"))
        script_lists = scripts.get(path.parent.name.lower(), {})
        for spawn in spawns:
            name = str(spawn.get("template") or "")
            tmpl = templates.get(name)
            if tmpl is None:
                continue
            pool = num(tmpl.get("id"))
            if pool is None:
                continue
            family = species.get((tmpl.get("species") or "").lower(), 0)
            base = num(tmpl.get("skill_list_id")) or 0
            key = (family, pool, zone)
            used = set(script_lists.get(name.lower(), ()))
            if base:
                used.add(base)
            lists_at.setdefault(key, set()).update(used)
            # The name the client shows. display_name when the template has one, otherwise the key.
            labels.setdefault(key, server_name("", tmpl.get("display_name") or name))
            span = (int(spawn["lo"]), int(spawn["hi"])) if "lo" in spawn and "hi" in spawn else None
            holder = {key: spans[key]} if key in spans else {}
            spans[key] = merge_span(holder, key, span)[key]
    by_list: dict[int, list[tuple[int, int, int]]] = {}
    for key, used in lists_at.items():
        for list_id in used:
            by_list.setdefault(list_id, []).append(key)
    lines: list[str] = []
    for spell in sorted(skills_for):
        for skill in sorted(skills_for[spell]):
            seen: dict[tuple[int, int, int], tuple[int, int] | None] = {}
            for list_id in lists_for.get(skill, ()):
                for key in by_list.get(list_id, ()):
                    seen[key] = spans.get(key)
            for family, pool, zone in sorted(seen):
                span = seen[(family, pool, zone)]
                lo, hi = (0, 0) if span is None else span
                label = labels.get((family, pool, zone), "")
                lines.append(f"{spell}\t{skill}\t{family}\t{pool}\t{zone}\t{lo}\t{hi}\t{label}")
    sources = [str(spell_path.relative_to(root)), str(list_path.relative_to(root)), "data/zones/*/mobs.yaml"]
    if zone_path.is_file():
        sources.append(str(zone_path.relative_to(root)))
    if species_path.is_file():
        sources.append(str(species_path.relative_to(root)))
    if scripts:
        sources.append("scripts/zones/*/mobs/*.lua")
        sources.append("scripts/mixins/families/*.lua")
    return lines, sources


def blue_sql_paths(root: Path) -> list[Path]:
    return [root / "sql" / name for name in ("mob_pools.sql", "mob_groups.sql", "mob_spawn_points.sql")]


def section_blue(root: Path) -> tuple[list[str], list[str]] | None:
    """BLUE from the zone mob yaml, or from SQL when that yaml is not complete."""
    spell_path = root / "sql" / "blue_spell_list.sql"
    list_path = root / "sql" / "mob_skill_lists.sql"
    if not need(spell_path, "BLUE") or not need(list_path, "BLUE"):
        return None
    yaml_zones = root / "data" / "zones"
    yaml_on = yaml_zones.is_dir() and any(yaml_zones.glob("*/mobs.yaml"))
    if yaml_on:
        zone_path = root / "data" / "enums" / "zone.yaml"
        species_path = root / "data" / "ecosystems.yaml"
        missing = [path for path in (zone_path, species_path) if not path.is_file()]
        if not missing:
            return section_blue_yaml(root, spell_path, list_path)
        # A missing enum used to become an empty map and a BLUE section with zero rows.
        if all(path.is_file() for path in blue_sql_paths(root)):
            for path in missing:
                print(f"warning: missing {path}, BLUE uses the SQL path", file=sys.stderr)
            return section_blue_sql(root, spell_path, list_path)
        for path in missing:
            print(f"warning: missing {path}, BLUE dropped", file=sys.stderr)
        return None
    if not all(need(path, "BLUE") for path in blue_sql_paths(root)):
        return None
    return section_blue_sql(root, spell_path, list_path)


def section_blue_sql(root: Path, spell_path: Path, list_path: Path) -> tuple[list[str], list[str]] | None:
    paths = [spell_path, list_path, *blue_sql_paths(root)]
    spell_cols, spell_rows = load_rows(paths[0], "blue_spell_list")
    list_cols, list_rows = load_rows(paths[1], "mob_skill_lists")
    pool_cols, pool_rows = load_rows(paths[2], "mob_pools")
    group_cols, group_rows = load_rows(paths[3], "mob_groups")
    spawn_cols, spawn_rows = load_rows(paths[4], "mob_spawn_points")

    skills_for: dict[int, set[int]] = {}
    for row in spell_rows:
        spell = num(col(row, spell_cols, "spellid"))
        skill = num(col(row, spell_cols, "mob_skill_id"))
        if spell is None or skill is None:
            continue
        skills_for.setdefault(spell, set()).add(skill)
    lists_for: dict[int, set[int]] = {}
    for row in list_rows:
        list_id = num(col(row, list_cols, "skill_list_id"))
        skill = num(col(row, list_cols, "mob_skill_id"))
        if list_id is None or skill is None:
            continue
        lists_for.setdefault(skill, set()).add(list_id)
    pools: list[tuple[int, int, int]] = []
    pool_family: dict[int, int] = {}
    pool_label: dict[int, str] = {}
    for row in pool_rows:
        pool = num(col(row, pool_cols, "poolid"))
        family = num(col(row, pool_cols, "speciesid"))
        list_id = num(col(row, pool_cols, "skill_list_id"))
        if pool is None:
            continue
        pool_family[pool] = 0 if family is None else family
        packet = col(row, pool_cols, "packet_name") or ""
        internal = col(row, pool_cols, "name") or ""
        pool_label[pool] = server_name(packet, internal)
        if list_id:
            pools.append((pool, pool_family[pool], list_id))
    groups: dict[tuple[int, int], set[int]] = {}
    for row in group_rows:
        group = num(col(row, group_cols, "groupid"))
        pool = num(col(row, group_cols, "poolid"))
        zone = num(col(row, group_cols, "zoneid"))
        if group is None or pool is None or zone is None or pool == 0:
            continue
        groups.setdefault((zone, group), set()).add(pool)
    # (zone, pool) -> (lo, hi) or None when a group has no spawn level.
    levels: dict[tuple[int, int], tuple[int, int] | None] = {}
    seen_group: set[tuple[int, int]] = set()
    for row in spawn_rows:
        mob = num(col(row, spawn_cols, "mobid"))
        group = num(col(row, spawn_cols, "groupid"))
        lo = num(col(row, spawn_cols, "minLevel"))
        hi = num(col(row, spawn_cols, "maxLevel"))
        if mob is None or group is None:
            continue
        zone = (mob >> 12) & 0xFFF
        pools_here = groups.get((zone, group))
        if not pools_here:
            continue
        seen_group.add((zone, group))
        if lo is None or hi is None:
            span = None
        else:
            if lo > hi:
                lo, hi = hi, lo
            span = (lo, hi)
        for pool in pools_here:
            key = (zone, pool)
            cur = levels.get(key, None)
            if key not in levels:
                levels[key] = span
            elif span is None:
                pass
            elif cur is None:
                levels[key] = span
            else:
                levels[key] = (min(cur[0], span[0]), max(cur[1], span[1]))
    for (zone, group), pools_here in groups.items():
        if (zone, group) in seen_group:
            continue
        for pool in pools_here:
            levels.setdefault((zone, pool), None)
    levels_by_pool: dict[int, list[tuple[int, tuple[int, int] | None]]] = {}
    for (zone, pool), span in levels.items():
        levels_by_pool.setdefault(pool, []).append((zone, span))

    list_pools: dict[int, list[tuple[int, int]]] = {}
    for pool, family, list_id in pools:
        list_pools.setdefault(list_id, []).append((pool, family))

    # A mob script or the family mixin it requires can put on a skill list the pool row does not.
    extra = script_skill_lists(root, group_rows, group_cols)
    lines: list[str] = []
    for spell in sorted(skills_for):
        for skill in sorted(skills_for[spell]):
            families: dict[tuple[int, int, int], tuple[int, int] | None] = {}
            for list_id in lists_for.get(skill, ()):
                for pool, family in list_pools.get(list_id, ()):
                    for zone, span in levels_by_pool.get(pool, ()):
                        key = (family, pool, zone)
                        families = merge_span(families, key, span)
                for (zone, pool), lists in extra.items():
                    if list_id not in lists:
                        continue
                    span = dict(levels_by_pool.get(pool, ())).get(zone)
                    if pool not in pool_family:
                        continue
                    # No group in this zone: the script named a pool the groups do not. Skip it.
                    if not any(z == zone for z, _ in levels_by_pool.get(pool, ())):
                        continue
                    key = (pool_family[pool], pool, zone)
                    families = merge_span(families, key, span)
            for (family, pool, zone) in sorted(families):
                span = families[(family, pool, zone)]
                lo, hi = (0, 0) if span is None else span
                label = pool_label.get(pool, "")
                lines.append(f"{spell}\t{skill}\t{family}\t{pool}\t{zone}\t{lo}\t{hi}\t{label}")
    sources = [str(p.relative_to(root)) for p in paths]
    if extra:
        sources.append("scripts/zones/*/mobs/*.lua")
        sources.append("scripts/mixins/families/*.lua")
    return lines, sources


def section_rule(root: Path) -> tuple[list[str], list[str], list[str]] | None:
    """RULE is the window and rank. CAP is GetMaxSkill's column for that rank."""
    cpp = root / "src" / "map" / "utils" / "blueutils.cpp"
    skills = root / "data" / "skills.yaml"
    ranks = root / "data" / "enums" / "skill_rank.yaml"
    paths = [cpp, skills, ranks]
    if not all(need(p, "RULE") for p in paths):
        return None
    cpp_text = cpp.read_text(encoding="utf-8", errors="replace")
    window_m = re.search(r"skillLvlForSpell\s*-\s*(\d+)", cpp_text)
    if not window_m:
        print("warning: blue learn window not found, RULE dropped", file=sys.stderr)
        return None
    window = int(window_m.group(1))
    skill_text = skills.read_text(encoding="utf-8", errors="replace")
    rank_m = re.search(r"blue_magic:\s*\{([^}]*)\}", skill_text)
    if not rank_m:
        print("warning: blue_magic rank not found, RULE dropped", file=sys.stderr)
        return None
    blu = re.search(r"\bblu:\s*([a-z_]+)", rank_m.group(1))
    if not blu:
        print("warning: BLU blue_magic rank not found, RULE dropped", file=sys.stderr)
        return None
    rank_name = blu.group(1)
    rank_text = ranks.read_text(encoding="utf-8", errors="replace")
    index = yaml_ints(rank_text).get(rank_name)
    if index is None:
        print(f"warning: skill rank {rank_name} has no index, RULE dropped", file=sys.stderr)
        return None
    caps: list[str] = []
    for m in re.finditer(r"^\s+(\d+)\s*:\s*\{([^}]*)\}", skill_text, re.M):
        level = int(m.group(1))
        cell = re.search(rf"\b{re.escape(rank_name)}\s*:\s*(-?\d+)", m.group(2))
        if cell is None:
            continue
        caps.append(f"{level}\t{int(cell.group(1))}")
    if not caps:
        print("warning: no skill caps, RULE dropped", file=sys.stderr)
        return None
    rel = [str(p.relative_to(root)) for p in paths]
    return [f"{window}\t{index}"], caps, rel


def section_fish(root: Path) -> tuple[list[str], list[str]] | None:
    names = [
        "fishing_fish.sql",
        "fishing_group.sql",
        "fishing_catch.sql",
        "fishing_area.sql",
        "fishing_bait_affinity.sql",
        "fishing_rod.sql",
        "fishing_mob.sql",
    ]
    paths = [root / "sql" / n for n in names]
    if not all(need(p, "FISH") for p in paths):
        return None
    fish_c, fish_r = load_rows(paths[0], "fishing_fish")
    group_c, group_r = load_rows(paths[1], "fishing_group")
    catch_c, catch_r = load_rows(paths[2], "fishing_catch")
    area_c, area_r = load_rows(paths[3], "fishing_area")
    bait_c, bait_r = load_rows(paths[4], "fishing_bait_affinity")
    rod_c, rod_r = load_rows(paths[5], "fishing_rod")
    mob_c, mob_r = load_rows(paths[6], "fishing_mob")

    fish: dict[int, tuple[int, int, int]] = {}
    for row in fish_r:
        if num(col(row, fish_c, "disabled")) not in (None, 0):
            continue
        item = num(col(row, fish_c, "fishid"))
        skill = num(col(row, fish_c, "skill_level"))
        size = num(col(row, fish_c, "size_type"))
        kind = 1 if num(col(row, fish_c, "item")) == 1 else 0
        if item is None:
            continue
        fish[item] = (0 if skill is None else skill, 0 if size is None else size, kind)

    by_group: dict[int, set[int]] = {}
    for row in group_r:
        group = num(col(row, group_c, "groupid"))
        item = num(col(row, group_c, "fishid"))
        if group is None or item is None or item not in fish:
            continue
        by_group.setdefault(group, set()).add(item)

    names_at: dict[tuple[int, int], str] = {}
    for row in area_r:
        zone = num(col(row, area_c, "zoneid"))
        area = num(col(row, area_c, "areaid"))
        name = col(row, area_c, "name") or ""
        if zone is None or area is None:
            continue
        names_at[(zone, area)] = clean_cell(name)

    spots: dict[tuple[int, int, int], None] = {}
    for row in catch_r:
        zone = num(col(row, catch_c, "zoneid"))
        area = num(col(row, catch_c, "areaid"))
        group = num(col(row, catch_c, "groupid"))
        if zone is None or area is None or group is None:
            continue
        for item in by_group.get(group, ()):
            spots[(item, zone, area)] = None

    baits: dict[int, set[int]] = {}
    for row in bait_r:
        bait = num(col(row, bait_c, "baitid"))
        item = num(col(row, bait_c, "fishid"))
        power = num(col(row, bait_c, "power"))
        if bait is None or item is None or not power:
            continue
        baits.setdefault(item, set()).add(bait)

    small: list[int] = []
    large: list[int] = []
    legendary: list[int] = []
    all_rods: list[int] = []
    for row in rod_r:
        rod = num(col(row, rod_c, "rodid"))
        size = num(col(row, rod_c, "size_type"))
        legend = num(col(row, rod_c, "legendary"))
        if rod is None:
            continue
        all_rods.append(rod)
        if legend:
            legendary.append(rod)
        elif size == 1:
            large.append(rod)
        else:
            small.append(rod)

    def rods_for(size: int) -> list[int]:
        matched = large if size == 1 else small
        return sorted(set(matched) | set(legendary))

    lines: list[str] = []
    for item, zone, area in sorted(spots):
        skill, size, kind = fish[item]
        rod_ids = ",".join(str(n) for n in rods_for(size))
        bait_ids = ",".join(str(n) for n in sorted(baits.get(item, ())))
        area_name = names_at.get((zone, area), "")
        lines.append(f"{item}\t{zone}\t{area}\t{skill}\t{kind}\t{rod_ids}\t{bait_ids}\t{area_name}")

    every = ",".join(str(n) for n in sorted(set(all_rods)))
    for row in mob_r:
        if num(col(row, mob_c, "disabled")) not in (None, 0):
            continue
        mob = num(col(row, mob_c, "mobid"))
        zone = num(col(row, mob_c, "zoneid"))
        area = num(col(row, mob_c, "areaid")) or 0
        if mob is None or zone is None:
            continue
        bait_ids = []
        for name in ("required_baitid", "alternative_baitid"):
            bait = num(col(row, mob_c, name))
            if bait:
                bait_ids.append(bait)
        bait_cell = ",".join(str(n) for n in sorted(set(bait_ids)))
        area_name = names_at.get((zone, area), "")
        lines.append(f"{mob}\t{zone}\t{area}\t0\t2\t{every}\t{bait_cell}\t{area_name}")
    lines.sort(key=lambda s: tuple(int(p) if p.isdigit() else 0 for p in s.split("\t")[:3]))
    return lines, [str(p.relative_to(root)) for p in paths]


def lua_number_list(text: str) -> list[int | None]:
    out: list[int | None] = []
    for part in text.split(","):
        part = part.strip()
        if not part:
            continue
        if part == "nil":
            out.append(None)
        else:
            try:
                out.append(int(part, 10))
            except ValueError:
                try:
                    out.append(int(float(part)))
                except ValueError:
                    out.append(None)
    return out


def lua_float_list(text: str) -> list[int]:
    """Multipliers stored as thousandths, so 0.125 becomes 125."""
    out: list[int] = []
    for part in text.split(","):
        part = part.strip()
        if not part or part == "nil":
            out.append(0)
            continue
        try:
            out.append(int(round(float(part) * 1000)))
        except ValueError:
            out.append(0)
    return out


def section_attach(root: Path) -> tuple[list[str], list[str]] | None:
    puppet = root / "sql" / "item_puppet.sql"
    lua = root / "scripts" / "globals" / "automaton.lua"
    mods = root / "data" / "enums" / "mod.yaml"
    paths = [puppet, lua, mods]
    if not all(need(p, "ATTACH") for p in paths):
        return None
    cols, rows = load_rows(puppet, "item_puppet")
    by_name: dict[str, tuple[int, int]] = {}
    for row in rows:
        if num(col(row, cols, "slot")) != 3:
            continue
        item = num(col(row, cols, "itemid"))
        name = col(row, cols, "name") or ""
        bits = num(col(row, cols, "element")) or 0
        elem = element_index(bits)
        if item is None or elem is None or not name:
            continue
        by_name[name.strip().lower()] = (item, elem)
    mod_ids = yaml_ints(mods.read_text(encoding="utf-8", errors="replace"))
    text = lua.read_text(encoding="utf-8", errors="replace")
    table_m = re.search(r"xi\.automaton\.attachmentModifiers\s*=\s*\{", text)
    if not table_m:
        print("warning: attachmentModifiers missing, ATTACH dropped", file=sys.stderr)
        return None
    open_at = text.find("{", table_m.start())
    end = brace_end(text, open_at)
    if end is None:
        print("warning: attachmentModifiers did not close, ATTACH dropped", file=sys.stderr)
        return None
    body = text[open_at:end]
    # One attachment: ['name'] = { { modifier = xi.mod.X, values = {...}, opticFiber = true }, ... }
    entries = re.finditer(
        r"\['([^']+)'\s*\]\s*=\s*\{",
        body,
    )
    regen = kit_tables(text, "repairKit", "regenBase", "regenMultiplier")
    refresh = kit_tables(text, "manaTank", "refreshBase", "refreshMultiplier")
    lines: list[str] = []
    for ent in entries:
        name = ent.group(1).strip().lower()
        found = by_name.get(name)
        if found is None:
            continue
        item, elem = found
        brace = body.find("{", ent.end() - 1)
        stop = brace_end(body, brace)
        if stop is None:
            continue
        block = body[brace:stop]
        for mod_m in re.finditer(
            r"modifier\s*=\s*xi\.mod\.([A-Za-z0-9_]+)\s*,\s*values\s*=\s*\{([^}]*)\}\s*,\s*opticFiber\s*=\s*(true|false)",
            block,
        ):
            mod_name = mod_m.group(1).lower()
            mod_id = mod_ids.get(mod_name)
            values = lua_number_list(mod_m.group(2))
            if mod_id is None or len(values) < 4:
                continue
            if any(v is None for v in values[:4]):
                continue
            optic = 1 if mod_m.group(3) == "true" else 0
            if name.startswith("optic_fiber"):
                optic = 2
            vals = [str(v) for v in values[:4]]
            lines.append(
                f"{item}\t{elem}\t{mod_id}\t{mod_name}\t{vals[0]}\t{vals[1]}\t{vals[2]}\t{vals[3]}\t{optic}\t0\t0\t0\t0\t0"
            )
        kit = regen.get(name) or refresh.get(name)
        if kit:
            bases, millis, scale = kit
            mod_name = "regen" if name in regen else "refresh"
            mod_id = mod_ids.get(mod_name)
            if mod_id is not None and len(bases) >= 4 and len(millis) >= 4:
                # The nil row in attachmentModifiers is this formula. Optic fiber still applies.
                optic = 1
                b = [str(bases[i] if bases[i] is not None else 0) for i in range(4)]
                m = [str(millis[i]) for i in range(4)]
                lines.append(
                    f"{item}\t{elem}\t{mod_id}\t{mod_name}\t{b[0]}\t{b[1]}\t{b[2]}\t{b[3]}\t{optic}\t{scale}\t{m[0]}\t{m[1]}\t{m[2]}\t{m[3]}"
                )
    lines.sort(key=lambda s: (int(s.split("\t")[0]), int(s.split("\t")[2])))
    return lines, [str(p.relative_to(root)) for p in paths]


def kit_tables(text: str, table: str, base_key: str, mult_key: str) -> dict[str, tuple[list[int | None], list[int], int]]:
    """name -> (bases, milli multipliers, scale). scale 1 is max HP, 2 is max MP."""
    scale = 1 if table == "repairKit" else 2
    m = re.search(rf"xi\.automaton\.{table}\s*=\s*\{{", text)
    if not m:
        return {}
    open_at = text.find("{", m.start())
    end = brace_end(text, open_at)
    if end is None:
        return {}
    body = text[open_at:end]
    out: dict[str, tuple[list[int | None], list[int], int]] = {}
    for ent in re.finditer(r"\['([^']+)'\s*\]\s*=\s*\{", body):
        brace = body.find("{", ent.end() - 1)
        stop = brace_end(body, brace)
        if stop is None:
            continue
        block = body[brace:stop]
        base_m = re.search(rf"{base_key}\s*=\s*\{{([^}}]*)\}}", block)
        mult_m = re.search(rf"{mult_key}\s*=\s*\{{([^}}]*)\}}", block)
        if not base_m or not mult_m:
            continue
        out[ent.group(1).strip().lower()] = (lua_number_list(base_m.group(1)), lua_float_list(mult_m.group(1)), scale)
    return out


def npc_scripts(path: Path) -> dict[str, int]:
    """script name -> npc id, from a zone's npcs.yaml. The first id wins."""
    out: dict[str, int] = {}
    current: int | None = None
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        head = re.match(r"^  (\d+)\s*:\s*$", line)
        if head:
            current = int(head.group(1))
            continue
        script = re.match(r"^\s+script:\s+(\S+)\s*$", line)
        if script and current is not None:
            out.setdefault(script.group(1), current)
            current = None
    return out


def zone_ids(path: Path) -> dict[str, int]:
    return yaml_ints(path.read_text(encoding="utf-8", errors="replace"))


def items_cell(pairs: list[tuple[int, int]]) -> str:
    merged: dict[int, int] = {}
    for item, count in pairs:
        if item <= 0 or count <= 0:
            continue
        merged[item] = merged.get(item, 0) + count
    return ",".join(f"{item}:{count}" for item, count in sorted(merged.items()))


def section_upgrade(root: Path) -> tuple[list[str], list[str]] | None:
    item_path = root / "scripts" / "enum" / "item.lua"
    zone_path = root / "data" / "enums" / "zone.yaml"
    zones = root / "scripts" / "zones"
    if not need(item_path, "UPGRADE") or not need(zone_path, "UPGRADE") or not zones.is_dir():
        if not zones.is_dir():
            print(f"warning: missing {zones}, UPGRADE dropped", file=sys.stderr)
        return None
    items = item_enum(item_path.read_text(encoding="utf-8", errors="replace"))
    zones_by_name = zone_ids(zone_path)
    rows: list[tuple[int, int, int, int, str, int, str]] = []
    sources = [str(item_path.relative_to(root)), str(zone_path.relative_to(root))]

    def place(script: Path) -> tuple[int, int] | None:
        folder = script.parent.parent.name
        zone = zones_by_name.get(folder.lower())
        npc_file = script.parent.parent.parent.parent / "data" / "zones" / folder.lower() / "npcs.yaml"
        # scripts/zones/<Zone>/npcs/file.lua -> data/zones/<zone>/npcs.yaml
        npc_file = root / "data" / "zones" / folder.lower() / "npcs.yaml"
        if zone is None or not npc_file.is_file():
            print(f"warning: no zone or npc list for {script.name}, skipped", file=sys.stderr)
            return None
        npc = npc_scripts(npc_file).get(script.stem)
        if npc is None:
            print(f"warning: {script.stem} is not in {npc_file.name}, skipped", file=sys.stderr)
            return None
        return npc, zone

    sagheera = zones / "Port_Jeuno" / "npcs" / "Sagheera.lua"
    if sagheera.is_file():
        sources.append(str(sagheera.relative_to(root)))
        where = place(sagheera)
        if where:
            npc, zone = where
            text = sagheera.read_text(encoding="utf-8", errors="replace")
            rows.extend(parse_sagheera(text, npc, zone))
    switch = zones / "Castle_Zvahl_Baileys" / "npcs" / "Switchstix.lua"
    if switch.is_file():
        sources.append(str(switch.relative_to(root)))
        where = place(switch)
        if where:
            npc, zone = where
            text = switch.read_text(encoding="utf-8", errors="replace")
            rows.extend(parse_switchstix(text, items, npc, zone))
    for script in sorted(zones.glob("*/npcs/relic*.lua")):
        sources.append(str(script.relative_to(root)))
        where = place(script)
        if not where:
            continue
        npc, zone = where
        text = script.read_text(encoding="utf-8", errors="replace")
        rows.extend(parse_relic_npc(text, items, npc, zone))
    lines = [
        f"{frm}\t{to}\t{npc}\t{zone}\t{cur}\t{amt}\t{req}"
        for frm, to, npc, zone, cur, amt, req in sorted(rows)
    ]
    return lines, sources


def parse_sagheera(text: str, npc: int, zone: int) -> list[tuple[int, int, int, int, str, int, str]]:
    out: list[tuple[int, int, int, int, str, int, str]] = []
    for m in re.finditer(
        r"trade\s*=\s*\{\s*(\d+)\s*,\s*([^}]+)\}\s*,\s*abc\s*=\s*(\d+)\s*,\s*reward\s*=\s*(\d+)",
        text,
    ):
        frm = int(m.group(1))
        rest = [num(p) for p in m.group(2).split(",")]
        req = items_cell([(n, 1) for n in rest if n])
        out.append((frm, int(m.group(4)), npc, zone, "ancient_beastcoin", int(m.group(3)), req))
    for m in re.finditer(
        r"trade\s*=\s*\{\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*\{\s*(\d+)\s*,\s*(\d+)\s*\}\s*\}\s*,\s*reward\s*=\s*(\d+)",
        text,
    ):
        frm = int(m.group(1))
        req = items_cell([(int(m.group(2)), 1), (int(m.group(3)), 1)])
        out.append((frm, int(m.group(6)), npc, zone, f"item:{int(m.group(4))}", int(m.group(5)), req))
    return out


def parse_switchstix(
    text: str, items: dict[str, int], npc: int, zone: int
) -> list[tuple[int, int, int, int, str, int, str]]:
    mark = text.find("local relics")
    if mark < 0:
        return []
    open_at = text.find("{", mark)
    end = brace_end(text, open_at)
    if end is None:
        return []
    out: list[tuple[int, int, int, int, str, int, str]] = []
    for entry in top_pieces(text[open_at:end]):
        key_m = re.match(r"\[(?:xi\.item\.([A-Z0-9_]+)|\s*(\d+))\s*\]\s*=\s*(\{.*)\Z", entry, re.S)
        if not key_m:
            continue
        frm = items.get(key_m.group(1)) if key_m.group(1) else num(key_m.group(2))
        if frm is None:
            continue
        parts = top_pieces(key_m.group(3).strip())
        if len(parts) < 4:
            continue
        stage = num(parts[3].strip())
        # Stage 4 is finished at the ??? NPCs, not here. The result of an earlier stage is this id plus one.
        if stage is None or stage == 4:
            continue
        req_parts = top_pieces(parts[0]) if parts[0].strip().startswith("{") else [parts[0]]
        req: list[tuple[int, int]] = []
        for piece in req_parts:
            item = resolve_item(piece, items)
            if item:
                req.append((item, 1))
        cur_item = resolve_item(parts[1], items)
        amount = num(parts[2].strip()) or 0
        if cur_item is None:
            continue
        # A 0 in the currency slot is no currency. The Aegis stages use that and check the trade size instead.
        if cur_item == 0:
            currency, amount = "none", 0
        else:
            currency = f"item:{cur_item}"
        out.append((frm, frm + 1, npc, zone, currency, amount, items_cell(req)))
    return out


def parse_relic_npc(
    text: str, items: dict[str, int], npc: int, zone: int
) -> list[tuple[int, int, int, int, str, int, str]]:
    out: list[tuple[int, int, int, int, str, int, str]] = []
    pat = re.compile(
        r"==\s*xi\.item\.([A-Z0-9_]+)\s+and\s+npcUtil\.tradeHas(?:Exactly)?\(\s*trade\s*,\s*\{([^}]+)\}.*?startEvent\(\s*\d+\s*,\s*xi\.item\.([A-Z0-9_]+)",
        re.S,
    )
    for m in pat.finditer(text):
        frm = items.get(m.group(1))
        to = items.get(m.group(3))
        if frm is None or to is None:
            continue
        req: list[tuple[int, int]] = []
        for token in m.group(2).split(","):
            item = resolve_item(token, items)
            if item and item != frm:
                req.append((item, 1))
        out.append((frm, to, npc, zone, "none", 0, items_cell(req)))
    return out


def render(root: Path) -> str:
    chunks = ["# vana-thor job-data 1", "V1"]
    blue = section_blue(root)
    if blue:
        lines, sources = blue
        chunks.append("BLUE")
        chunks.append("# spell\tskill\tfamily\tpool\tzone\tlo\thi\tname")
        chunks.extend(lines)
        print(f"BLUE {len(lines)} rows from {', '.join(sources)}", file=sys.stderr)
    rule = section_rule(root)
    if rule:
        rule_lines, cap_lines, sources = rule
        chunks.append("RULE")
        chunks.append("# window\trank")
        chunks.extend(rule_lines)
        chunks.append("CAP")
        chunks.append("# level\tcap")
        chunks.extend(cap_lines)
        print(f"RULE {len(rule_lines)} CAP {len(cap_lines)} rows from {', '.join(sources)}", file=sys.stderr)
    fish = section_fish(root)
    if fish:
        lines, sources = fish
        chunks.append("FISH")
        chunks.append("# item\tzone\tarea\tskill\tkind\trods\tbaits\tarea_name")
        chunks.extend(lines)
        print(f"FISH {len(lines)} rows from {', '.join(sources)}", file=sys.stderr)
    attach = section_attach(root)
    if attach:
        lines, sources = attach
        chunks.append("ATTACH")
        chunks.append("# item\telement\tmod\tname\tv0\tv1\tv2\tv3\toptic\tscale\tm0\tm1\tm2\tm3")
        chunks.extend(lines)
        print(f"ATTACH {len(lines)} rows from {', '.join(sources)}", file=sys.stderr)
    upgrade = section_upgrade(root)
    if upgrade:
        lines, sources = upgrade
        chunks.append("UPGRADE")
        chunks.append("# from\tto\tnpc\tzone\tcurrency\tamount\titems")
        chunks.extend(lines)
        print(f"UPGRADE {len(lines)} rows from {', '.join(sources)}", file=sys.stderr)
    chunks.append("")
    return "\n".join(chunks)


def self_check() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        sql = root / "sql"
        sql.mkdir()
        (sql / "blue_spell_list.sql").write_text(
            "CREATE TABLE `blue_spell_list` (`spellid` smallint NOT NULL, `mob_skill_id` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `blue_spell_list` VALUES (9001,4242,1);\n"
            "INSERT INTO `blue_spell_list` VALUES (9002,4243,1);\n",
            encoding="utf-8",
        )
        (sql / "mob_skill_lists.sql").write_text(
            "CREATE TABLE `mob_skill_lists` (`skill_list_name` varchar(40), `skill_list_id` smallint NOT NULL, "
            "`mob_skill_id` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `mob_skill_lists` VALUES ('Invented',7,4242);\n",
            encoding="utf-8",
        )
        (sql / "mob_pools.sql").write_text(
            "CREATE TABLE `mob_pools` (`poolid` int NOT NULL, `name` varchar(32), `packet_name` varchar(24), "
            "`speciesid` smallint NOT NULL, `modelid` binary(20) NOT NULL, `mJob` tinyint, `skill_list_id` smallint) ENGINE=Aria;\n"
            "INSERT INTO `mob_pools` VALUES (50,'Invented_Hare','Invented Hare',12,0x0100,1,7);\n",
            encoding="utf-8",
        )
        (sql / "mob_groups.sql").write_text(
            "CREATE TABLE `mob_groups` (`groupid` int NOT NULL, `poolid` int NOT NULL, `zoneid` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `mob_groups` VALUES (3,50,100);\n",
            encoding="utf-8",
        )
        # Zone is (mobid >> 12) & 0xFFF. 100 << 12 == 409600.
        (sql / "mob_spawn_points.sql").write_text(
            "CREATE TABLE `mob_spawn_points` (`mobid` int NOT NULL, `groupid` int NOT NULL, `minLevel` tinyint, "
            "`maxLevel` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `mob_spawn_points` VALUES (409601,3,4,9);\n"
            "INSERT INTO `mob_spawn_points` VALUES (409602,3,2,6);\n",
            encoding="utf-8",
        )
        (sql / "fishing_fish.sql").write_text(
            "CREATE TABLE `fishing_fish` (`fishid` int NOT NULL, `name` varchar(64), `skill_level` tinyint, "
            "`size_type` tinyint, `item` tinyint, `disabled` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_fish` VALUES (7001,'Invented Carp',12,0,0,0);\n"
            "INSERT INTO `fishing_fish` VALUES (7002,'Invented Log',1,1,1,0);\n"
            "INSERT INTO `fishing_fish` VALUES (7003,'Gone',1,0,0,1);\n",
            encoding="utf-8",
        )
        (sql / "fishing_group.sql").write_text(
            "CREATE TABLE `fishing_group` (`groupid` int NOT NULL, `fishid` int NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `fishing_group` VALUES (4,7001);\n"
            "INSERT INTO `fishing_group` VALUES (4,7002);\n",
            encoding="utf-8",
        )
        (sql / "fishing_catch.sql").write_text(
            "CREATE TABLE `fishing_catch` (`zoneid` smallint NOT NULL, `areaid` tinyint NOT NULL, `groupid` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `fishing_catch` VALUES (100,2,4);\n",
            encoding="utf-8",
        )
        (sql / "fishing_area.sql").write_text(
            "CREATE TABLE `fishing_area` (`zoneid` smallint NOT NULL, `areaid` smallint NOT NULL, `name` varchar(64) NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `fishing_area` VALUES (100,2,'Invented Pool');\n",
            encoding="utf-8",
        )
        (sql / "fishing_bait_affinity.sql").write_text(
            "CREATE TABLE `fishing_bait_affinity` (`baitid` smallint NOT NULL, `fishid` smallint NOT NULL, `power` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `fishing_bait_affinity` VALUES (8001,7001,2);\n"
            "INSERT INTO `fishing_bait_affinity` VALUES (8002,7001,0);\n",
            encoding="utf-8",
        )
        (sql / "fishing_rod.sql").write_text(
            "CREATE TABLE `fishing_rod` (`rodid` int NOT NULL, `name` varchar(64), `size_type` tinyint, `legendary` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_rod` VALUES (8101,'Small Rod',0,0);\n"
            "INSERT INTO `fishing_rod` VALUES (8102,'Large Rod',1,0);\n"
            "INSERT INTO `fishing_rod` VALUES (8103,'Story Rod',0,1);\n",
            encoding="utf-8",
        )
        (sql / "fishing_mob.sql").write_text(
            "CREATE TABLE `fishing_mob` (`mobid` int NOT NULL, `zoneid` smallint NOT NULL, `areaid` smallint, "
            "`required_baitid` smallint, `alternative_baitid` smallint, `disabled` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_mob` VALUES (50001,100,2,8001,0,0);\n",
            encoding="utf-8",
        )
        (sql / "item_puppet.sql").write_text(
            "CREATE TABLE `item_puppet` (`itemid` smallint NOT NULL, `name` tinytext, `slot` tinyint, `element` int) ENGINE=Aria;\n"
            "INSERT INTO `item_puppet` VALUES (8601,'invented_spring',3,1);\n"
            "INSERT INTO `item_puppet` VALUES (8602,'invented_head',1,16);\n"
            "INSERT INTO `item_puppet` VALUES (8603,'invented_kit',3,1);\n",
            encoding="utf-8",
        )
        data = root / "data" / "enums"
        data.mkdir(parents=True)
        (root / "data" / "skills.yaml").write_text(
            "skills:\n  ranks:\n    blue_magic: {blu: a_plus}\n  caps:\n"
            "    1: {a_plus: 6, a: 6}\n    2: {a_plus: 9, a: 9}\n",
            encoding="utf-8",
        )
        (data / "skill_rank.yaml").write_text("values:\n  none: 0\n  a_plus: 1\n  a: 2\n", encoding="utf-8")
        (data / "mod.yaml").write_text("values:\n  attp: 62\n  regen: 370\n", encoding="utf-8")
        (data / "zone.yaml").write_text(
            "values:\n  port_jeuno: 246\n  test_relic: 77\n",
            encoding="utf-8",
        )
        cpp = root / "src" / "map" / "utils"
        cpp.mkdir(parents=True)
        (cpp / "blueutils.cpp").write_text(
            "auto skillLvlForSpell = battleutils::GetMaxSkill(skill, job, level);\n"
            "if (playerSkillLvl >= skillLvlForSpell - 29)\n",
            encoding="utf-8",
        )
        lua_dir = root / "scripts" / "globals"
        lua_dir.mkdir(parents=True)
        (lua_dir / "automaton.lua").write_text(
            "xi.automaton.attachmentModifiers =\n{\n"
            "    ['invented_spring'] = { { modifier = xi.mod.ATTP, values = { 3, 6, 9, 12 }, opticFiber = true }, },\n"
            "    ['invented_kit'] = { { modifier = xi.mod.REGEN, values = { nil, nil, nil, nil }, opticFiber = true }, },\n"
            "}\n"
            "xi.automaton.repairKit =\n{\n  data =\n  {\n"
            "    ['invented_kit'] = { regenBase = { 0, 1, 2, 3 }, regenMultiplier = { 0, 0.125, 0.225, 0.375 } },\n"
            "  },\n}\n",
            encoding="utf-8",
        )
        enum = root / "scripts" / "enum"
        enum.mkdir()
        (enum / "item.lua").write_text(
            "xi.item =\n{\n    INVENTED_BASE = 6101,\n    INVENTED_PLUS = 6102,\n"
            "    INVENTED_SHARD = 6103,\n    INVENTED_BILL = 6104,\n}\n",
            encoding="utf-8",
        )
        npc = root / "scripts" / "zones" / "Port_Jeuno" / "npcs"
        npc.mkdir(parents=True)
        (npc / "Sagheera.lua").write_text(
            "local afArmorPlusOne =\n{\n"
            "    [1] = { trade = { 6101, 6103, 6104 }, abc = 20, reward = 6102 },\n"
            "}\n"
            "local relicArmorPlusOne =\n{\n"
            "    [9] = { trade = { 6201, 6202, 6203, { 1455, 4 } }, reward = 6209 },\n"
            "}\n",
            encoding="utf-8",
        )
        (root / "data" / "zones" / "port_jeuno").mkdir(parents=True)
        (root / "data" / "zones" / "port_jeuno" / "npcs.yaml").write_text(
            "npcs:\n  17784962:\n    script: Sagheera\n",
            encoding="utf-8",
        )
        relic = root / "scripts" / "zones" / "Test_Relic" / "npcs"
        relic.mkdir(parents=True)
        (relic / "relic.lua").write_text(
            "if\n"
            "    player:getCharVar('RELIC_IN_PROGRESS') == xi.item.INVENTED_BASE and\n"
            "    npcUtil.tradeHas(trade, { xi.item.INVENTED_BILL, xi.item.INVENTED_SHARD, xi.item.INVENTED_BASE })\n"
            "then\n"
            "    player:startEvent(1, xi.item.INVENTED_PLUS)\n"
            "end\n",
            encoding="utf-8",
        )
        (root / "data" / "zones" / "test_relic").mkdir(parents=True)
        (root / "data" / "zones" / "test_relic" / "npcs.yaml").write_text(
            "npcs:\n  42:\n    script: relic\n",
            encoding="utf-8",
        )
        (sql / "fishing_mob.sql").unlink()
        text = render(root)
        assert "warning:" not in text
    # The missing fishing_mob drops FISH. The other sections stay.
    assert text.startswith("# vana-thor job-data 1\nV1\n")
    assert "BLUE\n# spell\tskill\tfamily\tpool\tzone\tlo\thi\tname\n9001\t4242\t12\t50\t100\t2\t9\tInvented Hare\n" in text
    assert "9002" not in text
    assert "RULE\n# window\trank\n29\t1\n" in text
    assert "CAP\n# level\tcap\n1\t6\n2\t9\n" in text
    assert "\nFISH\n" not in text
    assert "8601\t0\t62\tattp\t3\t6\t9\t12\t1\t0\t0\t0\t0\t0\n" in text
    assert "8603\t0\t370\tregen\t0\t1\t2\t3\t1\t1\t0\t125\t225\t375\n" in text
    assert "invented_head" not in text
    assert "6101\t6102\t17784962\t246\tancient_beastcoin\t20\t6103:1,6104:1\n" in text
    assert "6201\t6209\t17784962\t246\titem:1455\t4\t6202:1,6203:1\n" in text
    assert "6101\t6102\t42\t77\tnone\t0\t6103:1,6104:1\n" in text
    # A complete fishing set is its own mini tree, so a present mob file is not mixed with the drop above.
    with tempfile.TemporaryDirectory() as tmp2:
        root2 = Path(tmp2)
        # Reuse the first tree's shape by rendering a copy that has the mob file. Easiest: call section_fish
        # on a fresh tree. The first render already proved the drop. Build just enough for section_fish.
        sql = root2 / "sql"
        sql.mkdir()
        (sql / "fishing_fish.sql").write_text(
            "CREATE TABLE `fishing_fish` (`fishid` int, `skill_level` tinyint, `size_type` tinyint, `item` tinyint, `disabled` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_fish` VALUES (7001,12,0,0,0);\n",
            encoding="utf-8",
        )
        (sql / "fishing_group.sql").write_text(
            "CREATE TABLE `fishing_group` (`groupid` int, `fishid` int) ENGINE=Aria;\n"
            "INSERT INTO `fishing_group` VALUES (4,7001);\n",
            encoding="utf-8",
        )
        (sql / "fishing_catch.sql").write_text(
            "CREATE TABLE `fishing_catch` (`zoneid` smallint, `areaid` tinyint, `groupid` smallint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_catch` VALUES (100,2,4);\n"
            "INSERT INTO `fishing_catch` VALUES (100,9,4);\n",
            encoding="utf-8",
        )
        (sql / "fishing_area.sql").write_text(
            "CREATE TABLE `fishing_area` (`zoneid` smallint, `areaid` smallint, `name` varchar(64)) ENGINE=Aria;\n"
            "INSERT INTO `fishing_area` VALUES (100,2,'Invented Pool');\n",
            encoding="utf-8",
        )
        (sql / "fishing_bait_affinity.sql").write_text(
            "CREATE TABLE `fishing_bait_affinity` (`baitid` smallint, `fishid` smallint, `power` smallint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_bait_affinity` VALUES (8001,7001,2);\n"
            "INSERT INTO `fishing_bait_affinity` VALUES (8002,7001,0);\n",
            encoding="utf-8",
        )
        (sql / "fishing_rod.sql").write_text(
            "CREATE TABLE `fishing_rod` (`rodid` int, `size_type` tinyint, `legendary` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_rod` VALUES (8101,0,0);\n"
            "INSERT INTO `fishing_rod` VALUES (8102,1,0);\n"
            "INSERT INTO `fishing_rod` VALUES (8103,0,1);\n",
            encoding="utf-8",
        )
        (sql / "fishing_mob.sql").write_text(
            "CREATE TABLE `fishing_mob` (`mobid` int, `zoneid` smallint, `areaid` smallint, "
            "`required_baitid` smallint, `alternative_baitid` smallint, `disabled` tinyint) ENGINE=Aria;\n"
            "INSERT INTO `fishing_mob` VALUES (50001,100,2,8001,0,0);\n",
            encoding="utf-8",
        )
        fish_lines, _sources = section_fish(root2) or ([], [])
    assert "7001\t100\t2\t12\t0\t8101,8103\t8001\tInvented Pool" in fish_lines
    # Area 9 has no fishing_area row, so the generator keeps an empty last column.
    assert "7001\t100\t9\t12\t0\t8101,8103\t8001\t" in fish_lines
    assert any(line.startswith("50001\t100\t2\t0\t2\t") and "8001" in line for line in fish_lines)
    relic = (
        "player:getCharVar('RELIC_IN_PROGRESS') == xi.item.INVENTED_BASE and "
        "npcUtil.tradeHas(trade, { xi.item.INVENTED_BASE }) then\n"
        "    player:startEvent(1, xi.item.INVENTED_PLUS)\n"
    )
    rows = parse_relic_npc(relic, {"INVENTED_BASE": 6101, "INVENTED_PLUS": 6102}, 42, 77)
    assert rows == [(6101, 6102, 42, 77, "none", 0, "")]
    assert "\t".join(str(part) for part in rows[0]).endswith("\t")
    _yaml_gap(False)
    _yaml_gap(True)
    _species_gap()
    _teacher_keys()
    print("gen_jobdata: ok")


def _render_captured(root: Path) -> tuple[str, str]:
    buf = io.StringIO()
    with redirect_stderr(buf):
        text = render(root)
    return text, buf.getvalue()


def _write_blue_sql(root: Path, pools: bool) -> None:
    sql = root / "sql"
    sql.mkdir(parents=True, exist_ok=True)
    (sql / "blue_spell_list.sql").write_text(
        "CREATE TABLE `blue_spell_list` (`spellid` smallint NOT NULL, `mob_skill_id` smallint NOT NULL) ENGINE=Aria;\n"
        "INSERT INTO `blue_spell_list` VALUES (9001,4242,1);\n",
        encoding="utf-8",
    )
    (sql / "mob_skill_lists.sql").write_text(
        "CREATE TABLE `mob_skill_lists` (`skill_list_name` varchar(40), `skill_list_id` smallint NOT NULL, "
        "`mob_skill_id` smallint NOT NULL) ENGINE=Aria;\n"
        "INSERT INTO `mob_skill_lists` VALUES ('Invented',7,4242);\n",
        encoding="utf-8",
    )
    if not pools:
        return
    (sql / "mob_pools.sql").write_text(
        "CREATE TABLE `mob_pools` (`poolid` int NOT NULL, `name` varchar(32), `packet_name` varchar(24), "
        "`speciesid` smallint NOT NULL, `modelid` binary(20) NOT NULL, `mJob` tinyint, `skill_list_id` smallint) ENGINE=Aria;\n"
        "INSERT INTO `mob_pools` VALUES (50,'Invented_Hare','Invented Hare',12,0x0100,1,7);\n",
        encoding="utf-8",
    )
    (sql / "mob_groups.sql").write_text(
        "CREATE TABLE `mob_groups` (`groupid` int NOT NULL, `poolid` int NOT NULL, `zoneid` smallint NOT NULL) ENGINE=Aria;\n"
        "INSERT INTO `mob_groups` VALUES (3,50,100);\n",
        encoding="utf-8",
    )
    # Zone is (mobid >> 12) & 0xFFF. 100 << 12 == 409600.
    (sql / "mob_spawn_points.sql").write_text(
        "CREATE TABLE `mob_spawn_points` (`mobid` int NOT NULL, `groupid` int NOT NULL, `minLevel` tinyint, "
        "`maxLevel` tinyint) ENGINE=Aria;\n"
        "INSERT INTO `mob_spawn_points` VALUES (409601,3,2,9);\n",
        encoding="utf-8",
    )


def _yaml_gap(sql_complete: bool) -> None:
    """Mobs yaml without zone.yaml or ecosystems.yaml must not write an empty BLUE section."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        _write_blue_sql(root, sql_complete)
        zone = root / "data" / "zones" / "invented"
        zone.mkdir(parents=True)
        (zone / "mobs.yaml").write_text("mobs: {}\n", encoding="utf-8")
        text, err = _render_captured(root)
        assert "zone.yaml" in err, err
        assert "ecosystems.yaml" in err, err
        if sql_complete:
            assert "BLUE uses the SQL path" in err, err
            assert "9001\t4242\t12\t50\t100\t2\t9\tInvented Hare\n" in text
        else:
            assert "BLUE dropped" in err, err
            assert "\nBLUE\n" not in text


def _species_gap() -> None:
    """A missing ecosystems file uses SQL when that path is complete, and does not write family 0."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        _write_blue_sql(root, True)
        zone = root / "data" / "zones" / "invented"
        zone.mkdir(parents=True)
        (zone / "mobs.yaml").write_text("mobs: {}\n", encoding="utf-8")
        enums = root / "data" / "enums"
        enums.mkdir(parents=True)
        (enums / "zone.yaml").write_text("values:\n  invented: 100\n", encoding="utf-8")
        text, err = _render_captured(root)
        assert "ecosystems.yaml" in err and "BLUE uses the SQL path" in err, err
        assert "missing" in err and "enums/zone.yaml" not in err, err
        assert "9001\t4242\t12\t50\t100\t2\t9\tInvented Hare\n" in text


def _teacher_keys() -> None:
    """A hyphen, a bracket, a space and a quoted key each keep their own fields. display_name is the shown name."""
    sample = """\
templates:
  Plain_Hare:
    id: 50
    species: rabbit
    skill_list_id: 7
  Jaggedy-Eared_Jack:
    id: 51
    species: rabbit
    skill_list_id: 8
  Bull_[Herd1]:
    id: 52
    species: sheep
    skill_list_id: 7
  Spaced Hare:
    id: 54
    species: rabbit
    skill_list_id: 8
  "Quoted_Bat":
    id: 53
    species: bat
    display_name: Mouse_Bat
    skill_list_id: 9
spawns:
  1:
    template: Plain_Hare
    level: [2, 4]
  2:
    template: Jaggedy-Eared_Jack
    level: [5, 6]
  3:
    template: Bull_[Herd1]
    level: 1
  4:
    template: Spaced Hare
    level: [7, 7]
  5:
    template: "Quoted_Bat"
    level: [3, 3]
"""
    templates, spawns = mobs_yaml(sample)
    assert templates["Plain_Hare"]["skill_list_id"] == "7"
    assert templates["Jaggedy-Eared_Jack"]["skill_list_id"] == "8", "a hyphenated key must not write onto the previous template"
    assert templates["Bull_[Herd1]"]["id"] == "52"
    assert templates["Spaced Hare"]["skill_list_id"] == "8"
    assert templates["Quoted_Bat"]["display_name"] == "Mouse_Bat"
    assert templates["Quoted_Bat"]["skill_list_id"] == "9"
    assert spawns[1]["template"] == "Jaggedy-Eared_Jack"
    assert spawns[4]["template"] == "Quoted_Bat"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        sql = root / "sql"
        sql.mkdir()
        (sql / "blue_spell_list.sql").write_text(
            "CREATE TABLE `blue_spell_list` (`spellid` smallint NOT NULL, `mob_skill_id` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `blue_spell_list` VALUES (9001,4242);\n"
            "INSERT INTO `blue_spell_list` VALUES (9002,4243);\n",
            encoding="utf-8",
        )
        (sql / "mob_skill_lists.sql").write_text(
            "CREATE TABLE `mob_skill_lists` (`skill_list_name` varchar(40), `skill_list_id` smallint NOT NULL, "
            "`mob_skill_id` smallint NOT NULL) ENGINE=Aria;\n"
            "INSERT INTO `mob_skill_lists` VALUES ('Plain',7,4242);\n"
            "INSERT INTO `mob_skill_lists` VALUES ('Jack',8,4243);\n"
            "INSERT INTO `mob_skill_lists` VALUES ('Bat',9,4242);\n",
            encoding="utf-8",
        )
        enums = root / "data" / "enums"
        enums.mkdir(parents=True)
        (enums / "zone.yaml").write_text("values:\n  invented: 100\n", encoding="utf-8")
        (root / "data" / "ecosystems.yaml").write_text(
            "ecosystems:\n"
            "  invented:\n"
            "    families:\n"
            "      invented:\n"
            "        id: 1\n"
            "        species:\n"
            "          rabbit:\n"
            "            id: 12\n"
            "          sheep:\n"
            "            id: 13\n"
            "          bat:\n"
            "            id: 14\n",
            encoding="utf-8",
        )
        zone = root / "data" / "zones" / "invented"
        zone.mkdir(parents=True)
        (zone / "mobs.yaml").write_text(sample, encoding="utf-8")
        lines, _sources = section_blue_yaml(root, sql / "blue_spell_list.sql", sql / "mob_skill_lists.sql") or ([], [])
    text = "\n".join(lines)
    assert "9001\t4242\t12\t50\t100\t2\t4\tPlain Hare" in text
    assert "9002\t4243\t12\t51\t100\t5\t6\tJaggedy-Eared Jack" in text, text
    assert "9001\t4242\t13\t52\t100\t1\t1\tBull [Herd1]" in text, text
    assert "9002\t4243\t12\t54\t100\t7\t7\tSpaced Hare" in text, text
    assert "9001\t4242\t14\t53\t100\t3\t3\tMouse Bat" in text, text
    assert "Quoted Bat" not in text
    assert "Mouse Bat Ronf" not in text


def main() -> None:
    parser = argparse.ArgumentParser(description="Build job-data.txt from a LandSandBoat checkout.")
    parser.add_argument("checkout", nargs="?", help="LandSandBoat checkout")
    parser.add_argument("--out", help="write here instead of stdout")
    parser.add_argument("--check", action="store_true", help="run the invented fixture and exit")
    args = parser.parse_args()
    if args.check:
        self_check()
        return
    if not args.checkout:
        parser.error("a LandSandBoat checkout path is required")
    text = render(Path(args.checkout))
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
