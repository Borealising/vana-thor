//! The modern UI's art and style (docs/modern-ui.md): themes (assets/modern/themes and the themes folder on disk:
//! palette, fonts, sizes, chrome styles, sprite overrides), the production pack v2 (assets/modern: manifest.json with
//! logical sizes and nine-slice insets, 2x atlases), the window frames built from it, and the bundled OFL fonts.

use egui::{
    Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, Rect, TextureHandle, TextureId,
    TextureOptions, Vec2, pos2, vec2,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

const MANIFEST: &str = include_str!("../../../assets/modern/manifest.json");
const ATLASES: [(&str, &[u8]); 13] = [
    ("atlases/frames_0@2x.png", include_bytes!("../../../assets/modern/atlases/frames_0@2x.png")),
    ("atlases/controls_0@2x.png", include_bytes!("../../../assets/modern/atlases/controls_0@2x.png")),
    ("atlases/gauges_0@2x.png", include_bytes!("../../../assets/modern/atlases/gauges_0@2x.png")),
    ("atlases/icons_0@2x.png", include_bytes!("../../../assets/modern/atlases/icons_0@2x.png")),
    ("atlases/indicators_0@2x.png", include_bytes!("../../../assets/modern/atlases/indicators_0@2x.png")),
    ("atlases/jobs_0@2x.png", include_bytes!("../../../assets/modern/atlases/jobs_0@2x.png")),
    ("atlases/status_0@2x.png", include_bytes!("../../../assets/modern/atlases/status_0@2x.png")),
    ("atlases/weather_0@2x.png", include_bytes!("../../../assets/modern/atlases/weather_0@2x.png")),
    ("atlases/markers_0@2x.png", include_bytes!("../../../assets/modern/atlases/markers_0@2x.png")),
    ("atlases/actions_0@2x.png", include_bytes!("../../../assets/modern/atlases/actions_0@2x.png")),
    ("atlases/actions_1@2x.png", include_bytes!("../../../assets/modern/atlases/actions_1@2x.png")),
    ("atlases/actions_2@2x.png", include_bytes!("../../../assets/modern/atlases/actions_2@2x.png")),
    ("atlases/actions_3@2x.png", include_bytes!("../../../assets/modern/atlases/actions_3@2x.png")),
];
const FONTS: [(&str, &[u8]); 6] = [
    ("FiraSans-Regular", include_bytes!("../../../assets/fonts/FiraSans-Regular.ttf")),
    ("FiraSans-SemiBold", include_bytes!("../../../assets/fonts/FiraSans-SemiBold.ttf")),
    ("Inter-SemiBold", include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf")),
    ("Inter-BoldItalic", include_bytes!("../../../assets/fonts/Inter-BoldItalic.ttf")),
    ("JetBrainsMono-Regular", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf")),
    // Noto Sans CJK JP cut to the JIS non-kanji symbols Fira lacks (8 KB).
    ("NotoSansCJKjp-Symbols", include_bytes!("../../../assets/fonts/NotoSansCJKjp-Symbols.otf")),
];
/// The window frames (80 x 80 logical, 24 insets, NINE_SLICE.md); their border is cut out with the border-only
/// frame's alpha, which every variant shares.
const FRAMES: [&str; 5] = ["window_normal", "window_focused", "window_inactive", "window_alert", "window_tooltip"];
const FRAME_MASK: &str = "frames/window_normal_border";

/// Emphasis beside egui's Proportional (Fira Sans) and Monospace (JetBrains Mono): titles and names; the bars' labels.
pub const STRONG: &str = "strong";
pub const LABEL: &str = "label";
/// Party-list names out of the zone: their face, kept whatever the interface's is.
pub const NAME: &str = "name";
/// The bundled face behind every family for the game's symbols the others lack (♪ ▲ ▼ ▶ ★ ※ ...).
pub const SYMBOLS: &str = "NotoSansCJKjp-Symbols";

/// The built-in themes (assets/modern/themes); every other theme starts from Bronze.
const BUILTIN: [(&str, &str); 10] = [
    ("Bronze", include_str!("../../../assets/modern/themes/bronze.toml")),
    ("Neon", include_str!("../../../assets/modern/themes/neon.toml")),
    ("Retro 1 Blue", include_str!("../../../assets/modern/themes/retro1.toml")),
    ("Retro 2 Steel", include_str!("../../../assets/modern/themes/retro2.toml")),
    ("Retro 3 Dusk", include_str!("../../../assets/modern/themes/retro3.toml")),
    ("Retro 4 Slate", include_str!("../../../assets/modern/themes/retro4.toml")),
    ("Retro 5 Smoke", include_str!("../../../assets/modern/themes/retro5.toml")),
    ("Retro 6 Navy", include_str!("../../../assets/modern/themes/retro6.toml")),
    ("Retro 7 Sand", include_str!("../../../assets/modern/themes/retro7.toml")),
    ("Retro 8 Teal", include_str!("../../../assets/modern/themes/retro8.toml")),
];
const ROOT: &str = "Bronze";

/// A theme file as written: only what it changes from its base.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct ThemeFile {
    base: Option<String>,
    palette: HashMap<String, String>,
    fonts: HashMap<String, String>,
    sizes: HashMap<String, f32>,
    style: StyleFile,
    sprites: HashMap<String, String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct StyleFile {
    frame: Option<String>,
    rows: Option<String>,
    controls: Option<String>,
    gauges: Option<String>,
    radius: Option<f32>,
    glow: Option<f32>,
    border: Option<f32>,
    anim: Option<f32>,
    window: Option<i64>,
}

impl ThemeFile {
    /// The file `name` with what it gets wrong left out, each with a warning: its base's value stands instead.
    fn checked(mut self, name: &str, problems: &mut Vec<String>) -> ThemeFile {
        let out = std::cell::RefCell::new(Vec::new());
        let warn = |what: &str, v: &dyn std::fmt::Debug, want: &str| {
            log::warn!("theme {name}: {what} = {v:?}: {want}");
            out.borrow_mut().push(format!("{name}: {what} = {v:?}: {want}"));
        };
        self.palette.retain(|k, v| {
            let ok = hex(v).is_some();
            if !ok {
                warn(k, v, "not #rrggbb or #rrggbbaa");
            }
            ok
        });
        self.sizes.retain(|k, v| {
            let ok = (6.0..=64.0).contains(v);
            if !ok {
                warn(k, v, "not 6 .. 64");
            }
            ok
        });
        let st = &mut self.style;
        let keep = |key: &str, v: &mut Option<String>, ok: &dyn Fn(&str) -> bool, want: &str| {
            if v.as_deref().is_some_and(|x| !ok(x)) {
                warn(key, v, want);
                *v = None;
            }
        };
        keep("style.frame", &mut st.frame, &|x| super::borders::Style::from_name(x).is_some(), "not a frame style");
        keep("style.rows", &mut st.rows, &|x| super::rows::Style::from_name(x).is_some(), "not a row style");
        keep(
            "style.controls",
            &mut st.controls,
            &|x| matches!(x, "pack" | "neon" | "retail"),
            "not pack, neon or retail",
        );
        // Bars have no game-drawn style.
        keep("style.gauges", &mut st.gauges, &|x| matches!(x, "pack" | "neon"), "not pack or neon");
        if st.window.is_some_and(|w| !(1..=8).contains(&w)) {
            warn("style.window", &st.window, "not 1 .. 8");
            st.window = None;
        }
        problems.extend(out.into_inner());
        self
    }

    /// `self` over `base`. Paths (fonts, sprites) are already resolved against the folder of the theme that named them.
    fn over(self, base: ThemeFile) -> ThemeFile {
        let mut out = base;
        out.palette.extend(self.palette);
        out.fonts.extend(self.fonts);
        out.sizes.extend(self.sizes);
        out.sprites.extend(self.sprites);
        let (s, o) = (self.style, &mut out.style);
        o.frame = s.frame.or(o.frame.take());
        o.rows = s.rows.or(o.rows.take());
        o.controls = s.controls.or(o.controls.take());
        o.gauges = s.gauges.or(o.gauges.take());
        o.radius = s.radius.or(o.radius);
        o.glow = s.glow.or(o.glow);
        o.border = s.border.or(o.border);
        o.anim = s.anim.or(o.anim);
        o.window = s.window.or(o.window);
        out
    }
}

/// Drawn from the pack's art, or procedurally in the neon style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chrome {
    #[default]
    Pack,
    Neon,
    /// The game's window art (retail.rs).
    Retail,
}

/// How a theme draws its chrome: frames, rows, controls and bars, the drawn styles' corner radius, glow (0 .. 2),
/// border width and animation speed (0 off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub frame: super::borders::Style,
    pub rows: super::rows::Style,
    pub controls: Chrome,
    pub gauges: Chrome,
    pub radius: f32,
    pub glow: f32,
    pub border: f32,
    pub anim: f32,
    /// The game's window style the `retail` chrome draws (0 .. 7: the Config's 1 .. 8).
    pub window: usize,
}

pub struct Theme {
    pub name: String,
    colors: HashMap<String, Color32>,
    /// Colours mods set (ui.skin.colour).
    skin: std::cell::RefCell<HashMap<String, Color32>>,
    /// Point sizes: body text, titles, small print.
    pub ui: f32,
    pub title: f32,
    pub small: f32,
    pub look: Look,
    /// Faces by role (body, title, label, name, mono): a bundled face's name or a font file's path.
    pub fonts: HashMap<String, String>,
    /// Pack sprites the theme replaces, by id, with their PNGs.
    pub sprites: Vec<(String, PathBuf)>,
    /// The theme files read (a disk theme and its bases) and their times then: an edit applies live.
    files: Vec<(PathBuf, Option<SystemTime>)>,
    /// What was wrong in them (left out, the base's value standing), for the player: Modern shows it in the chat log.
    pub problems: Vec<String>,
}

/// What reading a theme touched: its files (watched for edits) and what was wrong in them.
#[derive(Default)]
struct Read {
    files: Vec<(PathBuf, Option<SystemTime>)>,
    problems: Vec<String>,
    /// The themes read so far, the one asked for first (a base that comes back is a cycle).
    chain: Vec<String>,
}

/// "#rrggbb" or "#rrggbbaa".
fn hex(s: &str) -> Option<Color32> {
    let s = s.strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(v(0)?, v(2)?, v(4)?, v(6)?)),
        _ => None,
    }
}

/// Where themes on disk live: a folder per theme holding theme.toml (and its fonts and PNGs), or a lone NAME.toml.
pub fn themes_dir() -> PathBuf {
    match std::env::var_os("VANA_THEMES_DIR") {
        Some(d) => PathBuf::from(d),
        None => crate::config::data_dir().join("themes"),
    }
}

/// A disk theme's file in `d` by name, in any case.
fn disk_file(d: &Path, name: &str) -> Option<PathBuf> {
    let name = names_in(d).into_iter().find(|n| n.eq_ignore_ascii_case(name))?;
    [d.join(&name).join("theme.toml"), d.join(format!("{name}.toml"))].into_iter().find(|p| p.is_file())
}

/// Every theme's name: the built-in ones, then those on disk by name.
pub fn names() -> Vec<String> {
    names_in(&themes_dir())
}

/// `names` with the disk themes in `d`.
fn names_in(d: &Path) -> Vec<String> {
    // Each with whether it is a folder.
    let mut disk: Vec<(String, bool)> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let (name, folder) = if p.is_dir() && p.join("theme.toml").is_file() {
                (p.file_name()?.to_str()?.to_string(), true)
            } else if p.extension().is_some_and(|x| x == "toml") {
                (p.file_stem()?.to_str()?.to_string(), false)
            } else {
                return None;
            };
            (!BUILTIN.iter().any(|(b, _)| b.eq_ignore_ascii_case(&name))).then_some((name, folder))
        })
        .collect();
    disk.sort_by_key(|(n, folder)| (n.to_lowercase(), !folder));
    // A folder and a NAME.toml by one name (in any case) are one theme: the folder's, by its spelling (disk_file then
    // finds its theme.toml first).
    disk.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    BUILTIN.iter().map(|(n, _)| n.to_string()).chain(disk.into_iter().map(|(n, _)| n)).collect()
}

/// A theme file merged over its bases (the root theme last), with the files read.
fn resolve(d: &Path, name: &str, read: &mut Read) -> ThemeFile {
    read.chain.push(name.to_string());
    let builtin = BUILTIN.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
    let (text, dir) = match builtin {
        Some((_, t)) => (t.to_string(), None),
        None => match disk_file(d, name) {
            Some(p) => {
                read.files.push((p.clone(), std::fs::metadata(&p).and_then(|m| m.modified()).ok()));
                match std::fs::read_to_string(&p) {
                    Ok(t) => (t, p.parent().map(|d| d.to_path_buf())),
                    Err(e) => {
                        log::warn!("theme {name}: {e}");
                        read.problems.push(format!("{name}: {e}"));
                        (String::new(), None)
                    }
                }
            }
            None => {
                log::warn!("theme {name}: not found, using {ROOT}");
                read.problems.push(format!("{name}: not found, using {ROOT}"));
                (String::new(), None)
            }
        },
    };
    let f: ThemeFile = toml::from_str(&text).unwrap_or_else(|e| {
        log::error!("theme {name}: {e}");
        read.problems.push(format!("{name}: {}", e.message()));
        ThemeFile::default()
    });
    let mut f = f.checked(name, &mut read.problems);
    if let Some(d) = &dir {
        let file = |v: &mut String| *v = d.join(&*v).to_string_lossy().into_owned();
        f.sprites.values_mut().for_each(file);
        f.fonts.values_mut().filter(|v| v.ends_with(".ttf") || v.ends_with(".otf")).for_each(file);
        // Its PNGs and fonts are read with it: an edit to one reads the theme again too.
        let fonts = f.fonts.values().filter(|v| v.ends_with(".ttf") || v.ends_with(".otf"));
        for p in f.sprites.values().chain(fonts).map(PathBuf::from) {
            let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
            read.files.push((p, t));
        }
    }
    if builtin.is_some_and(|(n, _)| *n == ROOT) {
        return f;
    }
    let mut base = f.base.clone().unwrap_or_else(|| ROOT.to_string());
    if read.chain.iter().any(|n| n.eq_ignore_ascii_case(&base)) {
        let cycle = format!("{} -> {base}", read.chain.join(" -> "));
        log::warn!("theme {name}: base cycle {cycle}, using {ROOT}");
        read.problems.push(format!("{}: base cycle {cycle}, using {ROOT}", read.chain[0]));
        base = ROOT.to_string();
    }
    f.over(resolve(d, &base, read))
}

impl Theme {
    /// The root theme (Bronze).
    pub fn load() -> Self {
        Self::named(ROOT)
    }

    /// A theme by name, built in or on disk (an unknown one is the root theme).
    pub fn named(name: &str) -> Self {
        Self::named_in(&themes_dir(), name)
    }

    /// `named` with the disk themes in `d`.
    fn named_in(d: &Path, name: &str) -> Self {
        let mut read = Read::default();
        let f = resolve(d, name, &mut read);
        let colors = f.palette.iter().filter_map(|(k, v)| Some((k.clone(), hex(v)?))).collect();
        // Out-of-range sizes were left out as the file was read (ThemeFile::checked).
        let size = |k: &str, d: f32| f.sizes.get(k).copied().unwrap_or(d);
        let chrome = |s: &Option<String>| match s.as_deref() {
            Some("neon") => Chrome::Neon,
            Some("retail") => Chrome::Retail,
            _ => Chrome::Pack,
        };
        let st = &f.style;
        let look = Look {
            frame: st.frame.as_deref().and_then(super::borders::Style::from_name).unwrap_or_default(),
            rows: st.rows.as_deref().and_then(super::rows::Style::from_name).unwrap_or_default(),
            controls: chrome(&st.controls),
            gauges: chrome(&st.gauges),
            radius: st.radius.unwrap_or(6.0).clamp(0.0, 24.0),
            glow: st.glow.unwrap_or(0.0).clamp(0.0, 2.0),
            border: st.border.unwrap_or(1.0).clamp(0.0, 4.0),
            anim: st.anim.unwrap_or(0.0).clamp(0.0, 4.0),
            window: st.window.unwrap_or(1).clamp(1, 8) as usize - 1,
        };
        let name = names_in(d).into_iter().find(|n| n.eq_ignore_ascii_case(name)).unwrap_or_else(|| ROOT.to_string());
        Self {
            name,
            colors,
            skin: Default::default(),
            ui: size("ui", 16.0),
            title: size("title", 18.0),
            small: size("small", 14.5),
            look,
            fonts: f.fonts,
            sprites: f.sprites.into_iter().map(|(k, v)| (k, PathBuf::from(v))).collect(),
            files: read.files,
            problems: read.problems,
        }
    }

    /// Whether a theme file read has changed on disk since.
    pub fn stale(&self) -> bool {
        self.files.iter().any(|(p, t)| std::fs::metadata(p).and_then(|m| m.modified()).ok() != *t)
    }

    /// The mods' colours from the theme before this one.
    pub fn carry_skin(&self, from: &Theme) {
        *self.skin.borrow_mut() = from.skin.borrow().clone();
    }

    /// The colours mods set, in place of the palette's.
    pub fn set_skin(&self, colours: HashMap<String, Color32>) {
        *self.skin.borrow_mut() = colours;
    }

    /// A palette colour by name (a mod's first, ui.skin.colour); magenta for a name no theme defines.
    pub fn color(&self, name: &str) -> Color32 {
        if let Some(c) = self.skin.borrow().get(name) {
            return *c;
        }
        self.colors.get(name).copied().unwrap_or(Color32::MAGENTA)
    }

    /// The palette's colour names.
    pub fn colour_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.colors.keys().cloned().collect();
        v.sort();
        v
    }

    /// egui's zoom: the window height in pixels against 1080 times the size setting (percent), clamped to 0.25 .. 3.
    /// egui multiplies in the monitor's scale, so a 200% panel draws the interface twice as large. 0.25 (vana-thor
    /// 0.3.10's floor; upstream's is 0.4) is Interface Size 25% on a 1080-line screen, so the row's small stops still
    /// change the size on the Thor.
    pub fn zoom(&self, height_px: f32, scale: u32) -> f32 {
        (height_px / 1080.0 * scale as f32 / 100.0).clamp(0.25, 3.0)
    }
}

#[derive(Deserialize)]
struct ManifestFile {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    size: [f32; 2],
    png_size: [f32; 2],
    #[serde(default)]
    nine_slice: Option<[f32; 4]>,
    atlas: AtlasRef,
}

#[derive(Deserialize)]
struct AtlasRef {
    file: String,
    rect: [u32; 4],
}

/// A sprite in its atlas: the UV rect, its logical size, nine-slice insets in logical pixels, atlas pixels per
/// logical pixel, and the atlas size.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub tex: TextureId,
    pub uv: Rect,
    pub size: Vec2,
    pub margins: Option<[f32; 4]>,
    pub px: f32,
    pub atlas: Vec2,
}

/// A window frame for any size: its border on a separate texture (transparent inside), the interior's vertical
/// gradient (top to bottom), its logical size, corner insets and the interior's inset.
pub struct Frame {
    pub border: TextureHandle,
    pub gradient: Vec<Color32>,
    pub size: f32,
    pub corner: f32,
    pub inset: f32,
}

/// A mod's PNG (ui.skin): its texture key and pixels (width, height, RGBA).
pub type SkinImage = (String, Arc<(u32, u32, Vec<u8>)>);
/// A mod's frame: its name, border, and interior's top and bottom colours.
pub type SkinFrame = (String, Option<SkinImage>, Option<Color32>, Option<Color32>);
/// The mods' sprites and frames by name, and the textures they draw from.
type SkinArt = (HashMap<String, Sprite>, HashMap<String, std::rc::Rc<Frame>>, Vec<TextureHandle>);

/// The atlases on the GPU, the sprites by manifest id, the window frames by name.
pub struct Art {
    _textures: Vec<TextureHandle>,
    sprites: HashMap<String, Sprite>,
    frames: HashMap<String, std::rc::Rc<Frame>>,
    /// Sprites and frames mods set (ui.skin), with the textures they draw from.
    skin: std::cell::RefCell<SkinArt>,
    /// Sprites the theme replaces, under the mods'.
    themed: std::cell::RefCell<(HashMap<String, Sprite>, Vec<TextureHandle>)>,
}

fn decode(png: &[u8]) -> Option<([usize; 2], Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(png));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0u8; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    (info.color_type == png::ColorType::Rgba).then_some(([info.width as usize, info.height as usize], buf))
}

/// A rect of an RGBA image.
fn crop(img: &([usize; 2], Vec<u8>), r: [u32; 4]) -> Vec<u8> {
    let [x, y, w, h] = r.map(|v| v as usize);
    let stride = img.0[0] * 4;
    (y..y + h).flat_map(|row| img.1[row * stride + x * 4..row * stride + (x + w) * 4].iter().copied()).collect()
}

/// A window frame for the game UI's pass (the retail windows' frames while Modern is on): the border image
/// (transparent inside), its corner as a share of its side, the interior's top and bottom colours, and the interior's
/// inset as a share of the side.
pub struct FrameImage {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    pub corner_uv: f32,
    pub top: [f32; 4],
    pub bottom: [f32; 4],
    pub inset: f32,
}

/// The frame `name` (window_normal ...) as Art::load builds it, without egui.
pub fn frame_image(name: &str) -> Option<FrameImage> {
    let m: ManifestFile = serde_json::from_str(MANIFEST).ok()?;
    let find = |id: &str| m.items.iter().find(|it| it.id == id);
    let bytes = |file: &str| ATLASES.iter().find(|(n, _)| *n == file).map(|(_, b)| *b);
    let (mask, it) = (find(FRAME_MASK)?, find(&format!("frames/{name}"))?);
    let alpha: Vec<u8> = crop(&decode(bytes(&mask.atlas.file)?)?, mask.atlas.rect).chunks(4).map(|p| p[3]).collect();
    let (w, h) = (it.atlas.rect[2] as usize, it.atlas.rect[3] as usize);
    let mut rgba = crop(&decode(bytes(&it.atlas.file)?)?, it.atlas.rect);
    let cx = w / 2;
    let inside: Vec<usize> =
        (0..h).filter(|&y| rgba[(y * w + cx) * 4 + 3] > 0 && alpha.get(y * w + cx) == Some(&0)).collect();
    let (&top, &bottom) = (inside.first()?, inside.last()?);
    let col = |y: usize| {
        let k = (y * w + cx) * 4;
        [rgba[k] as f32 / 255.0, rgba[k + 1] as f32 / 255.0, rgba[k + 2] as f32 / 255.0, 1.0]
    };
    let (ct, cb) = (col(top), col(bottom));
    for (p, a) in rgba.chunks_mut(4).zip(&alpha) {
        p[3] = *a;
    }
    let corner_uv = it.nine_slice.map_or(24.0, |n| n[0]) / it.size[0];
    Some(FrameImage { size: [w, h], rgba, corner_uv, top: ct, bottom: cb, inset: top as f32 / w as f32 })
}

/// A sprite's pixels (its atlas cell, 2x) by manifest id, without egui: for the game UI's pass (mods' HUD icons).
/// Each atlas is decoded once, on first use.
pub fn sprite_pixels(id: &str) -> Option<(u32, u32, Vec<u8>)> {
    type Decoded = std::sync::Mutex<HashMap<String, Arc<([usize; 2], Vec<u8>)>>>;
    static MANIFEST_ITEMS: std::sync::OnceLock<HashMap<String, AtlasRef>> = std::sync::OnceLock::new();
    static DECODED: std::sync::OnceLock<Decoded> = std::sync::OnceLock::new();
    let items = MANIFEST_ITEMS.get_or_init(|| {
        serde_json::from_str::<ManifestFile>(MANIFEST)
            .map(|m| m.items.into_iter().map(|it| (it.id, it.atlas)).collect())
            .unwrap_or_default()
    });
    let a = items.get(id)?;
    let img = {
        let mut decoded = DECODED.get_or_init(Default::default).lock().ok()?;
        match decoded.get(&a.file) {
            Some(img) => img.clone(),
            None => {
                let bytes = ATLASES.iter().find(|(n, _)| *n == a.file).map(|(_, b)| *b)?;
                let img = Arc::new(decode(bytes)?);
                decoded.insert(a.file.clone(), img.clone());
                img
            }
        }
    };
    Some((a.rect[2], a.rect[3], crop(&img, a.rect)))
}

impl Art {
    pub fn load(ctx: &Context) -> Self {
        let mut textures = Vec::new();
        let mut images: HashMap<&str, ([usize; 2], Vec<u8>)> = HashMap::new();
        let mut atlases: HashMap<&str, (TextureId, Vec2)> = HashMap::new();
        for (name, bytes) in ATLASES {
            let Some(img) = decode(bytes) else {
                log::error!("modern UI: {name} does not decode");
                continue;
            };
            let t = ctx.load_texture(
                format!("modern/{name}"),
                ColorImage::from_rgba_unmultiplied(img.0, &img.1),
                TextureOptions::LINEAR,
            );
            atlases.insert(name, (t.id(), vec2(img.0[0] as f32, img.0[1] as f32)));
            textures.push(t);
            images.insert(name, img);
        }
        let m: ManifestFile = serde_json::from_str(MANIFEST).unwrap_or_else(|e| {
            log::error!("modern UI manifest.json: {e}");
            ManifestFile { items: Vec::new() }
        });
        let mut sprites = HashMap::new();
        for it in &m.items {
            let Some(&(tex, at)) = atlases.get(it.atlas.file.as_str()) else { continue };
            let [x, y, w, h] = it.atlas.rect.map(|v| v as f32);
            let uv = Rect::from_min_max(pos2(x / at.x, y / at.y), pos2((x + w) / at.x, (y + h) / at.y));
            sprites.insert(
                it.id.clone(),
                Sprite {
                    tex,
                    uv,
                    size: vec2(it.size[0], it.size[1]),
                    margins: it.nine_slice,
                    px: it.png_size[0] / it.size[0],
                    atlas: at,
                },
            );
        }
        let mut frames = HashMap::new();
        let find = |id: &str| m.items.iter().find(|it| it.id == id);
        if let Some(mask) = find(FRAME_MASK).and_then(|it| Some((images.get(it.atlas.file.as_str())?, it))) {
            let alpha: Vec<u8> = crop(mask.0, mask.1.atlas.rect).chunks(4).map(|p| p[3]).collect();
            for name in FRAMES {
                let Some(it) = find(&format!("frames/{name}")) else { continue };
                let Some(img) = images.get(it.atlas.file.as_str()) else { continue };
                let (w, h) = (it.atlas.rect[2] as usize, it.atlas.rect[3] as usize);
                let mut rgba = crop(img, it.atlas.rect);
                // The interior: the centre column inside the border (its first and last pixels where the mask ends).
                let cx = w / 2;
                let inside: Vec<usize> =
                    (0..h).filter(|&y| rgba[(y * w + cx) * 4 + 3] > 0 && alpha[y * w + cx] == 0).collect();
                let (Some(&top), Some(&bottom)) = (inside.first(), inside.last()) else { continue };
                let gradient = (top..=bottom)
                    .map(|y| {
                        Color32::from_rgb(
                            rgba[(y * w + cx) * 4],
                            rgba[(y * w + cx) * 4 + 1],
                            rgba[(y * w + cx) * 4 + 2],
                        )
                    })
                    .collect();
                for (p, a) in rgba.chunks_mut(4).zip(&alpha) {
                    p[3] = *a;
                }
                let px = it.png_size[0] / it.size[0];
                let border = ctx.load_texture(
                    format!("modern/{name}"),
                    ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                    TextureOptions::LINEAR,
                );
                let corner = it.nine_slice.map_or(24.0, |n| n[0]);
                frames.insert(
                    name.to_string(),
                    std::rc::Rc::new(Frame { border, gradient, size: it.size[0], corner, inset: top as f32 / px }),
                );
            }
        }
        Self { _textures: textures, sprites, frames, skin: Default::default(), themed: Default::default() }
    }

    pub fn sprite(&self, id: &str) -> Option<Sprite> {
        if let Some(s) = self.skin.borrow().0.get(id) {
            return Some(*s);
        }
        if let Some(s) = self.themed.borrow().0.get(id) {
            return Some(*s);
        }
        self.sprites.get(id).copied()
    }

    /// Whether a mod or the theme replaced sprite `id` (drawn as that sprite in every chrome style).
    pub fn overridden(&self, id: &str) -> bool {
        self.skin.borrow().0.contains_key(id) || self.themed.borrow().0.contains_key(id)
    }

    /// The theme's PNGs in place of the pack's sprites (each keeps the pack's logical size and insets).
    /// What could not be used is returned, for the player.
    pub fn set_theme_sprites(&self, ctx: &Context, sprites: &[(String, PathBuf)]) -> Vec<String> {
        let (mut out, mut problems) = ((HashMap::new(), Vec::new()), Vec::new());
        for (name, path) in sprites {
            let Some(base) = self.sprites.get(name) else {
                log::warn!("theme sprite {name}: no such pack sprite");
                problems.push(format!("sprite {name}: no such pack sprite"));
                continue;
            };
            let Some(img) = std::fs::read(path).ok().and_then(|b| decode(&b)) else {
                log::warn!("theme sprite {name}: {} is not an RGBA PNG", path.display());
                problems.push(format!("sprite {name}: {} is not an RGBA PNG", path.display()));
                continue;
            };
            let t = ctx.load_texture(
                format!("theme/{name}"),
                ColorImage::from_rgba_unmultiplied(img.0, &img.1),
                TextureOptions::LINEAR,
            );
            let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let at = vec2(img.0[0] as f32, img.0[1] as f32);
            out.0.insert(
                name.clone(),
                Sprite { tex: t.id(), uv: full, px: at.x / base.size.x.max(1.0), atlas: at, ..*base },
            );
            out.1.push(t);
        }
        *self.themed.borrow_mut() = out;
        problems
    }

    /// Whether a mod gave frame `name` (ui.skin.frame): it is drawn as that frame in every style.
    pub fn frame_skinned(&self, name: &str) -> bool {
        self.skin.borrow().1.contains_key(name)
    }

    pub fn frame(&self, name: &str) -> Option<std::rc::Rc<Frame>> {
        if let Some(f) = self.skin.borrow().1.get(name) {
            return Some(f.clone());
        }
        self.frames.get(name).cloned()
    }

    /// Mods' sprites and frames (ui.skin) in place of the pack's: a sprite keeps the pack's logical size and insets
    /// (its PNG's pixels spread over them); a frame keeps the pack's size, corners and inset, with the mod's border and
    /// interior colours (or the pack's where it gives none).
    pub fn set_skin(&self, ctx: &Context, sprites: &[(String, SkinImage)], frames: &[SkinFrame]) {
        let mut textures = Vec::new();
        let mut load = |key: &str, img: &(u32, u32, Vec<u8>)| {
            let t = ctx.load_texture(
                key,
                ColorImage::from_rgba_unmultiplied([img.0 as usize, img.1 as usize], &img.2),
                TextureOptions::LINEAR,
            );
            textures.push(t.clone());
            t
        };
        let mut s = HashMap::new();
        for (name, (key, img)) in sprites {
            let Some(base) = self.sprites.get(name) else { continue };
            let t = load(key, img);
            let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            s.insert(
                name.clone(),
                Sprite {
                    tex: t.id(),
                    uv: full,
                    px: img.0 as f32 / base.size.x.max(1.0),
                    atlas: vec2(img.0 as f32, img.1 as f32),
                    ..*base
                },
            );
        }
        let mut f = HashMap::new();
        for (name, border, top, bottom) in frames {
            let Some(base) = self.frames.get(name) else { continue };
            let border = match border {
                Some((key, img)) => load(key, img),
                None => base.border.clone(),
            };
            let (a, b) =
                (top.unwrap_or(base.gradient[0]), bottom.unwrap_or(*base.gradient.last().unwrap_or(&base.gradient[0])));
            let gradient = if top.is_none() && bottom.is_none() {
                base.gradient.clone()
            } else {
                (0..16).map(|i| a.lerp_to_gamma(b, i as f32 / 15.0)).collect()
            };
            f.insert(
                name.clone(),
                std::rc::Rc::new(Frame { border, gradient, size: base.size, corner: base.corner, inset: base.inset }),
            );
        }
        *self.skin.borrow_mut() = (s, f, textures);
    }
}

fn manifest() -> &'static ManifestFile {
    static M: std::sync::OnceLock<ManifestFile> = std::sync::OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST).unwrap_or(ManifestFile { items: Vec::new() }))
}

/// The pack's sprites by name with their logical sizes (the frames are `pack_frames`), for mods.
pub fn pack_sprites() -> &'static std::collections::BTreeMap<String, [f32; 2]> {
    static S: std::sync::OnceLock<std::collections::BTreeMap<String, [f32; 2]>> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        manifest().items.iter().filter(|it| !it.id.starts_with("frames/")).map(|it| (it.id.clone(), it.size)).collect()
    })
}

/// The root theme's colour names (every theme has them), for mods.
pub fn pack_colours() -> &'static Vec<String> {
    static C: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    C.get_or_init(|| Theme::load().colour_names())
}

/// The window frames: name, logical size and corner.
pub fn pack_frames() -> &'static Vec<(String, f32, f32)> {
    static F: std::sync::OnceLock<Vec<(String, f32, f32)>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        FRAMES
            .iter()
            .filter_map(|n| {
                manifest()
                    .items
                    .iter()
                    .find(|it| it.id == format!("frames/{n}"))
                    .map(|it| (n.to_string(), it.size[0], it.nine_slice.map_or(24.0, |s| s[0])))
            })
            .collect()
    })
}

/// A bundled font's bytes by name ("Inter-BoldItalic" ...).
pub fn font(name: &str) -> Option<&'static [u8]> {
    FONTS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// System fonts with Japanese (game text, Japanese players' chat) and their face index, tried in order *(ours: none of
/// the bundled faces has kana or kanji)*.
const CJK: [(&str, u32); 13] = [
    ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", 0),
    ("/usr/share/fonts/noto-cjk/NotoSansCJKjp-Regular.otf", 0),
    ("/usr/share/fonts/adobe-source-han-sans/SourceHanSansJP-Regular.otf", 0),
    ("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf", 0),
    ("/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc", 0),
    ("C:\\Windows\\Fonts\\YuGothM.ttc", 0),
    ("C:\\Windows\\Fonts\\meiryo.ttc", 0),
    ("C:\\Windows\\Fonts\\msgothic.ttc", 0),
    // macOS: Hiragino Sans (Japanese) before Hiragino Sans GB, a Chinese face without JIS row 2's symbols: the
    // game's U+266A (a line ending in a music note) drew as a missing glyph with GB alone.
    ("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", 0),
    ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
];

/// The first of `CJK` present, read once.
fn cjk_font() -> Option<Arc<FontData>> {
    static FONT: std::sync::OnceLock<Option<Arc<FontData>>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let (path, index) = CJK.iter().find(|(p, _)| std::path::Path::new(p).is_file())?;
        let bytes = std::fs::read(path).map_err(|e| log::warn!("CJK font {path}: {e}")).ok()?;
        log::info!("modern UI: Japanese glyphs from {path}");
        let mut f = FontData::from_owned(bytes);
        f.index = *index;
        Some(Arc::new(f))
    })
    .clone()
}

/// The theme's faces (by default Fira Sans for the interface (egui's Proportional), Fira Sans SemiBold for titles
/// (STRONG), Inter Bold Italic for the bars' labels and the party's names (LABEL), Inter SemiBold for names out of the
/// zone (NAME), JetBrains Mono for logs (Monospace)); behind them for missing glyphs the JIS symbols (`SYMBOLS`), egui's
/// fonts, then a system Japanese font (`CJK`).
pub fn install_fonts(ctx: &Context, theme: &Theme) -> Vec<String> {
    install_fonts_with(ctx, theme, None)
}

/// `install_fonts` with another body and title face (`modern-shot --font`, for comparing typefaces).
pub fn install_fonts_with(ctx: &Context, theme: &Theme, body: Option<(Vec<u8>, Vec<u8>)>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut defs = FontDefinitions::default();
    for (name, bytes) in FONTS {
        defs.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }
    // A role's face: a bundled one by name, else a font file the theme brings, else the default.
    let mut face = |role: &str, default: &str| -> String {
        let Some(v) = theme.fonts.get(role) else { return default.to_string() };
        if FONTS.iter().any(|(n, _)| n == v) {
            return v.clone();
        }
        match std::fs::read(v) {
            Ok(bytes) if skrifa::FontRef::from_index(&bytes, 0).is_err() => {
                log::warn!("theme {} font {v}: not a TTF or OTF font", theme.name);
                problems.push(format!("{}: font {v}: not a TTF or OTF font", theme.name));
                default.to_string()
            }
            Ok(bytes) => {
                let key = format!("theme-{role}");
                defs.font_data.insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
                key
            }
            Err(e) => {
                log::warn!("theme {} font {v}: {e}", theme.name);
                problems.push(format!("{}: font {v}: {e}", theme.name));
                default.to_string()
            }
        }
    };
    let (mut regular, mut strong) = (face("body", "FiraSans-Regular"), face("title", "FiraSans-SemiBold"));
    let (label, name, mono_face) =
        (face("label", "Inter-BoldItalic"), face("name", "Inter-SemiBold"), face("mono", "JetBrainsMono-Regular"));
    if let Some((r, s)) = body {
        defs.font_data.insert("body-regular".into(), Arc::new(FontData::from_owned(r)));
        defs.font_data.insert("body-strong".into(), Arc::new(FontData::from_owned(s)));
        (regular, strong) = ("body-regular".into(), "body-strong".into());
    }
    // The symbols face first behind every face: Fira Sans and JetBrains Mono lack the game's JIS symbols (U+266A, the
    // menu triangles, ...).
    let mut fallbacks = vec![SYMBOLS.to_string()];
    fallbacks.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    let cjk = cjk_font().map(|f| defs.font_data.insert("cjk".into(), f)).is_some();
    if cjk {
        fallbacks.push("cjk".into());
    }
    let with =
        |first: &str| -> Vec<String> { std::iter::once(first.to_string()).chain(fallbacks.iter().cloned()).collect() };
    defs.families.insert(FontFamily::Proportional, with(&regular));
    defs.families.insert(FontFamily::Name(STRONG.into()), with(&strong));
    defs.families.insert(FontFamily::Name(NAME.into()), with(&name));
    defs.families.insert(FontFamily::Name(LABEL.into()), with(&label));
    let mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    defs.families.insert(
        FontFamily::Monospace,
        std::iter::once(mono_face)
            .chain(std::iter::once(SYMBOLS.to_string()))
            .chain(mono)
            .chain(cjk.then(|| "cjk".to_string()))
            .collect(),
    );
    ctx.set_fonts(defs);
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_and_manifest_parse() {
        for name in BUILTIN.map(|b| b.0) {
            let t = Theme::named(name);
            assert_eq!(t.name, name);
            for c in Theme::load().colour_names() {
                assert_ne!(t.color(&c), Color32::MAGENTA, "{name} {c}");
            }
        }
        let m: ManifestFile = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(m.items.len(), 1257);
        assert!(m.items.iter().all(|it| ATLASES.iter().any(|(n, _)| *n == it.atlas.file)));
        for (_, bytes) in ATLASES {
            assert!(decode(bytes).is_some());
        }
        for f in FRAMES.iter().map(|f| format!("frames/{f}")).chain([FRAME_MASK.to_string()]) {
            assert!(m.items.iter().any(|it| it.id == f && it.nine_slice == Some([24.0; 4])), "{f}");
        }
    }

    /// Bronze is the look the layer had before themes; a disk theme names only what it changes, over its base.
    #[test]
    fn themes_merge_over_their_base() {
        let b = Theme::load();
        assert_eq!((b.look.frame, b.look.rows), (super::super::borders::Style::Pack, super::super::rows::Style::Gilt));
        assert_eq!((b.ui, b.title, b.small), (16.0, 18.0, 14.5));
        // Under target/, never the system temp dir (tmpfs here).
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let dir = target.join(format!("vana-themes-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Mine")).unwrap();
        std::fs::write(
            dir.join("Mine/theme.toml"),
            "base = \"Neon\"\n[palette]\ntext = \"#ff0000\"\n[sizes]\nui = 20\n[fonts]\ntitle = \"x.ttf\"\n",
        )
        .unwrap();
        // What a file gets wrong is left out: the base's value stands.
        std::fs::write(
            dir.join("Bad.toml"),
            "base = \"Neon\"\n[palette]\naccent = \"#zz\"\n[style]\nframe = \"wobbly\"\nwindow = -1\n",
        )
        .unwrap();
        // Two themes each the other's base: the root theme under them, the cycle said.
        std::fs::write(dir.join("Cyc1.toml"), "base = \"Cyc2\"\n[palette]\ntext = \"#00ff00\"\n").unwrap();
        std::fs::write(dir.join("Cyc2.toml"), "base = \"cyc1\"\n").unwrap();
        // A folder and a file by one name in two spellings: the folder's.
        std::fs::create_dir_all(dir.join("Dup")).unwrap();
        std::fs::write(dir.join("Dup/theme.toml"), "[palette]\ntext = \"#00ff00\"\n").unwrap();
        std::fs::write(dir.join("dup.toml"), "[palette]\ntext = \"#0000ff\"\n").unwrap();
        let names = names_in(&dir);
        assert!(names.contains(&"Mine".to_string()));
        assert_eq!(names.iter().filter(|n| n.eq_ignore_ascii_case("dup")).collect::<Vec<_>>(), ["Dup"]);
        let t = Theme::named_in(&dir, "mine");
        let bad = Theme::named_in(&dir, "Bad");
        let cyc = Theme::named_in(&dir, "Cyc1");
        let dup = Theme::named_in(&dir, "dup");
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!((cyc.color("text"), cyc.color("accent")), (Color32::from_rgb(0, 255, 0), b.color("accent")));
        assert_eq!(cyc.problems, ["Cyc1: base cycle Cyc1 -> Cyc2 -> cyc1, using Bronze"]);
        assert_eq!(dup.color("text"), Color32::from_rgb(0, 255, 0));
        let neon = Theme::named("Neon");
        assert_eq!(t.name, "Mine");
        assert_eq!(t.color("text"), Color32::from_rgb(255, 0, 0));
        assert_eq!(t.color("accent"), neon.color("accent"));
        assert_eq!(t.look, neon.look);
        assert_eq!((t.ui, t.small), (20.0, 14.5));
        assert_eq!(t.fonts.get("title").map(String::as_str), Some(dir.join("Mine").join("x.ttf").to_str().unwrap()));
        assert!(t.stale());
        assert_eq!(bad.name, "Bad");
        assert_eq!((bad.color("accent"), bad.look), (neon.color("accent"), neon.look));
        // Each said, for the player.
        assert_eq!(bad.problems.len(), 3, "{:?}", bad.problems);
        assert!(t.problems.is_empty() && neon.problems.is_empty(), "{:?}", t.problems);
    }

    /// A theme font that is no font is left out (egui panics on one), the role keeps its face.
    #[test]
    fn a_bad_theme_font_is_left_out() {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let dir = target.join(format!("vana-fonts-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Broken")).unwrap();
        std::fs::write(dir.join("Broken/theme.toml"), "[fonts]\ntitle = \"half.ttf\"\n").unwrap();
        std::fs::write(dir.join("Broken/half.ttf"), b"<html>not a font</html>").unwrap();
        let t = Theme::named_in(&dir, "Broken");
        let ctx = Context::default();
        let problems = install_fonts(&ctx, &t);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("half.ttf") && problems[0].contains("not a TTF or OTF font"), "{problems:?}");
        // The fonts set take effect the pass after.
        for _ in 0..2 {
            crate::client::egui_pass(&ctx, egui::RawInput::default(), |ui| {
                ui.label(egui::RichText::new("title").family(FontFamily::Name(STRONG.into())));
            });
        }
    }

    /// The symbols face stands right behind every family's first face: it has the game's symbols the others lack.
    #[test]
    fn symbols_behind_every_face() {
        let ctx = Context::default();
        install_fonts(&ctx, &Theme::load());
        for _ in 0..2 {
            crate::client::egui_pass(&ctx, egui::RawInput::default(), |_| {});
        }
        let fams = ctx.fonts(|f| f.definitions().families.clone());
        for (fam, faces) in &fams {
            assert_eq!(faces.get(1).map(String::as_str), Some(SYMBOLS), "{fam:?}: {faces:?}");
        }
        let sym = skrifa::FontRef::new(font(SYMBOLS).unwrap()).unwrap();
        for c in "♪△▲▽▼▶★※".chars() {
            use skrifa::MetadataProvider;
            assert!(sym.charmap().map(c).is_some(), "{SYMBOLS} lacks {c}");
        }
    }

    /// The game UI's copy of a sprite is its 2x atlas cell.
    #[test]
    fn sprite_pixels_cut_the_cell() {
        let (w, h, rgba) = sprite_pixels("status/s2").unwrap();
        assert_eq!((w, h, rgba.len()), (128, 128, 128 * 128 * 4));
        assert!(rgba.chunks(4).any(|p| p[3] > 0));
        assert!(sprite_pixels("status/none").is_none());
    }
}
