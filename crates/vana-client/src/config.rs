//! Persisted settings and the app's data locations.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// `base`/vana-client, moved there from the project's old name (ffxi-linux) the first time.
fn app_dir(base: Option<PathBuf>) -> PathBuf {
    let base = base.unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("vana-client");
    let old = base.join("ffxi-linux");
    if !dir.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &dir);
    }
    dir
}

pub fn data_dir() -> PathBuf {
    app_dir(dirs::data_dir())
}

/// Android's shared storage. The game files and the installer volumes live here: app storage (`$HOME`, set by
/// android_main) goes with the app and has no room for them.
#[cfg(target_os = "android")]
const SHARED_STORAGE: &str = "/storage/emulated/0";

/// Where a first start installs the game files.
pub fn default_game_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    return PathBuf::from(SHARED_STORAGE).join("Game").join("FFXI");
    #[cfg(not(target_os = "android"))]
    data_dir().join("game")
}

/// `path` is in Android's app storage.
#[cfg(target_os = "android")]
pub fn in_app_storage(path: &std::path::Path) -> bool {
    dirs::home_dir().is_some_and(|h| path.starts_with(h))
}

/// The Downloads folder: mod packs, Install from File, and on Android the installer volumes.
pub fn downloads_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        let root = PathBuf::from(SHARED_STORAGE);
        for name in ["Download", "Downloads"] {
            let p = root.join(name);
            if p.is_dir() {
                return Some(p);
            }
        }
        return Some(root.join("Download"));
    }
    #[cfg(not(target_os = "android"))]
    dirs::download_dir()
}

/// The PlayOnline Viewer's files, kept as its update leaves them (never run): its patch.ver gates a PlayOnline log-in.
pub fn viewer_dir() -> PathBuf {
    data_dir().join("PlayOnlineViewer")
}

/// A server-sent character name as a file name: letters and digits as they are, anything else (and a Windows device
/// name) as '_' and the name's bytes in hex, so the file stays in its folder and two names never share one.
fn name_file(name: &str) -> String {
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric()) && !(cfg!(windows) && device_name(name)) {
        return format!("{name}.json");
    }
    format!("_{}.json", name.bytes().map(|b| format!("{b:02x}")).collect::<String>())
}

/// CON, PRN, AUX, NUL, COM0..9 and LPT0..9, which Windows opens as devices whatever the extension.
fn device_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(n.as_str(), "con" | "prn" | "aux" | "nul")
        || (n.len() == 4 && (n.starts_with("com") || n.starts_with("lpt")) && n.as_bytes()[3].is_ascii_digit())
}

/// A character's saved chat lines (the modern chat's history): in the data dir, or beside an FFXI_CONFIG copy.
pub fn chat_history_path(name: &str) -> PathBuf {
    let dir = match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("chat"),
        None => data_dir().join("chat"),
    };
    dir.join(name_file(name))
}

/// The regime folder: in the data dir, or beside an FFXI_CONFIG copy, so a test run never writes the player's.
fn regime_dir() -> PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("regime"),
        None => data_dir().join("regime"),
    }
}

/// A character's training regime state (client/regime.rs): a folder per server ("127.0.0.1-54002", its search
/// address) and a file per character, so a same-named character on another server has its file.
pub fn regime_path(server: &str, name: &str) -> PathBuf {
    regime_dir().join(server).join(name_file(name))
}

/// Where earlier builds kept a character's regime (by name alone), read when the server's file is not there yet;
/// with FFXI_CONFIG, the data dir's by-name file too.
pub fn regime_legacy_paths(name: &str) -> Vec<PathBuf> {
    let mut v = vec![regime_dir().join(name_file(name))];
    v.extend(regime_moved(std::env::var_os("FFXI_CONFIG").is_some()).map(|d| d.join(name_file(name))));
    v
}

/// With FFXI_CONFIG, the data dir's file for this server and character: builds up to 1.0.5 kept every run's regime
/// there, so it is read before the by-name files while the one beside the config is not there yet.
pub fn regime_moved_path(server: &str, name: &str) -> Option<PathBuf> {
    regime_moved(std::env::var_os("FFXI_CONFIG").is_some()).map(|d| d.join(server).join(name_file(name)))
}

/// The data dir's regime folder when FFXI_CONFIG puts the current one elsewhere.
fn regime_moved(config_copy: bool) -> Option<PathBuf> {
    config_copy.then(|| data_dir().join("regime"))
}

/// The servers' certificate fingerprints (net/tls.rs): in the data dir, or beside an FFXI_CONFIG copy.
pub fn known_servers_path() -> PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("known_servers.json"),
        None => data_dir().join("known_servers.json"),
    }
}

pub fn server_catalogues_path() -> PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("server_catalogues.json"),
        None => data_dir().join("server_catalogues.json"),
    }
}

pub fn server_catalogue_key_search(ip: std::net::Ipv4Addr, port: u16) -> String {
    format!("{ip}-{port}")
}

pub fn server_catalogue_key_login(host: &str, auth_port: u16) -> String {
    format!("{}-{auth_port}", host.trim().to_ascii_lowercase())
}

pub fn active_server_keys(cfg: &Config, search: Option<(std::net::Ipv4Addr, u16)>) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some((ip, port)) = search {
        keys.push(server_catalogue_key_search(ip, port));
    }
    let login = server_catalogue_key_login(&cfg.server, cfg.auth_port);
    if keys.first().is_some_and(|s| *s != login) {
        keys.push(login);
    } else if search.is_none() && !cfg.server.trim().is_empty() {
        keys.push(login);
    }
    keys
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerCatalogueEntry {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mods: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dats: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Search IP-port key rows only: the login host-port key for this server (so lobby Save does not touch other servers).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub paired_login: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerCatalogues {
    #[serde(default = "server_catalogues_format")]
    format: u32,
    #[serde(default)]
    servers: std::collections::BTreeMap<String, ServerCatalogueEntry>,
}

fn server_catalogues_format() -> u32 {
    1
}

impl ServerCatalogues {
    pub fn load() -> Self {
        let path = server_catalogues_path();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                log::warn!("server catalogues: {}: {e}", path.display());
                return Self::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!("server catalogues: {} does not read ({e}); ignored", path.display());
            Self::default()
        })
    }

    pub fn save(&self) -> Result<()> {
        let path = server_catalogues_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        let mut f = std::fs::File::create(&tmp)?;
        use std::io::Write;
        f.write_all(serde_json::to_string_pretty(self)?.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&ServerCatalogueEntry> {
        self.servers.get(key)
    }

    pub fn set(&mut self, key: &str, entry: ServerCatalogueEntry) {
        if entry.repo.is_empty() && entry.mods.is_none() && entry.dats.is_none() {
            self.servers.remove(key);
        } else {
            self.servers.insert(key.to_string(), entry);
        }
    }

    pub fn clear(&mut self, key: &str) {
        self.servers.remove(key);
    }

    pub fn list(&self) -> impl Iterator<Item = (&String, &ServerCatalogueEntry)> {
        self.servers.iter()
    }

    pub fn url_for(&self, keys: &[String], list_file: &str) -> Option<String> {
        for key in keys {
            let Some(e) = self.servers.get(key) else { continue };
            let raw = if list_file == "mods.json" {
                e.mods.clone().or_else(|| (!e.repo.is_empty()).then(|| e.repo.clone()))
            } else {
                e.dats.clone().or_else(|| (!e.repo.is_empty()).then(|| e.repo.clone()))
            };
            let Some(v) = raw.filter(|s| !s.is_empty()) else { continue };
            if v.starts_with("http") {
                return Some(v);
            }
            if let Some(u) = expand_server_catalogue(&v, list_file) {
                return Some(u);
            }
            if v.starts_with('/') || v.contains(std::path::MAIN_SEPARATOR) {
                return Some(v);
            }
        }
        None
    }
}

/// `owner/repo` or `owner/repo@branch` → raw JSON URL under `catalogue/` (default branch `master`).
pub fn expand_server_catalogue(repo: &str, list_file: &str) -> Option<String> {
    let trimmed = repo.trim().trim_end_matches('/').trim_end_matches(".git");
    if trimmed.is_empty() {
        return None;
    }
    let (repo_part, branch) = match trimmed.rsplit_once('@') {
        Some((left, right)) if left.contains('/') && !left.contains("://") => (left, right.trim()),
        _ => (trimmed, "master"),
    };
    let mut s = repo_part.to_string();
    if let Some(rest) = s.strip_prefix("https://raw.githubusercontent.com/") {
        let base = rest.trim_end_matches('/');
        if base.ends_with("/master") || base.ends_with("/main") {
            return Some(format!("https://raw.githubusercontent.com/{base}/catalogue/{list_file}"));
        }
        return Some(format!("https://raw.githubusercontent.com/{base}/{branch}/catalogue/{list_file}"));
    }
    if let Some(rest) = s.strip_prefix("https://github.com/") {
        s = rest.to_string();
    }
    if s.contains("://") {
        return None;
    }
    if s.starts_with('/') || (cfg!(windows) && s.contains(':')) {
        return Some(PathBuf::from(s).join("catalogue").join(list_file).to_string_lossy().into_owned());
    }
    if s.contains('/') && !s.starts_with('/') {
        return Some(format!("https://raw.githubusercontent.com/{s}/{branch}/catalogue/{list_file}"));
    }
    None
}

/// The change notes an update left for the restarted client (client/notes.rs): in the data dir, or beside an
/// FFXI_CONFIG copy.
pub fn whats_new_path() -> PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("whats-new.json"),
        None => data_dir().join("whats-new.json"),
    }
}

/// The client's log: in the data dir, or beside an FFXI_CONFIG copy (test runs keep theirs).
pub fn log_path() -> PathBuf {
    match std::env::var_os("FFXI_CONFIG") {
        Some(p) => PathBuf::from(p).with_file_name("vana-client.log"),
        None => data_dir().join("vana-client.log"),
    }
}

/// A test run's copy of the config (FFXI_CONFIG): saving it never touches the user's file.
pub fn is_copy() -> bool {
    std::env::var_os("FFXI_CONFIG").is_some()
}

/// FFXI_CONFIG points test runs at a copy, so they never write the user's file.
pub(crate) fn config_path() -> PathBuf {
    std::env::var_os("FFXI_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| app_dir(dirs::config_dir()).join("config.json"))
}

/// Interface Size's range in percent (Settings steps it by 5). The low end is for scaled desktops: egui multiplies
/// the monitor's scale into the layer's size, so 20% at 300% is what 60% is at 100%.
pub const MODERN_SCALE: (u32, u32) = (20, 150);

/// Menu Size's steps of a `window` after the window's, as (fraction, size): 95 %, 90 % ... while the height stays
/// 512 or more (the v5 tool). Settings lists them; a first start (client/screen.rs) picks one.
pub fn ui_steps(window: [u32; 2]) -> Vec<(f32, [u32; 2])> {
    let [w, h] = window;
    let mut v = Vec::new();
    let mut f = 0.95;
    while h as f32 * f >= 512.0 && f > 0.3 {
        v.push((f, [(w as f32 * f).round() as u32, (h as f32 * f).round() as u32]));
        f -= 0.05;
    }
    v
}

/// Menu Size (0037 / 0038) when the window goes from `old` to `new`: one of the old window's steps moves to the same
/// step of the new one (the last there is, else the window's), so menus keep their share of the window; None leaves
/// any other size as it is.
pub fn ui_step_moved(old: [u32; 2], new: [u32; 2], ui: [u32; 2]) -> Option<[u32; 2]> {
    let i = ui_steps(old).iter().position(|s| s.1 == ui)?;
    let new = ui_steps(new);
    Some(new.get(i).or(new.last()).map_or([0, 0], |s| s.1))
}

/// A login that worked: the server, the account (the Square Enix ID for PlayOnline), PlayOnline's member ID, and its
/// Remember password with the password(s) sealed for that server and account (secret.rs), and its Trust this
/// computer with the server's trust token, sealed the same way.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedLogin {
    pub server: String,
    pub username: String,
    pub pol_id: String,
    pub remember_password: bool,
    pub saved_password: String,
    pub trust_computer: bool,
    pub trust_token: String,
    /// Fields of a newer client, kept as they are.
    #[serde(flatten)]
    pub unknown: serde_json::Map<String, serde_json::Value>,
}

/// Server names compare without case or outer spaces ("PlayOnline", "playonline").
fn same_server(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// A server's key in `server_game_dirs`: as same_server compares them.
fn server_key(server: &str) -> String {
    server.trim().to_ascii_lowercase()
}

/// What a server's rest ticks look like, as learnt (client/resttick.rs keeps it moving).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RestModel {
    /// From the rest's start to the first heal seen (seconds), a mean over rests.
    pub first: f32,
    /// The intervals after each heal, means over rests; the last stands for every later one.
    pub gaps: Vec<f32>,
    /// How many rests each value holds ([first, gaps...]), capped so later rests still move it.
    pub seen: Vec<u32>,
    /// The server's look period (its ticks land on the first look after their time); 0: on time.
    pub period: f32,
}

/// Map, Chat, Party, Gear, Items. Used when a config has no pin row yet.
fn default_nav_pins() -> Vec<u8> {
    crate::client::thor_logic::DEFAULT_NAV_PINS.to_vec()
}

/// Map, Chat, Party, Progress, Crossbar. The bar's pins before Gear and Items took the last two slots.
fn prev_nav_pins() -> Vec<u8> {
    vec![
        0,
        crate::client::thor_logic::CHAT_TAB,
        2,
        crate::client::thor_logic::PROGRESS_TAB,
        crate::client::thor_logic::CROSSBAR_TAB,
    ]
}

/// A pin that is not a tab id is dropped. A value that is not a list of ids does not fail the file.
fn de_nav_pins<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(list) = value.as_array() else {
        return Ok(default_nav_pins());
    };
    let mut out = Vec::new();
    for el in list {
        let Some(n) = el.as_u64() else { continue };
        if n < crate::client::thor_logic::TAB_COUNT as u64 && out.len() < crate::client::thor_logic::NAV_PIN_SAVED {
            out.push(n as u8);
        }
    }
    Ok(out)
}

/// serde default for options that stay on when an older config has no field for them.
fn default_on() -> bool {
    true
}

/// serde skip: the target card stays on, so a save writes the key only after it is turned off.
fn is_on(v: &bool) -> bool {
    *v
}

/// How many items still waiting open Treasure. An older config has no key, so it gets 3.
fn default_treasure_at() -> u8 {
    3
}

/// True when a saved config already had a pin row the owner filled or marked ready.
/// An empty `thor_pins` with ready still false is not a row yet: the defaults still belong there.
/// A bare `thor_recent` key does not count. Those keys have been written empty since the row existed.
fn json_has_quick_row(bytes: &[u8]) -> bool {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else { return false };
    let ready = v.get("thor_pins_ready").and_then(|b| b.as_bool()) == Some(true);
    let pins = v.get("thor_pins").and_then(|p| p.as_array()).is_some_and(|a| !a.is_empty());
    ready || pins
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Holds the "FINAL FANTASY XI" folder, laid out as the Windows installer does.
    pub game_dir: PathBuf,
    pub installed: bool,

    pub server: String,
    /// The login's account; the Square Enix ID for PlayOnline.
    pub username: String,
    /// PlayOnline's member ID (8 characters), for the PlayOnline server.
    pub pol_id: String,
    /// Logins that worked, most recent first: the login screen's Server and Account lists (not retail).
    pub logins: Vec<SavedLogin>,
    /// A server's own game folder (Account > Game files), by server name (trimmed, lowercase), for a server whose text
    /// ids follow older or newer game files than `game_dir`'s, such as one that pins its own copy. Not retail, where
    /// each server ships its install.
    pub server_game_dirs: std::collections::BTreeMap<String, PathBuf>,
    /// The game folder this login uses: its server's in `server_game_dirs`, none for `game_dir` (set by
    /// enter_server_game_dir at login).
    #[serde(skip)]
    pub login_game_dir: Option<PathBuf>,
    /// The login screen's Remember password (not retail), and the password sealed for this server and account
    /// (secret.rs; hex, empty when none).
    pub remember_password: bool,
    pub saved_password: String,
    /// The login screen's Trust this computer (not retail): with two-factor sign-in, the server's trust token is kept
    /// (secret.rs; hex, empty when none) and sent instead of the one-time code.
    pub trust_computer: bool,
    pub trust_token: String,
    pub auth_port: u16,
    pub data_port: u16,
    pub view_port: u16,
    pub profile_port: u16,
    pub irc_port: u16,
    /// Version string sent to the lobby; LSB rejects clients older than its CLIENT_VER. A patch applied to the game
    /// files moves it up (follow_applied_version).
    pub client_version: String,
    /// cpal output device id ("pipewire:..."); empty = the system default.
    pub audio_device: String,
    /// Frame limit in frames per second (one of FRAME_LIMITS), 0 = unlimited. Not a retail option;
    /// game ticks stay at 60 Hz and motions at 30 frames a second whatever this is.
    pub frame_limit: u32,
    /// Anisotropic filtering for scenery, models and the creator (1 = off, up to 16). Not a retail option.
    pub anisotropy: u16,
    /// Anti-aliasing of the 3D scene: 0 off (retail), 1 SMAA (was FXAA before 2026-11-04). Not a retail option.
    pub antialias: u32,
    /// Colour grading of the 3D scene: 0 off (retail), 1 Vivid, 2 Warm, 3 Cool, 4 Film (render/scale.rs). Not a
    /// retail option.
    pub grading: u32,
    /// HDR scene and tone mapping: 0 off (retail: the scene's 8-bit target clips at white), 1 Neutral, 2 Filmic
    /// (render/tonemap.rs). Not a retail option.
    pub tone_mapping: u32,
    /// Tone Mapping's exposure in percent of the scene's light (100 as drawn; 50..200) and its white point, the scene
    /// level that becomes white, in percent of retail's white (250 by default; 150..400). Not retail options.
    pub tone_exposure: u32,
    pub tone_white: u32,
    /// The scene's upscaler: 0 off (the scaling pass alone), 1 AMD FSR 3.1 (render/upscale), 2 an external engine fed
    /// the same inputs (the neural pass, through the raw Vulkan handles), 3 AMD FSR 1 (render/fsr1.rs: spatial, every
    /// backend; FSR 3.1 falls back to it where the device can't run it), 4 NVIDIA DLSS (render/upscale/dlss.rs: the
    /// `dlss` build, an NVIDIA RTX GPU on Vulkan with the runtime). Not a retail option.
    pub upscaler: u32,
    /// The upscaler's quality mode, the output-to-render ratio: 0 Native AA (1.0), 1 Quality (1.5), 2 Balanced (1.7),
    /// 3 Performance (2.0), 4 Ultra Performance (3.0).
    pub upscale_quality: u32,
    /// FSR's RCAS sharpening, 0 (off) .. 100.
    pub upscale_sharpness: u32,
    /// The upscaler's input shown in place of the scene: 0 none, 1 motion vectors, 2 depth, 3 reactive mask,
    /// 4 transparency and composition mask. Set by /updebug for the session, never saved.
    #[serde(skip)]
    pub upscale_debug: u32,
    /// Neural rendering by the engine library (vana_nr_dispatch) on the render-size colour before the upscale, with
    /// any Upscaling, Off included. Not a retail option.
    pub neural: bool,
    /// How far scenery, actors and effects draw, in percent of retail's distance (the zone's, scaled by the
    /// Clipping setting); 0 = no limit. Not a retail option: it starts at retail's (100), as every Enhanced Graphics
    /// row does.
    pub draw_distance: u32,
    /// How far characters (players, NPCs, monsters) draw, as `draw_distance` (percent of retail's, 0 no limit), or
    /// 1 (enhanced::SAME_DISTANCE, the default) as far as the scenery. Not a retail option.
    pub character_distance: u32,
    /// The scenery's draw distance on a ship's or airship's route (a zone with a voyage path), as `draw_distance`, or
    /// 1 (enhanced::SAME_DISTANCE, the default) the Draw Distance row's. Not a retail option.
    pub voyage_distance: u32,
    /// How far the scenery keeps its detailed meshes (render/cull.rs Detail): 0 Retail (each placement's own two
    /// distances), 1 Far (twice them), 2 Very far (four times), 3 Max (the high mesh at any distance). Not a retail
    /// option.
    pub model_detail: u32,
    /// Dynamic shadows by night (render/worldshadow.rs night_share, zone.wgsl lamp_fill): 0 As Day (the moon casts
    /// as the sun does), 1 Moonlit (the moon's shadows fainter, and lamplight fills them). Not a retail option.
    pub night_shadows: u32,
    /// Milliseconds between the datagrams sent to a private server's zone server (50..400; 400 is the game's, which a
    /// PlayOnline sign-in always keeps). The server answers each one, so its updates come sooner. Not a retail option.
    pub send_interval: u32,
    /// Mod Automation on PlayOnline: the bundled mods that play for the player (lua::api::RETAIL_LOCKED_MODS) keep
    /// automation and packets.write on a PlayOnline login. Off (the default), they act only on the player's input
    /// there. Not a retail option.
    pub playonline_automation: bool,
    /// Movement Rate: the retail frames a second our own character moves in, 30 (the game's, two ticks a frame) or 60
    /// (one tick a frame, as retail plays with an fps add-on): the drawn place and turn ease once per frame either way.
    /// Not a retail option.
    pub move_rate: u32,
    /// Party and alliance rows show TP (retail config 0xae bit 0, default off; ours on, as the add-ons do).
    pub party_tp: bool,
    /// Per-window opacity the player set (no row for it yet), by window: a modern panel's id, a mod's window
    /// ("mod:<mod>:<window>") or a mod's HUD window ("hud:<mod>:<window>"). It wins over a mod's.
    #[serde(default)]
    pub window_opacity: std::collections::BTreeMap<String, f32>,
    /// Auto-target picks the closest monster fighting our side (in front first, else behind) and keeps us engaged;
    /// not retail (the server picks in a front cone, or lets us go), and never on a PlayOnline login, where it would
    /// send target switches the game does not (client/target.rs `closest_on`).
    pub closest_auto_target: bool,
    /// Not retail (Settings' Material Maps): normal / roughness / metal maps from the material pack (material.rs); 0
    /// off, 1 on. An older config's 2 and 3 (Medium and High strengths, since dropped) load as 1 (`load`).
    pub material_maps: u32,
    /// Ambient occlusion on the scenery (render/ssao.rs). Not a retail option.
    pub ssao: bool,
    /// Indirect Light: characters lose the part of their ambient the walls and roofs around them hide
    /// (render/probes.rs). Not a retail option.
    pub indirect_light: bool,
    /// Grass on the ground around the camera (render/grass.rs): 0 Off, 1 Low, 2 Medium, 3 High. Not a retail option.
    pub grass: u32,
    /// With `grass`: the blades' height and width, percent (100 as made).
    pub grass_height: u32,
    pub grass_width: u32,
    /// With `grass`: how far it reaches in yalms, 0 by `grass`.
    pub grass_range: u32,
    /// With `grass`: how much of it each plant is, 0..100 by its key (grasslib.rs); one left out keeps the default.
    pub grass_plants: std::collections::BTreeMap<String, u32>,
    /// Reflections on water (render/reflect.rs). Not a retail option.
    pub reflections: bool,
    /// The water's own surface (render/reflect.rs, ours): 0 Retail, 1 Enhanced (the sun's and moon's highlight,
    /// refraction, clarity by depth, foam at the shore, rain rings), 2 High (Enhanced, and the scene mirrored in the
    /// nearest water level). Not a retail option.
    pub water: u32,
    /// Bloom over the 3D scene (render/bloom.rs): 0 off (retail), 1 Subtle, 2 Strong. Not a retail option.
    pub bloom: u32,
    /// Height fog over the game's own fog (render/fog.rs): 0 retail's only, 1 Height, 2 Dense. Not a retail option.
    pub height_fog: u32,
    /// Light shafts from the sun through gaps in the scenery (render/godrays.rs): 0 off (retail), 1 Subtle, 2 Strong.
    /// Not a retail option.
    pub god_rays: u32,
    /// Depth of field: the scenery behind what the camera looks at softened (render/dof.rs), how much in percent of
    /// the most (how much of the blur goes over the sharp scene), 0 off (retail). Replaces the older `dof` (1 Subtle, 2 Strong; migrate_dof), whose
    /// Subtle is 100. Not a retail option.
    pub depth_of_field: u32,
    /// Wet ground while it rains: the ground outdoors darkens and shines, with rain ripples and puddles
    /// (render/rain.rs): 0 off (retail), 1 Subtle, 2 Strong. Not a retail option.
    pub wet_ground: u32,
    /// PS2 Accuracy (ours): draws what the PC version draws differently from the PS2 as the PS2 does (the gear shine at
    /// the PS2's strength and mapping first). Off (retail) by default. Not a retail option.
    pub ps2_accuracy: bool,
    /// Calm Flashes (ours, accessibility): the effects' full-screen flash (thunder's lightning, some spells) capped
    /// and eased so it cannot strobe (client/calmflash.rs). Off (retail) by default. Not a retail option.
    pub calm_flashes: bool,
    /// Weather particles around the camera (render/weatherfx.rs): embers, dust and sand, leaves and wind streaks,
    /// snow, aurora motes and gloom ash by the zone's weather: 0 off (retail), 1 Subtle, 2 Strong. Not a retail option.
    pub weather_particles: u32,
    /// Which kinds of weather particles show, bit n for render::weatherfx::LOOKS[n] (all by default).
    pub weather_kinds: u32,
    /// Volumetric fog (render/volfog.rs): halos in the air round lamps, and a low drifting mist, thicker in fog and
    /// rain: 0 off (retail), 1 Subtle, 2 Strong. Not a retail option.
    pub volumetric_fog: u32,
    /// Sky clouds (render/clouds.rs): a layer of clouds over retail's sky dome, shaped by the zone's weather and lit
    /// by its sun or moon, retail's own cloud layers faded out under it: 0 Retail (the default), 1 Subtle, 2 Strong
    /// (self-shaded). Not a retail option.
    pub sky_clouds: u32,
    /// Sky clouds' amount and wind speed in percent of the weather's own (100): 0..200 and 0..400.
    pub sky_cloud_amount: u32,
    pub sky_cloud_speed: u32,
    /// Cloud shadows (render/clouds.rs Sky::shadow): the sky clouds' shadows on the ground, fixed to the world under
    /// the clouds seen, with Shadows on: 0 Off (the default), 1 On. Not a retail option.
    pub cloud_shadows: u32,
    /// Enhanced Graphics' Shadows (ours, crate::enhanced): 0 Retail (retail's blob / silhouette shadows), 1 Low,
    /// 2 Medium, 3 High (Dynamic shadows: the sun's map over scenery and characters, and lamp shadows). Replaces the
    /// older `actor_shadows`, `shadow_map` and `world_shadows` (migrate_enhanced). The renderer reads it through
    /// enhanced::Enhanced::effective. Not a retail option.
    pub shadows: u32,
    /// Enhanced Graphics' Lighting (ours, crate::enhanced): 0 Retail, 1 Enhanced (real lamp lights and per-pixel
    /// smooth lights). Replaces the older `lamp_lights` and `smooth_lights` (migrate_enhanced). Not a retail option.
    pub lighting: u32,
    /// `shadows` and `lighting` were set from the older keys (migrate_enhanced). Missing in a config written before
    /// them (false: it migrates once); a new config has nothing to migrate.
    #[serde(default)]
    pub enhanced_migrated: bool,
    /// Bump mapping (tool 0017) defaults to off, as FFXiMain's own default; a config written while ours was on keeps
    /// it on (migrate_bump_default). Missing in such a config (false: it migrates once); a new config is true.
    #[serde(default)]
    pub bump_default_off: bool,
    /// The Game Master window (ours, client/gm.rs): its request (c2s 0x1F0) goes out at a zone-in only while this is
    /// on and only to a private server. No Settings row: only a server with its GM extension can use it, so it is set
    /// in config.json by hand.
    pub gm_window: bool,
    /// The client language PlayOnline would hand the game (retail DAT_10457bd8 +8, dat::lang): "ja", "en", "de" or
    /// "fr". Only the auto-translate dictionary (its file, word keys and compares) and German's quotation marks follow
    /// it so far; every other text of the client stays English. No Settings row; set in config.json by hand.
    pub language: String,
    /// The version whose change notes were last shown (client/notes.rs): a newer client shows the notes since. A
    /// config from before the notes has none, so its first newer build shows that build's.
    #[serde(default)]
    pub notes_seen: String,
    /// The Timers (the bundled Timers mod's windows): the classic window's dock (0 left, 1 right, 2 top), its drawer
    /// out, folded sections (a bit each; the modern UI's three windows' folds).
    pub timers_dock: u32,
    pub timers_out: bool,
    pub timers_folded: u8,
    /// The training regime window's drawer out (client/regime.rs; the bundled Training Regime mod's window).
    pub regime_out: bool,
    /// The minimap (the bundled Minimap mod's window): its classic place (0 top right, 1 top left), size (0..2) and
    /// the map pixels across (the wheel's zoom).
    pub minimap_dock: u32,
    pub minimap_size: u32,
    pub minimap_span: f32,
    /// The HUD maps' opacity and the minimap marker's shading, 0..1: the last the Map Overlay mod gave (client option
    /// map_opacity), kept so it holds while the mod is off. No Settings row: the mod's page sets it.
    pub map_overlay_opacity: f32,
    /// Ours: resting's ticks as learnt per server (by its search address, "ip-port"; client/resttick.rs).
    pub rest_models: std::collections::BTreeMap<String, RestModel>,
    /// The drawn cursor's size (config 0021 off) in percent of retail's pixels on screen; 0 = auto (grows with the
    /// window height from 720). Not retail: it was sized for 640 x 480. The .ani cursors keep their size.
    pub cursor_size: u32,
    /// A key press hides the mouse cursor until the mouse moves (retail, FUN_10125f70(0)); off keeps it shown (ours).
    pub keys_hide_cursor: bool,
    /// Ours (user, 2026-11-02): Mouse/Cam.'s Camera Keys, the keys' X / Y sense apart from the mouse: 0 Same (the
    /// camera rows, keys and mouse alike, as retail), 1 normal, 2 inverted.
    pub cam_keys_x: u32,
    pub cam_keys_y: u32,
    /// Ours (user, 2026-10-25): containers whose sort window's Auto stays on, bit = container: a new item there sorts
    /// it again. Retail's Auto sorts once; Manual turns ours off.
    pub auto_sort: u32,
    /// The "FINAL FANTASY XI Config" tool's values by registry name (HKLM\...\FinalFantasyXI\0000..0043,
    /// read at start-up by FUN_10016c30); missing ones take TOOL_DEFAULTS.
    pub tool: std::collections::BTreeMap<String, u32>,
    /// Projection aspect from the config ratio (0x43 / 0xab, FUN_100147a0) instead of the window's. Not retail's
    /// default: retail always used the ratio.
    pub retail_aspect: bool,
    /// The monitor full screen and borderless go on, by its name (empty = the first). Not retail: Wayland can't
    /// tell which monitor is the main one.
    pub monitor: String,
    /// The AYN Thor's second screen (client/thor.rs): a companion view on a display other than the game's.
    /// Default on, including configs saved before this field existed. Off leaves the app as a single screen.
    #[serde(default = "default_on")]
    pub second_screen: bool,
    /// The player turned Second screen on or off. A phone that never touched the row does not toast about a
    /// missing display. Default off, so an older config (the feature already on) stays quiet.
    #[serde(default)]
    pub second_screen_user: bool,
    /// Desktop: the companion pages in a second window (client/deskcomp.rs). Default off. The Thor's second
    /// display is [`Self::second_screen`]. Closing the window sets [`Self::companion_suppressed`] for this run;
    /// the saved value is what the next launch opens with.
    #[serde(default)]
    pub companion_window: bool,
    /// Outer position and inner size of the companion window, physical pixels: x, y, width, height.
    /// None until the window has been moved or resized. A rect on a monitor that is gone is placed again.
    #[serde(default)]
    pub companion_rect: Option<[i32; 4]>,
    /// The companion window was closed this run. Not saved: the next launch follows [`Self::companion_window`].
    #[serde(skip)]
    pub companion_suppressed: bool,
    /// `--companion-window` for this run. Not saved.
    #[serde(skip)]
    pub companion_cli: bool,
    /// The companion's GM tab. Off, the tab is not in the row. Default off, including a config saved before
    /// this field existed and an install that already used the tab.
    #[serde(default)]
    pub thor_gm_tab: bool,
    /// The companion's Time tab. On, the tab is in the row. Default on, including a config saved
    /// before this field existed. Off leaves it out of the row.
    #[serde(default = "default_on")]
    pub thor_time_tab: bool,
    /// Which departure group the Time tab shows. 0 all, 1 ferries, 2 airships, 3 manaclipper.
    /// A missing key is all. The chips on the tab write this.
    #[serde(default)]
    pub thor_time_group: u8,
    /// Which group the Progress tab's Warps section shows. 0 home points, 1 survival guides,
    /// 2 outpost warps, 3 telepoints, 4 waypoints. A missing key is home points. The chips on
    /// that section write this.
    #[serde(default)]
    pub thor_warp_group: u8,
    /// The companion's Progress tab. On, the tab is in the row. Default on, including a config saved
    /// before this field existed. Off leaves it out of the row.
    #[serde(default = "default_on")]
    pub thor_progress_tab: bool,
    /// The companion's Treasure tab. On, the tab is in the row. Default on, including a config saved
    /// before this field existed. Off leaves it out of the row.
    #[serde(default = "default_on")]
    pub thor_treasure_tab: bool,
    /// Open the Treasure tab when enough items are still waiting. Default on, including a config
    /// saved before this field existed. Off leaves the companion on the tab the player picked.
    /// How many is [`Self::thor_treasure_at`].
    #[serde(default = "default_on")]
    pub thor_open_treasure: bool,
    /// Items still waiting for this character before Treasure opens. 1 to 10. Default 3, including
    /// a config saved before this field existed. [`Self::thor_open_treasure`] still turns that off.
    #[serde(default = "default_treasure_at")]
    pub thor_treasure_at: u8,
    /// Lot and Pass on a card above the bar, on every tab except Treasure, while loot is waiting.
    /// Default on, including a config saved before this field existed. Separate from
    /// [`Self::thor_open_treasure`].
    #[serde(default = "default_on")]
    pub thor_loot_bubbles: bool,
    /// Battle lines and item drops on the companion's All channel. Off, including a config saved
    /// before this field existed. On puts them back on All as well as Battle & Loot.
    #[serde(default)]
    pub thor_battle_in_all: bool,
    /// The companion's Bestiary tab. On, the tab is in the row. Default on, including a config saved
    /// before this field existed. Off leaves it out of the row.
    #[serde(default = "default_on")]
    pub thor_bestiary_tab: bool,
    /// The companion's Pets tab. On for SMN, BST and PUP. Default on, including a config saved
    /// before this field existed. Off leaves it out of the row.
    #[serde(default = "default_on")]
    pub thor_pets_tab: bool,
    /// The companion's Blue Magic tab. On when Blue Mage is the main job or the sub job.
    /// Default on, including a config saved before this field existed. Off leaves it out of the row.
    #[serde(default = "default_on")]
    pub thor_blue_tab: bool,
    /// "Teaches:" on the target card when the monster teaches a blue spell this character is missing.
    /// On by default. Main Blue Mage only. Written only when it is turned off.
    #[serde(default = "default_on", skip_serializing_if = "is_on")]
    pub thor_blue_notice: bool,
    /// Which Blue Magic chip is showing. 0 all, 1 missing, 2 set, 3 seen teacher.
    #[serde(default)]
    pub thor_blue_chip: u8,
    /// The family filter. 0 is every family.
    #[serde(default)]
    pub thor_blue_family: u8,
    /// The companion's Fishing tab. Saved for a later build. Default on. The tab stays hidden
    /// until that page is drawn.
    #[serde(default = "default_on")]
    pub thor_fishing_tab: bool,
    /// A tap on a Pets row runs that command. On by default, including a config saved
    /// before this field existed. Off, the page is view only. A file that already names
    /// the key keeps that value. The key is written only when it is turned off, so a
    /// save does not stamp the new default into an older file. A two-hour still needs a hold.
    #[serde(default = "default_on", skip_serializing_if = "is_on")]
    pub thor_pets_tap: bool,
    /// Which list the short Pets page shows. 0 commands, 1 job. The chips write this.
    #[serde(default)]
    pub thor_pets_chip: u8,
    /// Which Gear view is showing. 0 equipped, 1 upgrades. The chips on that tab write this.
    /// It is not a row in Companion settings. A config saved before the field existed opens on equipped.
    #[serde(default)]
    pub thor_gear_view: u8,
    /// A card on the companion while a monster is targeted. On by default, including a config
    /// saved before this field existed. Off hides the card. Written only when it is turned off.
    #[serde(default = "default_on", skip_serializing_if = "is_on")]
    pub thor_target_card: bool,
    /// Draw Hotbars' crossbar on the game screen. Off by default: the held layer is drawn on the companion.
    /// On asks the mod to show that window as well. LT and RT still run the slots either way.
    #[serde(default)]
    pub thor_crossbar_top: bool,
    /// The one-time change that turns a saved game-screen crossbar off. A choice made after it stays.
    #[serde(default)]
    pub thor_crossbar_top_migrated: bool,
    /// vana-thor: the one-time Android frame-limit change (300 -> 60) has run. A limit picked after it stays.
    #[serde(default)]
    pub thor_fps_migrated: bool,
    /// Tabs pinned on the companion's floating bar. The bar draws five. A hidden job pin can make the
    /// saved row longer. Missing key: Map, Chat, Party, Gear, Items.
    /// An empty list is a bar with only More and the shrink button.
    #[serde(default = "default_nav_pins", deserialize_with = "de_nav_pins")]
    pub thor_nav_pins: Vec<u8>,
    /// The one-time change from Map, Chat, Party, Progress, Crossbar to Map, Chat, Party, Gear, Items.
    /// A choice made after it stays, including pinning Progress again.
    #[serde(default)]
    pub thor_nav_pins_migrated: bool,
    /// The floating bar is folded to the corner button.
    #[serde(default)]
    pub thor_nav_shrunk: bool,
    /// Companion keyboard: `/` commands the owner pinned, newest first.
    /// An empty row that is not marked ready is filled with the built-in set once.
    /// Saved pins stay in front; missing defaults are appended after them.
    #[serde(default)]
    pub thor_pins: Vec<String>,
    /// The pin row has been seeded or the owner has edited it. Empty pins then stay empty.
    #[serde(default)]
    pub thor_pins_ready: bool,
    /// The loaded file had a non-empty pin row, or the owner had marked it ready. Not saved.
    /// An empty row with ready still false is seeded with the defaults.
    #[serde(skip)]
    pub thor_quick_prior: bool,
    /// Companion keyboard: the last short slash commands sent, newest first, at most 8.
    #[serde(default)]
    pub thor_recent: Vec<String>,
    /// How the gamepad moves focus onto the companion. 0 is Select+R3. Select is held back for about
    /// 150 ms so the chord can form; a shorter press is replayed and still hides windows. R3 is first
    /// person on its own. 1 is Select held for about 600 ms.
    #[serde(default)]
    pub thor_focus_combo: u8,
    /// Unused. Handwriting was removed. Kept so a config that still has this key loads, and a save
    /// writes it back. Nothing reads it.
    #[serde(default)]
    pub thor_handwriting: bool,
    /// Unused. The handwriting model's Wi-Fi wait. Kept so a config that still has this key loads.
    /// Nothing reads it.
    #[serde(default = "default_on")]
    pub thor_ink_wifi: bool,
    /// Drag across the companion keyboard to enter a word. A short tap still types one letter.
    /// Default on, including configs saved before this field existed.
    #[serde(default = "default_on")]
    pub thor_swipe: bool,
    /// The companion's Keyboard tab: off draws the companion's keys, on shows a text box for Android's own
    /// keyboard (Gboard etc.). Default off (Companion), including configs saved before this field existed.
    #[serde(default)]
    pub thor_android_keyboard: bool,
    /// Names on the companion's map: one label per monster kind, and notable-monster names. Default on.
    #[serde(default = "default_on")]
    pub thor_map_names: bool,
    /// Shade where each monster kind has been seen on the companion's map. Default off. Off hides
    /// the shade; the marks are still recorded.
    #[serde(default)]
    pub thor_map_habitats: bool,
    /// A line on the companion's map to a pin or a tracked target, along walkable ground when a
    /// path is found. Otherwise a straight line, and the map says so. Default on.
    #[serde(default = "default_on")]
    pub thor_map_guide: bool,
    /// The pinned quest's next step, under the help line on the top screen. Default on.
    /// Off hides the line. The pin itself is kept.
    #[serde(default = "default_on")]
    pub thor_quest_pin: bool,
    /// The companion's Map tab runs Wide Scan by itself every this many seconds while it shows (0 Off, 15, 20; an old 30 loads as 20).
    /// Default Off (0) for a fresh config, since some servers treat automatic scanning as botting. A saved
    /// config keeps the value it holds.
    #[serde(default)]
    pub thor_auto_scan: u16,
    /// vana-thor asks GitHub once a day whether a newer vana-thor release is out (client/thor_update.rs) and shows it
    /// in the Update window. Nothing is downloaded. Default on, including configs saved before this field existed.
    #[serde(default = "default_on")]
    pub thor_update_check: bool,
    /// The update check also offers pre-releases (test builds). A build that is itself a pre-release is offered
    /// them either way. Default off.
    #[serde(default)]
    pub thor_update_prerelease: bool,
    /// When the update check last asked (Unix seconds; 0 never), and how many requests have failed since an answer
    /// (a failed one is tried again an hour later, a few times).
    #[serde(default)]
    pub thor_update_last: u64,
    #[serde(default)]
    pub thor_update_fails: u8,
    /// The newer release the last check found (its tag and title; empty: none), shown until it is installed, and
    /// whether it was a pre-release (GitHub's flag), so turning Test builds off withdraws it.
    #[serde(default)]
    pub thor_update_tag: String,
    #[serde(default)]
    pub thor_update_title: String,
    #[serde(default)]
    pub thor_update_tag_pre: bool,
    /// The graphics adapter by name (empty = the high-performance one); read at start-up. Not retail.
    pub gpu: String,
    /// Set by builds that halved the background the first time a software adapter (WARP, llvmpipe) was seen; no
    /// longer read (low_spec_defaults runs on a first start only), kept so those configs load. Not retail.
    pub software_gpu_seen: bool,
    /// Set once a low-spec GPU (GL / GLES, no BC textures, software) was first seen and `low_spec_defaults` ran.
    /// Not retail.
    pub low_spec_seen: bool,
    /// No config file was there to load: the UI sizes are picked from the screen once its window opens
    /// (client/screen.rs).
    #[serde(skip)]
    pub first_start: bool,
    /// The file was read, or there was no file. An unreadable file stays put until the player changes something.
    #[serde(skip)]
    pub loaded_ok: bool,
    /// `for_disk` JSON just after load. A pause saves only when this differs or `loaded_ok` is set.
    #[serde(skip)]
    pub suspend_baseline: String,
    /// FFXiMain's options by config id (the in-game and lobby Config menus).
    pub game: crate::gamecfg::GameConfig,
    /// DAT overlays (not retail; dat::overlay): folders under mods_dir(), highest priority first.
    pub mods: Vec<ModRef>,
    /// Not retail (docs/modern-ui.md): the modern UI layer instead of the retail HUD windows it replaces, its panels'
    /// places by character, then panel, and the chat window's font size in points.
    pub modern_ui: bool,
    /// The modern layer's size in percent of its 1080-line design.
    pub modern_scale: u32,
    /// How opaque the modern windows' backgrounds are (0.1 ..= 1).
    pub modern_opacity: f32,
    /// The modern UI's theme by name (assets/modern/themes, or a folder in the themes folder on disk).
    pub modern_theme: String,
    pub modern_places: std::collections::BTreeMap<String, ModernLayout>,
    pub modern_chat_font: f32,
    /// The modern edge windows folded to their tabs, by panel (the minimap, Wide Scan).
    pub modern_folded: std::collections::BTreeMap<String, bool>,
    /// The Wide Scan flyout's kinds shown: 2 NPCs, 4 monsters (players, 1, always: LSB sends none).
    pub modern_scan_kinds: u8,
    /// The modern chat's All tab shows the battle lines too (the Battle tab has them alone).
    pub modern_battle_in_all: bool,
    /// The modern chat merges an action's lines that differ only in their number (BattleMod's condensing).
    pub modern_condense: bool,
    /// The modern chat's tabs hidden by its settings, by name (All always shows).
    pub modern_chat_hidden: Vec<String>,
    /// The list search's recent picks by character, newest first (listsearch.rs).
    pub modern_recent: std::collections::BTreeMap<String, Vec<String>>,
    /// The modern UI's mode presets (client/modern/modes.rs).
    pub modern_modes: ModernModes,
    /// Favourites by character, in the strip's order (client/favs.rs), and whether the strip shows (/favs).
    pub modern_favourites: std::collections::BTreeMap<String, Vec<String>>,
    pub modern_fav_strip: bool,
    /// How fast a mouse drag turns the camera, in % of the old fixed speed (ours; the controller is not touched).
    pub mouse_camera_speed: u32,
    /// Our sound mixer (not retail; 100 = retail): world effects, the zone's ambient loop and interface sounds, each in
    /// % of the game's Sound Effects volume (audio::Mix).
    pub world_volume: u32,
    pub ambient_volume: u32,
    pub interface_volume: u32,
    /// Read a game controller (client/gamepad.rs; retail: padmode000's first flag).
    pub gamepad: bool,
    /// Stick travel ignored around the centre as a fraction of full: retail's 42 of 127 (ours round).
    pub gamepad_deadzone: f32,
    /// Read the pad while the window is in the background (padmode000's [4], DISCL_BACKGROUND).
    pub gamepad_background: bool,
    /// The pad rumbles with effects' quakes and the chat call (padmode000's [1], "Enable Force Feedback").
    pub gamepad_rumble: bool,
    /// The button settings in retail's padsin000 format (FFXiPadConfig's registry value: 32 numbers, XInput button
    /// numbers or axis codes 32 + n); empty = gamepad::DEFAULT_PADSIN.
    pub gamepad_padsin: String,
    /// padexsin000, the map used while slot 34 is held; empty = gamepad::DEFAULT_PADEXSIN.
    pub gamepad_padexsin: String,
    /// padguid000: the controller that plays, its DirectInput instance GUID as FFXiPadConfig writes it
    /// ("{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}"); empty = retail's padguid000, else the first controller.
    pub gamepad_padguid: String,
    /// Read an XInput controller through XInput (padmode000's [5], "Use XInput"); unset: retail's padmode000, else on.
    pub gamepad_xinput: Option<bool>,
    /// A DirectInput controller's sliders take axis codes 7 and 8 (padmode000's [2]); unset as gamepad_xinput.
    pub gamepad_sliders: Option<bool>,
    /// A DirectInput controller's hat switch takes axis codes 9 and 10 (padmode000's [3]); unset as gamepad_xinput.
    pub gamepad_hat: Option<bool>,
    /// LAN voice chat (ours, hidden: Ctrl+Alt+Shift+V).
    pub voice: crate::voice::Settings,
    /// Fields a newer client wrote, kept and saved back as they are: an older client drops nothing it doesn't know. An
    /// older client's keys since dropped land here too (migrate_enhanced reads them).
    #[serde(flatten)]
    pub unknown: serde_json::Map<String, serde_json::Value>,
}

/// The modern UI's mode presets: per mode (Exploration, Combat, Management) the HUD panels it hides, the panels shown
/// in every mode, and whether panels fade in and out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModernModes {
    pub hidden: [Vec<String>; 3],
    pub pinned: Vec<String>,
    pub fades: bool,
}

impl ModernModes {
    /// The one Timers window became three (recasts, buffs, debuffs): a mode or pin that named it names them.
    pub fn split_timers(&mut self) {
        for list in self.hidden.iter_mut().chain(std::iter::once(&mut self.pinned)) {
            if let Some(k) = list.iter().position(|p| p == "timers") {
                list.splice(k..=k, ["timers_recasts", "timers_buffs", "timers_debuffs"].map(String::from));
            }
        }
    }
}

impl Default for ModernModes {
    fn default() -> Self {
        // Combat hides the location panel (user, 2026-11-01) and the training regime; the skillchain helper only in
        // combat.
        let v = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect();
        Self {
            hidden: [v(&["skillchains"]), v(&["where", "regime"]), v(&["skillchains"])],
            pinned: Vec::new(),
            fades: true,
        }
    }
}

/// A modern UI panel's place: its left and top (or, for the panels that grow upward, its bottom `b`) as fractions of the
/// screen, so it keeps its place whatever the Interface Size or the resolution; for the chat window its room in points
/// (0: the default); or held to another panel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, from = "SavedPlace")]
pub struct ModernPlace {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub b: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ModernAnchor>,
    /// Merged into another panel's tabs (not retail): that panel's id. The group shows one at a time, at its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    /// An edge window let go away from the edges: it stands at x / y with its whole frame.
    pub float: bool,
    /// An edge window held by the top (1) or the bottom (2) edge, x its left; 0 the left or right edge by x's sign.
    pub edge: u8,
}

/// A place as saved, a save from before anchors with its `dock`: read as that anchor.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SavedPlace {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    b: f32,
    dock: Option<ModernDock>,
    anchor: Option<ModernAnchor>,
    tab: Option<String>,
    float: bool,
    edge: u8,
}

/// The modern UI's theme when the config names none. vana-thor: the Thor (Android) keeps Bronze, the look it had
/// before upstream made Neon the default (1.0.17); other platforms follow upstream.
#[cfg(target_os = "android")]
pub const DEFAULT_THEME: &str = "Bronze";
/// The modern UI's theme when the config names none.
#[cfg(not(target_os = "android"))]
pub const DEFAULT_THEME: &str = "Neon";

/// The edge windows a dock once named: those docks were never drawn (the panel stood at its place), so they are dropped.
const DOCK_REFUSED: [&str; 7] =
    ["timers", "minimap", "widescan", "regime", "timers_recasts", "timers_buffs", "timers_debuffs"];

impl From<SavedPlace> for ModernPlace {
    fn from(s: SavedPlace) -> Self {
        let dock = s.dock.filter(|d| !DOCK_REFUSED.contains(&d.to.as_str()));
        let anchor = s.anchor.or_else(|| dock.map(|d| d.anchor()));
        ModernPlace { x: s.x, y: s.y, w: s.w, h: s.h, b: s.b, anchor, tab: s.tab, float: s.float, edge: s.edge }
    }
}

/// A panel sitting on another: `gap` points between its bottom and the other's top, `dx` from the other's left, or
/// from its right (`right`) for one placed from the right edge, whose left moves as it folds or grows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModernDock {
    pub to: String,
    pub gap: f32,
    pub dx: f32,
    #[serde(default)]
    pub right: bool,
}

impl ModernDock {
    /// The same place as an anchor: its bottom left on the other's top left (top right for `right`).
    pub fn anchor(&self) -> ModernAnchor {
        ModernAnchor {
            to: self.to.clone(),
            from: [0.0, 1.0],
            at: [if self.right { 1.0 } else { 0.0 }, 0.0],
            off: [self.dx, -self.gap],
        }
    }
}

/// A panel held to another (not retail): its point `from` (fractions of its width and height) on the other's point
/// `at`, `off` points apart. The group moves together; only the layout editor joins or parts them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModernAnchor {
    pub to: String,
    pub from: [f32; 2],
    pub at: [f32; 2],
    pub off: [f32; 2],
}

impl ModernAnchor {
    /// Stacked on `to`: its bottom left `gap` points over the other's top left, `dx` to the right.
    pub fn on(to: &str, gap: f32, dx: f32) -> Self {
        ModernAnchor { to: to.into(), from: [0.0, 1.0], at: [0.0, 0.0], off: [dx, -gap] }
    }
}

/// A character's panel places by panel id.
pub type ModernLayout = std::collections::BTreeMap<String, ModernPlace>;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ModRef {
    pub name: String,
    pub enabled: bool,
    /// A Lua mod's switch kept per character and / or per job (not retail): `on` holds a character's ("<World>-<Name>",
    /// client/uiconf.rs), a job's ("WHM") or a character's job's ("<World>-<Name>/WHM"); one never switched follows
    /// `enabled`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_character: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_job: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub on: std::collections::BTreeMap<String, bool>,
}

impl ModRef {
    pub fn new(name: impl Into<String>, enabled: bool) -> Self {
        ModRef { name: name.into(), enabled, ..Default::default() }
    }

    /// The key of `on` this character and job switch (none without a scope, or before the scope's job or character
    /// is known).
    pub fn key(&self, character: Option<&str>, job: Option<&str>) -> Option<String> {
        match (self.per_character, self.per_job) {
            (false, false) => None,
            (true, false) => character.map(str::to_string),
            (false, true) => job.map(str::to_string),
            (true, true) => Some(format!("{}/{}", character?, job?)),
        }
    }

    /// Whether it runs for this character and job: its switch, else `enabled`; none while a scope's job or
    /// character is not known yet.
    pub fn active(&self, character: Option<&str>, job: Option<&str>) -> Option<bool> {
        if !self.per_character && !self.per_job {
            return Some(self.enabled);
        }
        let k = self.key(character, job)?;
        Some(self.on.get(&k).copied().unwrap_or(self.enabled))
    }

    /// A scope row changed: the key this character and job switch now (with no scope left, `enabled`) takes the state
    /// they had, so changing the scope alone never turns the mod on or off for them. Unknown (the scope's job not
    /// known yet): only the scope changes.
    pub fn set_scope(&mut self, character: Option<&str>, job: Option<&str>, per_character: bool, per_job: bool) {
        let before = self.active(character, job);
        (self.per_character, self.per_job) = (per_character, per_job);
        let Some(on) = before else { return };
        match self.key(character, job) {
            Some(k) => {
                self.on.insert(k, on);
            }
            None if !per_character && !per_job => self.enabled = on,
            None => {}
        }
    }

    /// Switched on or off for this character and job: its switch with a scope; without one, or in the lobby (no
    /// character yet), `enabled`, which every one never switched follows. In game before a Per Job mod's job is known
    /// there is nothing to switch: false.
    pub fn switch(&mut self, character: Option<&str>, job: Option<&str>, on: bool) -> bool {
        match self.key(character, job) {
            Some(k) => {
                self.on.insert(k, on);
                true
            }
            None if character.is_none() || (!self.per_character && !self.per_job) => {
                self.enabled = on;
                true
            }
            None => false,
        }
    }
}

/// Where mod folders live.
pub fn mods_dir() -> PathBuf {
    // VANA_MODS_DIR: another mods folder for test runs; a test config (FFXI_CONFIG) with a mods folder beside it uses
    // that one, as its Lua mods do.
    if let Some(d) = std::env::var_os("VANA_MODS_DIR") {
        return PathBuf::from(d);
    }
    match std::env::var_os("FFXI_CONFIG").map(|p| PathBuf::from(p).with_file_name("mods")) {
        Some(d) if d.is_dir() => d,
        _ => data_dir().join("mods"),
    }
}

/// The enabled mods' folders, highest priority first (none with FFXI_NO_MODS set).
pub fn enabled_mod_dirs() -> Vec<PathBuf> {
    if std::env::var_os("FFXI_NO_MODS").is_some() {
        return Vec::new();
    }
    Config::load().mods.iter().filter(|m| m.enabled).map(|m| mods_dir().join(&m.name)).filter(|d| d.is_dir()).collect()
}

/// Merged overlay DATs (rebuilt when a source changes).
pub fn merged_dir() -> PathBuf {
    app_dir(dirs::cache_dir()).join("merged")
}

/// The mod catalogue's last list and its downloads.
pub fn catalogue_dir() -> PathBuf {
    app_dir(dirs::cache_dir()).join("catalogue")
}

/// Config-tool values with our defaults (FFXiMain's default in the comment where it differs).
pub const TOOL_DEFAULTS: &[(&str, u32)] = &[
    ("0000", 1),    // MIP mapping (FFXiMain 0)
    ("0001", 1280), // window width (FFXiMain 640, the tool 800)
    ("0002", 800),  // window height (480 / 600)
    ("0003", 0),    // background width, 0 = the window's (FFXiMain 512, the tool 800)
    ("0004", 0),    // background height (512 / 600)
    ("0007", 1),    // sound
    ("0011", 2),    // environment animation (FFXiMain 1)
    ("0017", 0),    // bump mapping
    ("0018", 1),    // texture compression
    ("0019", 1),    // map compression
    ("0021", 0),    // hardware mouse
    ("0022", 1),    // opening movie
    ("0023", 0),    // simplified character creation
    ("0028", 0),    // gamma base 0.0
    ("0029", 12),   // sound effect channels (retail 12..20; ours to 100, not retail)
    ("0030", 0),    // 3D LCD mode
    ("0034", 1),    // window mode (FFXiMain 0 full screen)
    ("0035", 1),    // sound in the background (FFXiMain 0)
    ("0036", 0),    // font quality
    ("0037", 0),    // UI width, 0 = the window's
    ("0038", 0),    // UI height
    ("0040", 0),    // graphics stabilization
    ("0043", 0),    // screenshots at screen size
];

/// Choices for `frame_limit` (0 = unlimited).
pub const FRAME_LIMITS: [u32; 14] = [30, 60, 75, 90, 100, 120, 144, 165, 180, 200, 240, 300, 360, 0];

impl Default for Config {
    fn default() -> Self {
        Self {
            game_dir: default_game_dir(),
            installed: false,
            server: "127.0.0.1".into(),
            username: String::new(),
            pol_id: String::new(),
            logins: Vec::new(),
            server_game_dirs: Default::default(),
            login_game_dir: None,
            remember_password: false,
            saved_password: String::new(),
            trust_computer: false,
            trust_token: String::new(),
            auth_port: 54231,
            data_port: 54230,
            view_port: 54001,
            profile_port: 51220,
            irc_port: 51240,
            client_version: "30261006_0".into(),
            audio_device: String::new(),
            // vana-thor: 300 is above every handheld panel, which picks Mailbox/Immediate and renders up to 300 fps
            // (the Thor ran ~10 C hotter). Android starts at 60.
            frame_limit: if cfg!(target_os = "android") { 60 } else { 300 },
            anisotropy: 16,
            antialias: 0,
            grading: 0,
            tone_mapping: 0,
            tone_exposure: 100,
            tone_white: 250,
            upscaler: 0,
            upscale_quality: 1,
            upscale_sharpness: 50,
            upscale_debug: 0,
            neural: false,
            draw_distance: 100,
            character_distance: crate::enhanced::SAME_DISTANCE,
            voyage_distance: crate::enhanced::SAME_DISTANCE,
            model_detail: 0,
            night_shadows: 0,
            send_interval: 400,
            playonline_automation: false,
            move_rate: crate::client::ground::MOVE_RATE_GAME,
            party_tp: true,
            window_opacity: Default::default(),
            gm_window: false,
            language: "en".into(),
            notes_seen: env!("CARGO_PKG_VERSION").into(),
            closest_auto_target: true,
            material_maps: 0,
            ssao: false,
            indirect_light: false,
            grass: 0,
            grass_height: 100,
            grass_width: 100,
            grass_range: 0,
            grass_plants: Default::default(),
            reflections: false,
            water: 0,
            bloom: 0,
            height_fog: 0,
            god_rays: 0,
            depth_of_field: 0,
            wet_ground: 0,
            ps2_accuracy: false,
            calm_flashes: false,
            weather_particles: 0,
            weather_kinds: crate::render::weatherfx::ALL,
            volumetric_fog: 0,
            sky_clouds: 0,
            sky_cloud_amount: 100,
            sky_cloud_speed: 100,
            cloud_shadows: 0,
            shadows: 0,
            lighting: 0,
            enhanced_migrated: true,
            bump_default_off: true,
            timers_dock: 0,
            timers_out: true,
            timers_folded: 0,
            regime_out: true,
            minimap_dock: 0,
            minimap_size: 1,
            minimap_span: 160.0,
            map_overlay_opacity: 0.6,
            rest_models: Default::default(),
            cursor_size: 0,
            keys_hide_cursor: true,
            cam_keys_x: 0,
            cam_keys_y: 0,
            auto_sort: 0,
            mods: Vec::new(),
            modern_ui: true,
            modern_scale: 60,
            modern_opacity: 0.85,
            modern_theme: DEFAULT_THEME.into(),
            modern_places: Default::default(),
            modern_chat_font: 15.0,
            modern_folded: Default::default(),
            modern_scan_kinds: 7,
            modern_battle_in_all: true,
            modern_condense: true,
            modern_chat_hidden: Vec::new(),
            modern_recent: Default::default(),
            modern_modes: Default::default(),
            modern_favourites: Default::default(),
            modern_fav_strip: true,
            mouse_camera_speed: 100,
            world_volume: 100,
            ambient_volume: 100,
            interface_volume: 100,
            gamepad: true,
            gamepad_deadzone: 0.33,
            gamepad_background: false,
            gamepad_rumble: true,
            gamepad_padsin: String::new(),
            gamepad_padexsin: String::new(),
            gamepad_padguid: String::new(),
            gamepad_xinput: None,
            gamepad_sliders: None,
            gamepad_hat: None,
            voice: Default::default(),
            unknown: Default::default(),
            tool: Default::default(),
            retail_aspect: false,
            monitor: String::new(),
            second_screen: true,
            second_screen_user: false,
            companion_window: false,
            companion_rect: None,
            companion_suppressed: false,
            companion_cli: false,
            thor_gm_tab: false,
            thor_time_tab: true,
            thor_time_group: 0,
            thor_warp_group: 0,
            thor_progress_tab: true,
            thor_treasure_tab: true,
            thor_open_treasure: true,
            thor_treasure_at: 3,
            thor_loot_bubbles: true,
            thor_battle_in_all: false,
            thor_bestiary_tab: true,
            thor_pets_tab: true,
            thor_blue_tab: true,
            thor_blue_notice: true,
            thor_blue_chip: 0,
            thor_blue_family: 0,
            thor_fishing_tab: true,
            thor_pets_tap: true,
            thor_pets_chip: 0,
            thor_gear_view: 0,
            thor_target_card: true,
            thor_crossbar_top: false,
            thor_crossbar_top_migrated: true,
            thor_fps_migrated: true,
            thor_nav_pins: default_nav_pins(),
            thor_nav_pins_migrated: true,
            thor_nav_shrunk: false,
            thor_pins: Vec::new(),
            thor_pins_ready: false,
            thor_quick_prior: false,
            thor_recent: Vec::new(),
            thor_focus_combo: 0,
            thor_handwriting: false,
            thor_ink_wifi: true,
            thor_swipe: true,
            thor_android_keyboard: false,
            thor_map_names: true,
            thor_map_habitats: false,
            thor_map_guide: true,
            thor_quest_pin: true,
            thor_auto_scan: 0,
            thor_update_check: true,
            thor_update_prerelease: false,
            thor_update_last: 0,
            thor_update_fails: 0,
            thor_update_tag: String::new(),
            thor_update_title: String::new(),
            thor_update_tag_pre: false,
            gpu: String::new(),
            software_gpu_seen: false,
            low_spec_seen: false,
            first_start: false,
            loaded_ok: true,
            suspend_baseline: String::new(),
            game: Default::default(),
        }
    }
}

fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    if let Some(dir) = path.parent()
        && let Ok(d) = std::fs::File::open(dir)
    {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Command history and favourite lists. The text is something the player typed, including /tell targets.
const HISTORY_KEYS: &[&str] = &["thor_recent", "thor_pins", "modern_recent", "modern_favourites"];
/// Maps whose keys are character names, or server addresses (`server_game_dirs`, lower-cased there, so the secret
/// list would miss them). The keys are blanked; the values stay.
const NAMED_MAPS: &[&str] = &["modern_places", "window_opacity", "modern_folded", "server_game_dirs"];

/// Drops secrets and command history, blanks character-name keys (a mod's `on` map included),
/// then redacts secrets inside object keys and string values. Numbers are left alone, so a pol
/// id of "1234" cannot rewrite `minimap_span`.
fn redact_value(v: &mut serde_json::Value, secrets: &[String]) {
    match v {
        serde_json::Value::Object(map) => {
            let old = std::mem::take(map);
            // A mod entry is `name` + `enabled`, and `on` is keyed by "<World>-<Name>" or "<World>-<Name>/WHM".
            let mod_switch = old.contains_key("name") && old.contains_key("enabled");
            for (k, mut child) in old {
                if secret_key(&k) || k == "rest_models" || HISTORY_KEYS.contains(&k.as_str()) {
                    continue;
                }
                if NAMED_MAPS.contains(&k.as_str()) || (mod_switch && k == "on") {
                    blank_keys(&mut child);
                }
                // A server's own game folder: the path can name the server too, so it goes as well.
                if k == "server_game_dirs"
                    && let Some(dirs) = child.as_object_mut()
                {
                    for dir in dirs.values_mut() {
                        *dir = serde_json::Value::String("[redacted]".into());
                    }
                }
                if k == "game"
                    && let Some(chars) = child.get_mut("characters")
                {
                    blank_keys(chars);
                }
                redact_value(&mut child, secrets);
                put_key(map, redact_secrets(&k, secrets), child);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                redact_value(child, secrets);
            }
        }
        serde_json::Value::String(s) => *s = redact_secrets(s, secrets),
        _ => {}
    }
}

fn put_key(map: &mut serde_json::Map<String, serde_json::Value>, key: String, val: serde_json::Value) {
    if !map.contains_key(&key) {
        map.insert(key, val);
        return;
    }
    let mut n = 2u32;
    loop {
        let next = format!("{key}#{n}");
        if !map.contains_key(&next) {
            map.insert(next, val);
            return;
        }
        n = n.saturating_add(1);
    }
}

fn blank_keys(v: &mut serde_json::Value) {
    let serde_json::Value::Object(map) = v else { return };
    let old = std::mem::take(map);
    for (i, (_, val)) in old.into_iter().enumerate() {
        map.insert(format!("c{}", i + 1), val);
    }
}

fn secret_key(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k.contains("password")
        || k.contains("token")
        || k.contains("secret")
        || k == "username"
        || k == "server"
        || k == "pol_id"
        || k == "logins"
}

/// Replaces known secrets, whatever their letters' case (a server name is saved in lower case in places and logged
/// as typed in others), and IPv4 addresses. Short secrets are left alone so they cannot eat ordinary words.
pub fn redact_secrets(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    let mut secrets: Vec<&str> = secrets.iter().map(|s| s.trim()).filter(|s| s.len() >= 3).collect();
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    secrets.dedup();
    for s in secrets {
        out = replace_ignoring_case(&out, s, "[redacted]");
    }
    redact_ipv4(&out)
}

/// `text` with every `what` replaced by `with`, ASCII letters matching in either case.
fn replace_ignoring_case(text: &str, what: &str, with: &str) -> String {
    // ASCII lower-casing keeps every byte offset, so the matches found in the copies are places in `text`.
    let (low, what) = (text.to_ascii_lowercase(), what.to_ascii_lowercase());
    if what.is_empty() || !low.contains(&what) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = low[at..].find(&what) {
        out.push_str(&text[at..at + i]);
        out.push_str(with);
        at += i + what.len();
    }
    out.push_str(&text[at..]);
    out
}

fn redact_ipv4(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            let mut groups = 0;
            let mut ok = true;
            while groups < 4 && i < b.len() && b[i].is_ascii_digit() {
                let g = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i - g == 0 || i - g > 3 || text[g..i].parse::<u32>().unwrap_or(256) > 255 {
                    ok = false;
                    break;
                }
                groups += 1;
                if groups < 4 {
                    if i < b.len() && b[i] == b'.' {
                        i += 1;
                    } else {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && groups == 4 {
                out.push_str("[redacted]");
                continue;
            }
            i = start;
        }
        let ch = text[i..].chars().next().unwrap_or('\u{fffd}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// What a "FINAL FANTASY XI" folder lacks of the files a login reads first (its file tables, FFXiMain.dll); none:
/// it can be a server's game folder.
pub fn game_files_missing(ffxi_dir: &std::path::Path) -> Option<&'static str> {
    if !ffxi_dir.join("VTABLE.DAT").is_file() {
        Some("VTABLE.DAT")
    } else if !ffxi_dir.join("FTABLE.DAT").is_file() {
        Some("FTABLE.DAT")
    } else if !crate::dat::ffximain(ffxi_dir).is_file() {
        Some("FFXiMain.dll")
    } else {
        None
    }
}

impl Config {
    /// The desktop companion window should be open this run. The saved switch, or the CLI flag, unless the
    /// window was closed since launch. Closing does not change the saved switch.
    pub fn companion_window_live(&self) -> bool {
        (self.companion_window || self.companion_cli) && !self.companion_suppressed
    }

    /// The cursor's on-screen scale for a window `height` pixels high.
    pub fn cursor_scale(&self, height: u32) -> f32 {
        match self.cursor_size {
            0 => ((height as f32 / 720.0) * 2.0).round().max(2.0) / 2.0,
            n => n as f32 / 100.0,
        }
    }

    pub fn load() -> Self {
        Self::load_from(&config_path())
    }

    /// `load`, from `path` (tests). A bad file is copied aside and the defaults are used.
    pub fn load_from(path: &std::path::Path) -> Self {
        let mut c: Self = match std::fs::read(path) {
            Ok(b) => {
                let prior = json_has_quick_row(&b);
                serde_json::from_slice(&b).map_or_else(
                    |e| {
                        // Copied aside first, so the save that follows can't lose it.
                        let aside = path.with_extension("json.bad");
                        log::error!("{}: {e}; copied to {} and the defaults used", path.display(), aside.display());
                        let _ = std::fs::copy(&path, &aside);
                        Self { loaded_ok: true, ..Self::default() }
                    },
                    |mut parsed: Self| {
                        // `loaded_ok` is not stored. A successful read may be saved.
                        parsed.loaded_ok = true;
                        parsed.thor_quick_prior = prior;
                        parsed
                    },
                )
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Self { first_start: true, loaded_ok: true, ..Self::default() }
            }
            // There but unreadable: not a first start, so nothing saves over it unprompted.
            Err(e) => {
                log::error!("{}: {e}; the defaults used", path.display());
                Self { loaded_ok: false, ..Self::default() }
            }
        };
        // A config from before the lists: its one login starts them.
        if c.logins.is_empty() && !c.server.trim().is_empty() && !c.username.trim().is_empty() {
            c.remember_login();
        }
        c.modern_modes.split_timers();
        c.migrate_enhanced();
        c.migrate_dof();
        c.migrate_material_maps();
        c.migrate_bump_default();
        c.migrate_crossbar_top();
        c.migrate_nav_pins();
        c.follow_applied_version();
        // vana-thor: a config saved with upstream's 300 default renders uncapped on a 60 Hz handheld. Once.
        if cfg!(target_os = "android") && !c.thor_fps_migrated {
            if c.frame_limit == 300 {
                log::info!("frame limit 300 -> 60 (vana-thor, Android)");
                c.frame_limit = 60;
            }
            c.thor_fps_migrated = true;
        }
        // Movement Rate has two values; a hand-edited other one runs at the game's and is saved as it.
        if c.move_rate != crate::client::ground::MOVE_RATE_TICK {
            c.move_rate = crate::client::ground::MOVE_RATE_GAME;
        }
        // vana-thor 0.3.9: the auto scan's steps are 15 s / 20 s (the 20 s scan TTL); a saved 30 runs as 20.
        c.thor_auto_scan = crate::client::thor_logic::auto_scan_setting(c.thor_auto_scan);
        #[cfg(target_os = "android")]
        Self::migrate_android_paths(&mut c);
        c.suspend_baseline = serde_json::to_string(&c.for_disk()).unwrap_or_default();
        c
    }

    /// A pause may write the file when it was read, or when a later change made it differ from that read.
    pub fn save_on_suspend(&self) -> bool {
        if self.loaded_ok {
            return true;
        }
        serde_json::to_string(&self.for_disk()).ok().is_some_and(|s| s != self.suspend_baseline)
    }

    /// Game files live on shared storage; configs from desktop builds or older APKs often point at app storage.
    #[cfg(target_os = "android")]
    fn migrate_android_paths(c: &mut Self) {
        if in_app_storage(&c.game_dir) {
            let to = default_game_dir();
            log::info!("game_dir was in app storage; using {}", to.display());
            c.game_dir = to;
            c.login_game_dir = None;
            if c.installed && game_files_missing(&c.ffxi_dir()).is_some() {
                c.installed = false;
            }
        }
    }

    /// Enhanced Graphics from the keys it replaces, once (a config written before it). What the older defaults left
    /// starts at Retail; what the player chose stays. Lighting: Enhanced only if Light Shading Smooth was turned on
    /// (Lamp Lights Real was on by default, so it says nothing). Draw Distance: the old default, no limit (0), becomes
    /// Retail (100); 1.5x, 2x and 3x stay. Shadows: the nearest level to the Real character shadows (their map size:
    /// 1024 Low, 2048 Medium, 4096 High) or World Shadows (Low, High), the higher of the two. The older keys are no
    /// longer fields: they are read from `unknown`, where they stay as they were. Whether any came out above Retail.
    pub fn migrate_enhanced(&mut self) -> bool {
        if self.enhanced_migrated {
            return false;
        }
        self.enhanced_migrated = true;
        self.lighting = u32::from(self.unknown.get("smooth_lights").and_then(|v| v.as_bool()).unwrap_or(false));
        if self.draw_distance == 0 {
            self.draw_distance = 100;
        }
        self.shadows = self.legacy_shadows();
        log::info!(
            "Enhanced Graphics from the older keys: Shadows {}, Lighting {}, Draw Distance {}",
            self.shadows,
            self.lighting,
            self.draw_distance
        );
        self.shadows != 0 || self.lighting != 0 || self.draw_distance != 100
    }

    /// Depth of Field from the older `dof` key (0 off, 1 Subtle, 2 Strong), once: Subtle and Strong both become 100,
    /// the most there is now (Subtle's blur; Strong's was dropped). An older key left with nothing set here moves over;
    /// it is taken out of `unknown` so a later Off stays off. Whether it moved one.
    pub fn migrate_dof(&mut self) -> bool {
        // A hand-set value over the most is the most.
        self.depth_of_field = self.depth_of_field.min(100);
        let Some(old) = self.unknown.remove("dof") else { return false };
        if self.depth_of_field == 0 && old.as_u64().is_some_and(|v| v > 0) {
            self.depth_of_field = 100;
            return true;
        }
        false
    }

    /// A config written while bump mapping defaulted to on and left at that default keeps it on (only new configs
    /// start with FFXiMain's off).
    pub fn migrate_bump_default(&mut self) {
        if !self.bump_default_off {
            if !self.tool.contains_key("0017") {
                self.tool.insert("0017".into(), 1);
            }
            self.bump_default_off = true;
        }
    }

    /// Material Maps from before its strengths were dropped: Medium (2) and High (3) are On (1), Low's strength.
    pub fn migrate_material_maps(&mut self) {
        self.material_maps = self.material_maps.min(1);
    }

    /// A saved bar that is still Map, Chat, Party, Progress, Crossbar becomes Map, Chat, Party, Gear, Items,
    /// once. A list the player changed is left alone. True only on the call that replaces the old default.
    pub fn migrate_nav_pins(&mut self) -> bool {
        if self.thor_nav_pins_migrated {
            return false;
        }
        self.thor_nav_pins_migrated = true;
        if self.thor_nav_pins == prev_nav_pins() {
            self.thor_nav_pins = default_nav_pins();
            log::info!("tab bar: Progress and Crossbar replaced by Gear and Items (vana-thor, once)");
            return true;
        }
        false
    }

    /// A config that saved the game-screen crossbar on (the old default) turns it off, once.
    /// A choice made after that stays. True only on the call that turns a saved true off.
    pub fn migrate_crossbar_top(&mut self) -> bool {
        if self.thor_crossbar_top_migrated {
            return false;
        }
        self.thor_crossbar_top_migrated = true;
        if self.thor_crossbar_top {
            self.thor_crossbar_top = false;
            log::info!("game-screen crossbar off (vana-thor, once)");
            return true;
        }
        false
    }

    /// The Shadows level the older keys stand for: the nearest to the Real character shadows (`actor_shadows` on, by
    /// their map size `shadow_map`: 1024 Low, 2048 Medium (its default), 4096 High) or World Shadows (`world_shadows`
    /// 1 Low, 2 High), the higher of the two.
    fn legacy_shadows(&self) -> u32 {
        let old = |k: &str, default: u64| self.unknown.get(k).and_then(|v| v.as_u64()).unwrap_or(default);
        let real = match (old("actor_shadows", 0), old("shadow_map", 2048)) {
            (0, _) => 0,
            (_, ..=1024) => 1,
            (_, ..=2048) => 2,
            _ => 3,
        };
        let world = match old("world_shadows", 0) {
            0 => 0,
            1 => 1,
            _ => 3,
        };
        real.max(world)
    }

    /// `language` as the client's (an unknown value is English).
    pub fn client_language(&self) -> crate::dat::items::Lang {
        crate::dat::items::Lang::parse(&self.language).unwrap_or(crate::dat::items::Lang::En)
    }

    /// The lobby version follows the game files, as retail's does: a patch applied here (crate::patch's stamp file)
    /// newer than the saved `client_version` replaces it. A newer or hand-written saved value stays. Whether it moved.
    pub fn follow_applied_version(&mut self) -> bool {
        let Some(applied) = crate::patch::applied_version_cached(&self.main_ffxi_dir()) else { return false };
        match (crate::patch::version_key(&applied), crate::patch::version_key(&self.client_version)) {
            (Some(a), Some(saved)) if a > saved => {
                log::info!("client version {} -> {applied} (game files patched)", self.client_version);
                self.client_version = applied;
                true
            }
            _ => false,
        }
    }

    /// The servers logged in to, most recent first.
    pub fn servers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for l in &self.logins {
            if !out.iter().any(|s| same_server(s, &l.server)) {
                out.push(l.server.clone());
            }
        }
        out
    }

    /// The accounts logged in with on a server, most recent first.
    pub fn accounts(&self, server: &str) -> Vec<String> {
        self.logins.iter().filter(|l| same_server(&l.server, server)).map(|l| l.username.clone()).collect()
    }

    /// The saved login for a server and account; with no account, the server's most recent.
    pub fn saved_login(&self, server: &str, username: Option<&str>) -> Option<&SavedLogin> {
        self.logins.iter().find(|l| same_server(&l.server, server) && username.is_none_or(|u| l.username == u))
    }

    /// Makes a saved login the form's: its server, account, PlayOnline ID, Remember password and sealed passwords,
    /// Trust this computer and the token.
    pub fn use_login(&mut self, l: &SavedLogin) {
        self.server = l.server.clone();
        self.username = l.username.clone();
        self.pol_id = l.pol_id.clone();
        self.remember_password = l.remember_password;
        self.saved_password = l.saved_password.clone();
        self.trust_computer = l.trust_computer;
        self.trust_token = l.trust_token.clone();
    }

    /// The saved login for a server and account (outer spaces aside), to change.
    pub fn saved_login_mut(&mut self, server: &str, username: &str) -> Option<&mut SavedLogin> {
        let username = username.trim();
        self.logins.iter_mut().find(|l| same_server(&l.server, server) && l.username == username)
    }

    /// A trust token for a server and account (sealed; empty: none): the form's when it is that login, and the saved
    /// login's.
    pub fn set_trust_token(&mut self, server: &str, username: &str, sealed: String) {
        if same_server(&self.server, server) && self.username.trim() == username.trim() {
            self.trust_token = sealed.clone();
        }
        if let Some(l) = self.saved_login_mut(server, username) {
            l.trust_token = sealed;
        }
    }

    /// The form's login, first in the lists (after a login that worked, or a change to its Remember password).
    pub fn remember_login(&mut self) {
        let (server, username) = (self.server.trim().to_string(), self.username.trim().to_string());
        // A newer client's fields of this login stay with it.
        let unknown = self
            .logins
            .iter()
            .find(|o| same_server(&o.server, &server) && o.username == username)
            .map(|o| o.unknown.clone())
            .unwrap_or_default();
        let l = SavedLogin {
            server,
            username,
            pol_id: self.pol_id.clone(),
            remember_password: self.remember_password,
            saved_password: self.saved_password.clone(),
            trust_computer: self.trust_computer,
            trust_token: self.trust_token.clone(),
            unknown,
        };
        self.logins.retain(|o| !(same_server(&o.server, &l.server) && o.username == l.username));
        self.logins.insert(0, l);
    }

    /// Drops a saved login (with its password); with no account, every login of the server.
    pub fn forget_login(&mut self, server: &str, username: Option<&str>) {
        self.logins.retain(|l| !(same_server(&l.server, server) && username.is_none_or(|u| l.username == u)));
        // The server's last login gone: its game folder too.
        if !self.logins.iter().any(|l| same_server(&l.server, server)) {
            self.server_game_dirs.remove(&server_key(server));
        }
    }

    /// The server's own game folder (the one holding "FINAL FANTASY XI"), if it has one.
    pub fn server_game_dir(&self, server: &str) -> Option<&std::path::Path> {
        self.server_game_dirs.get(&server_key(server)).map(PathBuf::as_path)
    }

    /// Gives the server its own game folder; none: `game_dir` again.
    pub fn set_server_game_dir(&mut self, server: &str, dir: Option<PathBuf>) {
        match dir {
            Some(d) => self.server_game_dirs.insert(server_key(server), d),
            None => self.server_game_dirs.remove(&server_key(server)),
        };
    }

    /// At login: the form's server's game folder (server_game_dirs, else `game_dir`) is the one ffxi_dir names from here
    /// on. Err: that folder has no game files left.
    pub fn enter_server_game_dir(&mut self) -> Result<(), String> {
        let dir = self.server_game_dir(&self.server).map(PathBuf::from);
        if let Some(d) = &dir
            && let Some(missing) = game_files_missing(&d.join("FINAL FANTASY XI"))
        {
            return Err(format!(
                "No game files in {} ({missing} missing), this server's game folder: choose another in Account > Game \
                 files.",
                d.display()
            ));
        }
        self.login_game_dir = dir;
        Ok(())
    }

    /// Drops unknown keys that repeat a field this struct owns. A flattened copy is written after the
    /// real field, so a stale `second_screen: true` would win on the next load (the default is on).
    fn for_disk(&self) -> Self {
        let mut c = self.clone();
        c.unknown.clear();
        let Ok(owned) = serde_json::to_value(&c) else { return self.clone() };
        c.unknown = self.unknown.clone();
        if let Some(obj) = owned.as_object() {
            for k in obj.keys() {
                c.unknown.remove(k);
            }
        }
        c
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&config_path())
    }

    /// Writes `path` via a temp file and `sync`. A recents swipe kills the process; truncating
    /// `config.json` in place could leave a partial file, which loads as the defaults (`second_screen` on).
    pub fn save_to(&self, path: &std::path::Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let bytes = serde_json::to_vec_pretty(&self.for_disk())?;
        atomic_write(path, &bytes)
    }

    /// The game files in use: this login's server's own folder (login_game_dir), else `game_dir`'s.
    pub fn ffxi_dir(&self) -> PathBuf {
        self.login_game_dir.as_ref().unwrap_or(&self.game_dir).join("FINAL FANTASY XI")
    }

    /// `game_dir`'s game files, whatever the login: the ones the updater patches and the first start installs.
    pub fn main_ffxi_dir(&self) -> PathBuf {
        self.game_dir.join("FINAL FANTASY XI")
    }

    /// A Config-tool value (registry name "0000".."0043").
    pub fn tool(&self, name: &str) -> u32 {
        self.tool.get(name).copied().or_else(|| TOOL_DEFAULTS.iter().find(|d| d.0 == name).map(|d| d.1)).unwrap_or(0)
    }

    /// Sets a Config-tool value; the default is not stored.
    pub fn set_tool(&mut self, name: &str, v: u32) {
        if TOOL_DEFAULTS.iter().any(|d| d.0 == name && d.1 == v) {
            self.tool.remove(name);
        } else {
            self.tool.insert(name.to_string(), v);
        }
    }

    /// The first start (no config file yet, so every setting is at its default) on a low-spec GPU
    /// (render::GpuClass): cheaper values, the changes as log lines. `window`: the window's size; `monitor`: its
    /// screen's, when known.
    /// - anisotropy 1 (retail samples without it). The frame limit keeps its default (300).
    /// - Draw Distance Retail (100) rather than Unlimited.
    /// - the background (0003 / 0004): half the window on a software rasterizer, three quarters on a GPU with a
    ///   window over 960 wide; the UI stays at the window's size.
    /// - a window larger than its screen (a 640x480 or 720x720 handheld) goes borderless at the screen's size.
    pub fn low_spec_defaults(
        &mut self,
        class: crate::render::GpuClass,
        window: [u32; 2],
        monitor: Option<[u32; 2]>,
    ) -> Vec<String> {
        use crate::render::GpuClass;
        let mut out = Vec::new();
        if class == GpuClass::Capable {
            return out;
        }
        self.anisotropy = 1;
        self.draw_distance = 100;
        self.character_distance = crate::enhanced::SAME_DISTANCE;
        self.voyage_distance = crate::enhanced::SAME_DISTANCE;
        out.extend(["anisotropic filtering 1x", "draw distance Retail"].map(String::from));
        let mut window = window;
        // Already borderless: the scene's size is the screen's.
        if let Some(m) = monitor.filter(|_| self.window_mode() == 3) {
            window = m;
        }
        if let Some([mw, mh]) = monitor
            && (window[0] > mw || window[1] > mh)
            && self.window_mode() != 3
        {
            self.set_tool("0034", 3);
            window = [mw, mh];
            out.push(format!("borderless at the screen's {mw}x{mh}"));
        }
        let (num, den) = match class {
            GpuClass::Software => (1, 2),
            _ if window[0] > 960 => (3, 4),
            _ => (1, 1),
        };
        if num != den {
            self.set_tool("0003", (window[0] * num / den).max(320));
            self.set_tool("0004", (window[1] * num / den).max(240));
            out.push(format!("background {}x{}", self.tool("0003"), self.tool("0004")));
        }
        out
    }

    /// Window size (0001 / 0002).
    pub fn window_size(&self) -> [u32; 2] {
        [self.tool("0001"), self.tool("0002")].map(|v| v.clamp(320, 16384))
    }

    /// Window mode 0034: 0 full screen, 1 windowed, 2 borderless at the window size, 3 borderless at the
    /// desktop size.
    pub fn window_mode(&self) -> u32 {
        self.tool("0034").min(3)
    }

    /// The scene's size for a window of `window` pixels (0003 / 0004; 0 = the window's, not retail).
    pub fn background(&self, window: [u32; 2]) -> [u32; 2] {
        match [self.tool("0003"), self.tool("0004")] {
            [w, h] if w > 0 && h > 0 => [w.min(8192), h.min(8192)],
            _ => window,
        }
    }

    /// The UI layout size (0037 / 0038, 0 = the window's): laid out there and stretched to the window.
    pub fn ui_size(&self, window: [u32; 2]) -> [u32; 2] {
        match [self.tool("0037"), self.tool("0038")] {
            [w, h] if w >= 320 && h >= 240 => [w.min(window[0].max(320) * 4), h.min(window[1].max(240) * 4)],
            _ => window,
        }
    }

    /// Gamma base 0028 (an f32 in the DWORD, -1..1).
    pub fn gamma_base(&self) -> f32 {
        f32::from_bits(self.tool("0028")).clamp(-1.0, 1.0)
    }

    /// config.json for Download, with passwords, tokens, logins, usernames and server addresses removed.
    pub fn redacted_json(&self) -> String {
        let mut v = serde_json::to_value(self.for_disk()).unwrap_or(serde_json::Value::Null);
        redact_value(&mut v, &self.secret_strings());
        let mut text = serde_json::to_string_pretty(&v).unwrap_or_default();
        text.push('\n');
        text
    }

    pub(crate) fn secret_strings(&self) -> Vec<String> {
        let mut out = vec![
            self.server.clone(),
            self.username.clone(),
            self.pol_id.clone(),
            self.saved_password.clone(),
            self.trust_token.clone(),
        ];
        for l in &self.logins {
            out.push(l.server.clone());
            out.push(l.username.clone());
            out.push(l.pol_id.clone());
            out.push(l.saved_password.clone());
            out.push(l.trust_token.clone());
        }
        // Servers with a game folder of their own, which need not be among the logins.
        out.extend(self.server_game_dirs.keys().cloned());
        let mut out: Vec<String> = out.iter().map(|s| s.trim().to_string()).collect();
        out.retain(|s| s.len() >= 3);
        out
    }

    /// The frame limit in effect: FFXI_FRAME_LIMIT overrides the file (test runs), 0 = unlimited.
    pub fn frame_limit(&self) -> u32 {
        std::env::var("FFXI_FRAME_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(self.frame_limit)
    }
}

#[cfg(test)]
mod tests {
    /// New configs start with bump mapping off (FFXiMain's default); one written while ours was on keeps it on, and
    /// a value saved either way stays.
    #[test]
    fn bump_mapping_default() {
        assert_eq!(Config::default().tool("0017"), 0);
        let old = |text: &str| {
            let mut c: Config = serde_json::from_str(text).unwrap();
            c.migrate_bump_default();
            c
        };
        assert_eq!(old("{}").tool("0017"), 1);
        assert_eq!(old(r#"{"tool": {"0017": 0}}"#).tool("0017"), 0);
        let new = old(r#"{"bump_default_off": true}"#);
        assert_eq!(new.tool("0017"), 0);
        // Migrated once: a later off sticks.
        let mut c = old("{}");
        c.set_tool("0017", 0);
        c.migrate_bump_default();
        assert_eq!(c.tool("0017"), 0);
    }

    use super::*;

    /// A capable GPU keeps every default; a low-spec one takes the cheaper values, a software rasterizer half the
    /// window, and a handheld screen smaller than the window goes borderless at its size.
    #[test]
    fn low_spec_defaults_on_first_start() {
        use crate::render::GpuClass;
        let mut c = Config::default();
        assert!(c.low_spec_defaults(GpuClass::Capable, [1280, 800], Some([1920, 1080])).is_empty());
        assert_eq!(c.tool, Config::default().tool);

        let mut c = Config::default();
        c.low_spec_defaults(GpuClass::LowSpec, [1280, 800], Some([1920, 1080]));
        assert_eq!((c.tool("0017"), c.anisotropy, c.frame_limit, c.draw_distance), (0, 1, 300, 100));
        assert_eq!((c.tool("0003"), c.tool("0004"), c.window_mode()), (960, 600, 1));

        let mut c = Config::default();
        c.low_spec_defaults(GpuClass::LowSpec, [1280, 800], Some([640, 480]));
        assert_eq!((c.window_mode(), c.tool("0003"), c.tool("0004")), (3, 0, 0));

        let mut c = Config::default();
        c.low_spec_defaults(GpuClass::Software, [1280, 800], None);
        assert_eq!((c.tool("0003"), c.tool("0004")), (640, 400));

        // Borderless already on a 720x720 screen: the background is worked out from the screen, not the saved window.
        let mut c = Config::default();
        c.set_tool("0034", 3);
        c.low_spec_defaults(GpuClass::LowSpec, [1280, 800], Some([720, 720]));
        assert_eq!((c.tool("0003"), c.tool("0004")), (0, 0));
    }

    #[test]
    fn export_keeps_json_and_drops_history_and_names() {
        let mut c = Config::default();
        c.pol_id = "1234".into();
        c.minimap_span = 1234.0;
        c.thor_recent = vec!["/tell Friend hi".into()];
        c.thor_pins = vec!["/say hello there".into()];
        c.modern_places.insert("Character Name".into(), Default::default());
        c.game.characters.insert("Character Name".into(), Default::default());
        let red = c.redacted_json();
        let v: serde_json::Value = serde_json::from_str(&red).expect("export is json");
        assert_eq!(v["minimap_span"], serde_json::json!(1234.0));
        assert!(v.get("thor_recent").is_none());
        assert!(v.get("thor_pins").is_none());
        assert!(v.get("pol_id").is_none());
        let places = v["modern_places"].as_object().unwrap();
        assert!(!places.keys().any(|k| k.contains("Character")));
        let chars = v["game"]["characters"].as_object().unwrap();
        assert!(!chars.keys().any(|k| k.contains("Character")));
        assert!(!red.contains("/tell Friend"));
    }

    /// Mod `on` keys are character names, and a username, server or IP in any object key is redacted.
    #[test]
    fn export_blanks_mod_switches_and_redacts_keys() {
        let mut c = Config::default();
        c.username = "Keeper".into();
        c.server = "secret.example".into();
        let mut hotbar = ModRef::new("hotbar", true);
        hotbar.per_character = true;
        hotbar.on.insert("Asura-Nine".into(), true);
        hotbar.on.insert("Asura-Nine/WHM".into(), false);
        c.mods = vec![hotbar];
        c.unknown.insert("Keeper-notes".into(), serde_json::json!({"host": "ok"}));
        c.unknown.insert("edge-10.9.8.7-x".into(), serde_json::json!(true));
        let red = c.redacted_json();
        let v: serde_json::Value = serde_json::from_str(&red).expect("export is json");
        assert!(!red.contains("Asura-Nine"), "{red}");
        assert!(!red.contains("Keeper"), "{red}");
        assert!(!red.contains("10.9.8.7"), "{red}");
        assert!(!red.contains("secret.example"), "{red}");
        let on = v["mods"][0]["on"].as_object().unwrap();
        assert!(on.keys().all(|k| k.starts_with('c') && !k.contains('-')));
        assert!(on.values().any(|v| v.as_bool() == Some(true)));
        let unknown_keys: Vec<&String> =
            v.as_object().unwrap().keys().filter(|k| k.contains("notes") || k.contains("edge")).collect();
        assert!(unknown_keys.iter().any(|k| k.contains("[redacted]")));
        assert!(unknown_keys.iter().all(|k| !k.contains("Keeper") && !k.contains("10.9.8.7")));
    }

    /// vana-thor's update check is on unless it was turned off, also for a config saved before it existed; test
    /// builds are off unless asked for.
    #[test]
    fn update_check_defaults() {
        let c = Config::default();
        assert!(c.thor_update_check && !c.thor_update_prerelease && c.thor_update_last == 0);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_update_check && !old.thor_update_prerelease && old.thor_update_tag.is_empty());
        let off: Config =
            serde_json::from_str(r#"{"thor_update_check": false, "thor_update_prerelease": true}"#).unwrap();
        assert!(!off.thor_update_check && off.thor_update_prerelease);
        let back: Config = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.thor_update_check && back.thor_update_prerelease);
    }

    /// Map names are on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn map_names_default_on() {
        assert!(Config::default().thor_map_names);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_map_names);
        let off: Config = serde_json::from_str(r#"{"thor_map_names": false}"#).unwrap();
        assert!(!off.thor_map_names);
    }

    /// The GM tab is off unless the setting says so, including a config saved before the field existed.
    #[test]
    fn gm_tab_defaults_off_and_a_saved_on_stays_on() {
        assert!(!Config::default().thor_gm_tab);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(!old.thor_gm_tab);
        let on: Config = serde_json::from_str(r#"{"thor_gm_tab": true}"#).unwrap();
        assert!(on.thor_gm_tab);
        let back: Config = serde_json::from_str(&serde_json::to_string(&on).unwrap()).unwrap();
        assert!(back.thor_gm_tab);
    }

    /// A config with no pin row loads Map, Chat, Party, Gear, Items. An empty row stays empty.
    #[test]
    fn nav_pins_default_when_missing_and_round_trip() {
        let fresh = vec![0, 7, 2, 1, 3];
        assert_eq!(Config::default().thor_nav_pins, fresh);
        assert!(Config::default().thor_nav_pins_migrated);
        assert!(!Config::default().thor_nav_shrunk);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(old.thor_nav_pins, fresh);
        assert!(!old.thor_nav_shrunk);
        let saved: Config = serde_json::from_str(r#"{"thor_nav_pins":[0,1],"thor_nav_shrunk":true}"#).unwrap();
        assert_eq!(saved.thor_nav_pins, vec![0, 1]);
        assert!(saved.thor_nav_shrunk);
        let back: Config = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(back.thor_nav_pins, vec![0, 1]);
        assert!(back.thor_nav_shrunk);
        let empty: Config = serde_json::from_str(r#"{"thor_nav_pins":[]}"#).unwrap();
        assert!(empty.thor_nav_pins.is_empty());
        let dropped: Config = serde_json::from_str(r#"{"thor_nav_pins":[0,300,-1,"Map",2]}"#).unwrap();
        assert_eq!(dropped.thor_nav_pins, vec![0, 2]);
        let pets: Config = serde_json::from_str(r#"{"thor_nav_pins":[0,1,2,3,14,15,16,17]}"#).unwrap();
        assert_eq!(pets.thor_nav_pins, vec![0, 1, 2, 3, 14, 15, 16]);
        let back_pets: Config = serde_json::from_str(&serde_json::to_string(&pets).unwrap()).unwrap();
        assert_eq!(back_pets.thor_nav_pins, vec![0, 1, 2, 3, 14, 15, 16]);
        let wrong: Config = serde_json::from_str(r#"{"thor_nav_pins":"Map"}"#).unwrap();
        assert_eq!(wrong.thor_nav_pins, fresh);
    }

    /// The old default bar becomes Gear and Items, once. A row the player changed, and a later
    /// choice that puts Progress and Crossbar back, stay.
    #[test]
    fn nav_pins_migrate_the_old_default_once() {
        let fresh = vec![0, 7, 2, 1, 3];
        let mut old: Config = serde_json::from_str(r#"{"thor_nav_pins":[0,7,2,10,13]}"#).unwrap();
        assert_eq!(old.thor_nav_pins, prev_nav_pins());
        assert!(!old.thor_nav_pins_migrated);
        assert!(old.migrate_nav_pins());
        assert_eq!(old.thor_nav_pins, fresh);
        assert!(old.thor_nav_pins_migrated);
        old.thor_nav_pins = prev_nav_pins();
        assert!(!old.migrate_nav_pins(), "the flag stops a second migration");
        assert_eq!(old.thor_nav_pins, prev_nav_pins(), "pinning Progress and Crossbar back stays");

        let mut custom: Config = serde_json::from_str(r#"{"thor_nav_pins":[0,1,3]}"#).unwrap();
        assert!(!custom.migrate_nav_pins());
        assert_eq!(custom.thor_nav_pins, vec![0, 1, 3], "a custom list is left alone");
        assert!(custom.thor_nav_pins_migrated);
        let mut reordered: Config = serde_json::from_str(r#"{"thor_nav_pins":[0,7,2,13,10]}"#).unwrap();
        assert!(!reordered.migrate_nav_pins());
        assert_eq!(reordered.thor_nav_pins, vec![0, 7, 2, 13, 10]);

        let path = std::env::temp_dir().join(format!("thor-nav-pins-{}", std::process::id()));
        std::fs::write(&path, r#"{"thor_nav_pins":[0,7,2,10,13]}"#).unwrap();
        let loaded = Config::load_from(&path);
        assert_eq!(loaded.thor_nav_pins, fresh);
        assert!(loaded.thor_nav_pins_migrated);
        std::fs::write(&path, r#"{"thor_nav_pins":[4,5]}"#).unwrap();
        let kept = Config::load_from(&path);
        assert_eq!(kept.thor_nav_pins, vec![4, 5]);
        assert!(kept.thor_nav_pins_migrated);
        std::fs::write(&path, r#"{"thor_nav_pins":[0,7,2,10,13],"thor_nav_pins_migrated":true}"#).unwrap();
        let again = Config::load_from(&path);
        assert_eq!(again.thor_nav_pins, prev_nav_pins());
        assert!(again.thor_nav_pins_migrated);
        let _ = std::fs::remove_file(&path);
    }

    /// The Time tab is on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn time_tab_defaults_on() {
        assert!(Config::default().thor_time_tab);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_time_tab);
        let off: Config = serde_json::from_str(r#"{"thor_time_tab": false}"#).unwrap();
        assert!(!off.thor_time_tab);
        let back: Config = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.thor_time_tab);
    }

    /// The Time tab's departure filter. A config saved before the field existed shows every route.
    #[test]
    fn time_group_defaults_to_all() {
        assert_eq!(Config::default().thor_time_group, 0);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(old.thor_time_group, 0);
        let ferries: Config = serde_json::from_str(r#"{"thor_time_group": 1}"#).unwrap();
        assert_eq!(ferries.thor_time_group, 1);
        let back: Config = serde_json::from_str(&serde_json::to_string(&ferries).unwrap()).unwrap();
        assert_eq!(back.thor_time_group, 1);
    }

    /// Warps opens on Home Points. A config saved before the field existed does too.
    #[test]
    fn warp_group_defaults_to_home_points() {
        assert_eq!(Config::default().thor_warp_group, 0);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(old.thor_warp_group, 0);
        let guides: Config = serde_json::from_str(r#"{"thor_warp_group": 1}"#).unwrap();
        assert_eq!(guides.thor_warp_group, 1);
        let back: Config = serde_json::from_str(&serde_json::to_string(&guides).unwrap()).unwrap();
        assert_eq!(back.thor_warp_group, 1);
    }

    /// The Progress tab is on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn progress_tab_defaults_on() {
        assert!(Config::default().thor_progress_tab);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_progress_tab);
        let off: Config = serde_json::from_str(r#"{"thor_progress_tab": false}"#).unwrap();
        assert!(!off.thor_progress_tab);
    }

    /// The Treasure tab is on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn treasure_tab_defaults_on() {
        assert!(Config::default().thor_treasure_tab);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_treasure_tab);
        let off: Config = serde_json::from_str(r#"{"thor_treasure_tab": false}"#).unwrap();
        assert!(!off.thor_treasure_tab);
    }

    /// Open Treasure on new loot is on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn open_treasure_defaults_on() {
        assert!(Config::default().thor_open_treasure);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_open_treasure);
        let off: Config = serde_json::from_str(r#"{"thor_open_treasure": false}"#).unwrap();
        assert!(!off.thor_open_treasure);
        let back: Config = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.thor_open_treasure);
    }

    /// Loot buttons on every tab are on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn loot_card_setting_defaults_on() {
        assert!(Config::default().thor_loot_bubbles);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_loot_bubbles);
        let off: Config = serde_json::from_str(r#"{"thor_loot_bubbles": false}"#).unwrap();
        assert!(!off.thor_loot_bubbles);
        let back: Config = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.thor_loot_bubbles);
        assert!(back.thor_open_treasure, "the two settings are separate");
    }

    /// Open Treasure at N drops is 3 unless the setting says otherwise, including a config saved
    /// before the field existed.
    #[test]
    fn treasure_opens_at_three_drops_including_an_old_config() {
        assert_eq!(Config::default().thor_treasure_at, 3);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(old.thor_treasure_at, 3);
        let five: Config = serde_json::from_str(r#"{"thor_treasure_at": 5}"#).unwrap();
        assert_eq!(five.thor_treasure_at, 5);
        let back: Config = serde_json::from_str(&serde_json::to_string(&five).unwrap()).unwrap();
        assert_eq!(back.thor_treasure_at, 5);
        assert!(back.thor_open_treasure, "the count and the switch are separate");
    }

    /// Battle and loot stay off All unless the setting says on, including a config saved before the field existed.
    #[test]
    fn battle_loot_stays_off_all() {
        assert!(!Config::default().thor_battle_in_all);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(!old.thor_battle_in_all);
        let on: Config = serde_json::from_str(r#"{"thor_battle_in_all": true}"#).unwrap();
        assert!(on.thor_battle_in_all);
        let back: Config = serde_json::from_str(&serde_json::to_string(&on).unwrap()).unwrap();
        assert!(back.thor_battle_in_all);
    }

    /// Pets, Blue Magic, Fishing and a tap on a pet command default on. A file without the key
    /// gets that tap. A file that already says off keeps off, and a save of the default does not write the key.
    #[test]
    fn pet_tabs_and_tap_default_on_and_an_explicit_off_is_kept() {
        let c = Config::default();
        assert!(c.thor_pets_tab && c.thor_blue_tab && c.thor_fishing_tab);
        assert!(c.thor_pets_tap);
        assert!(c.thor_blue_notice);
        assert_eq!((c.thor_blue_chip, c.thor_blue_family), (0, 0));
        assert_eq!(c.thor_pets_chip, 0);
        assert_eq!(c.thor_gear_view, 0);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(old.thor_gear_view, 0, "a config from before the chips opens on the equipped grid");
        assert!(old.thor_pets_tab && old.thor_pets_tap && old.thor_blue_notice);
        let fresh = serde_json::to_string(&Config::default()).unwrap();
        assert!(!fresh.contains("thor_pets_tap"), "the default is not written");
        assert!(!fresh.contains("thor_blue_notice"), "the notice default is not written");
        let off: Config = serde_json::from_str(r#"{"thor_pets_tap": false}"#).unwrap();
        assert!(!off.thor_pets_tap);
        let saved = serde_json::to_string(&off).unwrap();
        assert!(saved.contains("\"thor_pets_tap\":false"));
        let back: Config = serde_json::from_str(&saved).unwrap();
        assert!(!back.thor_pets_tap);
        let on: Config = serde_json::from_str(r#"{"thor_pets_tap": true}"#).unwrap();
        assert!(on.thor_pets_tap);
    }

    /// The Bestiary tab is on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn bestiary_tab_defaults_on() {
        assert!(Config::default().thor_bestiary_tab);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_bestiary_tab);
        let off: Config = serde_json::from_str(r#"{"thor_bestiary_tab": false}"#).unwrap();
        assert!(!off.thor_bestiary_tab);
    }

    /// The target card is on unless the setting says off. A config that never touched it does not gain the key.
    #[test]
    fn target_card_defaults_on_and_is_written_only_when_changed() {
        assert!(Config::default().thor_target_card);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_target_card);
        let untouched = serde_json::to_string(&Config::default()).unwrap();
        assert!(!untouched.contains("thor_target_card"), "the default is not written");
        let mut off = Config::default();
        off.thor_target_card = false;
        let saved = serde_json::to_string(&off).unwrap();
        assert!(saved.contains("\"thor_target_card\":false"));
        let mut back: Config = serde_json::from_str(&saved).unwrap();
        assert!(!back.thor_target_card);
        back.thor_target_card = true;
        let restored = serde_json::to_string(&back).unwrap();
        assert!(!restored.contains("thor_target_card"), "turning it back on drops the key");
    }

    /// The game-screen crossbar is off. A saved true is turned off once; a choice after that stays.
    #[test]
    fn crossbar_top_defaults_off_and_migrates_a_saved_true_once() {
        assert!(!Config::default().thor_crossbar_top);
        assert!(Config::default().thor_crossbar_top_migrated);
        let missing: Config = serde_json::from_str("{}").unwrap();
        assert!(!missing.thor_crossbar_top);
        assert!(!missing.thor_crossbar_top_migrated);
        let mut saved: Config = serde_json::from_str(r#"{"thor_crossbar_top":true}"#).unwrap();
        assert!(saved.thor_crossbar_top);
        assert!(saved.migrate_crossbar_top());
        assert!(!saved.thor_crossbar_top);
        assert!(saved.thor_crossbar_top_migrated);
        saved.thor_crossbar_top = true;
        assert!(!saved.migrate_crossbar_top());
        assert!(saved.thor_crossbar_top, "a choice after the migration stays");
        let mut already_off: Config = serde_json::from_str(r#"{"thor_crossbar_top":false}"#).unwrap();
        assert!(!already_off.migrate_crossbar_top());
        assert!(!already_off.thor_crossbar_top);
        assert!(already_off.thor_crossbar_top_migrated);

        let path = std::env::temp_dir().join(format!("thor-crossbar-top-{}", std::process::id()));
        std::fs::write(&path, r#"{"thor_crossbar_top":true}"#).unwrap();
        let loaded = Config::load_from(&path);
        assert!(!loaded.thor_crossbar_top);
        assert!(loaded.thor_crossbar_top_migrated);
        std::fs::write(&path, r#"{"thor_crossbar_top":true,"thor_crossbar_top_migrated":true}"#).unwrap();
        let again = Config::load_from(&path);
        assert!(again.thor_crossbar_top);
        assert!(again.thor_crossbar_top_migrated);
        let _ = std::fs::remove_file(&path);
    }

    /// The quest pin line is on unless the setting says off, including a config saved before the field existed.
    #[test]
    fn quest_pin_defaults_on() {
        assert!(Config::default().thor_quest_pin);
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.thor_quest_pin);
        let off: Config = serde_json::from_str(r#"{"thor_quest_pin": false}"#).unwrap();
        assert!(!off.thor_quest_pin);
    }

    /// A config saved when handwriting existed still loads. The keys are not acted on.
    #[test]
    fn old_handwriting_keys_still_load() {
        let c: Config = serde_json::from_str(r#"{"thor_handwriting":true,"thor_ink_wifi":false}"#).unwrap();
        assert!(c.thor_handwriting);
        assert!(!c.thor_ink_wifi);
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(back.thor_handwriting && !back.thor_ink_wifi);
    }

    /// A server's own game folder is keyed by the server's address in lower case: the export blanks the key.
    #[test]
    fn export_blanks_server_game_dir_keys() {
        let mut c = Config::default();
        c.server = "Secret.Example".into();
        c.server_game_dirs.insert("secret.example".into(), "/sdcard/Game/Other".into());
        c.server_game_dirs.insert("other.example".into(), "/sdcard/Game/Third".into());
        let red = c.redacted_json();
        let v: serde_json::Value = serde_json::from_str(&red).expect("export is json");
        assert!(!red.to_ascii_lowercase().contains("secret.example") && !red.contains("other.example"), "{red}");
        let dirs = v["server_game_dirs"].as_object().unwrap();
        assert_eq!(dirs.len(), 2);
        assert!(dirs.keys().all(|k| k.starts_with('c')));
    }

    /// Server names are matched in either case, in keys, values and log text, and a server's game folder path is
    /// not exported: it can name the server, also one that is not among the logins.
    #[test]
    fn export_redacts_server_names_in_any_case_and_folder_paths() {
        let mut c = Config::default();
        c.server = " MyServer.Example ".into();
        c.server_game_dirs.insert("myserver.example".into(), "/storage/emulated/0/Game/myserver.example".into());
        c.server_game_dirs.insert("other.example".into(), "/storage/emulated/0/Game/Other.Example".into());
        c.unknown.insert("note".into(), serde_json::json!("last seen on MYSERVER.EXAMPLE and other.EXAMPLE"));
        let red = c.redacted_json();
        let low = red.to_ascii_lowercase();
        assert!(!low.contains("myserver.example") && !low.contains("other.example"), "{red}");
        assert!(!red.contains("/storage/emulated/0/Game/"), "{red}");
        let v: serde_json::Value = serde_json::from_str(&red).expect("export is json");
        let dirs = v["server_game_dirs"].as_object().unwrap();
        assert_eq!(dirs.len(), 2);
        assert!(dirs.values().all(|d| d == "[redacted]"));
        assert_eq!(v["note"], "last seen on [redacted] and [redacted]");
        // The diagnostics text goes through the same list (client/thor.rs).
        let log = redact_secrets("login to MyServer.example:54231 (OTHER.example folder)", &c.secret_strings());
        assert_eq!(log, "login to [redacted]:54231 ([redacted] folder)");
        // Text around a match is kept as it was; nothing matches inside ordinary words by case alone.
        assert_eq!(redact_secrets("Abc ABC abc", &["abc".to_string()]), "[redacted] [redacted] [redacted]");
        assert_eq!(redact_secrets("Ünïcode ok", &["zzz".to_string()]), "Ünïcode ok");
    }

    #[test]
    fn unreadable_config_is_not_a_first_save() {
        let dir = std::env::temp_dir().join(format!("vana-thor-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing.json");
        let fresh = Config::load_from(&missing);
        assert!(fresh.loaded_ok && fresh.first_start && fresh.save_on_suspend());
        let blocked = Config::load_from(&dir);
        assert!(!blocked.loaded_ok && !blocked.first_start);
        assert!(!blocked.save_on_suspend());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An empty pin row that was never marked ready is still a first seed. A filled row, or one
    /// the owner marked ready, is not.
    #[test]
    fn an_older_pin_row_is_not_a_first_launch() {
        let dir = std::env::temp_dir().join(format!("vana-thor-pins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, b"{}").unwrap();
        assert!(!Config::load_from(&path).thor_quick_prior);
        std::fs::write(&path, br#"{"thor_pins":[],"thor_pins_ready":false}"#).unwrap();
        let empty = Config::load_from(&path);
        assert!(!empty.thor_quick_prior && empty.thor_pins.is_empty() && !empty.thor_pins_ready);
        std::fs::write(&path, br#"{"thor_pins":[],"thor_pins_ready":true}"#).unwrap();
        let ready = Config::load_from(&path);
        assert!(ready.thor_quick_prior && ready.thor_pins_ready && ready.thor_pins.is_empty());
        std::fs::write(&path, br#"{"thor_pins":["/wave"]}"#).unwrap();
        let one = Config::load_from(&path);
        assert!(one.thor_quick_prior && one.thor_pins == vec!["/wave".to_string()]);
        std::fs::write(&path, br#"{"thor_recent":[]}"#).unwrap();
        assert!(!Config::load_from(&path).thor_quick_prior, "an empty recent list is not a pin row");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2026-11-16: Per Character turned off on Nine's RDM (on there, off everywhere else) left the mod off, the new
    /// "RDM" key never switched. Now the new key takes the state it had; other characters and jobs keep theirs.
    #[test]
    fn scope_change_keeps_the_state() {
        let mut m = ModRef { per_character: true, per_job: true, ..ModRef::new("hotbar", false) };
        m.switch(Some("Nameless-Nine"), Some("RDM"), true);
        m.set_scope(Some("Nameless-Nine"), Some("RDM"), false, true);
        assert_eq!(m.active(Some("Nameless-Nine"), Some("RDM")), Some(true));
        assert_eq!(m.active(Some("Asura-Tsetse"), Some("RDM")), Some(true));
        assert_eq!(m.active(Some("Nameless-Nine"), Some("WHM")), Some(false));
        // Both scopes off: the switch everybody follows takes it.
        m.set_scope(Some("Nameless-Nine"), Some("WHM"), false, false);
        assert!(!m.enabled && m.active(None, None) == Some(false));
        // A job not known yet: only the scope changes.
        m.set_scope(Some("Nameless-Nine"), None, false, true);
        assert!(m.per_job && !m.enabled);
    }

    /// A mod kept per job switches each job's; one never switched follows `enabled`; per character and job keys
    /// both; the job not known yet decides nothing.
    #[test]
    fn mod_scopes() {
        let mut m = ModRef::new("gearswap", true);
        assert_eq!(m.active(Some("W-Nine"), None), Some(true));
        m.per_job = true;
        assert_eq!(m.active(Some("W-Nine"), None), None);
        m.switch(Some("W-Nine"), Some("WAR"), false);
        assert_eq!(
            (m.active(Some("W-Nine"), Some("WAR")), m.active(Some("W-Nine"), Some("WHM"))),
            (Some(false), Some(true))
        );
        assert!(m.enabled && m.on.get("WAR") == Some(&false));
        m.per_character = true;
        assert_eq!(m.key(Some("W-Nine"), Some("WAR")).as_deref(), Some("W-Nine/WAR"));
        assert_eq!(m.active(Some("W-Nine"), Some("WAR")), Some(true));
        m.switch(Some("W-Nine"), Some("WAR"), false);
        assert_eq!(m.active(Some("W-Tsetse"), Some("WAR")), Some(true));
        // In the lobby (no character, no job) a scoped mod's switch is the one everybody follows; in game before the
        // job is known a Per Job one has nothing to switch.
        let mut lobby = ModRef { per_job: true, ..ModRef::new("dps", true) };
        assert!(!lobby.switch(Some("W-Nine"), None, false) && lobby.enabled && lobby.on.is_empty());
        assert!(lobby.switch(None, None, false) && !lobby.enabled && lobby.on.is_empty());
        // Without a scope the switch is `enabled`, as before; an old config's entry reads as unscoped.
        let mut plain = ModRef::new("clock", false);
        plain.switch(None, None, true);
        assert!(plain.enabled && plain.on.is_empty());
        let old: ModRef = serde_json::from_str(r#"{"name": "clock", "enabled": true}"#).unwrap();
        assert_eq!(old, ModRef::new("clock", true));
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"name":"clock","enabled":true}"#);
    }

    /// A Menu Size step moves to the same step of a new window (the last there is, else the window's); any other
    /// size stays.
    #[test]
    fn ui_step_follows_the_window() {
        let ui_90 = ui_steps([1280, 800])[1].1;
        assert_eq!(ui_90, [1152, 720]);
        assert_eq!(ui_step_moved([1280, 800], [2560, 1440], ui_90), Some([2304, 1296]));
        // 600 lines (75 %) of 800; 640x480 has no steps of 512 lines.
        assert_eq!(ui_step_moved([1280, 800], [1920, 1080], [960, 600]), Some([1440, 810]));
        assert_eq!(ui_step_moved([1280, 800], [640, 480], [960, 600]), Some([0, 0]));
        assert_eq!(ui_step_moved([2560, 1440], [1280, 800], ui_steps([2560, 1440])[8].1), Some([832, 520]));
        assert_eq!(ui_step_moved([1280, 800], [1920, 1080], [1000, 700]), None);
        assert_eq!(ui_step_moved([1280, 800], [1920, 1080], [0, 0]), None);
    }

    /// After a patch the lobby gets the patched files' version; a newer or hand-written saved one stays.
    #[test]
    fn client_version_follows_the_applied_patch() {
        let base = std::env::temp_dir().join(format!("vana-config-version-{}", std::process::id()));
        let root = base.join("FINAL FANTASY XI");
        std::fs::create_dir_all(&root).unwrap();
        let mut c = Config { game_dir: base.clone(), client_version: "30261006_0".into(), ..Config::default() };
        assert!(!c.follow_applied_version() && c.client_version == "30261006_0");
        let stamp = |v: &str| {
            let text = format!(
                "file ROM/0/0.DAT {{\n30261006_0 1 1 1 30261006_0/Direct/ROM/0/0.DAT.slc 5\n{v} 2 2 2 {v}/Direct/ROM/0/0.DAT.slc 6\n}}\nend\n"
            );
            std::fs::write(root.join(crate::patch::STAMP_FILE), text).unwrap();
        };
        stamp("30261102_0");
        assert!(c.follow_applied_version());
        assert_eq!(c.client_version, "30261102_0");
        c.client_version = "30270101_0".into();
        assert!(!c.follow_applied_version() && c.client_version == "30270101_0");
        c.client_version = "custom".into();
        assert!(!c.follow_applied_version() && c.client_version == "custom");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The first key or value of `a` that `b` lacks or changes (objects compared key by key, recursively).
    fn lost(a: &serde_json::Value, b: &serde_json::Value, at: &str) -> Option<String> {
        match (a, b) {
            (serde_json::Value::Object(a), serde_json::Value::Object(b)) => a.iter().find_map(|(k, v)| {
                // A panel's old dock is saved as its anchor.
                if k == "dock" && (v.is_null() || b.contains_key("anchor")) {
                    return None;
                }
                b.get(k).map_or_else(|| Some(format!("{at}.{k} dropped")), |w| lost(v, w, &format!("{at}.{k}")))
            }),
            (serde_json::Value::Array(a), serde_json::Value::Array(b)) if a.len() == b.len() => {
                a.iter().zip(b).enumerate().find_map(|(i, (v, w))| lost(v, w, &format!("{at}[{i}]")))
            }
            _ => (a != b).then(|| format!("{at}: {a} became {b}")),
        }
    }

    /// The config as save writes it, read back (to_value would widen an f32: 0.33 to 0.33000001...).
    fn written(c: &Config) -> serde_json::Value {
        serde_json::from_slice(&serde_json::to_vec_pretty(c).unwrap()).unwrap()
    }

    fn kept(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        lost(a, b, "").inspect(|l| eprintln!("lost: {l}")).is_none()
    }

    /// A newer client's fields, at the top and in a saved login, survive a load and a save.
    #[test]
    fn unknown_fields_kept() {
        let text = r#"{"server": "x", "username": "u", "future": {"a": [1, 2]}, "logins": [{"server": "x", "username": "u", "later": 7}]}"#;
        let mut c: Config = serde_json::from_str(text).unwrap();
        assert_eq!(c.unknown.get("future"), Some(&serde_json::json!({"a": [1, 2]})));
        c.remember_login();
        let out = written(&c);
        assert!(kept(&serde_json::from_str(text).unwrap(), &out), "{out}");
    }

    /// `/updebug`'s view is for this run only: never written, and a saved one (from an older build) is not read.
    #[test]
    fn upscale_debug_not_saved() {
        let c = Config { upscale_debug: 3, ..Config::default() };
        assert!(written(&c).get("upscale_debug").is_none());
        let c: Config = serde_json::from_str(r#"{"upscale_debug": 2}"#).unwrap();
        assert_eq!(c.upscale_debug, 0);
    }

    /// A server's game folder: named by any spelling of the server, used from its login on (not saved as in use), a
    /// folder without game files refused, and dropped with the server's last login.
    #[test]
    fn server_game_folder() {
        let base = std::env::temp_dir().join(format!("vana-serverdir-{}", std::process::id()));
        let own = base.join("own");
        std::fs::create_dir_all(own.join("FINAL FANTASY XI")).unwrap();
        let mut c = Config { game_dir: base.join("main"), server: " Catseye.example ".into(), ..Config::default() };
        c.username = "u".into();
        c.remember_login();
        c.set_server_game_dir("catseye.EXAMPLE", Some(own.clone()));
        assert_eq!(c.server_game_dir("Catseye.example"), Some(own.as_path()));
        assert!(c.enter_server_game_dir().is_err_and(|e| e.contains("No game files")));
        assert_eq!(c.ffxi_dir(), base.join("main").join("FINAL FANTASY XI"));
        std::fs::write(own.join("FINAL FANTASY XI").join("VTABLE.DAT"), b"").unwrap();
        assert!(c.enter_server_game_dir().is_err_and(|e| e.contains("FTABLE.DAT missing")));
        std::fs::write(own.join("FINAL FANTASY XI").join("FTABLE.DAT"), b"").unwrap();
        // The DATs without the DLL: refused too, the login's folder unchanged.
        assert!(c.enter_server_game_dir().is_err_and(|e| e.contains("FFXiMain.dll missing")));
        assert_eq!(c.ffxi_dir(), base.join("main").join("FINAL FANTASY XI"));
        std::fs::write(own.join("FINAL FANTASY XI").join("FFXiMain.dll"), b"").unwrap();
        assert_eq!(c.enter_server_game_dir(), Ok(()));
        assert_eq!(c.ffxi_dir(), own.join("FINAL FANTASY XI"));
        assert_eq!(c.main_ffxi_dir(), base.join("main").join("FINAL FANTASY XI"));
        let out = written(&c);
        assert!(out.get("login_game_dir").is_none() && out["server_game_dirs"]["catseye.example"].is_string(), "{out}");
        // Another server: game_dir's files again.
        c.server = "127.0.0.1".into();
        assert_eq!(c.enter_server_game_dir(), Ok(()));
        assert_eq!(c.ffxi_dir(), base.join("main").join("FINAL FANTASY XI"));
        c.forget_login("CATSEYE.example", Some("u"));
        assert!(c.server_game_dirs.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The older Depth of Field levels (Subtle, Strong) both become the most there is now, once; Off and a value set
    /// since stay.
    #[test]
    fn dof_from_older_key() {
        let load = |json: &str| {
            let mut c: Config = serde_json::from_str(json).unwrap();
            let moved = c.migrate_dof();
            (c.depth_of_field, moved, c.unknown.contains_key("dof"))
        };
        assert_eq!(load("{}"), (0, false, false));
        assert_eq!(load(r#"{"dof": 0}"#), (0, false, false));
        assert_eq!(load(r#"{"dof": 1}"#), (100, true, false));
        assert_eq!(load(r#"{"dof": 2}"#), (100, true, false));
        assert_eq!(load(r#"{"dof": 2, "depth_of_field": 40}"#), (40, false, false));
        assert_eq!(load(r#"{"depth_of_field": 250}"#), (100, false, false));
        assert_eq!(load(r#"{"dof": "Strong"}"#), (0, false, false));
        // Saved without the older key: an Off set since stays off at the next load.
        let mut c: Config = serde_json::from_str(r#"{"dof": 1}"#).unwrap();
        c.migrate_dof();
        c.depth_of_field = 0;
        let mut again: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(!again.migrate_dof());
        assert_eq!(again.depth_of_field, 0);
    }

    /// An older config's Material Maps strengths load as On; its last-strength key is kept as it was.
    #[test]
    fn material_maps_from_older_strengths() {
        for (old, now) in [(0, 0), (1, 1), (2, 1), (3, 1)] {
            let mut c: Config =
                serde_json::from_str(&format!(r#"{{"material_maps": {old}, "material_maps_last": 2}}"#)).unwrap();
            c.migrate_material_maps();
            assert_eq!(c.material_maps, now, "{old}");
            assert_eq!(c.unknown.get("material_maps_last"), Some(&serde_json::json!(2)));
        }
    }

    /// A config from before Enhanced Graphics takes Shadows and Lighting from the keys they replace, once; a new one
    /// and one already moved keep theirs.
    #[test]
    fn enhanced_from_older_keys() {
        let load = |json: &str| {
            let mut c: Config = serde_json::from_str(json).unwrap();
            c.migrate_enhanced();
            (c.shadows, c.lighting, c.draw_distance, c.enhanced_migrated)
        };
        // What the older defaults left starts at Retail; what the player chose stays.
        assert_eq!(load("{}"), (0, 0, 100, true));
        assert_eq!(load(r#"{"lamp_lights": true, "smooth_lights": false, "draw_distance": 0}"#), (0, 0, 100, true));
        assert_eq!(load(r#"{"smooth_lights": true}"#), (0, 1, 100, true));
        assert_eq!(load(r#"{"draw_distance": 200}"#), (0, 0, 200, true));
        for (map, level) in [(1024, 1), (2048, 2), (4096, 3)] {
            let j = format!(r#"{{"actor_shadows": 1, "shadow_map": {map}}}"#);
            assert_eq!(load(&j), (level, 0, 100, true));
        }
        assert_eq!(load(r#"{"actor_shadows": 0, "shadow_map": 4096}"#), (0, 0, 100, true));
        assert_eq!(load(r#"{"world_shadows": 1}"#), (1, 0, 100, true));
        assert_eq!(load(r#"{"world_shadows": 2}"#), (3, 0, 100, true));
        // The higher of the two.
        assert_eq!(load(r#"{"actor_shadows": 1, "shadow_map": 2048, "world_shadows": 1}"#), (2, 0, 100, true));
        // Moved already: the keys keep what the player set since.
        assert_eq!(
            load(r#"{"enhanced_migrated": true, "world_shadows": 2, "shadows": 0, "lighting": 1, "draw_distance": 0}"#),
            (0, 1, 0, true)
        );
        let mut fresh = Config::default();
        assert!(!fresh.migrate_enhanced());
        assert_eq!((fresh.shadows, fresh.lighting, fresh.draw_distance), (0, 0, 100));
        // The older keys are no longer written by a new config; an old one's are saved back as they were.
        let out = written(&fresh);
        for k in ["lamp_lights", "smooth_lights", "actor_shadows", "shadow_map", "world_shadows"] {
            assert!(out.get(k).is_none(), "{k}: {out}");
        }
        let mut old: Config = serde_json::from_str(r#"{"actor_shadows": 1, "world_shadows": 2}"#).unwrap();
        old.migrate_enhanced();
        let out = written(&old);
        assert_eq!(
            (out["actor_shadows"].as_u64(), out["world_shadows"].as_u64(), out["shadows"].as_u64()),
            (Some(1), Some(2), Some(3))
        );
    }

    /// The real config (when there is one) loses nothing through a load and a save (read only).
    #[test]
    fn real_config_round_trips() {
        let Ok(b) = std::fs::read(config_path()) else { return };
        let Ok(before) = serde_json::from_slice::<serde_json::Value>(&b) else { return };
        let c: Config = serde_json::from_slice(&b).expect("the config parses");
        assert!(kept(&before, &written(&c)));
    }

    /// Only a config copy (FFXI_CONFIG) moves the regime folder, so only then is the data dir's read as well.
    #[test]
    fn regime_moved_with_a_config_copy() {
        assert_eq!(super::regime_moved(false), None);
        assert_eq!(super::regime_moved(true), Some(super::data_dir().join("regime")));
    }

    #[test]
    fn expand_github_owner_repo_to_raw_url() {
        let u = super::expand_server_catalogue("arusiasotto/vana-server-catalogue-template", "mods.json").unwrap();
        assert_eq!(
            u,
            "https://raw.githubusercontent.com/arusiasotto/vana-server-catalogue-template/master/catalogue/mods.json"
        );
        let u = super::expand_server_catalogue("org/repo@main", "mods.json").unwrap();
        assert_eq!(u, "https://raw.githubusercontent.com/org/repo/main/catalogue/mods.json");
    }

    #[test]
    fn server_catalogue_url_for_repo_not_local_path() {
        let mut store = super::ServerCatalogues::default();
        store.set(
            "login:example:54030",
            super::ServerCatalogueEntry {
                repo: "arusiasotto/vana-server-catalogue-template".into(),
                ..Default::default()
            },
        );
        let url = store.url_for(&["login:example:54030".into()], "mods.json").unwrap();
        assert!(url.starts_with("https://raw.githubusercontent.com/"));
    }

    #[test]
    fn companion_window_stays_off_until_asked_and_a_close_is_this_run_only() {
        let c = Config::default();
        assert!(!c.companion_window);
        assert!(c.companion_rect.is_none());
        assert!(!c.companion_window_live());
        let mut c = c;
        c.companion_window = true;
        assert!(c.companion_window_live());
        c.companion_suppressed = true;
        assert!(!c.companion_window_live());
        assert!(c.companion_window, "closing does not clear the saved switch");
        c.companion_window = false;
        c.companion_suppressed = false;
        c.companion_cli = true;
        assert!(c.companion_window_live());
    }

    #[test]
    fn name_file_stays_in_its_folder() {
        assert_eq!(name_file("Steven"), "Steven.json");
        assert_eq!(name_file("../x"), "_2e2e2f78.json");
        assert_eq!(name_file("a/b\\c"), "_612f625c63.json");
        assert_eq!(name_file(""), "_.json");
        // Names that differ only in a replaced character keep separate files.
        assert_ne!(name_file("a/b"), name_file("a\\b"));
        assert_eq!(chat_history_path("../x").file_name().unwrap(), "_2e2e2f78.json");
        assert!(device_name("Con") && device_name("nul") && device_name("COM1") && device_name("Lpt9"));
        assert!(!device_name("Conan") && !device_name("Comx") && !device_name("Nine"));
    }
}
