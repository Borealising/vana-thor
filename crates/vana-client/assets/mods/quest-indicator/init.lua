-- Quest indicator test mod: overlay + //questmark debug. No quest titles — only ! ? … states.

local function merge_quest_tables(generated, manual)
  local out = {}
  if type(generated) == "table" then
    for k, v in pairs(generated) do
      out[k] = v
    end
  end
  if type(manual) == "table" then
    for k, v in pairs(manual) do
      out[k] = v
    end
  end
  return out
end

local generated = {}
local gen_err = nil
local ok, gen = pcall(require, "npc_quest.generated")
if ok and type(gen) == "table" then
  generated = gen
elseif not ok then
  gen_err = gen
end
local NPC_QUEST = merge_quest_tables(generated, require("npc_quest"))

local function quest_table_count(t)
  local n = 0
  for _ in pairs(t) do
    n = n + 1
  end
  return n
end

local function trim(s)
  return (s or ""):gsub("^%s+", ""):gsub("%s+$", "")
end

-- Not quest givers: Voidwatch / scenery NPCs (LSB animationsub, never journal targets).
local WORLD_OBJECT = {
  ["Planar Rift"] = true,
  ["Synergy Furnace"] = true,
  ["Artificially-Reinforced Column"] = true,
  ["Treasure Casket"] = true,
  ["Treasure Chest"] = true,
  ["Treasure Coffer"] = true,
}

-- Many zones reuse the same display name (e.g. every residential Moogle).
local AMBIGUOUS_NPC = {
  ["Moogle"] = true,
  ["Nomad Moogle"] = true,
  ["Monument"] = true,
  ["Home Point"] = true,
  ["Waypoint"] = true,
  ["Cavernous Maw"] = true,
  ["Cavernous Maw 2"] = true,
  ["Treasure Casket"] = true,
  ["Treasure Chest"] = true,
  ["Treasure Coffer"] = true,
}

local function filter_ambiguous(name, edges)
  if not edges or not AMBIGUOUS_NPC[name] then
    return edges
  end
  local z = game.zone()
  local out = {}
  for _, e in ipairs(edges) do
    if e.zone == z then
      out[#out + 1] = e
    end
  end
  return #out > 0 and out or nil
end

local function is_world_object(npc)
  local name = trim(npc.name or "")
  if name == "" or not WORLD_OBJECT[name] then
    return false
  end
  return true
end

local function quest_edges(npc)
  if is_world_object(npc) then
    return nil
  end
  local name = trim(npc.name)
  local edges = name ~= "" and filter_ambiguous(name, NPC_QUEST[name])
  if edges then
    return edges
  end
  if npc.id then
    local wide = game.npc_names()[npc.id]
    if type(wide) == "string" and wide ~= "" then
      local n = trim(wide)
      return filter_ambiguous(n, NPC_QUEST[n])
    end
  end
  return nil
end

-- Tentative retail sub_animation -> glyph (refine with //questmark debug in zones).
local SUB_GLYPH = {
  [0] = nil,
  [1] = "!",
  [2] = "!",
  [3] = "?",
  [4] = "?",
  [5] = "…",
  [6] = "!",
  [7] = "?",
}

local COLOUR = {
  ["!"] = { 255, 220, 80, 255 },
  ["?"] = { 120, 190, 255, 255 },
  ["…"] = { 200, 200, 210, 255 },
}

local function say(t)
  chat.add("Questmark: " .. t)
end

if type(storage.character.hidden) ~= "table" then
  storage.character.hidden = {}
end

local function progress_get(key)
  return storage.character.hidden[key]
end

local function progress_set(key, val)
  storage.character.hidden[key] = val
  storage.save()
end

local function npc_name_by_id(id)
  if type(id) ~= "number" then
    return ""
  end
  local ent = game.entity(id)
  if ent and ent.name and trim(ent.name) ~= "" then
    return trim(ent.name)
  end
  local w = game.npc_names()[id]
  return type(w) == "string" and trim(w) or ""
end

local function note_npc_talk(actor_id)
  local name = npc_name_by_id(actor_id)
  if name == "" then
    return
  end
  local edges = NPC_QUEST[name]
  if not edges then
    return
  end
  for _, e in ipairs(edges) do
    if e.hidden and e.role == "offer" and not progress_get(e.hidden) then
      progress_set(e.hidden, "started")
    end
  end
end

local last_event, last_actor = false, nil

local function retail_server()
  local m = settings.get("mode")
  if m == "retail" then
    return true
  end
  if m == "private" then
    return false
  end
  return lobby.state().playonline == true
end

local function quest_area(area)
  local q = game.quests()
  return q and q[area] or nil
end

local function quest_row(area, number)
  local list = quest_area(area)
  if not list then
    return nil
  end
  for _, row in ipairs(list) do
    if row.number == number then
      return row
    end
  end
  return nil
end

local function edge_in_zone(e)
  if e.zones then
    local z = game.zone()
    for _, want in ipairs(e.zones) do
      if z == want then
        return true
      end
    end
    return false
  end
  if e.zone == nil then
    return true
  end
  return game.zone() == e.zone
end

local function glyph_from_quest(npc)
  local edges = quest_edges(npc)
  if not edges then
    return nil
  end
  local best, rank = nil, 0
  for _, e in ipairs(edges) do
    if not edge_in_zone(e) then
      goto continue
    end
    local glyph
    if e.glyph then
      glyph = e.glyph
    elseif e.area ~= nil and e.number ~= nil then
      local row = quest_row(e.area, e.number)
      if not row then
        glyph = (e.role == "offer" and settings.get("offers")) and "!" or nil
      elseif e.role == "offer" and settings.get("offers") and not row.current and not row.completed then
        glyph = "!"
      elseif e.role == "turnin" and row.current then
        glyph = "?"
      elseif e.role == "progress" and row.current and not row.completed then
        glyph = "…"
      else
        glyph = nil
      end
    elseif e.role == "offer" then
      if e.hidden then
        local st = progress_get(e.hidden)
        if st == "done" then
          glyph = nil
        elseif st then
          glyph = "…"
        else
          glyph = "!"
        end
      else
        glyph = "!"
      end
    else
      glyph = nil
    end
    if glyph then
      local r = (glyph == "?" and 3) or (glyph == "!" and 2) or 1
      if r > rank then
        rank, best = r, glyph
      end
    end
    ::continue::
  end
  return best
end

local function glyph_from_server(npc)
  -- Retail sets u32 @0x28 bit 26 when the sub is a quest/status icon. LSB reuses subs 1..7 for
  -- scenery (planar rifts, synergy furnaces, etc.) without that flag — ignore those.
  if not npc.sub_animation_flag then
    return nil
  end
  local sub = npc.sub_animation or 0
  if sub == 0 then
    return nil
  end
  return SUB_GLYPH[sub] or "?"
end

local function resolve_glyph(npc, is_retail)
  local from_srv = glyph_from_server(npc)
  local from_tbl = glyph_from_quest(npc)
  if is_retail then
    return from_srv or from_tbl
  end
  return from_tbl or from_srv
end

local function label_text(glyph, npc)
  if not settings.get("show_sub") or not npc.sub_animation_flag or not npc.sub_animation then
    return glyph
  end
  return ("%s(%d)"):format(glyph, npc.sub_animation)
end

local function head_at(npc)
  local h = npc.height
  if type(h) ~= "number" or h <= 0 then
    h = 2.0
  end
  local lift = settings.get("lift") or 0.6
  return { x = npc.pos.x, y = npc.pos.y - h - lift, z = npc.pos.z }
end

events.on("frame", function()
  local ev = game.event()
  local active = ev ~= nil
  if ev and ev.text and type(ev.text.actor) == "number" then
    last_actor = ev.text.actor
  end
  if last_event and not active then
    if type(last_actor) == "number" then
      note_npc_talk(last_actor)
    end
    last_actor = nil
  end
  last_event = active

  if not settings.get("overlay") then
    return
  end
  local is_retail = retail_server()
  local dist = settings.get("distance") or 40
  draw.clear()
  for _, npc in ipairs(game.entities({ kinds = { "npc" }, distance = dist })) do
    if type(npc.id) ~= "number" then
      goto next_npc
    end
    if npc.name and npc.name ~= "" and not npc.hidden and not is_world_object(npc) then
      local glyph = resolve_glyph(npc, is_retail)
      if glyph then
        draw.text("qm:" .. tostring(npc.id), {
          at = head_at(npc),
          text = label_text(glyph, npc),
          colour = COLOUR[glyph] or { 255, 255, 255, 255 },
          outline = { 0, 0, 0, 240 },
          size = settings.get("size") or 3,
        })
      end
    end
    ::next_npc::
  end
end)

local function debug_nearby()
  local dist = settings.get("distance") or 40
  local is_retail = retail_server()
  say(("mode=%s playonline=%s overlay=%s"):format(
    settings.get("mode") or "auto",
    tostring(lobby.state().playonline),
    tostring(settings.get("overlay"))
  ))
  local n = 0
  local in_tbl = 0
  for _, npc in ipairs(game.entities({ kinds = { "npc" }, distance = dist })) do
    n = n + 1
    if quest_edges(npc) then
      in_tbl = in_tbl + 1
    end
    local flag = npc.sub_animation_flag
    local sub = npc.sub_animation
    local g_srv = glyph_from_server(npc)
    local g_tbl = glyph_from_quest(npc)
    local g = resolve_glyph(npc, is_retail)
    local hid = ""
    for _, e in ipairs(quest_edges(npc) or {}) do
      if e.hidden then
        hid = ("%s=%s"):format(e.hidden, tostring(progress_get(e.hidden)))
      end
    end
    local edge_hint = "-"
    local qedges = quest_edges(npc)
    if qedges then
      for _, e in ipairs(qedges) do
        if e.area ~= nil and e.number ~= nil then
          edge_hint = ("%d:%d %s"):format(e.area, e.number, e.role)
          break
        end
      end
    end
    say(("%s  sub_flag=%s sub=%s  srv=%s table=%s  draw=%s  edge=%s  hidden[%s]  %.1f y"):format(
      npc.name or ("#" .. npc.id),
      flag == nil and "-" or tostring(flag),
      sub == nil and "-" or tostring(sub),
      g_srv or "-",
      g_tbl or "-",
      g or "-",
      edge_hint,
      hid ~= "" and hid or "-",
      npc.distance
    ))
  end
  if n == 0 then
    say(("no NPCs within %.0f yalms."):format(dist))
  end
  local zid = game.zone()
  local zname = (type(zid) == "number" and res.zone(zid)) or "?"
  local gstat = gen_err and ("load_err") or quest_table_count(generated)
  say(("zone=%s (%s)  npcs=%d  in quest table=%d  generated=%s  total_keys=%d  Selele=%s"):format(
    tostring(zid), zname, n, in_tbl, tostring(gstat), quest_table_count(NPC_QUEST), tostring(NPC_QUEST.Selele ~= nil)))
  local going = 0
  for area = 0, 10 do
    for _, q in ipairs(quest_area(area) or {}) do
      if q.current then
        going = going + 1
      end
    end
  end
  say(("%d quest(s) current in the journal (any area)."):format(going))
end

commands.register("questmark", function(sub)
  sub = (sub or ""):lower()
  if sub == "" or sub == "debug" then
    debug_nearby()
  elseif sub == "overlay" then
    settings.set("overlay", not settings.get("overlay"))
    say("overlay " .. (settings.get("overlay") and "on" or "off"))
  elseif sub == "reset" then
    storage.character.hidden = {}
    storage.save()
    say("cleared hidden-quest progress for this character.")
  else
    say("//questmark debug | //questmark overlay | //questmark reset")
  end
end)