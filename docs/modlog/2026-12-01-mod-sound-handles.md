## Mod sounds: handles (ours, 2026-12-01)
Nothing of retail's: the game has no mods. For a mod that speaks NPC lines (it must stop a line and know when one
has ended).
- `audio.play` returns a handle that counts up from 1 over every mod and is never given twice;
  `audio.playing`, `audio.stop` and `audio.volume` take it, and a mod reaches only its own. The mixer knows the
  sound by another handle, from `audio::MOD_HANDLES` (0x4d4f0000..0x4d500000, clear of the game's voice handles):
  those are 65,536 and go round, passing over any still in use, so the mod's handle is kept apart from them (the
  first version gave the mixer's to the mod, and one kept for an hour could come to name another mod's sound). A
  mod sound goes to the mixer as `Cmd::PlaySe` under its mixer handle with the effects limit as its steal limit, so
  at a full table it takes the oldest voice that may give way (as `play_voice` does) rather than being refused, as
  the handle-less call was.
- `audio.playing` reads the host's table of the mods' sounds (`lua::audio::Playing`, one `Rc` for the host and
  every mod's VM). A sound is in it from the `audio.play` call; the app marks it once it has given it to the mixer
  (`lua::audio::frame`, after the mod phase), and from then on it is dropped on the first frame the mixer's alive
  list (voices on their way included) no longer has it. No frame count is kept, so a logout changes nothing for a
  lobby mod's handles, and no world is needed, so `audio.play` works where none is lent (a chat filter). The first
  version kept the list on the World and asked the world for it, which failed in both places.
- A mod's sounds stop when it unloads (`lua::audio::unloaded`: a stop for each the mixer has, and the requests
  still on their way are skipped), and every mod's at logout (`lua::audio::logout`, a lobby mod's too). Without
  it a sound played on with nothing able to reach it: a looping SeWave file for good, and through the lobby.
- A mod sound plays at `audio::MOD_PRIORITY` (10000: above the game's effects at 0, below the kept ambient loops
  at 20000), so on a full table a new game effect at 0 takes another effect's voice and not a mod's sound (mixer
  test `effects_do_not_take_a_mod_sound`). What can take a mod's voice: another mod sound, the share when the
  limit drops, and a sound of the game's at 20000 (a flag-0x20 file) when no voice below a mod's is left; each
  ends it as "taken". Whether the game plays a flag-0x20 file through the stealing call was not looked at.
- The mixer takes commands only while its handle lists have room for what one more can add (`Mixer::render`), so
  more plays in one mix than the lists hold wait a mix instead of growing a list in the audio callback or losing
  a sound's end (mixer test `a_burst_of_plays_waits_for_room`). Before, every `audio.play` pushed its handle on
  `taken_now` unchecked, and 70 plays in one frame made it allocate there.
- The mods' sounds together hold half of the limit they play under at most (the effects limit, config 0029; at
  least one voice): at that share the mixer gives a new mod sound the oldest mod sound's voice, with free voices or
  without (`Cmd::PlaySe`, by the handles being `MOD_HANDLES` ones; test `mod_sounds_keep_to_half_the_limit`). Without
  it a mod playing as many sounds as the limit filled the table with voices no effect may take, and every game
  effect was dropped for want of a slot until one ended (a looping SeWave file never does). At a limit of 1 the one
  voice is the mod sound's while it plays, and the game's effects are refused for that long.
- The share is kept when the limit drops under sounds already playing. `update_audio` sets `max_se` to 20 while an
  event has asked for it (`event_voices`) and back to config 0029 at its end, and the player can lower the setting.
  `Audio::update` sends the mixer `Cmd::ModShare` when `max_se` has changed, and `Mixer::trim_mods` stops the
  oldest mod voices past half of the new limit, told of like stolen ones ("taken"); a `Cmd::PlaySe` of a mod's
  trims by its own limit first, the two commands being sent apart (mixer test `mod_share_follows_the_limit_down`,
  audio test `mod_share_limit_is_sent_when_it_changes`). Before, the share was looked at only when a mod sound
  arrived, so ten sounds started in an event kept ten voices of twelve after it.
- A mod sound under its share that finds no voice by the game's rule (no free one under the limit, none it may
  take: the limit reached by kept ambient loops) takes a free voice past the limit, so at a limit of 1 a zone's
  ambient loop does not shut the mods out. With no voice free at all its handle is told of as never played
  (`Status::stolen`'s second field) and it ends as "failed"; before, it left the alive list unexplained and ended
  as "finished" without having been heard (mixer test `mod_sound_without_a_voice_is_told_unplayed`).
- A mod sound's level follows the effects factor while it plays: `play_bytes` and `mod_level` keep the level in
  `raw_levels` like `play_voice`, and `voice_level_of` gives a `MOD_HANDLES` voice the effects factor without the
  event channels (audio test `mod_sound_follows_the_effects_factor`). Before, the level was worked out once at
  the call. `raw_levels` is also cleared of ended voices once it holds more than 256, a mod's handles not being
  used again soon.
- The `sound_end(handle, how)` event: each frame the handles that have left the list are raised with how they
  ended: "stopped" (a mod's `audio.stop` was handed over), "taken" (the mixer publishes the handles of stolen
  voices in `Status::stolen` before the alive list loses them, holding that list back a mix when it cannot, and
  the app reads the alive list first and the stolen handles second), "failed" for one the mixer had no voice for
  (the same list), else "finished"; "failed" at once when the bytes could not be decoded, or when there is no
  mixer to give them to (no audio device, or sound off: the queue is emptied all the same). Raised to every mod.
- `Status::stolen` gets the mods' voices only (the game's own steals, in a fight or from the lobby's effect
  engines, are nobody's to ask about), is made with its room (`Status::default`), is read by draining
  (`Status::take_stolen`, so it keeps that room) and is never filled past it: the publish runs in the audio
  callback and must not allocate. Steals past its room (64) between two reads, as from a hundred mod sounds in
  one frame with two mixes before the game reads, stay in the mixer's `stolen_now` and go out at a later mix; until
  they have, the alive list is not rewritten and the taken handles are not published, and `stolen_now` does not
  grow meanwhile, as commands wait while it is near full (tests `stolen_list_keeps_its_room`,
  `steals_past_the_room_wait_for_the_next_read`). Before, the ones past the room were dropped and those sounds
  ended as "finished". The list is read in the world only (`lua::audio::frame`); outside it `update_audio` drains
  it, so steals left from the frames before a logout do not hold the alive list back in the lobby.
- Seen and heard in game (2026-12-14), with a test mod's tones: a sound that runs out ends "finished" after its
  length, and `audio.playing` is true from the call and false after; `audio.stop` silences it at once and it ends
  "stopped"; at Sound Effect Channels 20, 12 and 20 sounds at once keep 10 and end the rest "taken" at once, with
  the game's effects still heard; two lines chained on "finished" play in turn; 70 sounds asked for in one frame
  all end (60 "taken", 10 "finished") with no crackle or stall; a playing sound follows the effects volume
  slider, plays on through a zone change and a cutscene, and stops at a mod reload and at logout (silent at
  character select). At Sound Effect Channels 1 (set in the config file: the settings screen offers 12 to 20) a
  sound in a zone with an ambient loop is heard and ends "finished". Not seen: the limit falling under sounds
  already playing at the end of an event that raised it, as which events raise it is not known.
