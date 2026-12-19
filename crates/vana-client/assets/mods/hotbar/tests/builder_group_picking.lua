-- Hotbars' group building in the Builder: a search for several names, members picked by clicking, Add All Shown,
-- Move Up and Remove in the group's own list, and a group of system commands. Editing a group: an older one's trusts
-- saved as spells, the chosen member and the last pick staying on their actions, and added members taking the target.

local spells = {
  [1] = { name = "Ayame", kind = 8, mp = 0, cast_time = 1, recast = 1, targets = 1 },
  [2] = { name = "Kupipi", kind = 8, mp = 0, cast_time = 1, recast = 1, targets = 1 },
  [3] = { name = "Zeid", kind = 8, mp = 0, cast_time = 1, recast = 1, targets = 1 },
  [4] = { name = "Cure", kind = 1, mp = 8, cast_time = 1, recast = 1, targets = 0x1f },
  [5] = { name = "Cure II", kind = 1, mp = 24, cast_time = 1, recast = 1, targets = 0x1f },
  [6] = { name = "Dia", kind = 1, mp = 7, cast_time = 1, recast = 1, targets = 0x20 },
}
res = setmetatable({ spell = function(id) return spells[id] end, ability = function() end,
  job = function(id) return ({ [22] = "RUN" })[id] end }, { __index = function() return function() end end })
game = setmetatable({ player = function() return { main_job = 22, sub_job = 0 } end,
  spells = function() return { 1, 2, 3, 4, 5, 6 } end, abilities = function() return {} end,
  find_items = function() return {} end,
  recasts = function() return { spells = {}, abilities = {}, totals = { spells = {}, abilities = {} } } end },
  { __index = function() return function() return {} end end })
chat = { add = function() end }
local on_window = ui.on
ui.on = function(id, f)
  if id == "manager" then H = f end
  on_window(id, f)
end
-- Whether the Builder last hid its Target menu.
local target_hidden
local update_window = ui.update
ui.update = function(win, id, props)
  if id == "target" and props.hidden ~= nil then target_hidden = props.hidden end
  return update_window(win, id, props)
end
local data = require("src.data")
data.init({ read = function() return nil end, write = function() end, decode = json.decode, encode = json.encode })
local builder = require("src.builder")
local manager = require("src.manager")
manager.hooks = { changed = function() end, rebind = function() end }
manager.open()

local function press(id, index) H("manager", { kind = "press", id = id, index = index }) end
local function click(index) H("manager", { kind = "select", id = "found", index = index }) end
local function kind(k) H("manager", { kind = "set", id = "btype", index = builder.type_index(k) }) end
local function search(text)
  ui.update("manager", "q", { text = text })
  H("manager", { kind = "edit", id = "q", text = text })
end
local function names(entry)
  local out = {}
  for k, m in ipairs(entry.group) do out[k] = m.name end
  return table.concat(out, ",")
end

-- Commas separate search terms: any one matching is enough.
local found = {}
for k, e in ipairs(builder.find("trust", " kupipi , zeid,")) do found[k] = e.name end
assert(table.concat(found, ",") == "Kupipi,Zeid", table.concat(found, ","))

-- Pick for a Group starts empty; a click adds a result, another takes it out.
press("lbtn", 1)
kind("trust")
search("kupipi, zeid")
press("grp", 2)
click(2)
click(1)
click(1)
click(1)
-- Show Members, then the second member up one place.
press("grp", 3)
click(2)
press("ord", 1)
-- Show All, Add All Shown (Ayame is new), back to the members and Remove it.
press("grp", 3)
press("grp", 2)
press("grp", 3)
click(3)
press("ord", 3)
press("bbar", 2)
local it = data.library("RUN")[1]
assert(it and names(it.entry) == "Kupipi,Zeid", it and names(it.entry) or "not saved")
assert(it.entry.name == "Kupipi", it.entry.name)

-- Commands group too: the one picked starts it, under its title, and each keeps its own target.
press("lbtn", 1)
kind("cmd")
click(2)
press("grp", 2)
click(1)
press("bbar", 2)
local cmds = data.library("RUN")[2]
assert(cmds and names(cmds.entry) == "Disengage,Attack", cmds and names(cmds.entry) or "not saved")
local first, second = cmds.entry.group[1].action, cmds.entry.group[2].action
assert(first.name == "/attackoff" and first.target == "", first.name .. " " .. first.target)
assert(second.name == "/attack" and second.target == "t", second.name .. " " .. second.target)

-- An older group's trusts, saved as spells, are marked and taken out like any other.
local function trust(name) return { name = name, action = { kind = "ma", name = name, target = "me" } } end
local old = data.save_entry("RUN", nil, { name = "Old", group = { trust("Kupipi"), trust("Zeid"), trust("Ayame") } })
manager.edit_entry(old)
-- Zeid chosen, then Kupipi (above it) taken out from the results: Zeid stays chosen and moves down.
click(2)
press("grp", 3)
click(2)
press("grp", 3)
press("ord", 2)
press("bbar", 2)
local saved = data.get_entry("RUN", old)
assert(names(saved) == "Ayame,Zeid", names(saved))
assert(saved.group[1].action.kind == "trust", saved.group[1].action.kind)

-- The last pick follows its member when the group is reordered.
data.set_last_member(data.macro_of("RUN", old), 2)
manager.edit_entry(old)
click(2)
press("ord", 1)
press("bbar", 2)
assert(names(data.get_entry("RUN", old)) == "Zeid,Ayame")
assert(data.current_member(data.macro_of("RUN", old)).name == "Zeid")

-- Members added by a click or Add All Shown take the group's target.
local function targets(entry)
  local out = {}
  for k, m in ipairs(entry.group) do out[k] = m.name .. " " .. m.action.target end
  return table.concat(out, ",")
end
local function target_at(value)
  for i, c in ipairs(builder.TARGETS) do
    if c[1] == value then H("manager", { kind = "set", id = "target", index = i }) end
  end
end
press("lbtn", 1)
search("")
press("grp", 2)
search("cure")
click(1)
target_at("p1")
search("dia")
click(1)
search("cure ii")
press("grp", 2)
press("bbar", 2)
local lib = data.library("RUN")
local last = lib[#lib].entry
assert(targets(last) == "Cure p1,Dia p1,Cure II p1", targets(last))

-- Duplicate, and a chosen member's own target: Cure on three targets in one group.
press("lbtn", 1)
search("")
press("grp", 2)
search("cure")
click(1)
-- The only member is chosen already.
press("grp", 3)
target_at("me")
press("ord", 4)
target_at("p1")
press("ord", 4)
target_at("p2")
press("bbar", 2)
lib = data.library("RUN")
local three = lib[#lib]
assert(targets(three.entry) == "Cure me,Cure p1,Cure p2", targets(three.entry))
assert(three.entry.group[1].was == nil, "the Builder's marks are not saved")

-- The slot's list tells the copies apart by their targets.
local chooser = require("src.chooser")
chooser.open(data.macro_of("RUN", three.id), nil, nil, 1)
local shown = TEST.window("group").rows
assert(shown[2][1] == "Cure <p1>", tostring(shown[2] and shown[2][1]))
chooser.close()

-- The last pick stays on its own copy through a reorder and a new target.
data.set_last_member(data.macro_of("RUN", three.id), 2)
manager.edit_entry(three.id)
click(2)
press("ord", 1)
target_at("p3")
press("bbar", 2)
assert(targets(data.get_entry("RUN", three.id)) == "Cure p3,Cure me,Cure p2",
  targets(data.get_entry("RUN", three.id)))
assert(data.current_member(data.macro_of("RUN", three.id)).action.target == "p3")

-- Away from the members list with members differing, the menu's first row is "(mixed)", which changes nothing, and a
-- new member keeps its own target.
manager.edit_entry(three.id)
search("dia")
click(1)
search("")
H("manager", { kind = "set", id = "target", index = 1 })
H("manager", { kind = "press", id = "grp", index = 3 })
press("bbar", 2)
local after = targets(data.get_entry("RUN", three.id))
assert(after == "Cure p3,Cure me,Cure p2,Dia t", after)

-- Unticking a result takes every copy out.
manager.edit_entry(three.id)
search("cure")
click(1)
press("bbar", 2)
after = targets(data.get_entry("RUN", three.id))
assert(after == "Dia t", after)

-- After Make a Group of These the Target menu sets every member's; a saved group opens on its first member, whose
-- target alone it sets.
press("lbtn", 1)
search("cure")
press("grp", 1)
target_at("p1")
press("bbar", 2)
lib = data.library("RUN")
local made = lib[#lib].id
assert(targets(data.get_entry("RUN", made)) == "Cure p1,Cure II p1", targets(data.get_entry("RUN", made)))
manager.edit_entry(made)
target_at("p2")
press("bbar", 2)
assert(targets(data.get_entry("RUN", made)) == "Cure p2,Cure II p1", targets(data.get_entry("RUN", made)))

-- With Equip picked, equipment slots never become the other members' targets: the menu is hidden over a group unless
-- an equipment member is chosen, and a slot chosen on it anyway changes none of them.
press("lbtn", 1)
search("cure")
press("grp", 1)
target_at("p1")
kind("equip")
assert(target_hidden, "the Equipment slot menu is hidden over a group")
for i, c in ipairs(builder.EQUIP_SLOTS) do
  if c[1] == "ring1" then H("manager", { kind = "set", id = "target", index = i }) end
end
kind("ma")
assert(target_hidden == false, "the Target menu is back with the spells")
search("dia")
click(1)
press("bbar", 2)
lib = data.library("RUN")
local mixed = lib[#lib].entry
assert(targets(mixed) == "Cure p1,Cure II p1,Dia p1", targets(mixed))
