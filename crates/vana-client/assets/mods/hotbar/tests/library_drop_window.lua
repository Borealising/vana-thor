-- Hotbars, Window display: a library tile dropped on a slot is assigned, from the job's macros ("tiles") and from
-- the shared ones ("shared") alike; a drop from any other canvas is not.

local slotview = require("src.slotview")
local tiledrag = require("src.tiledrag")

local function drop(from)
  local got
  local h = {
    st = {},
    hit = function() return { b = 1, i = 1 } end,
    key_of = function() return "1:1" end,
    draw = function() end,
    drop = function(_, id) got = id end,
  }
  tiledrag.last = 7
  slotview.handle({ kind = "drop", x = 5, y = 5, from = from }, h)
  return got
end

assert(drop("tiles") == 7, "a job macro dropped on a slot is assigned")
assert(drop("shared") == 7, "a shared macro dropped on a slot is assigned")
assert(drop("copy") == nil, "another job's tile does not go onto the bars")
