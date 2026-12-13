## hud.image: game sprites (ours, 2026-12-11)
Nothing of retail's is claimed: the game has no mods.
- `hud.image` (and `hud.set` on an image) takes a game sprite in place of a PNG: `game` (a sprite library of the
  in-game menus by name, e.g. "menu    keytops3") with `index` (`hud::load_game`, `GameUi::sprite_rgba`). The pixels
  come from the menu file the client has loaded from the player's game files, so a mod can draw the game's own art
  (the map's point markers, say) without carrying a copy.
- The name is taken with or without the trailing blanks the game's files pad it with to 16 bytes
  ("menu    frames  "), and in any case: `UiFile::lib` trims and lowercases it as `UiFile::menu` does, and the stored
  names are kept that way (`norm_name`; `lib_name_padded_to_16_bytes_is_found`).
- The texture is keyed by library (trimmed, lower case), index and the pixels' hash (`hud::game_key`), shared by
  every mod and every spelling of the name: a sprite whose cells use a window style's texture is other pixels after
  `GameUi::set_style`, and the older texture goes stale as a changed PNG's does (`GameUi::image`;
  `hud_game_sprite_key_has_its_pixels`).
- It needs the game's UI data, which mods have from load on but only in the mod phase (`api::GuRef`, lent in
  `lua::frame`): in a filter, a packet hook or an input filter it raises, as `res.status_info` and `game.map` do.
- `index` without `game` raises ("index needs game"), in `hud.image` and in `hud.set` on any element: `hud.set` with
  `index` alone would otherwise change nothing and say nothing. `game` without `index` raises too.
- The errors are tested (`hud_image_names_its_picture_one_way`); a sprite drawn this way has not been seen in game
  yet.
