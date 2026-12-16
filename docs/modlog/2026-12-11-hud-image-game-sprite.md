## hud.image: game sprites (ours, 2026-12-11)
Nothing of retail's is claimed: the game has no mods.
- `hud.image` (and `hud.set` on an image) takes a game sprite in place of a PNG: `game` (a sprite library of the
  in-game menus by name, e.g. "menu    keytops3") with `index` (`hud::load_game`, `GameUi::hud_sprite`). The cells
  come from the menu file the client has loaded from the player's game files, so a mod can draw the game's own art
  (the map's point markers, say) without carrying a copy. The window style's library ("menu    win00") is the style
  file's (`GameUiData::style`), not the lobby's.
- Drawn cell by cell in both UIs (`GameUi::hud_sprite_draw`, `modern::hudmods::game_sprite`), not as one picture:
  `Sprite::bake` puts each cell's corner colours (0x80 = 1.0, alpha up to 1.5, clamped as the UI shader clamps) and
  its blend into its texels: blend off and the opaque blend (0, 2, 2) as alpha 1 where the alpha test (GREATER 0)
  passes. A tint and `hud.opacity` are then a plain multiply in both UIs, so a faded sprite fades the same in both.
  Classic draws added and subtracted cells with the UI's own blend states; the modern UI adds with zero alpha under
  egui's premultiplied blend (exact) and draws a subtracted cell as black at its luminance (`BakedCell::darken_rgba`:
  egui has no reverse subtract; close over light backdrops, lighter over dark ones). In the 3789 sprites of the lobby
  file and its companions, 1369 have a subtracted cell (202 in keytops3), 1792 an added one, 70 a turned one; no cell
  colour is above 0x80 in RGB. keytops3 516 (the home point crystal) is one turned blend-off cell
  (`home_point_marker_bakes_whole`).
- Seen live in both UIs (keytops3 500..549, 516 at 1x / 4x / tinted, win00 0..9, a window at opacity 0.5): the two
  match but for the subtracted cells' backdrop.
- The name is taken with or without the trailing blanks the game's files pad it with to 16 bytes
  ("menu    frames  "), and in any case: `UiFile::lib` trims and lowercases it as `UiFile::menu` does, and the stored
  names are kept that way (`norm_name`; `lib_name_padded_to_16_bytes_is_found`).
- Each cell's texture is keyed by library (trimmed, lower case, `lang_lib`'s renames), index, cell and the texels'
  hash (`game_ui::hud_sprite_key`), shared by every mod and every spelling of the name. The baked sprite is cached
  per window style (`GameUi::hud_sprite`); after `GameUi::set_style` it is baked again and the older textures go
  stale as a changed PNG's do (`GameUi::image`; `hud_sprite_key_has_its_texels`). A sprite left without `w` / `h`
  takes the current style's size on that axis.
- It needs the game's UI data, which mods have from load on but only in the mod phase (`api::GuRef`, lent in
  `lua::frame`): in a filter, a packet hook, an input filter or the lobby (`lobby_frame` lends none) it raises, as
  `res.status_info` and `game.map` do. A bind's function has it: `input::run_binds` runs inside `lua::frame` while it
  is lent.
- `index` without `game` raises ("index needs game"), in `hud.image` and in `hud.set` on any element: `hud.set` with
  `index` alone would otherwise change nothing and say nothing. `game` without `index` raises too.
- The errors are tested (`hud_image_names_its_picture_one_way`), and the bake (`bake_*`).
- `hud.sprite_info(game, index)` gives a game sprite's size and its bounds' top-left from its origin
  (`BakedSprite::origin`), the point the game draws it from (FUN_1011ff00 in 30261204_0 puts each corner at origin +
  corner x scale). The bake counts corners from the bounds' top-left, so without it a mod could neither keep a
  sprite's shape when scaling it (keytops3 525 and 526, the map's up and down arrows, are 8 x 14) nor draw it with its
  origin on a point, as the game draws it: 516 reaches 2 pixels above its origin, 523 3, 525 and 526 1. Not checked
  against `map::draw_mark`, which centres a marker by cell 0's first and last corners (`GameUi::cell_bounds`): for a
  turned cell (516, 525, 526) that pair is a diagonal, so its placement of those differs; whether retail's does was not
  read (its FUN_101ee7b0 citation is from a build before 30261102_0). Tested with the game's files
  (`hud_sprite_info_reads_the_game`, which also runs hud.md's example; skipped where the game is not installed).
- Each baked cell has a border of one texel, its uv one texel in (`bake_cell`), so what a filtered sample at the
  cell's edge mixes in is the border in both UIs, whatever their samplers do past a texture's edge (the classic UI
  repeats, egui clamps). Ours, not retail's: retail magnifies UI textures with POINT and minifies with LINEAR
  (FUN_10161b70 in 30261204_0, the UI pass's states), so an enlarged sprite there mixes in nothing; both our UIs
  filter linearly (`render::ui`'s sampler, `Modern::texture`'s LINEAR). The border is chosen to add no edge line:
  - beside the cell inside its image: that texel in the edge's colour (bled if transparent): what minification
    mixes in, as retail's does
    (`bake_borders_the_cell_with_its_neighbours`);
  - past the image's edge: the cell's own edge texel, not the image's far side
    (`bake_border_does_not_wrap_past_the_image`). Wrapped, as first written, it drew at 8x (seen 2026-12-15) a
    hairline beside keytops3 516 (the crystal's tip, its image's bottom row, mixed into the empty top edge and cut
    solid; both UIs) and a faint line at keytops3 501's seam (its first frame cell ends at buttonto's right edge;
    clear in the classic UI, barely seen in the modern one);
  - transparent: the colour of the cell's edge texel beside it, alpha 0 (alpha bleeding;
    `bake_bleeds_the_edge_colour_into_a_transparent_border`). The classic UI filters straight colour and alpha, so
    a transparent neighbour's colour shows at an enlarged edge: 501's second frame cell ends beside transparent
    black (buttonto u 40). The modern UI premultiplies and is not affected.
  Only for a cell drawn over its own corners: a tiled piece (a window's background) is drawn from its image with
  wrapping.
- Seen in game, 2026-12-15, with a test mod (mod-dev-utils `/spritetest`) in the classic and the modern UI:
  `hud.sprite_info` gives the map markers' sizes and origins (516 {16, 16, 0, -2}, 525 and 526 {8, 14, 4, -1}, and
  the rest) and nil for a missing sprite or library; the seven markers drawn at 4x and 8x with their origin on a
  point are whole, inside their `sprite_info` bounds, 525 and 526 keeping their shape; a fade and window opacity 0.5
  even in both; the window style's pieces redrawn in a new style after a change (classic); a bind's function reads a
  game sprite. At 8x, after the border's rule past the image's edge and its bleeding (above), 516 shows no hairline
  and 501's seam no line, in both UIs alike.
