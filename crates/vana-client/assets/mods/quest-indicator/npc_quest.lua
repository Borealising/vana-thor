-- Manual NPC marker rules (merged over npc_quest.generated.lua from `vana-client questmark-gen`).
-- Journal: { area = 0..10, number = <id>, role = "offer" | "progress" | "turnin" }
-- Hidden / tutorial (not in game.quests()): { role = "offer", hidden = "<key>" }

return {
  ["Selele"] = { { role = "offer", hidden = "tutorial" } },
  ["Gulldago"] = { { role = "offer", hidden = "tutorial" } },
  ["Alaune"] = { { role = "offer", hidden = "tutorial" } },
}