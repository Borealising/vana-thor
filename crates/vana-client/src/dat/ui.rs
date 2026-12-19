//! Menu resources: IMG textures (0x20), sprite libraries (0x31) and menu layouts (0x30).
//!
//! The in-game menus and the lobby / title menus are language slots 0 and 1 (FUN_1025cb90(0) in FUN_10010d20,
//! FUN_1025cb90(1) in FUN_10011a00); 78 / 79 are the PS2-era US set.

use super::{chunks, zone::parse_img};
use anyhow::{Result, bail};
use std::collections::HashMap;

/// Language slot 0, ja / en / de / fr: the in-game menus.
pub const MENU: [u32; 4] = [39532, 39542, 55746, 56166];
/// Language slot 1: the lobby and title menus.
pub const LOBBY: [u32; 4] = [39533, 39541, 55745, 56165];
pub const LOBBY_US: u32 = LOBBY[1];

/// The in-game menu file of the file language.
pub fn menu_file() -> u32 {
    super::lang::file(&MENU)
}

/// The lobby menu file of the file language.
pub fn lobby_file() -> u32 {
    super::lang::file(&LOBBY)
}
/// Window frame styles 1..8 (config "window type"): FFXiMain loads file 14 + style (FUN_10159a70).
pub const WINDOW_STYLE_BASE: u32 = 14;
/// Icon images ("menu    magiconw", lobycwin's "menu    ustats"), resident from startup (FUN_10010080 loads 0x9a7f).
pub const ICONS: u32 = 39551;
/// "menu    magico2w" (FUN_10010080, 0x9a88): HD trust and SP2 ability list icons (kind 6 of FUN_10220cf0).
pub const ICONS2: u32 = 39560;
/// "menumap m_x36_00": the map preview's backdrop (FUN_101cc620(0xd0c2), loaded on demand in retail).
pub const MAP_BACKDROP: u32 = 53442;
/// The Maze Tabula windows (prvdungp, prvdunsi), the "prvdunge" library and its "tex4" image (FUN_101c8950 ->
/// FUN_101cc620(0x5c) at UI start).
pub const MAZE_UI: u32 = 92;

/// Files whose images a UI file's sprites also draw from.
pub fn companions(id: u32) -> &'static [u32] {
    const LOBBY_WITH: [[u32; 4]; 4] = [
        [MENU[0], WINDOW_STYLE_BASE, ICONS, ICONS2],
        [MENU[1], WINDOW_STYLE_BASE, ICONS, ICONS2],
        [MENU[2], WINDOW_STYLE_BASE, ICONS, ICONS2],
        [MENU[3], WINDOW_STYLE_BASE, ICONS, ICONS2],
    ];
    if let Some(l) = LOBBY.iter().position(|&f| f == id) {
        &LOBBY_WITH[l]
    } else if MENU.contains(&id) {
        &[WINDOW_STYLE_BASE]
    } else {
        &[]
    }
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn i16_at(b: &[u8], o: usize) -> i16 {
    u16_at(b, o) as i16
}

/// The library a sprite reference names (FUN_1011c840 as layouts load): one starting "menu    frames" or "menu
/// comwin" (_strncmp 0xe) or "menu    key1top" (0xf) is the file language's (FUN_1025cbd0 rows 0, 1, 5), so "menu
/// framesus" in our code finds framesde in German as retail's FUN_1025cbd0(0) callers do; layouts name the PS2 library
/// lobbyps2, renamed lobbywin.
pub fn lang_lib(name: &str) -> Option<&'static str> {
    use super::lang::lib;
    if name.starts_with("menu    frames") {
        Some(lib(0))
    } else if name.starts_with("menu    comwin") {
        Some(lib(1))
    } else if name.starts_with("menu    key1top") {
        Some(lib(5))
    } else if name == "menu    lobbyps2" {
        Some("menu    lobbywin")
    } else {
        None
    }
}

/// The layout the windows retail opens by FUN_1025cbd0(row) use: the raise prompt (row 2, FUN_101d2790), the job
/// list (row 6, FUN_10146a80 / FUN_10146dd0 / FUN_10146e90) and the party languages (row 7, FUN_10206fb0). Our code
/// names the English one; this is the file language's.
pub fn lang_menu(name: &str) -> Option<&'static str> {
    use super::lang::lib;
    if name.starts_with("menu    resyn") {
        Some(lib(2))
    } else if name.starts_with("menu    jobcsel") {
        Some(lib(6))
    } else if name.starts_with("menu    prty5") {
        Some(lib(7))
    } else {
        None
    }
}

/// A cell corner colour as FUN_1011adf0 loads it: RGB + 1 below 255, alpha 1..254 -> min((a + 1) * 1.5, 255).
pub fn cell_color([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let up = |v: u8| if v < 0xff { v + 1 } else { v };
    let a = if a == 0 || a == 0xff { a } else { ((a as f32 + 1.0) * 1.5).min(255.0) as u8 };
    [up(r), up(g), up(b), a]
}

/// 16-byte resource names ("menu    yubi    "): compared case-insensitively, trailing blanks dropped.
pub fn norm_name(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim_end().to_ascii_lowercase()
}

pub struct UiImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One textured quad of a sprite (61 bytes on disk).
#[derive(Clone, Debug)]
pub struct Cell {
    /// Corners TL, TR, BL, BR in sprite space (pixels).
    pub corners: [[i16; 2]; 4],
    pub size: [u16; 2],
    pub uv: [u16; 2],
    /// Bit 0 mirrors U, bit 1 mirrors V.
    pub flip: u8,
    /// RGBA per corner, PS2 scale (0x80 = 1.0).
    pub colors: [[u8; 4]; 4],
    /// PS2 GS alpha blend: enable, A, B, D of (A - B) * As + D with 0 = source, 1 = frame, 2 = zero.
    pub blend: [u8; 4],
    pub texture: String,
}

pub const CELL_SIZE: usize = 61;

#[derive(Clone, Debug, Default)]
pub struct Sprite {
    pub cells: Vec<Cell>,
}

/// How a baked cell meets what is under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellBlend {
    /// Alpha blended (blend off and the opaque blend are baked into the texels with alpha 1).
    Over,
    /// (Cs - 0) As + Cd.
    Add,
    /// (0 - Cs) As + Cd.
    Subtract,
}

/// One cell with its corner colours and blend mode baked into its texels (straight RGBA), so a tint or a fade on top
/// is a plain multiply: the colour clamp (0x80 = 1.0, alpha up to 1.5) and the blend-off cut happen here.
#[derive(Clone, Debug)]
pub struct BakedCell {
    /// Corners TL, TR, BL, BR from the sprite's top-left, in sprite pixels.
    pub corners: [[f32; 2]; 4],
    /// Each corner's place in `rgba` (0..1), the cell's flips applied: one texel in from each side, past the border.
    pub uv: [[f32; 2]; 4],
    pub blend: CellBlend,
    /// `rgba`'s size: the cell's texels and a border of one texel round them (`bake_cell`).
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

impl BakedCell {
    /// A subtractive cell as a black overlay taking away its luminance: the nearest a plain alpha blend gets.
    pub fn darken_rgba(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.rgba.len()];
        for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.rgba.as_chunks::<4>().0) {
            let lum = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
            o[3] = (lum * p[3] as f32 / 255.0).round().min(255.0) as u8;
        }
        out
    }
}

/// A sprite's cells baked for drawing at any size (`Sprite::bake`).
#[derive(Clone, Debug)]
pub struct BakedSprite {
    /// The cells' bounds, in sprite pixels.
    pub size: [f32; 2],
    /// The bounds' top-left from the sprite's origin, the point the game draws it from: FUN_1011ff00 (30261204_0)
    /// puts each corner at origin + corner x scale. `BakedCell::corners` count from the bounds' top-left instead.
    pub origin: [f32; 2],
    pub cells: Vec<BakedCell>,
}

/// A cell's blend as its (enable, A, B, D) picks it (render::ui::Blend; FUN_10120880 in 30261204_0 sets the D3D blend
/// states from them, and blending off when the enable byte is 0 or for (0, 2, 0)).
#[derive(Clone, Copy, PartialEq)]
enum CellMode {
    Alpha,
    Add,
    Subtract,
    Opaque,
    /// Blending off: drawn whole where the alpha test passes.
    Cut,
}

impl Sprite {
    /// Each cell's texels as FFXiMain draws them (its colours as FUN_10121630 in 30261204_0 scales them, 0x80 = 1.0;
    /// its blend), from `images`; None for a sprite with no cells. Texels wrap as the UI sampler's ADDRESSU/V = WRAP.
    pub fn bake(&self, images: &HashMap<String, UiImage>) -> Option<BakedSprite> {
        let xs = self.cells.iter().flat_map(|c| c.corners.iter().map(|p| p[0]));
        let ys = self.cells.iter().flat_map(|c| c.corners.iter().map(|p| p[1]));
        let (x0, x1, y0, y1) = (xs.clone().min()?, xs.max()?, ys.clone().min()?, ys.max()?);
        let cells = self.cells.iter().filter_map(|c| bake_cell(c, images.get(&c.texture)?, [x0, y0])).collect();
        Some(BakedSprite {
            size: [(x1 as i32 - x0 as i32).max(1) as f32, (y1 as i32 - y0 as i32).max(1) as f32],
            origin: [x0 as f32, y0 as f32],
            cells,
        })
    }
}

/// The largest cell side `bake_cell` bakes, in texels.
const CELL_MAX: u32 = 4096;

/// One cell's texels with a border of one texel round them, drawn with the uv one texel in, so what a filtered sample
/// at the cell's edge mixes in is the border, whatever the sampler does past a texture's edge (the classic UI's
/// repeats, egui's clamps; neither is reached).
///
/// Ours, not retail's. Retail magnifies UI textures with POINT and minifies with LINEAR (FUN_10161b70 in 30261204_0,
/// the UI pass's states), so an enlarged sprite there mixes in no neighbour at all. Both our UIs filter linearly
/// either way, so the border is chosen to add no line at the cell's edge rather than to copy retail's texels:
/// - a texel beside the cell inside its image is that texel in the edge's colour (bled if transparent, below): what
///   linear minification mixes in, as retail's does;
/// - past the image's edge it is the cell's own edge texel, not the image's far side. Seen at 8x on 2026-12-15 with
///   the wrapped border: keytops3 516, the home point crystal, is one turned blend-off cell over its whole 32 x 32
///   image (maphp), whose bottom row is the crystal's tip and whose top row is empty, so the tip was mixed into the
///   top edge and the blend-off cut drew it solid, a hairline beside the crystal (both UIs); keytops3 501's first
///   frame cell ends at its image's right edge (buttonto, u 16..63 of 64), so column 0's half-transparent texels
///   made a faint line at the button's seam (clear in the classic UI, barely seen in the modern one);
/// - a transparent border texel takes the colour of the cell's edge texel beside it (alpha bleeding). The classic
///   UI filters straight colour and alpha, so a transparent neighbour's own colour shows through at an enlarged
///   cell's edge (the modern UI premultiplies, so it does not): 501's second frame cell ends beside transparent
///   black texels (buttonto u 40), which would darken the button's right edge there.
///
/// The colour and the alpha test are still per texel here, applied before filtering. The border is for drawing the
/// cell over its own corners; a cell tiled past its texels (a window's background, `UiBatch::push_cell_rect`) must be
/// drawn from its image with wrapping, not from this.
fn bake_cell(c: &Cell, img: &UiImage, origin: [i16; 2]) -> Option<BakedCell> {
    let (w, h) = (c.size[0].max(1) as u32, c.size[1].max(1) as u32);
    // A broken DAT or pack can give any u16 size: such a cell is left out, as one without its image is.
    if w > CELL_MAX || h > CELL_MAX {
        return None;
    }
    let (bw, bh) = (w + 2, h + 2);
    let (iw, ih) = (img.width.max(1), img.height.max(1));
    let mode = match (c.blend[0], c.blend[1], c.blend[2], c.blend[3]) {
        (0, ..) | (_, 0, 2, 0) => CellMode::Cut,
        (_, 0, 2, 1) => CellMode::Add,
        (_, 2, 0, 1) => CellMode::Subtract,
        (_, 0, 2, 2) => CellMode::Opaque,
        _ => CellMode::Alpha,
    };
    let col = c.colors.map(|k| k.map(|v| v as f32 / 128.0));
    let mut rgba = vec![0u8; bw as usize * bh as usize * 4];
    for by in 0..bh {
        for bx in 0..bw {
            // (tx, ty): the texel from the cell's first, -1 and w (h) the border's.
            let (tx, ty) = (bx as i64 - 1, by as i64 - 1);
            // The corner colours land where the corners do: a flipped cell's left texels are on its right. A border
            // texel takes its nearest edge's colour, which the vertex colour is at that edge.
            let fx = (tx.clamp(0, w as i64 - 1) as f32 + 0.5) / w as f32;
            let fy = (ty.clamp(0, h as i64 - 1) as f32 + 0.5) / h as f32;
            let fx = if c.flip & 1 != 0 { 1.0 - fx } else { fx };
            let fy = if c.flip & 2 != 0 { 1.0 - fy } else { fy };
            let k: [f32; 4] = std::array::from_fn(|i| {
                let top = col[0][i] + (col[1][i] - col[0][i]) * fx;
                let bottom = col[2][i] + (col[3][i] - col[2][i]) * fx;
                top + (bottom - top) * fy
            });
            // A border texel past the image's edge is the cell's own edge texel; the cell's texels themselves wrap as
            // the UI sampler's ADDRESSU/V = WRAP does.
            let src = |t: i64, n: u32, at: u16, len: u32| -> u32 {
                let outside = (t < 0 || t >= len as i64) && !(0..n as i64).contains(&(at as i64 + t));
                let t = if outside { t.clamp(0, len as i64 - 1) } else { t };
                (at as i64 + t).rem_euclid(n as i64) as u32
            };
            let (u, v) = (src(tx, iw, c.uv[0], w), src(ty, ih, c.uv[1], h));
            let si = (v as usize * img.width as usize + u as usize) * 4;
            let Some(s) = img.rgba.get(si..si + 4) else { continue };
            let p: [f32; 4] = std::array::from_fn(|i| (s[i] as f32 / 255.0 * k[i]).min(1.0));
            // The alpha test (GREATER 0) cuts what blend off and the opaque blend draw whole.
            let whole = if p[3] > 0.0 { 1.0 } else { 0.0 };
            let p = match mode {
                CellMode::Cut => [p[0], p[1], p[2], whole],
                CellMode::Opaque => [p[0] * p[3], p[1] * p[3], p[2] * p[3], whole],
                _ => p,
            };
            let di = ((by * bw + bx) * 4) as usize;
            for i in 0..4 {
                rgba[di + i] = (p[i] * 255.0).round() as u8;
            }
        }
    }
    // Alpha bleeding: a transparent border texel takes the colour of the cell's texel beside it (see above: 501).
    for by in 0..bh {
        for bx in 0..bw {
            let inside = (1..bw - 1).contains(&bx) && (1..bh - 1).contains(&by);
            let di = ((by * bw + bx) * 4) as usize;
            if inside || rgba[di + 3] != 0 {
                continue;
            }
            let ei = ((by.clamp(1, bh - 2) * bw + bx.clamp(1, bw - 2)) * 4) as usize;
            let edge = [rgba[ei], rgba[ei + 1], rgba[ei + 2]];
            rgba[di..di + 3].copy_from_slice(&edge);
        }
    }
    let (mut u0, mut u1) = (1.0 / bw as f32, (bw - 1) as f32 / bw as f32);
    let (mut v0, mut v1) = (1.0 / bh as f32, (bh - 1) as f32 / bh as f32);
    if c.flip & 1 != 0 {
        std::mem::swap(&mut u0, &mut u1);
    }
    if c.flip & 2 != 0 {
        std::mem::swap(&mut v0, &mut v1);
    }
    Some(BakedCell {
        corners: c.corners.map(|p| [(p[0] as i32 - origin[0] as i32) as f32, (p[1] as i32 - origin[1] as i32) as f32]),
        uv: [[u0, v0], [u1, v0], [u0, v1], [u1, v1]],
        blend: match mode {
            CellMode::Add => CellBlend::Add,
            CellMode::Subtract => CellBlend::Subtract,
            _ => CellBlend::Over,
        },
        size: [bw, bh],
        rgba,
    })
}

#[derive(Clone)]
pub struct SpriteLib {
    pub name: String,
    pub textures: Vec<String>,
    pub sprites: Vec<Sprite>,
}

pub fn parse_sprite_lib(p: &[u8]) -> Result<SpriteLib> {
    if p.len() < 19 {
        bail!("sprite library too short");
    }
    let name = norm_name(&p[0..16]);
    let ntex = p[16] as usize;
    let mut at = 17;
    let mut textures = Vec::with_capacity(ntex);
    for _ in 0..ntex {
        textures.push(norm_name(p.get(at..at + 16).ok_or_else(|| anyhow::anyhow!("{name}: texture list cut"))?));
        at += 16;
    }
    if at + 2 > p.len() {
        bail!("{name}: sprite count cut");
    }
    let nsprites = u16_at(p, at) as usize;
    at += 2;
    let mut sprites = Vec::with_capacity(nsprites);
    for i in 0..nsprites {
        let Some(&ncells) = p.get(at) else { bail!("{name}: sprite {i} of {nsprites} cut") };
        at += 1;
        let mut cells = Vec::with_capacity(ncells as usize);
        for _ in 0..ncells {
            let c = p.get(at..at + CELL_SIZE).ok_or_else(|| anyhow::anyhow!("{name}: cell cut in sprite {i}"))?;
            let corner = |k: usize| [i16_at(c, k * 4), i16_at(c, k * 4 + 2)];
            let color = |k: usize| cell_color([c[0x19 + k * 4], c[0x1A + k * 4], c[0x1B + k * 4], c[0x1C + k * 4]]);
            cells.push(Cell {
                corners: [corner(0), corner(1), corner(2), corner(3)],
                size: [u16_at(c, 0x10), u16_at(c, 0x12)],
                uv: [u16_at(c, 0x14), u16_at(c, 0x16)],
                flip: c[0x18],
                colors: [color(0), color(1), color(2), color(3)],
                blend: [c[0x29], c[0x2A], c[0x2B], c[0x2C]],
                texture: norm_name(&c[0x2D..0x3D]),
            });
            at += CELL_SIZE;
        }
        sprites.push(Sprite { cells });
    }
    Ok(SpriteLib { name, textures, sprites })
}

/// A sprite reference of a menu element: (state kind, sprite index, library).
#[derive(Clone, Debug)]
pub struct SpriteRef {
    pub kind: u16,
    pub index: u16,
    pub lib: String,
}

/// One element of a menu layout: the window (first) or a child (cursor stop).
#[derive(Clone, Debug)]
pub struct MenuElement {
    pub x: i16,
    pub y: i16,
    pub w: u16,
    pub h: u16,
    /// The 32-byte header as stored (fields not decoded yet).
    pub head: [u8; 32],
    /// Child id and its cursor links (children only).
    pub id: u16,
    pub links: [u8; 6],
    pub refs: Vec<SpriteRef>,
    pub strings: [String; 2],
}

#[derive(Clone)]
pub struct Menu {
    pub name: String,
    pub elements: Vec<MenuElement>,
}

impl MenuElement {
    /// The header's offset (+0xe, +0x10): where a child's sprite is drawn from its place, and its mouse box with it.
    pub fn offset(&self) -> (i16, i16) {
        (i16::from_le_bytes([self.head[0xe], self.head[0xf]]), i16::from_le_bytes([self.head[0x10], self.head[0x11]]))
    }
}

impl Menu {
    /// The child under the mouse (the hit test FUN_1011a140, run on the active window every frame by the mouse
    /// routine FUN_101267f0 and again on the button's release, FUN_1015f420). `at` is the window's place, `off` the
    /// children in state 0x10. The first child in file order whose box holds the mouse wins; the box is the child's
    /// place moved by its header offset, both ends included (`jg` / `jl` around each bound). Every child is the same
    /// kind of part (type 1), so a caption or an arrow sprite that no cursor link reaches takes the mouse like a row
    /// does. The window frame is not asked: only the hover while the button is held (FUN_1015f360) wants the mouse
    /// inside it (FUN_1011a0a0).
    pub fn hit(&self, at: (f32, f32), p: (f32, f32), off: &[u16]) -> Option<u16> {
        self.elements
            .iter()
            .skip(1)
            .filter(|e| !off.contains(&e.id))
            .find(|e| {
                let (ox, oy) = e.offset();
                let (x, y) = (at.0 + (e.x + ox) as f32, at.1 + (e.y + oy) as f32);
                p.0 >= x && p.0 <= x + e.w as f32 && p.1 >= y && p.1 <= y + e.h as f32
            })
            .map(|e| e.id)
            .filter(|&id| id > 0)
    }
}

/// Window header keeps its counts at 0x14..0x16, child headers at 0x1B..0x1E (FUN_10118090 / FUN_10118390).
fn parse_element(p: &[u8], at: usize, child: bool) -> Result<(MenuElement, usize)> {
    let e = p.get(at..at + 32).ok_or_else(|| anyhow::anyhow!("element header cut"))?;
    let size = u16_at(e, 0) as usize;
    let (n, l1, l2) = if child { (e[0x1B], e[0x1D], e[0x1E]) } else { (e[0x14], e[0x15], e[0x16]) };
    let mut o = at + 32;
    let mut refs = Vec::new();
    for _ in 0..n {
        let r = p.get(o..o + 20).ok_or_else(|| anyhow::anyhow!("sprite ref cut"))?;
        refs.push(SpriteRef { kind: u16_at(r, 0), index: u16_at(r, 2), lib: norm_name(&r[4..20]) });
        o += 20;
    }
    let s1 = norm_name(p.get(o..o + l1 as usize).unwrap_or(&[]));
    o += l1 as usize + 1;
    let s2 = norm_name(p.get(o..o + l2 as usize).unwrap_or(&[]));
    let mut links = [0u8; 6];
    if child {
        links.copy_from_slice(&e[0x15..0x1B]);
    }
    let el = MenuElement {
        x: i16_at(e, 2),
        y: i16_at(e, 4),
        w: u16_at(e, 10),
        h: u16_at(e, 12),
        head: e.try_into().unwrap(),
        id: if child { u16_at(e, 0x12) } else { 0 },
        links,
        refs,
        strings: [s1, s2],
    };
    if size < 32 {
        bail!("element size {size}");
    }
    Ok((el, at + size))
}

pub fn parse_menu(p: &[u8]) -> Result<Menu> {
    if p.len() < 32 {
        bail!("menu too short");
    }
    let name = norm_name(&p[0..16]);
    let children = p[0x11] as usize;
    let (win, mut at) = parse_element(p, 0x20, false)?;
    let mut elements = vec![win];
    for _ in 0..children {
        let (el, next) = parse_element(p, at, true)?;
        elements.push(el);
        at = next;
    }
    Ok(Menu { name, elements })
}

/// Everything UI-related in one DAT.
#[derive(Default)]
pub struct UiFile {
    pub images: HashMap<String, UiImage>,
    pub libs: Vec<SpriteLib>,
    pub menus: Vec<Menu>,
    pub warnings: Vec<String>,
}

impl UiFile {
    pub fn parse(file: &[u8]) -> Result<Self> {
        let mut out = UiFile::default();
        for c in chunks(file)? {
            match c.kind {
                0x20 => match parse_img(c.data) {
                    Ok(t) => {
                        let key = norm_name(&c.data[1..17]);
                        out.images.insert(key, UiImage { width: t.width, height: t.height, rgba: t.into_rgba() });
                    }
                    Err(e) => out.warnings.push(format!("{}: {e}", c.name())),
                },
                0x31 => match parse_sprite_lib(c.data) {
                    Ok(l) => out.libs.push(l),
                    Err(e) => out.warnings.push(format!("{}: {e}", c.name())),
                },
                0x30 => match parse_menu(c.data) {
                    Ok(m) => out.menus.push(m),
                    Err(e) => out.warnings.push(format!("{}: {e}", c.name())),
                },
                _ => {}
            }
        }
        Ok(out)
    }

    /// Texture names are global in the client: take another file's images where ours have none.
    pub fn absorb_images(&mut self, other: UiFile) {
        self.absorb(other, false);
    }

    /// Sprite libraries (and menus) are looked up by name across loaded files as well (FUN_1011cd60).
    pub fn absorb(&mut self, other: UiFile, libs: bool) {
        for (k, v) in other.images {
            self.images.entry(k).or_insert(v);
        }
        if libs {
            for l in other.libs {
                if self.lib(&l.name).is_none() {
                    self.libs.push(l);
                }
            }
            for m in other.menus {
                if self.menu(&m.name).is_none() {
                    self.menus.push(m);
                }
            }
        }
    }

    /// A sprite library by name; a name padded to 16 bytes ("menu    frames  ") finds the trimmed one as norm_name
    /// keeps it, as `menu` does.
    pub fn lib(&self, name: &str) -> Option<&SpriteLib> {
        let name = name.trim_end().to_ascii_lowercase();
        let name = lang_lib(&name).unwrap_or(&name);
        self.libs.iter().find(|l| l.name == name)
    }

    /// A layout by name; a name padded to 16 bytes ("menu    mogdoor ") finds the trimmed one as norm_name keeps it.
    pub fn menu(&self, name: &str) -> Option<&Menu> {
        let name = name.trim_end().to_ascii_lowercase();
        let name = lang_menu(&name).unwrap_or(&name);
        self.menus.iter().find(|m| m.name == name)
    }

    /// A sprite as straight RGBA over its cells' bounds (each cell's texture area stretched to its corners, its first
    /// corner colour applied, 0x80 = 1.0).
    pub fn sprite_rgba(&self, lib: &str, index: usize) -> Option<(u32, u32, Vec<u8>)> {
        let s = self.lib(lib)?.sprites.get(index)?;
        let xs = s.cells.iter().flat_map(|c| c.corners.iter().map(|p| p[0] as i32));
        let ys = s.cells.iter().flat_map(|c| c.corners.iter().map(|p| p[1] as i32));
        let (x0, x1, y0, y1) = (xs.clone().min()?, xs.max()?, ys.clone().min()?, ys.max()?);
        let (w, h) = ((x1 - x0).max(1) as usize, (y1 - y0).max(1) as usize);
        let mut out = vec![0u8; w * h * 4];
        for c in &s.cells {
            let Some(img) = self.images.get(&c.texture) else { continue };
            let (l, t) = (c.corners[0][0] as i32 - x0, c.corners[0][1] as i32 - y0);
            let (cw, ch) =
                ((c.corners[3][0] - c.corners[0][0]).max(1) as i32, (c.corners[3][1] - c.corners[0][1]).max(1) as i32);
            let k = c.colors[0].map(|v| v as f32 / 128.0);
            for py in 0..ch {
                for px in 0..cw {
                    let (mut u, mut v) = (px * c.size[0] as i32 / cw, py * c.size[1] as i32 / ch);
                    if c.flip & 1 != 0 {
                        u = c.size[0] as i32 - 1 - u;
                    }
                    if c.flip & 2 != 0 {
                        v = c.size[1] as i32 - 1 - v;
                    }
                    let (u, v) = (c.uv[0] as i32 + u, c.uv[1] as i32 + v);
                    let (ox, oy) = (l + px, t + py);
                    if u < 0
                        || v < 0
                        || u >= img.width as i32
                        || v >= img.height as i32
                        || ox < 0
                        || oy < 0
                        || ox >= w as i32
                        || oy >= h as i32
                    {
                        continue;
                    }
                    let si = (v as usize * img.width as usize + u as usize) * 4;
                    let src: [f32; 4] = std::array::from_fn(|i| (img.rgba[si + i] as f32 * k[i]).min(255.0));
                    let di = (oy as usize * w + ox as usize) * 4;
                    // Over what is there.
                    let a = src[3] / 255.0;
                    for i in 0..3 {
                        out[di + i] = (src[i] * a + out[di + i] as f32 * (1.0 - a)) as u8;
                    }
                    out[di + 3] = (src[3] + out[di + 3] as f32 * (1.0 - a)).min(255.0) as u8;
                }
            }
        }
        Some((w as u32, h as u32, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_colour_as_ffximain_loads_it() {
        assert_eq!(cell_color([0x7f, 0x40, 0, 0x7f]), [0x80, 0x41, 1, 192]);
        assert_eq!(cell_color([0xff, 0xfe, 0x7f, 0x20]), [0xff, 0xff, 0x80, 49]);
        assert_eq!([0, 8, 0x40, 0x70, 0xa9, 0xff].map(|a| cell_color([0, 0, 0, a])[3]), [0, 13, 97, 169, 255, 255]);
    }

    fn child(id: u16, x: i16, y: i16, w: u16, h: u16, off: (i16, i16)) -> MenuElement {
        let mut head = [0u8; 32];
        head[0xe..0x10].copy_from_slice(&off.0.to_le_bytes());
        head[0x10..0x12].copy_from_slice(&off.1.to_le_bytes());
        MenuElement { x, y, w, h, head, id, links: [0xff; 6], refs: Vec::new(), strings: Default::default() }
    }

    /// FUN_1011a140 on a window at (100, 50): boxes at place + header offset with both ends in, the first child in
    /// file order, the children in state 0x10 passed over; the frame plays no part.
    #[test]
    fn hit_boxes() {
        let m = Menu {
            name: "menu    test".into(),
            elements: vec![
                child(0, 100, 50, 112, 58, (0, 0)),
                child(1, 16, 6, 88, 16, (0, 0)),
                child(2, 16, 22, 88, 16, (0, 0)),
                child(3, -16, 7, 15, 9, (0, 0)),
                child(4, 0, 0, 73, 9, (19, -3)),
            ],
        };
        let at = (100.0, 50.0);
        assert_eq!(m.hit(at, (116.0, 56.0), &[]), Some(1));
        assert_eq!(m.hit(at, (204.0, 72.0), &[]), Some(1));
        assert_eq!(m.hit(at, (204.0, 73.0), &[]), Some(2));
        assert_eq!(m.hit(at, (205.0, 73.0), &[]), None);
        // An arrow left of the frame and a caption across its top edge are hit where they are drawn.
        assert_eq!(m.hit(at, (90.0, 60.0), &[]), Some(3));
        assert_eq!(m.hit(at, (119.0, 47.0), &[]), Some(4));
        assert_eq!(m.hit(at, (105.0, 52.0), &[]), None);
        assert_eq!(m.hit(at, (119.0, 47.0), &[4]), None);
        assert_eq!(m.hit(at, (130.0, 56.0), &[4]), Some(1));
        assert_eq!(m.elements[4].offset(), (19, -3));
    }

    fn cell(blend: [u8; 4], colors: [[u8; 4]; 4], flip: u8) -> Cell {
        Cell {
            corners: [[0, 0], [2, 0], [0, 1], [2, 1]],
            size: [2, 1],
            uv: [0, 0],
            flip,
            colors,
            blend,
            texture: "t".into(),
        }
    }

    fn bake(c: Cell, texels: &[u8]) -> BakedCell {
        let img = UiImage { width: (texels.len() / 4) as u32, height: 1, rgba: texels.to_vec() };
        let images = HashMap::from([("t".to_string(), img)]);
        Sprite { cells: vec![c] }.bake(&images).unwrap().cells.remove(0)
    }

    /// The cell's own texels of `rgba` (a baked cell's, or its darkened copy), without the border.
    fn inner(c: &BakedCell, rgba: &[u8]) -> Vec<u8> {
        let [bw, bh] = c.size.map(|v| v as usize);
        (1..bh - 1).flat_map(|y| rgba[(y * bw + 1) * 4..(y * bw + bw - 1) * 4].to_vec()).collect()
    }

    const WHITE: [[u8; 4]; 4] = [[0x80, 0x80, 0x80, 0x80]; 4];
    /// Alpha 1.5, a cell's full alpha as `cell_color` loads it.
    const FULL: [[u8; 4]; 4] = [[0x80, 0x80, 0x80, 192]; 4];

    /// The colour multiply and its clamp go into the texels: a half-alpha texel under alpha 1.5 is 0.75, a whole one
    /// stays 1; the blend comes out as the cell's.
    #[test]
    fn bake_clamps_the_cell_colour() {
        let c = bake(cell([1, 0, 1, 0], FULL, 0), &[200, 100, 50, 128, 10, 20, 30, 255]);
        assert_eq!(inner(&c, &c.rgba), [200, 100, 50, 192, 10, 20, 30, 255]);
        assert_eq!(c.blend, CellBlend::Over);
        assert_eq!(bake(cell([1, 0, 2, 1], WHITE, 0), &[0; 8]).blend, CellBlend::Add);
        assert_eq!(bake(cell([1, 2, 0, 1], WHITE, 0), &[0; 8]).blend, CellBlend::Subtract);
    }

    /// A cell of a broken DAT's size is left out, not baked (its buffer's size would wrap), and corners far apart
    /// do not overflow.
    #[test]
    fn bake_leaves_out_a_huge_cell() {
        let mut huge = cell([1, 0, 1, 0], WHITE, 0);
        huge.size = [u16::MAX, u16::MAX];
        huge.corners = [[i16::MIN, i16::MIN], [i16::MAX, i16::MIN], [i16::MIN, i16::MAX], [i16::MAX, i16::MAX]];
        let img = UiImage { width: 2, height: 1, rgba: vec![255; 8] };
        let images = HashMap::from([("t".to_string(), img)]);
        let s = Sprite { cells: vec![huge, cell([1, 0, 1, 0], WHITE, 0)] }.bake(&images).unwrap();
        assert_eq!((s.cells.len(), s.size), (1, [65535.0, 65535.0]));
    }

    /// Blend off (byte 0 clear) draws whole where the alpha test passes; the opaque blend draws Cs As whole.
    #[test]
    fn bake_cuts_blend_off_and_opaque() {
        let texels = [200, 100, 50, 128, 10, 20, 30, 0];
        let off = bake(cell([0, 0, 2, 1], WHITE, 0), &texels);
        assert_eq!((off.blend, inner(&off, &off.rgba)), (CellBlend::Over, vec![200, 100, 50, 255, 10, 20, 30, 0]));
        let opaque = bake(cell([1, 0, 2, 2], WHITE, 0), &texels);
        assert_eq!(inner(&opaque, &opaque.rgba), [100, 50, 25, 255, 0, 0, 0, 0]);
    }

    /// A flipped cell's corners sample the far texels, and its corner colours land where the corners are drawn.
    #[test]
    fn bake_flips_uv_and_colours() {
        let left_red = [[0x80, 0, 0, 0x80], [0, 0, 0x80, 0x80], [0x80, 0, 0, 0x80], [0, 0, 0x80, 0x80]];
        let c = bake(cell([1, 0, 1, 0], left_red, 1), &[255; 8]);
        // One texel in from each side of the 4 x 3 bordered texture, then flipped.
        let (t, b) = (1.0 / 3.0, 2.0 / 3.0);
        assert_eq!(c.uv, [[0.75, t], [0.25, t], [0.75, b], [0.25, b]]);
        // Texel 0 is drawn at the right corner (blue), texel 1 at the left (red).
        let px = inner(&c, &c.rgba);
        assert!(px[2] > px[0] && px[4] > px[6], "{px:?}");
    }

    /// Texels past the image wrap (ADDRESSU WRAP); turned corners are placed from the cells' top-left.
    #[test]
    fn bake_wraps_and_places_turned_cells() {
        let mut c = cell([1, 0, 1, 0], WHITE, 0);
        c.uv = [1, 0];
        let w = bake(c.clone(), &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(inner(&w, &w.rgba), [5, 6, 7, 8, 1, 2, 3, 4]);
        c.corners = [[0, 5], [9, -2], [7, 14], [16, 7]];
        let img = UiImage { width: 2, height: 1, rgba: vec![255; 8] };
        let s = Sprite { cells: vec![c] }.bake(&HashMap::from([("t".to_string(), img)])).unwrap();
        assert_eq!(s.size, [16.0, 16.0]);
        assert_eq!(s.origin, [0.0, -2.0]);
        assert_eq!(s.cells[0].corners, [[0.0, 7.0], [9.0, 0.0], [7.0, 16.0], [16.0, 9.0]]);
    }

    /// The border is the texels beside the cell in its image, in its nearest edge's colour; past the image's edge it is
    /// the cell's own edge texel, not the image's far side.
    #[test]
    fn bake_borders_the_cell_with_its_neighbours() {
        let mut c =
            cell([1, 0, 1, 0], [[0x80, 0, 0, 0x80], [0, 0, 0x80, 0x80], [0x80, 0, 0, 0x80], [0, 0, 0x80, 0x80]], 0);
        c.uv = [1, 0];
        // Four white texels, told apart by alpha: 10, 20, 30, 40. The cell is texels 1 and 2.
        let px: Vec<u8> = [10, 20, 30, 40].iter().flat_map(|&a| [255, 255, 255, a]).collect();
        let b = bake(c.clone(), &px);
        assert_eq!(b.size, [4, 3]);
        let row =
            |y: usize| -> Vec<[u8; 4]> { (0..4).map(|x| b.rgba[(y * 4 + x) * 4..][..4].try_into().unwrap()).collect() };
        // Left border: texel 0, red as the left edge; the cell's texels; right border: texel 3, blue as the right edge.
        let mid = row(1);
        assert_eq!(mid.iter().map(|p| p[3]).collect::<Vec<_>>(), [10, 20, 30, 40]);
        assert!(mid[0][0] > mid[0][2] && mid[3][2] > mid[3][0], "{mid:?}");
        // The image is one row high, so the rows above and below are past its edge: the cell's own rows.
        assert_eq!(row(0), mid);
        assert_eq!(row(2), mid);
        // At the image's left edge the left border is the cell's own first texel (10), not the image's last (40).
        c.uv = [0, 0];
        let e = bake(c, &px);
        assert_eq!(e.rgba[4 * 4 + 3], 10);
    }

    /// keytops3 516's case: a blend-off cell over its whole image, empty in its top row and solid in its bottom one.
    /// The border above the cell is its own empty top row, so nothing of the bottom is mixed into the top edge.
    #[test]
    fn bake_border_does_not_wrap_past_the_image() {
        let mut c = cell([0, 0, 2, 1], WHITE, 0);
        (c.size, c.corners) = ([1, 2], [[0, 0], [1, 0], [0, 2], [1, 2]]);
        let img = UiImage { width: 1, height: 2, rgba: vec![0, 0, 0, 0, 90, 120, 200, 255] };
        let b = Sprite { cells: vec![c] }.bake(&HashMap::from([("t".to_string(), img)])).unwrap().cells.remove(0);
        assert_eq!(b.size, [3, 4]);
        let a = |x: usize, y: usize| b.rgba[(y * 3 + x) * 4 + 3];
        assert_eq!((a(1, 0), a(1, 1), a(1, 2), a(1, 3)), (0, 0, 255, 255));
    }

    /// A transparent border texel takes the colour of the cell's texel beside it (keytops3 501's right edge, beside
    /// transparent black): its alpha stays 0, so the classic UI's straight filtering mixes in no other colour.
    #[test]
    fn bake_bleeds_the_edge_colour_into_a_transparent_border() {
        let mut c = cell([1, 0, 1, 0], WHITE, 0);
        c.uv = [1, 0];
        // Texel 0 transparent blue, 1 and 2 opaque red (the cell), 3 transparent green.
        let px = [0, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 255, 0, 255, 0, 0];
        let b = bake(c, &px);
        let at = |x: usize| b.rgba[(4 + x) * 4..][..4].to_vec();
        assert_eq!((at(0), at(3)), (vec![255, 0, 0, 0], vec![255, 0, 0, 0]));
        assert_eq!(at(1), [255, 0, 0, 255]);
    }

    /// A subtracted cell's stand-in is black, as opaque as the cell is bright.
    #[test]
    fn darken_is_black_by_luminance() {
        let c = bake(cell([1, 2, 0, 1], WHITE, 0), &[255, 255, 255, 255, 255, 0, 0, 128]);
        assert_eq!(inner(&c, &c.darken_rgba()), [0, 0, 0, 255, 0, 0, 0, 38]);
    }

    /// keytops3 516, the map's home point marker: one turned cell, drawn whole (not a strip), and its bounds from its
    /// origin; 525 (the up arrow) is not square. Needs the installed game; skipped without it.
    #[test]
    fn home_point_marker_bakes_whole() {
        let Ok(index) = crate::dat::DatIndex::open(&crate::config::Config::load().ffxi_dir()) else { return };
        let Ok(file) = index.read(LOBBY_US) else { return };
        let mut ui = UiFile::parse(&file).unwrap();
        for &c in companions(LOBBY_US) {
            ui.absorb(UiFile::parse(&index.read(c).unwrap()).unwrap(), true);
        }
        let lib = ui.lib("menu    keytops3").unwrap();
        let s = lib.sprites[516].bake(&ui.images).unwrap();
        assert_eq!((s.size, s.origin), ([16.0, 16.0], [0.0, -2.0]));
        assert_eq!(s.cells.len(), 1);
        // The map's up arrow: two turned cells over one 8 x 14 rectangle, 4 right of the origin and 1 above it.
        let up = lib.sprites[525].bake(&ui.images).unwrap();
        assert_eq!((up.size, up.origin, up.cells.len()), ([8.0, 14.0], [4.0, -1.0], 2));
        let c = &s.cells[0];
        let px = inner(c, &c.rgba);
        let shown = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        assert!(shown * 4 > px.len() / 4, "{shown} of {:?}", c.size);
        // Its image's bottom row is the crystal's tip and its top row is empty: the border above the top edge is the
        // top row, not the tip (the hairline beside it at 8x when it wrapped).
        let top = &c.rgba[..c.size[0] as usize * 4];
        assert!(top.as_chunks::<4>().0.iter().all(|p| p[3] == 0), "{top:?}");
    }

    /// A library is found by its name as the files pad it (16 bytes) and in any case, and through lang_lib's
    /// renames either way.
    #[test]
    fn lib_name_padded_to_16_bytes_is_found() {
        let lib = |name: &str| SpriteLib { name: name.into(), textures: Vec::new(), sprites: Vec::new() };
        let ui = UiFile { libs: vec![lib("menu    yubi"), lib("menu    framesus")], ..Default::default() };
        assert!(ui.lib("menu    yubi").is_some());
        assert!(ui.lib("menu    yubi    ").is_some());
        assert!(ui.lib("MENU    Yubi    ").is_some());
        assert_eq!(ui.lib("menu    frames  ").map(|l| l.name.as_str()), Some("menu    framesus"));
        assert!(ui.lib("menu    yub").is_none());
    }

    /// Needs the installed game; skipped without it.
    #[test]
    fn lobby_layout_matches_ffximain_tables() {
        let Ok(index) = crate::dat::DatIndex::open(&crate::config::Config::load().ffxi_dir()) else { return };
        let Ok(file) = index.read(LOBBY_US) else { return };
        let ui = UiFile::parse(&file).unwrap();
        assert!(ui.warnings.is_empty(), "{:?}", ui.warnings);
        let lib = ui.lib("menu    lobbywin").unwrap();
        assert_eq!(lib.sprites.len(), 236);
        // Expansion logo table 0x1037bf00 points at single ex*us cells in the right column.
        for i in [0x8d, 0x9d, 0x9f, 0xac, 0xad, 0xae, 0xaf, 0xb1, 0xb2, 0xb3, 0xb4] {
            let c = &lib.sprites[i].cells;
            assert_eq!(c.len(), 1);
            assert!(c[0].texture.starts_with("menu    ex"), "{i}: {}", c[0].texture);
            assert_eq!(c[0].corners[0][0], 768);
        }
        // Title buttons: loby2win child refs are the 1-based ids of 0x1037beec minus one.
        let m = ui.menu("menu    loby2win").unwrap();
        let refs: Vec<u16> = m.elements[1..].iter().map(|e| e.refs[0].index).collect();
        assert_eq!(refs, [126, 128, 130, 132, 183]);
    }
}
