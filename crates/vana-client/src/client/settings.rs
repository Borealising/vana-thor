//! Our Settings and Extras pages (not retail). Settings holds what retail set in the Windows "FINAL FANTASY XI
//! Config" tool before starting (registry names 0000..0043, read by FUN_10016c30) plus our display options;
//! Extras holds the gameplay additions (the add-ons' features), each off until turned on. Both are drawn as the
//! Config pages are (FUN_101144b0 over windowps 465: bullets, fontshp text, the buttons, markers and
//! sliders of conf2win / conf3win), at the pages' place in game and centred in the lobby. Both have several pages,
//! turned as miss00 turns its nations: red arrows (menu frames 25 / 26) at the top corners and the page's name beside
//! the left one (FUN_1022de70).

use super::game_ui::GameUi;
use crate::audio::Ui as Se;
use crate::config::{Config, FRAME_LIMITS};

/// What the pages edit (merged back into the config by the app).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub tool: std::collections::BTreeMap<String, u32>,
    pub frame_limit: u32,
    pub anisotropy: u16,
    pub antialias: u32,
    pub grading: u32,
    pub tone_mapping: u32,
    pub tone_exposure: u32,
    pub tone_white: u32,
    pub upscaler: u32,
    pub upscale_quality: u32,
    pub upscale_sharpness: u32,
    pub neural: bool,
    pub draw_distance: u32,
    pub character_distance: u32,
    pub voyage_distance: u32,
    pub model_detail: u32,
    pub send_interval: u32,
    pub playonline_automation: bool,
    pub move_rate: u32,
    pub party_tp: bool,
    pub lighting: u32,
    pub material_maps: u32,
    pub shadows: u32,
    pub night_shadows: u32,
    pub ssao: bool,
    pub indirect_light: bool,
    pub grass: u32,
    pub grass_height: u32,
    pub grass_width: u32,
    pub grass_range: u32,
    pub grass_plants: std::collections::BTreeMap<String, u32>,
    pub reflections: bool,
    pub water: u32,
    pub bloom: u32,
    pub height_fog: u32,
    pub volumetric_fog: u32,
    pub god_rays: u32,
    pub dof: u32,
    pub wet_ground: u32,
    pub weather_particles: u32,
    pub weather_kinds: u32,
    pub sky_clouds: u32,
    pub sky_cloud_amount: u32,
    pub sky_cloud_speed: u32,
    pub cloud_shadows: u32,
    pub ps2_accuracy: bool,
    pub calm_flashes: bool,
    pub timers_dock: u32,
    pub minimap_dock: u32,
    pub minimap_size: u32,
    pub music: u32,
    pub effects: u32,
    pub retail_aspect: bool,
    pub monitor: String,
    /// The Thor's companion view (config `second_screen`).
    pub second_screen: bool,
    /// Desktop companion window, as the row shows it (config `companion_window`, or off for this run after a close).
    pub companion_window: bool,
    /// The row was changed this visit. A store writes the switch only then, so closing the window (off for this
    /// run) is not saved by leaving Settings untouched. Once set, every later change in the visit is written,
    /// including turning the saved option off while the window is already closed for this run. Closing the
    /// window with its X clears this ([`Self::note_companion_closed`]), so a later change of another row does
    /// not open the window again.
    pub companion_touched: bool,
    /// The companion's GM tab (config `thor_gm_tab`). Off by default.
    pub thor_gm_tab: bool,
    /// The companion's Time tab (config `thor_time_tab`). On by default.
    pub thor_time_tab: bool,
    /// The companion's Progress tab (config `thor_progress_tab`). On by default.
    pub thor_progress_tab: bool,
    /// The companion's Treasure tab (config `thor_treasure_tab`). On by default.
    pub thor_treasure_tab: bool,
    /// Open the Treasure tab when loot arrives (config `thor_open_treasure`). On by default.
    pub thor_open_treasure: bool,
    /// How many items still waiting open Treasure (config `thor_treasure_at`). 1 to 10, default 3.
    pub thor_treasure_at: u8,
    /// Lot and Pass above the bar on every tab (config `thor_loot_bubbles`). On by default.
    pub thor_loot_bubbles: bool,
    /// Battle lines and item drops on All (config `thor_battle_in_all`). Off by default.
    pub thor_battle_in_all: bool,
    /// The companion's Bestiary tab (config `thor_bestiary_tab`). On by default.
    pub thor_bestiary_tab: bool,
    /// The companion's Pets tab (config `thor_pets_tab`). On by default.
    pub thor_pets_tab: bool,
    /// The companion's Blue Magic tab (config `thor_blue_tab`). On by default.
    pub thor_blue_tab: bool,
    /// "Teaches:" on the target card (config `thor_blue_notice`). On by default.
    pub thor_blue_notice: bool,
    /// The companion's Fishing tab (config `thor_fishing_tab`). On by default. The tab stays hidden
    /// until that page is drawn.
    pub thor_fishing_tab: bool,
    /// A tap on a Pets row runs the command (config `thor_pets_tap`). On by default.
    pub thor_pets_tap: bool,
    /// A card while a monster is targeted (config `thor_target_card`). On by default.
    pub thor_target_card: bool,
    /// Hotbars' crossbar on the game screen (config `thor_crossbar_top`). Off by default.
    pub thor_crossbar_top: bool,
    /// Names on the companion's map (config `thor_map_names`). On by default.
    pub thor_map_names: bool,
    /// Shade where each kind has been seen (config `thor_map_habitats`). Off hides the shade. Off by default.
    pub thor_map_habitats: bool,
    /// A guide line along walkable ground (config `thor_map_guide`). On by default.
    pub thor_map_guide: bool,
    /// The pinned quest line on the top screen (config `thor_quest_pin`). On by default.
    pub thor_quest_pin: bool,
    /// 0 Select+R3, 1 Select held (config `thor_focus_combo`).
    pub thor_focus_combo: u8,
    /// Swipe to type on the companion keyboard (config `thor_swipe`). On by default.
    pub thor_swipe: bool,
    /// The Keyboard tab uses Android's keyboard (config `thor_android_keyboard`). Off by default.
    pub thor_android_keyboard: bool,
    /// vana-thor's daily check for a newer release (config `thor_update_check`). On by default.
    pub thor_update_check: bool,
    /// The check also offers pre-releases (config `thor_update_prerelease`). Off by default.
    pub thor_update_prerelease: bool,
    pub gpu: String,
    pub cursor_size: u32,
    pub keys_hide_cursor: bool,
    pub modern_ui: bool,
    pub modern_scale: u32,
    pub modern_opacity: u32,
    pub modern_theme: String,
    /// The mod packs in priority order (the Mods page; config `mods`).
    pub mods: Vec<crate::config::ModRef>,
    /// UI Setup's Reset pressed: this character's modern panels go back to where they start; its From: the setup
    /// in SettingsUi::profiles copied in (neither kept).
    pub reset_places: bool,
    pub copy_ui: Option<usize>,
    /// Edit Layout pressed: the layout editor opens.
    pub edit_layout: bool,
    /// A game controller read (config gamepad), and its sticks' dead zone in % of full (gamepad_deadzone).
    pub gamepad: bool,
    pub gamepad_dead: u32,
    /// Mouse drag camera speed in % (config mouse_camera_speed).
    pub mouse_camera_speed: u32,
    /// Our mixer's shares in % (config world_volume, ambient_volume, interface_volume).
    pub world_volume: u32,
    pub ambient_volume: u32,
    pub interface_volume: u32,
}

impl Settings {
    pub fn of(c: &Config) -> Self {
        let pct = |v: f32| (v.clamp(0.0, 1.0) * 100.0).round() as u32;
        Self {
            tool: c.tool.clone(),
            frame_limit: c.frame_limit,
            anisotropy: c.anisotropy,
            antialias: c.antialias,
            grading: c.grading,
            tone_mapping: c.tone_mapping,
            // As drawn (crate::enhanced): a hand-edited value outside the rows' range shows clamped.
            tone_exposure: c.tone_exposure.clamp(50, 200),
            tone_white: c.tone_white.clamp(150, 400),
            upscaler: c.upscaler,
            upscale_quality: c.upscale_quality,
            upscale_sharpness: c.upscale_sharpness,
            neural: c.neural,
            draw_distance: c.draw_distance,
            character_distance: c.character_distance,
            voyage_distance: c.voyage_distance,
            model_detail: c.model_detail,
            send_interval: c.send_interval,
            playonline_automation: c.playonline_automation,
            move_rate: c.move_rate,
            party_tp: c.party_tp,
            lighting: c.lighting,
            material_maps: c.material_maps,
            shadows: c.shadows,
            night_shadows: c.night_shadows,
            ssao: c.ssao,
            indirect_light: c.indirect_light,
            grass: c.grass,
            grass_height: c.grass_height,
            grass_width: c.grass_width,
            grass_range: c.grass_range,
            grass_plants: c.grass_plants.clone(),
            reflections: c.reflections,
            water: c.water,
            bloom: c.bloom,
            height_fog: c.height_fog,
            volumetric_fog: c.volumetric_fog,
            god_rays: c.god_rays,
            dof: c.depth_of_field,
            wet_ground: c.wet_ground,
            weather_particles: c.weather_particles,
            weather_kinds: c.weather_kinds,
            sky_clouds: c.sky_clouds,
            sky_cloud_amount: c.sky_cloud_amount,
            sky_cloud_speed: c.sky_cloud_speed,
            cloud_shadows: c.cloud_shadows,
            ps2_accuracy: c.ps2_accuracy,
            calm_flashes: c.calm_flashes,
            timers_dock: c.timers_dock,
            minimap_dock: c.minimap_dock,
            minimap_size: c.minimap_size,
            // The game's volumes (Gameplay page, config 10 / 9; the lobby's 0xa8): set by the opener.
            music: 100,
            effects: 100,
            retail_aspect: c.retail_aspect,
            monitor: c.monitor.clone(),
            second_screen: c.second_screen,
            companion_window: c.companion_window_live(),
            companion_touched: false,
            thor_gm_tab: c.thor_gm_tab,
            thor_time_tab: c.thor_time_tab,
            thor_progress_tab: c.thor_progress_tab,
            thor_treasure_tab: c.thor_treasure_tab,
            thor_open_treasure: c.thor_open_treasure,
            thor_treasure_at: c.thor_treasure_at.clamp(1, 10),
            thor_loot_bubbles: c.thor_loot_bubbles,
            thor_battle_in_all: c.thor_battle_in_all,
            thor_bestiary_tab: c.thor_bestiary_tab,
            thor_pets_tab: c.thor_pets_tab,
            thor_blue_tab: c.thor_blue_tab,
            thor_blue_notice: c.thor_blue_notice,
            thor_fishing_tab: c.thor_fishing_tab,
            thor_pets_tap: c.thor_pets_tap,
            thor_target_card: c.thor_target_card,
            thor_crossbar_top: c.thor_crossbar_top,
            thor_map_names: c.thor_map_names,
            thor_map_habitats: c.thor_map_habitats,
            thor_map_guide: c.thor_map_guide,
            thor_quest_pin: c.thor_quest_pin,
            thor_focus_combo: c.thor_focus_combo,
            thor_swipe: c.thor_swipe,
            thor_android_keyboard: c.thor_android_keyboard,
            thor_update_check: c.thor_update_check,
            thor_update_prerelease: c.thor_update_prerelease,
            gpu: c.gpu.clone(),
            cursor_size: c.cursor_size,
            keys_hide_cursor: c.keys_hide_cursor,
            modern_ui: c.modern_ui,
            modern_scale: c.modern_scale,
            modern_opacity: pct(c.modern_opacity),
            modern_theme: c.modern_theme.clone(),
            mods: crate::modpack::merged(&c.mods, &crate::modpack::folders()),
            reset_places: false,
            copy_ui: None,
            edit_layout: false,
            gamepad: c.gamepad,
            gamepad_dead: (c.gamepad_deadzone * 100.0).round() as u32,
            mouse_camera_speed: c.mouse_camera_speed,
            world_volume: c.world_volume.min(100),
            ambient_volume: c.ambient_volume.min(100),
            interface_volume: c.interface_volume.min(100),
        }
    }

    /// The companion window was closed with its X. This visit must not open it again until the row changes.
    pub fn note_companion_closed(&mut self) {
        self.companion_touched = false;
    }

    pub fn store(&self, c: &mut Config) {
        c.monitor = self.monitor.clone();
        c.second_screen = self.second_screen;
        if self.companion_touched {
            c.companion_window = self.companion_window;
            c.companion_suppressed = false;
            if !self.companion_window {
                c.companion_cli = false;
            }
        }
        c.thor_gm_tab = self.thor_gm_tab;
        c.thor_time_tab = self.thor_time_tab;
        c.thor_progress_tab = self.thor_progress_tab;
        c.thor_treasure_tab = self.thor_treasure_tab;
        c.thor_open_treasure = self.thor_open_treasure;
        c.thor_treasure_at = self.thor_treasure_at.clamp(1, 10);
        c.thor_loot_bubbles = self.thor_loot_bubbles;
        c.thor_battle_in_all = self.thor_battle_in_all;
        c.thor_bestiary_tab = self.thor_bestiary_tab;
        c.thor_pets_tab = self.thor_pets_tab;
        c.thor_blue_tab = self.thor_blue_tab;
        c.thor_blue_notice = self.thor_blue_notice;
        c.thor_fishing_tab = self.thor_fishing_tab;
        c.thor_pets_tap = self.thor_pets_tap;
        c.thor_target_card = self.thor_target_card;
        c.thor_crossbar_top = self.thor_crossbar_top;
        c.thor_map_names = self.thor_map_names;
        c.thor_map_habitats = self.thor_map_habitats;
        c.thor_map_guide = self.thor_map_guide;
        c.thor_quest_pin = self.thor_quest_pin;
        c.thor_focus_combo = self.thor_focus_combo;
        c.thor_swipe = self.thor_swipe;
        c.thor_android_keyboard = self.thor_android_keyboard;
        c.thor_update_check = self.thor_update_check;
        c.thor_update_prerelease = self.thor_update_prerelease;
        c.gpu = self.gpu.clone();
        c.tool = self.tool.clone();
        c.frame_limit = self.frame_limit;
        c.anisotropy = self.anisotropy;
        c.antialias = self.antialias;
        c.grading = self.grading;
        c.tone_mapping = self.tone_mapping;
        c.tone_exposure = self.tone_exposure;
        c.tone_white = self.tone_white;
        c.upscaler = self.upscaler;
        c.upscale_quality = self.upscale_quality;
        c.upscale_sharpness = self.upscale_sharpness;
        c.neural = self.neural;
        c.draw_distance = self.draw_distance;
        c.character_distance = self.character_distance;
        c.voyage_distance = self.voyage_distance;
        c.model_detail = self.model_detail;
        c.send_interval = self.send_interval;
        c.playonline_automation = self.playonline_automation;
        c.move_rate = self.move_rate;
        c.party_tp = self.party_tp;
        c.lighting = self.lighting;
        c.material_maps = self.material_maps;
        c.shadows = self.shadows;
        c.night_shadows = self.night_shadows;
        c.ssao = self.ssao;
        c.indirect_light = self.indirect_light;
        c.grass = self.grass;
        c.grass_height = self.grass_height;
        c.grass_width = self.grass_width;
        c.grass_range = self.grass_range;
        c.grass_plants = self.grass_plants.clone();
        c.reflections = self.reflections;
        c.water = self.water;
        c.bloom = self.bloom;
        c.height_fog = self.height_fog;
        c.volumetric_fog = self.volumetric_fog;
        c.god_rays = self.god_rays;
        c.depth_of_field = self.dof;
        c.wet_ground = self.wet_ground;
        c.weather_particles = self.weather_particles;
        c.weather_kinds = self.weather_kinds;
        c.sky_clouds = self.sky_clouds;
        c.sky_cloud_amount = self.sky_cloud_amount;
        c.sky_cloud_speed = self.sky_cloud_speed;
        c.cloud_shadows = self.cloud_shadows;
        c.ps2_accuracy = self.ps2_accuracy;
        c.calm_flashes = self.calm_flashes;
        c.timers_dock = self.timers_dock;
        c.minimap_dock = self.minimap_dock;
        c.minimap_size = self.minimap_size;
        c.retail_aspect = self.retail_aspect;
        c.cursor_size = self.cursor_size;
        c.keys_hide_cursor = self.keys_hide_cursor;
        c.modern_ui = self.modern_ui;
        c.modern_scale = self.modern_scale;
        c.modern_opacity = self.modern_opacity as f32 / 100.0;
        c.modern_theme = self.modern_theme.clone();
        c.mods = self.mods.clone();
        c.gamepad = self.gamepad;
        c.gamepad_deadzone = self.gamepad_dead as f32 / 100.0;
        c.mouse_camera_speed = self.mouse_camera_speed;
        c.world_volume = self.world_volume;
        c.ambient_volume = self.ambient_volume;
        c.interface_volume = self.interface_volume;
    }
}

/// The Graphics Quality row's reading when the rows match no preset (shown, never picked).
const CUSTOM: u32 = crate::enhanced::PRESETS.len() as u32;

/// The rows a Graphics Quality preset sets (crate::enhanced::Preset; the struct literal fails to build when it gains a
/// field not named here).
macro_rules! preset_rows {
    ($($f:ident),* $(,)?) => {
        impl Settings {
            /// The rows' values as a preset.
            fn preset(&self) -> crate::enhanced::Preset {
                crate::enhanced::Preset { $($f: self.$f),* }
            }

            /// A preset picked: its rows set, the others kept.
            fn set_preset(&mut self, p: crate::enhanced::Preset) {
                $(self.$f = p.$f;)*
            }
        }
    };
}
preset_rows!(
    lighting,
    indirect_light,
    shadows,
    night_shadows,
    ssao,
    reflections,
    water,
    bloom,
    height_fog,
    volumetric_fog,
    god_rays,
    wet_ground,
    antialias,
    grass,
    draw_distance,
    model_detail,
    weather_particles,
    sky_clouds,
);

impl Settings {
    /// The Graphics Quality row: the preset the rows match, else CUSTOM.
    fn quality(&self) -> u32 {
        let now = self.preset();
        crate::enhanced::PRESETS.iter().position(|p| *p == now).map_or(CUSTOM, |i| i as u32)
    }
}

/// Which page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Settings,
    Extras,
}

/// When a change shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When {
    Now,
    NextZone,
    Restart,
}

#[derive(Clone, Copy, Debug)]
enum Val {
    Tool(&'static str),
    /// Width / height names; the choices are sizes.
    Size(&'static str, &'static str, Sizes),
    Gamma,
    FrameLimit,
    Aniso,
    Antialias,
    Grading,
    ToneMapping,
    ToneExposure,
    ToneWhite,
    /// The upscaler and its quality in one: 0 off, 1..5 FSR 3.1 at quality 0..4, 6 the external engine, 7..10 FSR 1
    /// at quality 1..4, 11..15 DLSS at quality 0..4.
    Upscaler,
    UpscaleSharpness,
    /// Config `neural`: Unavailable (and left as it is) while upscale::neural_status says it cannot run.
    Neural,
    DrawDistance,
    /// Config `character_distance` / `voyage_distance` (enhanced::SAME_DISTANCE: Same).
    CharacterDistance,
    VoyageDistance,
    /// Config `model_detail`.
    ModelDetail,
    SendRate,
    PlayOnlineAutomation,
    MoveRate,
    PartyTp,
    MaterialMaps,
    /// Enhanced Graphics' Graphics Quality: the preset (crate::enhanced::PRESETS) the rows match, else CUSTOM; not saved.
    Quality,
    /// Enhanced Graphics' Lighting (config `lighting`).
    Lighting,
    /// Enhanced Graphics' Shadows (config `shadows`).
    Shadows,
    /// Enhanced Graphics' Night Shadows (config `night_shadows`).
    NightShadows,
    Ssao,
    /// Enhanced Graphics' Indirect Light (config `indirect_light`).
    IndirectLight,
    /// Enhanced Graphics' Grass (config `grass`).
    Grass,
    /// Its blades' size (config `grass_height`, `grass_width`).
    GrassHeight,
    GrassWidth,
    /// How far it reaches (config `grass_range`).
    GrassRange,
    /// How much of it a plant of grasslib::PLANTS is (config `grass_plants`).
    GrassPlant(usize),
    Reflections,
    /// Enhanced Graphics' Water (config `water`).
    Water,
    Bloom,
    HeightFog,
    /// Enhanced Graphics' Volumetric Fog (config `volumetric_fog`).
    VolumetricFog,
    GodRays,
    Dof,
    WetGround,
    /// Enhanced Graphics' Weather Particles (config `weather_particles`).
    WeatherParticles,
    /// One kind of them (config `weather_kinds`, bit n render::weatherfx::LOOKS[n]).
    WeatherKind(usize),
    /// Enhanced Graphics' Sky (config `sky_clouds`), Cloud Amount and Cloud Speed (`sky_cloud_amount`,
    /// `sky_cloud_speed`, percent).
    SkyClouds,
    SkyCloudAmount,
    SkyCloudSpeed,
    /// Enhanced Graphics' Cloud Shadows (config `cloud_shadows`).
    CloudShadows,
    /// Enhanced Graphics' PS2 Accuracy (config `ps2_accuracy`), on the Effects page.
    Ps2Accuracy,
    /// Calm Flashes (config `calm_flashes`), on the Effects page.
    CalmFlashes,
    TimersDock,
    MinimapDock,
    MinimapSize,
    Music,
    Effects,
    RetailAspect,
    CursorSize,
    KeysHideCursor,
    /// The monitor for full screen, from the list the app passes in.
    Monitor,
    /// The Thor's second display (config `second_screen`).
    SecondScreen,
    /// Desktop: the companion in a second window (config `companion_window`).
    #[cfg(not(target_os = "android"))]
    CompanionWindow,
    /// The companion's GM tab (config `thor_gm_tab`).
    GmTab,
    /// The companion's Time tab (config `thor_time_tab`).
    TimeTab,
    /// The companion's Progress tab (config `thor_progress_tab`).
    ProgressTab,
    /// The companion's Treasure tab (config `thor_treasure_tab`).
    TreasureTab,
    /// Open the Treasure tab when enough items are still waiting (config `thor_open_treasure`).
    OpenTreasure,
    /// How many of those items open it (config `thor_treasure_at`). 1 to 10.
    TreasureAt,
    /// Lot and Pass above the bar while loot is waiting (config `thor_loot_bubbles`).
    LootBubbles,
    /// Battle lines and item drops on the All channel (config `thor_battle_in_all`).
    BattleInAll,
    /// The companion's Bestiary tab (config `thor_bestiary_tab`).
    BestiaryTab,
    /// The companion's Pets tab (config `thor_pets_tab`).
    PetsTab,
    /// The companion's Blue Magic tab (config `thor_blue_tab`).
    BlueTab,
    /// "Teaches:" on the target card (config `thor_blue_notice`).
    BlueNotice,
    /// The companion's Fishing tab (config `thor_fishing_tab`).
    FishingTab,
    /// A tap on a Pets row runs the command (config `thor_pets_tap`).
    PetsTap,
    /// A card while a monster is targeted (config `thor_target_card`).
    TargetCard,
    /// Hotbars' crossbar on the game screen (config `thor_crossbar_top`).
    CrossbarTop,
    /// Names on the companion's map (config `thor_map_names`).
    MapNames,
    /// Shade where each monster kind has been seen (config `thor_map_habitats`).
    MapHabitats,
    /// Clears habitat marks. Not stored. 1 this zone, 2 every zone.
    HabitatReset,
    /// A straight line to a pin or a tracked target (config `thor_map_guide`).
    MapGuide,
    /// The pinned quest's next step under the help line (config `thor_quest_pin`).
    QuestPin,
    /// Select+R3, or Select held, moves the pad to the companion.
    FocusCombo,
    /// Swipe to type on the companion keyboard (config `thor_swipe`).
    Swipe,
    /// The Keyboard tab: the companion's keys or Android's keyboard (config `thor_android_keyboard`).
    AndroidKeyboard,
    /// vana-thor's daily check for a newer release (config `thor_update_check`).
    UpdateCheck,
    /// The check also offers pre-releases (config `thor_update_prerelease`).
    UpdatePre,
    /// Android: write a redacted diagnostics or config file. Not stored. 1 diagnostics, 2 config.
    Export,
    /// The graphics adapter ("Default" then the app's list).
    Gpu,
    ModernUi,
    ModernScale,
    ModernOpacity,
    ModernTheme,
    EditLayout,
    ResetPlaces,
    Gamepad,
    PadDeadZone,
    MouseCamSpeed,
    /// Our mixer's shares (config world_volume, ambient_volume, interface_volume).
    WorldVolume,
    AmbientVolume,
    InterfaceVolume,
    /// A Lua mod's declared setting: its row on the mod's page (docs/lua-mods.md 4.12).
    Mod(usize),
    /// A bundled mod's setting on one of our Extras tabs (`SettingsUi::tab_rows`).
    Tabbed(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sizes {
    Window,
    Background,
    Ui,
}

#[derive(Clone, Copy)]
struct SRow {
    label: &'static str,
    help: &'static str,
    val: Val,
    /// Named choices (value, label); empty for sizes and numbers. Up to three are buttons, more a slider.
    choices: &'static [(u32, &'static str)],
    when: When,
}

/// A row as the page uses it: a static table's, or a mod setting's.
#[derive(Clone)]
struct Row {
    label: String,
    help: String,
    val: Val,
    choices: Vec<(u32, String)>,
    when: When,
}

impl From<&SRow> for Row {
    fn from(r: &SRow) -> Self {
        Row {
            label: r.label.into(),
            help: r.help.into(),
            val: r.val,
            choices: r.choices.iter().filter(|c| offered(r.val, c.0)).map(|c| (c.0, c.1.to_string())).collect(),
            when: r.when,
        }
    }
}

/// Whether a row's choice is offered on this device: Upscaling leaves out FSR 3.1 (1..5) and External (6) where they
/// can't run (GL / GLES, small limits, no engine), so FSR 1 is what such a device gets, and DLSS (11..15) but on an
/// NVIDIA RTX GPU on Vulkan with the runtime, in a `dlss` build.
fn offered(v: Val, x: u32) -> bool {
    use crate::render::upscale::status;
    !matches!(v, Val::Upscaler)
        || offered_on(status(1).is_ok(), status(2).is_ok(), status(crate::render::upscale::dlss::DLSS).is_ok(), x)
}

/// `fsr3` / `external` / `dlss`: whether those run here (render::upscale::status).
fn offered_on(fsr3: bool, external: bool, dlss: bool, upscaling: u32) -> bool {
    match upscaling {
        1..=5 => fsr3,
        6 => external,
        11..=15 => dlss,
        _ => true,
    }
}

/// A Lua mod's page on Extras: its declared settings that buttons and sliders can show.
#[derive(Clone, Debug)]
pub struct ModPage {
    pub id: String,
    pub name: String,
    pub rows: Vec<ModRow>,
}

/// A mod setting: its key, heading, help, the choices (label, value) and the one that holds.
#[derive(Clone, Debug)]
pub struct ModRow {
    pub key: String,
    pub label: String,
    pub help: String,
    pub choices: Vec<(String, serde_json::Value)>,
    pub at: usize,
    /// One of our Extras tabs it shows on (a bundled mod's, in the rows of the extra it replaces), at row `place`.
    pub tab: String,
    pub place: Option<usize>,
    pub place_modern: Option<usize>,
    /// The interface sound its value is an offset from, played as the value changes (manifest `preview_sound`).
    pub preview: Option<u32>,
    /// How it changes: from its choices, or edited (a text, colour or key setting: its one choice holds the value).
    pub edit: Edit,
}

/// How a mod setting changes. Only the Mods window edits; the Extras pages show the chosen ones.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Edit {
    #[default]
    Choice,
    /// `string`: typed.
    Text,
    /// `colour`: typed as #RRGGBB, or picked.
    Colour,
    /// `key`: the next key pressed (with its modifiers).
    Key,
}

const OFF_ON: &[(u32, &str)] = &[(1, "ON"), (0, "OFF")];

/// Open Treasure at N drops. Ten choices, so the row is a slider.
const TREASURE_AT: &[(u32, &str)] =
    &[(1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5"), (6, "6"), (7, "7"), (8, "8"), (9, "9"), (10, "10")];
/// Our mixer's sliders: 0..100% in 5% steps.
const MIX: &[(u32, &str)] = &[
    (0, "0%"),
    (5, "5%"),
    (10, "10%"),
    (15, "15%"),
    (20, "20%"),
    (25, "25%"),
    (30, "30%"),
    (35, "35%"),
    (40, "40%"),
    (45, "45%"),
    (50, "50%"),
    (55, "55%"),
    (60, "60%"),
    (65, "65%"),
    (70, "70%"),
    (75, "75%"),
    (80, "80%"),
    (85, "85%"),
    (90, "90%"),
    (95, "95%"),
    (100, "100%"),
];

/// The Neural Rendering row's buttons past On / Off (client/neural.rs): use the DLL a game has, pick a file, open the
/// drop folder, and a button that only shows what is going on.
const NR_USE: u32 = 100;
const NR_PICK: u32 = 101;
const NR_FOLDER: u32 = 102;
const NR_BUSY: u32 = 103;

/// Why the model needs a file from the player (keep all three points: what it is, why we can't ship it, where it is).
const NR_NEEDS: &str = "Neural Rendering runs NVIDIA's DLSS 5 neural rendering network, which vana-client can't distribute: it reads the network's weights from a copy of NVIDIA's nvngx_dlssnr.dll you have (version 310.9.16 or 310.8.0). The DLL is never run. Games with DLSS 5 neural rendering include it.";

/// The Neural Rendering row as its state has it: its buttons and the help after the row's (the engine's sentences
/// as it wrote them). `modern`: the in-game file picker is offered.
fn neural_row(r: &mut Row, modern: bool) {
    use super::neural::State;
    let (state, found, scanning, restart, last) = super::neural::view();
    let on_off = || OFF_ON.iter().map(|c| (c.0, c.1.to_string())).collect::<Vec<_>>();
    let mb = |b: u64| format!("{:.1}", b as f64 / 1_000_000.0);
    let mut help = String::new();
    r.choices = match &state {
        State::Unavailable(e) => {
            help = format!(" Unavailable here: {}", sentence(e));
            vec![(NR_BUSY, "Unavailable".into())]
        }
        State::Absent => {
            help = " Turning it on downloads the engine (12 MB) from this release.".into();
            on_off()
        }
        // The classic page's buttons are narrow: short captions, the rest in the help.
        State::Downloading(done, all) if !modern => {
            help = format!(" Downloading the engine: {} of {} MB.", mb(*done), mb(*all));
            vec![(NR_BUSY, format!("{} / {} MB", mb(*done), mb(*all)))]
        }
        State::Downloading(done, all) => vec![(NR_BUSY, format!("Downloading {} of {} MB", mb(*done), mb(*all)))],
        State::NotInRelease => {
            help = " The engine is not in this release.".into();
            vec![(NR_BUSY, if modern { "Not in This Release" } else { "Not Here" }.into())]
        }
        State::NeedsDll => {
            // Shown: look again for a DLL dropped in (at most every few seconds).
            super::neural::scan_soon();
            help = format!(" {NR_NEEDS}");
            let mut c = Vec::new();
            if let Some(f) = found.first() {
                c.push((NR_USE, if modern { format!("Use the One in {}", f.game) } else { "Use It".into() }));
                if !modern {
                    help += &format!(" Use It: the one in {}.", f.game);
                }
                help += &format!(" {}", sentence(&f.note));
                if found.len() > 1 {
                    let others: Vec<&str> = found[1..].iter().map(|f| f.game.as_str()).collect();
                    help += &format!(" Also in: {}.", others.join(", "));
                }
            } else if scanning {
                help += " Looking in your Steam games...";
            }
            if modern {
                c.push((NR_PICK, "Choose File...".into()));
            }
            c.push((NR_FOLDER, "Open Folder".into()));
            help += &format!(
                " Or put the DLL (or a zip holding it) in {}: it is found there.",
                super::neural::drop_folder().display()
            );
            if let Some(why) = &last {
                help += &format!(" {}", sentence(why));
            }
            c
        }
        State::Making(f) if !modern => {
            help = " Making the model from the DLL.".into();
            vec![(NR_BUSY, format!("Model {:.0}%", f * 100.0))]
        }
        State::Making(f) => vec![(NR_BUSY, format!("Making the Model: {:.0}%", f * 100.0))],
        State::Ready(msg) => {
            if !msg.trim().is_empty() {
                help = format!(" {}", sentence(msg));
            }
            on_off()
        }
        State::Error(msg) => {
            help = format!(" {}", sentence(msg));
            vec![(NR_BUSY, "Not Ready".into())]
        }
    };
    if restart && matches!(state, State::Ready(_) | State::NeedsDll) {
        help += " Downloaded: restart vana-client to turn it on.";
    }
    r.help += &help;
}

/// A row of action buttons (neural_row's setup states), pressed rather than chosen.
fn actions(r: &Row) -> bool {
    matches!(r.val, Val::Neural) && r.choices.iter().any(|c| c.0 >= NR_USE)
}

/// `s` ending in a full stop.
fn sentence(s: &str) -> String {
    let s = s.trim();
    if s.ends_with(['.', '!', '?']) { s.to_string() } else { format!("{s}.") }
}
/// Interface Size: config::MODERN_SCALE in steps of 5.
const MODERN_SCALES: &[(u32, &str)] = &[
    (20, "20%"),
    (25, "25%"),
    (30, "30%"),
    (35, "35%"),
    (40, "40%"),
    (45, "45%"),
    (50, "50%"),
    (55, "55%"),
    (60, "60%"),
    (65, "65%"),
    (70, "70%"),
    (75, "75%"),
    (80, "80%"),
    (85, "85%"),
    (90, "90%"),
    (95, "95%"),
    (100, "100%"),
    (105, "105%"),
    (110, "110%"),
    (115, "115%"),
    (120, "120%"),
    (125, "125%"),
    (130, "130%"),
    (135, "135%"),
    (140, "140%"),
    (145, "145%"),
    (150, "150%"),
];

/// The Target card row. The tap sentence is only there while the Bestiary tab itself is on.
const fn target_card_help(bestiary_tab: bool) -> &'static str {
    if bestiary_tab {
        "Shows a card while a monster is targeted: its name, level, health, and what the Bestiary has recorded. A tap opens the Bestiary card. Off, that card stays hidden."
    } else {
        "Shows a card while a monster is targeted: its name, level, health, and what the Bestiary has recorded. Off, that card stays hidden."
    }
}

const fn row(
    label: &'static str,
    help: &'static str,
    val: Val,
    choices: &'static [(u32, &'static str)],
    when: When,
) -> SRow {
    SRow { label, help, val, choices, when }
}

/// Grass Height and Width.
const GRASS_SIZES: &[(u32, &str)] = &[
    (50, "50%"),
    (75, "75%"),
    (100, "100%"),
    (125, "125%"),
    (150, "150%"),
    (200, "200%"),
    (250, "250%"),
    (300, "300%"),
];

/// Tone Mapping's exposure, in percent of the scene's light.
const TONE_EXPOSURES: &[(u32, &str)] = &[
    (50, "50%"),
    (60, "60%"),
    (70, "70%"),
    (80, "80%"),
    (90, "90%"),
    (100, "100%"),
    (110, "110%"),
    (120, "120%"),
    (130, "130%"),
    (140, "140%"),
    (150, "150%"),
    (175, "175%"),
    (200, "200%"),
];

/// Tone Mapping's white point, in percent of retail's white.
const TONE_WHITES: &[(u32, &str)] = &[
    (150, "150%"),
    (175, "175%"),
    (200, "200%"),
    (225, "225%"),
    (250, "250%"),
    (300, "300%"),
    (350, "350%"),
    (400, "400%"),
];

/// Depth of Field, in percent of the most.
const DOF_AMOUNTS: &[(u32, &str)] = &[
    (0, "Off"),
    (10, "10%"),
    (20, "20%"),
    (30, "30%"),
    (40, "40%"),
    (50, "50%"),
    (60, "60%"),
    (70, "70%"),
    (80, "80%"),
    (90, "90%"),
    (100, "100%"),
];

/// A plant's share of the grass.
const GRASS_SHARES: &[(u32, &str)] = &[
    (0, "0"),
    (10, "10"),
    (20, "20"),
    (30, "30"),
    (40, "40"),
    (50, "50"),
    (60, "60"),
    (70, "70"),
    (80, "80"),
    (90, "90"),
    (100, "100"),
];

/// The Grass Library pages' rows, seven plants a page.
const fn plant_rows<const N: usize>(first: usize) -> [SRow; N] {
    let mut out = [const { row("", "", Val::Grass, GRASS_SHARES, When::Now) }; N];
    let mut k = 0;
    while k < N {
        let p = &crate::grasslib::PLANTS[first + k];
        out[k] = row(p.name, p.help, Val::GrassPlant(first + k), GRASS_SHARES, When::Now);
        k += 1;
    }
    out
}

/// The Weather page's switches, a kind each (render/weatherfx.rs LOOKS).
const fn weather_rows() -> [SRow; crate::render::weatherfx::KINDS] {
    let mut out = [const { row("", "", Val::WeatherParticles, OFF_ON, When::Now) }; crate::render::weatherfx::KINDS];
    let mut k = 0;
    while k < crate::render::weatherfx::KINDS {
        let l = &crate::render::weatherfx::LOOKS[k];
        out[k] = row(l.name, l.help, Val::WeatherKind(k), OFF_ON, When::Now);
        k += 1;
    }
    out
}

/// The rows on other pages that are Enhanced Graphics' (left out on an adapter that can't run it): Anti-aliasing, Tone
/// Mapping and Neural Rendering on Upscaling, Material Maps on Textures, PS2 Accuracy on Effects (Enhanced World holds Graphics Quality in its place).
fn enhanced_row(v: &Val) -> bool {
    matches!(
        v,
        Val::Neural
            | Val::Antialias
            | Val::ToneMapping
            | Val::ToneExposure
            | Val::ToneWhite
            | Val::MaterialMaps
            | Val::Ps2Accuracy
    )
}

const TABS: [&str; 20] = [
    "General",
    "Screen",
    "Textures",
    "Effects",
    "Sound",
    "Misc.",
    "Client",
    "Controls",
    "Enhanced World",
    "Enhanced Effects",
    "Enhanced Scenery",
    "Grass Library 1",
    "Grass Library 2",
    "Grass Library 3",
    "Enhanced Weather",
    "Enhanced Sky",
    "Enhanced Distance",
    "Upscaling",
    "DAT Packs",
    "Mods",
];
/// Enhanced Graphics' pages (crate::enhanced): left out on an adapter that can't run it.
const ENHANCED: [usize; 9] = [8, 9, 10, 11, 12, 13, 14, 15, 16];
/// The DAT Packs and Mods pages (client/modsui.rs): their rows come from the mods folder, not a table.
const PACKS: usize = 18;
const MODS: usize = 19;
const EXTRA_TABS: [&str; 4] = ["Maps", "Timers", "Battle", "Misc."];

#[cfg(not(target_os = "android"))]
const BACKGROUND_HELP: &str = "How sharp the 3D world is drawn. Above the window it is sharper but slower: the world and its effects, Enhanced Graphics' included, are drawn at this size and then shrunk to the window, so the cost grows with the pixel count (twice the width and height is four times the work). Below the window is faster.";
/// Android: every stop is a share of this screen. 100% follows the screen. The others are that percentage of its
/// lines, in the same shape.
#[cfg(target_os = "android")]
const BACKGROUND_HELP: &str = "How sharp the 3D world is drawn. 100% is this screen. Each other step is that share of its lines, in the same shape: 50% draws half as many, 200% draws twice as many. Lower is faster, higher is sharper. Menus and text stay sharp.";

/// Companion rows. Android's classic Screen page holds these too. Desktop's classic pages hold
/// seven rows, so the modern window is where they show there.
/// The off-state line is the same one the Pets page shows (`thor_pets::TAP_HINT`).
const PETS_TAP_HELP: &str = "On by default. A tap runs that one command the way typing it would. Turn this off and the Pets page is view only: a tap does nothing, and Apply is dimmed and says \"Turn on Pet commands on tap\". Two-hour abilities (Astral Flow, Familiar, Overdrive and the like) need a hold either way. With this on, Apply sends the same automaton packets as the equipment window, one a second.";
const COMPANION_ROWS: &[SRow] = &[
    row(
        "GM tab",
        "Shows the GM tab on the companion. Off, that tab is not in the row. The commands only work for a character with GM rights on the server.",
        Val::GmTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Time tab",
        "Shows the Time tab on the companion: Vana'diel time, the moon, this zone's weather, and the fixed boat, airship (each way) and guild hours. Off, that tab is not in the row.",
        Val::TimeTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Progress tab",
        "Shows the Progress tab on the companion: quests and missions, survival guides, and checklists of warps, spells, trusts, key items and skills. Off, that tab is not in the row.",
        Val::ProgressTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Treasure tab",
        "Shows the Treasure tab on the companion: the pool, and Lot and Pass. Loot Rules opens from a button on that tab. Off, that tab is not in the row.",
        Val::TreasureTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Open Treasure on new loot",
        "Switches to the Treasure tab when enough items are still waiting for you, and goes back to the tab you were on when the pool is empty, unless you picked another tab. How many is Open Treasure at N drops. It waits while you are typing or a list is open. Off, the tab stays where you left it. The Treasure tab has to be on.",
        Val::OpenTreasure,
        OFF_ON,
        When::Now,
    ),
    row(
        "Open Treasure at N drops",
        "How many items still waiting for you open the Treasure tab. Fewer leave you on the tab you are on, and Lot and Pass stay on the card above the bar. From 1 to 10. Open Treasure on new loot turns the switch off entirely. The Treasure tab has to be on.",
        Val::TreasureAt,
        TREASURE_AT,
        When::Now,
    ),
    row(
        "Loot buttons on every tab",
        "Shows Lot and Pass on a card above the tab bar while an item in the treasure pool is still waiting, on every tab except Treasure. The buttons act on the oldest item still waiting. Off, those buttons stay on the Treasure tab. Separate from Open Treasure on new loot.",
        Val::LootBubbles,
        OFF_ON,
        When::Now,
    ),
    row(
        "Show battle and loot in All",
        "Battle lines and item drops (finds, lots, obtains, gil found, and items lost) also show on All. Off, they stay on Battle & Loot.",
        Val::BattleInAll,
        OFF_ON,
        When::Now,
    ),
    row(
        "Bestiary tab",
        "Shows the Bestiary tab on the companion: monsters you have seen and defeated. Off, that tab is not in the row.",
        Val::BestiaryTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Pets tab",
        "Shows the Pets tab on the companion when Summoner, Beastmaster or Puppetmaster is your main job or your sub job. The page is the pet and its commands. Off, that tab is not in the row.",
        Val::PetsTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Blue Magic tab",
        "Shows the Blue Magic tab on the companion when Blue Mage is your main job or your sub job. The page is the spell list. Off, that tab is not in the row. Opening it sends nothing.",
        Val::BlueTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Blue Magic notice",
        "On the target card, one line naming a blue spell you have not learned when the monster teaches it. Main Blue Mage only. Off, the card does not say so. On by default.",
        Val::BlueNotice,
        OFF_ON,
        When::Now,
    ),
    row(
        "Fishing tab",
        "Saved for a later build. The tab stays hidden until that page is in. Off, it stays out then too.",
        Val::FishingTab,
        OFF_ON,
        When::Now,
    ),
    row(
        "Pet commands on tap",
        PETS_TAP_HELP,
        Val::PetsTap,
        OFF_ON,
        When::Now,
    ),
    row("Target card", target_card_help(true), Val::TargetCard, OFF_ON, When::Now),
    row(
        "Crossbar on the game screen",
        "In gamepad mode, Hotbars also draws its crossbar on the game screen. Off by default: that window stays hidden, and the companion draws the layer you are holding. LT and RT still run the slots.",
        Val::CrossbarTop,
        OFF_ON,
        When::Now,
    ),
    row(
        "Quest pin",
        "Shows the pinned quest or mission's next step under the help line on the top screen. Off hides that line. The pin is kept.",
        Val::QuestPin,
        OFF_ON,
        When::Now,
    ),
    row(
        "Map names",
        "Names on the companion's map. On shows one name for each kind of monster, on the nearest of its dots, and keeps notable-monster names. Off leaves the dots. A tap on a dot still shows its name.",
        Val::MapNames,
        OFF_ON,
        When::Now,
    ),
    row(
        "Map habitats",
        "Shades the area where each monster kind has been seen on the companion's map. Off hides the shade. The marks are still kept, per zone, either way. A dot's Habitat button shows one kind.",
        Val::MapHabitats,
        OFF_ON,
        When::Now,
    ),
    row(
        "Reset habitats",
        "Forgets where monsters have been seen. This zone clears the zone you are standing in. All zones clears every saved map.",
        Val::HabitatReset,
        &[(1, "This zone"), (2, "All zones")],
        When::Now,
    ),
    row(
        "Guide line",
        "Draws a line on the companion's map from you to a pin or a tracked target, along walkable ground when a path is found. Otherwise a straight line, and the map says so, with the distance and the compass point. It clears when you arrive, or when you tap empty map. Off draws no line.",
        Val::MapGuide,
        OFF_ON,
        When::Now,
    ),
    row(
        "Pad focus",
        "Select+R3 moves the controller between the game and the companion. Select is held back for a moment so that chord can form; releasing it sooner still hides windows. Select held does the same after a longer moment. R3 is first person on its own. B on the companion's top level comes back.",
        Val::FocusCombo,
        &[(0, "Select+R3"), (1, "Select held")],
        When::Now,
    ),
    row(
        "Swipe typing",
        "Drag across letters to enter a word. The next suggestions sit on the preview line. A short tap still types one letter. Off leaves tap typing as it is.",
        Val::Swipe,
        OFF_ON,
        When::Now,
    ),
    #[cfg(target_os = "android")]
    row(
        "Keyboard",
        "The companion's Keyboard tab. Companion draws its own keys. Android shows a text box for the phone's keyboard (Gboard or another); Enter on that keyboard sends the line. Android's keyboard opens on the bottom screen only after a one-time setup on the device; otherwise it opens on the top screen.",
        Val::AndroidKeyboard,
        &[(0, "Companion"), (1, "Android")],
        When::Now,
    ),
    row(
        "Update check",
        "On asks GitHub once a day whether a newer vana-thor release is out (github.com/Cocien/vana-thor) and shows it under Update on the title screen. Update there opens the release page in the browser; nothing is downloaded or installed by the app. No account or device detail is sent. Off asks nothing.",
        Val::UpdateCheck,
        OFF_ON,
        When::Now,
    ),
    row(
        "Test builds",
        "On also offers pre-releases (test builds) in the update check. A build that is itself a test build is offered them either way. Used when Update check is on.",
        Val::UpdatePre,
        OFF_ON,
        When::Now,
    ),
    #[cfg(target_os = "android")]
    row(
        "Export diagnostics",
        "Writes a file in Download. Diagnostics is displays, inputs and recent logs (vana-thor-diagnostics.txt). Config is the settings without passwords, tokens, logins or server addresses (vana-thor-config.json).",
        Val::Export,
        &[(1, "Diagnostics"), (2, "Config")],
        When::Now,
    ),
];

/// Rows only the modern UI's Config page shows (it groups rows by name; no classic page holds them).
const MODERN_ONLY: &[SRow] = &[
    row(
        "Theme",
        "How the modern windows look. Themes are folders or .toml files in the themes folder of vana-client's data (not \
         retail).",
        Val::ModernTheme,
        &[],
        When::Now,
    ),
    row(
        "Edit Layout",
        "Shows every window, open or not, to move them and join them to each other: drop a window's edge on \
         another's to join them, and the group then moves as one. Escape or Done ends it; /uiedit opens it too (not \
         retail).",
        Val::EditLayout,
        &[(1, "Edit")],
        When::Now,
    ),
];

/// `in_game`: the volumes are the Gameplay page's there, so the Sound page leaves them out. `modern`: the minimap's and
/// the Timers' place and size are set by dragging them there, so those rows are left out.
fn rows(kind: Kind, tab: usize, in_game: bool, modern: bool) -> &'static [SRow] {
    use Val::*;
    use When::*;
    const GENERAL: &[SRow] = &[
        #[cfg(not(target_os = "android"))]
        row(
            "Window Mode",
            "Full screen, a window, or a borderless window at your chosen size or the size of your desktop.",
            Tool("0034"),
            &[(0, "Full Screen"), (1, "Windowed"), (2, "Borderless"), (3, "Desktop")],
            Now,
        ),
        row(
            "MIP Mapping",
            "Uses smaller copies of textures on things far away, which stops distant ground and walls from shimmering.",
            Tool("0000"),
            OFF_ON,
            NextZone,
        ),
        // After MIP Mapping: General's first two rows are what `pages_turn` walks (a slider, then a button row
        // whose saved value is the first button). This switch is OFF by default, so it cannot sit on that row.
        #[cfg(not(target_os = "android"))]
        row(
            "Companion window",
            "Opens the companion pages in a second window. Left click is a touch, the wheel scrolls the list under the pointer, and right click is Back. It can sit on another monitor, or on this one beside the game. Closing the window hides it until the next time the game starts, if this stays on. Off leaves the game as one window.",
            CompanionWindow,
            OFF_ON,
            Now,
        ),
        row(
            "Gamma Base",
            "Overall brightness. The Gameplay page's red, green and blue brightness sliders are added on top.",
            Gamma,
            &[],
            Now,
        ),
        row(
            "Mod Automation on PlayOnline",
            "Lets the mods that play for you work while signed in through PlayOnline: Synthesis Amount, Event Rules, Loot Rules, Party Tools, Multibox and Auto Advance. Off, they only act on what you do yourself there. Gear swapping, hotbars and the other mods work either way. Add-ons that play for you are against the game's terms of service.",
            PlayOnlineAutomation,
            OFF_ON,
            Now,
        ),
    ];
    const SCREEN: &[SRow] = &[
        // The Thor's bottom panel. Off dismisses it on the next frame. Desktop has no second display.
        #[cfg(target_os = "android")]
        row(
            "Second screen",
            "Draws the map, equipment and party on another display, such as the bottom screen. Off leaves this app as a single screen (not retail).",
            SecondScreen,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "GM tab",
            "Shows the GM tab on the companion. Off, that tab is not in the row. The commands only work for a character with GM rights on the server.",
            GmTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Time tab",
            "Shows the Time tab on the companion: Vana'diel time, the moon, this zone's weather, and the fixed boat, airship (each way) and guild hours. Off, that tab is not in the row.",
            TimeTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Progress tab",
            "Shows the Progress tab on the companion: quests and missions, survival guides, and checklists of warps, spells, trusts, key items and skills. Off, that tab is not in the row.",
            ProgressTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Treasure tab",
            "Shows the Treasure tab on the companion: the pool, and Lot and Pass. Loot Rules opens from a button on that tab. Off, that tab is not in the row.",
            TreasureTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Open Treasure on new loot",
            "Switches to the Treasure tab when enough items are still waiting for you, and goes back to the tab you were on when the pool is empty, unless you picked another tab. How many is Open Treasure at N drops. It waits while you are typing or a list is open. Off, the tab stays where you left it. The Treasure tab has to be on.",
            OpenTreasure,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Open Treasure at N drops",
            "How many items still waiting for you open the Treasure tab. Fewer leave you on the tab you are on, and Lot and Pass stay on the card above the bar. From 1 to 10. Open Treasure on new loot turns the switch off entirely. The Treasure tab has to be on.",
            TreasureAt,
            TREASURE_AT,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Loot buttons on every tab",
            "Shows Lot and Pass on a card above the tab bar while an item in the treasure pool is still waiting, on every tab except Treasure. The buttons act on the oldest item still waiting. Off, those buttons stay on the Treasure tab. Separate from Open Treasure on new loot.",
            LootBubbles,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Show battle and loot in All",
            "Battle lines and item drops (finds, lots, obtains, gil found, and items lost) also show on All. Off, they stay on Battle & Loot.",
            BattleInAll,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Bestiary tab",
            "Shows the Bestiary tab on the companion: monsters you have seen and defeated. Off, that tab is not in the row.",
            BestiaryTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Pets tab",
            "Shows the Pets tab on the companion when Summoner, Beastmaster or Puppetmaster is your main job or your sub job. The page is the pet and its commands. Off, that tab is not in the row.",
            PetsTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Blue Magic tab",
            "Saved for a later build. The tab stays hidden until that page is in. Off, it stays out then too.",
            BlueTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Fishing tab",
            "Saved for a later build. The tab stays hidden until that page is in. Off, it stays out then too.",
            FishingTab,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Pet commands on tap",
            PETS_TAP_HELP,
            PetsTap,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row("Target card", target_card_help(true), TargetCard, OFF_ON, Now),
        #[cfg(target_os = "android")]
        row(
            "Crossbar on the game screen",
            "In gamepad mode, Hotbars also draws its crossbar on the game screen. Off by default: that window stays hidden, and the companion draws the layer you are holding. LT and RT still run the slots.",
            CrossbarTop,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Quest pin",
            "Shows the pinned quest or mission's next step under the help line on the top screen. Off hides that line. The pin is kept.",
            QuestPin,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Map names",
            "Names on the companion's map. On shows one name for each kind of monster, on the nearest of its dots, and keeps notable-monster names. Off leaves the dots. A tap on a dot still shows its name.",
            MapNames,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Map habitats",
            "Shades the area where each monster kind has been seen on the companion's map. Off hides the shade. The marks are still kept, per zone, either way. A dot's Habitat button shows one kind.",
            MapHabitats,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Reset habitats",
            "Forgets where monsters have been seen. This zone clears the zone you are standing in. All zones clears every saved map.",
            HabitatReset,
            &[(1, "This zone"), (2, "All zones")],
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Guide line",
            "Draws a line on the companion's map from you to a pin or a tracked target, along walkable ground when a path is found. Otherwise a straight line, and the map says so, with the distance and the compass point. It clears when you arrive, or when you tap empty map. Off draws no line.",
            MapGuide,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Pad focus",
            "Select+R3 moves the controller between the game and the companion. Select is held back for a moment so that chord can form; releasing it sooner still hides windows. Select held does the same after a longer moment. R3 is first person on its own. B on the companion's top level comes back.",
            FocusCombo,
            &[(0, "Select+R3"), (1, "Select held")],
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Swipe typing",
            "Drag across letters to enter a word. The next suggestions sit on the preview line. A short tap still types one letter. Off leaves tap typing as it is.",
            Swipe,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Keyboard",
            "The companion's Keyboard tab. Companion draws its own keys. Android shows a text box for the phone's keyboard (Gboard or another); Enter on that keyboard sends the line. Android's keyboard opens on the bottom screen only after a one-time setup on the device; otherwise it opens on the top screen.",
            AndroidKeyboard,
            &[(0, "Companion"), (1, "Android")],
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Update check",
            "On asks GitHub once a day whether a newer vana-thor release is out (github.com/Cocien/vana-thor) and shows it under Update on the title screen. Update there opens the release page in the browser; nothing is downloaded or installed by the app. No account or device detail is sent. Off asks nothing.",
            UpdateCheck,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Test builds",
            "On also offers pre-releases (test builds) in the update check. A build that is itself a test build is offered them either way. Used when Update check is on.",
            UpdatePre,
            OFF_ON,
            Now,
        ),
        #[cfg(target_os = "android")]
        row(
            "Export diagnostics",
            "Writes a file in Download. Diagnostics is displays, inputs and recent logs (vana-thor-diagnostics.txt). Config is the settings without passwords, tokens, logins or server addresses (vana-thor-config.json).",
            Export,
            &[(1, "Diagnostics"), (2, "Config")],
            Now,
        ),
        #[cfg(not(target_os = "android"))]
        row("Resolution", "The size of the game window.", Size("0001", "0002", Sizes::Window), &[], Now),
        #[cfg(not(target_os = "android"))]
        row("Monitor", "Which monitor the game opens on (not retail).", Monitor, &[], Now),
        row(
            "GPU",
            "Which graphics card draws the game. Default picks the faster one in laptops with two (not retail).",
            Gpu,
            &[],
            Restart,
        ),
        row("Background", BACKGROUND_HELP, Size("0003", "0004", Sizes::Background), &[], Now),
        row(
            "Menu Size",
            "The size menus and text are drawn at before they are stretched to the window. Smaller numbers make menus bigger.",
            Size("0037", "0038", Sizes::Ui),
            &[],
            Now,
        ),
        row(
            "3D Aspect",
            "Window keeps the 3D world in proportion to the window. Config uses the shape set in the game's config tool, as retail does.",
            RetailAspect,
            &[(0, "Window"), (1, "Config")],
            Now,
        ),
    ];
    const TEXTURES: &[SRow] = &[
        row(
            "Textures",
            "Texture quality. High and Low save video memory, Full is the sharpest.",
            Tool("0018"),
            &[(0, "High"), (1, "Low"), (2, "Full")],
            NextZone,
        ),
        row(
            "2-D Mapping",
            "Map quality. Compressed saves memory, Full is the sharpest.",
            Tool("0019"),
            &[(0, "Compressed"), (1, "Full")],
            NextZone,
        ),
        row(
            "Fonts",
            "Text quality. Higher is sharper.",
            Tool("0036"),
            &[(0, "Compressed"), (1, "Full"), (2, "High")],
            Restart,
        ),
        row(
            "Material Maps",
            "Gives textures bumps and shine from a material pack (installed beside the game as materials), lit by the sun, the moon and lamps. Not retail.",
            MaterialMaps,
            OFF_ON,
            NextZone,
        ),
    ];
    const EFFECTS: &[SRow] = &[
        row(
            "Environment Animation",
            "Makes grass, trees and other plants sway. Smooth sways them more smoothly than Normal.",
            Tool("0011"),
            &[(0, "Off"), (1, "Normal"), (2, "Smooth")],
            Now,
        ),
        row(
            "Bump Mapping",
            "Gives some walls and floors a raised, textured look. Off also lights them a little differently.",
            Tool("0017"),
            OFF_ON,
            NextZone,
        ),
        row(
            "Graphics Stabilization",
            "Retail's fix for glitches on some old graphics cards. It only changes the moving shine some spells and effects put on characters. Leave it Off unless that shine looks broken.",
            Tool("0040"),
            OFF_ON,
            Now,
        ),
        row(
            "PS2 Accuracy",
            "Draws some things as the PlayStation 2 version did, where the PC version changed them: the shine on metal armour and weapons is as strong as on the PS2, the gleam of light on gear is broader and softer and takes the light's colour, the glow round avatars and some trusts is drawn from the full-size model, so it stays sharp and stands clear of it, Port Bastok's harbour keeps its colour up close instead of going black, and some bosses' change of form breaks their body into tumbling pieces with smoke (not retail).",
            Ps2Accuracy,
            OFF_ON,
            Now,
        ),
        row(
            "Calm Flashes",
            "Softens the flashes that light up the whole screen, such as lightning in thunderstorms and some spells: they are dimmer and fade in and out instead of flickering. For players sensitive to flashing light. Not retail.",
            CalmFlashes,
            OFF_ON,
            Now,
        ),
        row(
            "3D LCD Mode",
            "Draws the game for 3D screens that need two side-by-side pictures. Leave it Off on a normal screen.",
            Tool("0030"),
            OFF_ON,
            Now,
        ),
    ];
    const SOUND_ON: SRow = row("Sound", "Turns all sound on or off.", Tool("0007"), OFF_ON, Now);
    const CHANNELS: SRow = row(
        "Sound Effect Channels",
        "How many sound effects can play at the same time. More means fewer sounds are cut off. Retail allows 12 to 20 (more is not retail).",
        Tool("0029"),
        &[
            (12, "12"),
            (13, "13"),
            (14, "14"),
            (15, "15"),
            (16, "16"),
            (17, "17"),
            (18, "18"),
            (19, "19"),
            (20, "20"),
            (24, "24"),
            (32, "32"),
            (48, "48"),
            (64, "64"),
            (100, "100"),
        ],
        Now,
    );
    const BACKGROUND: SRow =
        row("Sound in Background", "Keeps playing sound while you are in another window.", Tool("0035"), OFF_ON, Now);
    // The title's one volume (lobby config 0xa8); in game the Gameplay page has them (rows left out there), and our
    // mixer's shares of its Sound Effects volume take their place.
    const SOUND: &[SRow] = &[
        SOUND_ON,
        CHANNELS,
        BACKGROUND,
        row(
            "Music Volume",
            "Music volume at the title screen. In game, use the sliders on the Gameplay page.",
            Music,
            &[],
            Now,
        ),
        row(
            "Sound Effects Volume",
            "Sound effects volume at the title screen. In game, use the sliders on the Gameplay page.",
            Effects,
            &[],
            Now,
        ),
    ];
    const SOUND_GAME: &[SRow] = &[
        SOUND_ON,
        CHANNELS,
        BACKGROUND,
        row(
            "World Effects Volume",
            "Spells, weapons, footsteps and other sounds in the world, as a share of the Gameplay page's Sound Effects volume. 100% sounds as retail does (not retail).",
            WorldVolume,
            MIX,
            Now,
        ),
        row(
            "Ambient Volume",
            "The area's background sound (wind, water, crowds), as a share of the Gameplay page's Sound Effects volume. 100% sounds as retail does (not retail).",
            AmbientVolume,
            MIX,
            Now,
        ),
        row(
            "Interface Volume",
            "Menu and targeting sounds, chat calls and mod alerts, as a share of the Gameplay page's Sound Effects volume. 100% sounds as retail does (not retail).",
            InterfaceVolume,
            MIX,
            Now,
        ),
    ];
    const MISC: &[SRow] = &[
        row(
            "Hardware Mouse",
            "Uses your system's mouse pointer with the game's cursor images, instead of a cursor the game draws.",
            Tool("0021"),
            OFF_ON,
            Now,
        ),
        row(
            "Cursor Size",
            "How big the game's cursor is, when Hardware Mouse is Off. Auto makes it bigger in bigger windows (not retail).",
            CursorSize,
            &[(0, "Auto"), (100, "1x"), (150, "1.5x"), (200, "2x"), (300, "3x"), (400, "4x")],
            Now,
        ),
        row(
            "Keys Hide the Cursor",
            "On, as the game does, a key press hides the mouse cursor until the mouse moves. Off keeps it shown while you walk with the keys (not retail).",
            KeysHideCursor,
            OFF_ON,
            Now,
        ),
        row(
            "Opening Movie",
            "Plays the opening movie before the title screen. Any key skips it.",
            Tool("0022"),
            OFF_ON,
            Restart,
        ),
        row(
            "Simple Character Creation",
            "Shows flat pictures instead of 3D models during character creation.",
            Tool("0023"),
            OFF_ON,
            Now,
        ),
        row(
            "Screenshot Size",
            "Also saves each screenshot at your screen's size, in ffxiuser/screenshots.",
            Tool("0043"),
            OFF_ON,
            Now,
        ),
        row(
            "Send Rate",
            "How often the client sends to a private server, which answers each time: faster brings what happens around you sooner. A PlayOnline sign-in keeps the game's rate (not retail).",
            SendRate,
            &[(400, "Retail"), (200, "2x"), (100, "4x"), (50, "8x")],
            Now,
        ),
    ];
    const CLIENT: &[SRow] = &[
        row(
            "Frame Limit",
            "The most frames drawn each second. The game itself always runs at the same speed.",
            FrameLimit,
            &[],
            Now,
        ),
        row(
            "Anisotropic Filtering",
            "Keeps ground and walls sharp when you look at them at a slant. Higher is sharper.",
            Aniso,
            &[(1, "Off"), (2, "2x"), (4, "4x"), (8, "8x"), (16, "16x")],
            NextZone,
        ),
        row("Party TP", "Shows each member's TP in the party window.", PartyTp, OFF_ON, Now),
        row(
            "Interface",
            "Classic uses the game's windows. Modern uses the new windows where there is one (not retail).",
            ModernUi,
            &[(0, "Classic"), (1, "Modern")],
            Now,
        ),
        row("Interface Size", "How big the modern windows are (not retail).", ModernScale, MODERN_SCALES, Now),
        row(
            "Panel Opacity",
            "How see-through the modern windows' backgrounds are (not retail).",
            ModernOpacity,
            &[],
            Now,
        ),
        row(
            "UI Setup",
            "Each character and job keeps its modern windows. Reset puts this one's back where they started; From \
             copies another's places, modes and chat window settings. Pick one, then press Enter or click (not retail).",
            ResetPlaces,
            &[(0, "As Moved"), (1, "Reset")],
            Now,
        ),
    ];
    // Enhanced Graphics (ours, crate::enhanced): the looks retail never had, each Retail or Off unless chosen, on an
    // adapter that can run them (a page holds 7 rows).
    const ENHANCED_WORLD: &[SRow] = &[
        row(
            "Graphics Quality",
            "Sets the Enhanced Graphics rows together. Retail is the game's own look; Balanced, High and Ultra each look better and cost more speed and video memory. Any row can still be changed on its own, and this then shows Custom. Depth of Field, Colour Grading, Tone Mapping, Material Maps, PS2 Accuracy, Upscaling, Neural Rendering, the grass's size, range and plants and the weather kinds are left as you set them (not retail).",
            Quality,
            &[(0, "Retail"), (1, "Balanced"), (2, "High"), (3, "Ultra")],
            Now,
        ),
        row(
            "Lighting",
            "Retail keeps the lamplight painted onto the walls and lights the world from the corners of its triangles. Enhanced makes the lamps give off real light and lights every pixel, fading each light's edge out (not retail).",
            Lighting,
            &[(0, "Retail"), (1, "Enhanced")],
            Now,
        ),
        row(
            "Indirect Light",
            "Characters under arches and roofs and in narrow alleys lose the part of the sky's light the walls around them hide, as the world has it painted on, so they no longer glow in the shade. Out in the open nothing changes (not retail).",
            IndirectLight,
            OFF_ON,
            Now,
        ),
        row(
            "Shadows",
            "Retail keeps the game's simple shadows. Low, Medium and High let the sun and moon cast real shadows from buildings, trees and characters onto the world and onto each other, and characters cast shadows from lamps. Higher is sharper and reaches farther, and costs more speed and video memory. The game's painted shade is kept (not retail).",
            Shadows,
            &[(0, "Retail"), (1, "Low"), (2, "Medium"), (3, "High")],
            Now,
        ),
        row(
            "Night Shadows",
            "With Shadows on, the moon casts shadows as dark as the sun's. Moonlit makes them fainter and lets lamplight fill them, so a lamp's pool of light is not cut by the moon's shadow (not retail).",
            NightShadows,
            &[(0, "As Day"), (1, "Moonlit")],
            Now,
        ),
        row(
            "Ambient Occlusion",
            "Adds soft shade in corners and creases of the world, so buildings look more solid (not retail).",
            Ssao,
            OFF_ON,
            Now,
        ),
        row(
            "Reflections",
            "Water reflects the sky, the scenery and characters around it (not retail).",
            Reflections,
            OFF_ON,
            Now,
        ),
    ];
    // How much of the world there is to see.
    const ENHANCED_SCENERY: &[SRow] = &[
        row(
            "Grass",
            "Grows grass on the ground around you, where the ground is painted as grass, coloured and lit as it is. Higher is thicker, reaches farther and costs more speed (not retail).",
            Grass,
            &[(0, "Off"), (1, "Low"), (2, "Medium"), (3, "High")],
            Now,
        ),
        row(
            "Grass Height",
            "How tall the grass of the Grass setting stands (not retail).",
            GrassHeight,
            GRASS_SIZES,
            Now,
        ),
        row("Grass Width", "How wide the blades of the Grass setting are (not retail).", GrassWidth, GRASS_SIZES, Now),
        row(
            "Grass Range",
            "How far the grass of the Grass setting reaches, in yalms. Auto follows Grass: 32 at Low, 48 at Medium, 64 at High. Farther costs more speed and memory (not retail).",
            GrassRange,
            &[(0, "Auto"), (32, "32"), (48, "48"), (64, "64"), (96, "96"), (128, "128")],
            Now,
        ),
        row(
            "Water",
            "Water gets a life of its own: the sun and moon glint on its ripples, you see the bottom through clear shallows while deep water darkens, foam gathers at the shore, and rain rings it. High also mirrors the whole scene in the nearest water, cliffs and buildings off screen too, at some cost in speed. Works with or without Reflections (not retail).",
            Water,
            &[(0, "Retail"), (1, "Enhanced"), (2, "High")],
            Now,
        ),
    ];
    // How far things draw (ours): the scenery, the characters, a voyage's scenery, and the scenery's detail.
    const ENHANCED_DISTANCE: &[SRow] = &[
        row(
            "Draw Distance",
            "How far away scenery, characters and effects still appear. Retail is the game's distance, the others reach farther (not retail).",
            DrawDistance,
            &[(100, "Retail"), (150, "1.5x"), (200, "2x"), (300, "3x"), (0, "Unlimited")],
            Now,
        ),
        row(
            "Character Distance",
            "How far away players, NPCs and monsters still appear. Same follows Draw Distance; the others set their own, so characters can reach farther than the scenery or stay nearer than a far Draw Distance for speed in crowds (not retail). Targeting keeps the game's range.",
            CharacterDistance,
            &[
                (crate::enhanced::SAME_DISTANCE, "Same"),
                (100, "Retail"),
                (150, "1.5x"),
                (200, "2x"),
                (300, "3x"),
                (0, "Unlimited"),
            ],
            Now,
        ),
        row(
            "Voyage Distance",
            "How far away scenery appears on the ferries and airships, in place of Draw Distance there. Same keeps Draw Distance (not retail).",
            VoyageDistance,
            &[
                (crate::enhanced::SAME_DISTANCE, "Same"),
                (100, "Retail"),
                (150, "1.5x"),
                (200, "2x"),
                (300, "3x"),
                (0, "Unlimited"),
            ],
            Now,
        ),
        row(
            "Model Detail",
            "How far away scenery keeps its detailed models before the game swaps in simpler ones. Retail is the game's distances, Far doubles them, Very far is four times, Max always draws the detailed model (not retail).",
            ModelDetail,
            &[(0, "Retail"), (1, "Far"), (2, "Very far"), (3, "Max")],
            Now,
        ),
    ];
    // What the grass is (grasslib.rs), seven plants a page.
    const GRASS_1: &[SRow] = &plant_rows::<7>(0);
    const GRASS_2: &[SRow] = &plant_rows::<7>(7);
    const GRASS_3: &[SRow] = &plant_rows::<{ crate::grasslib::COUNT - 14 }>(14);
    // What the weather carries in the air (render/weatherfx.rs): the setting, then a switch a kind.
    const WEATHER: &[SRow] = &{
        let kinds = weather_rows();
        let mut out = [row(
            "Weather Particles",
            "Small things the weather carries drift in the air around you outdoors: embers in the heat, dust and sand in storms, leaves and streaks of wind, snow, motes of light under auroras, and ash in gloom. They fade in and out slowly as the weather changes. Strong shows more of them, not brighter. Each kind has its own switch below (not retail).",
            WeatherParticles,
            &[(0, "Off"), (1, "Subtle"), (2, "Strong")],
            Now,
        ); 1 + crate::render::weatherfx::KINDS];
        let mut k = 0;
        while k < kinds.len() {
            out[k + 1] = kinds[k];
            k += 1;
        }
        out
    };
    // The sky's clouds (render/clouds.rs): the setting, how many and how fast.
    const SKY: &[SRow] = &[
        row(
            "Sky",
            "Clouds drift across the sky outdoors, shaped by the weather: a few small ones in fair weather, bigger ones when cloudy, a grey cover in rain and snow, dark towers in thunder. They are lit by the sun or moon in the sky's own colours at every hour, and the game's own cloud layers fade out under them. Strong shades each cloud by the sun. Experimental (not retail).",
            SkyClouds,
            &[(0, "Retail"), (1, "Subtle"), (2, "Strong")],
            Now,
        ),
        row(
            "Cloud Amount",
            "How much of the sky the clouds of the Sky setting cover, against what the weather gives (not retail).",
            SkyCloudAmount,
            &[(0, "None"), (50, "Less"), (100, "Weather's"), (150, "More"), (200, "Most")],
            Now,
        ),
        row(
            "Cloud Speed",
            "How fast the wind carries the clouds of the Sky setting, against the weather's own (not retail).",
            SkyCloudSpeed,
            &[(0, "Still"), (50, "Slow"), (100, "Weather's"), (200, "Fast"), (400, "Fastest")],
            Now,
        ),
        row(
            "Cloud Shadows",
            "The clouds of the Sky setting cast soft shadows on the ground by day: patches drift across the land under the clouds you see, and rain or snow dims it evenly. The clouds stay over the world as you walk. Needs Shadows on (not retail).",
            CloudShadows,
            OFF_ON,
            Now,
        ),
    ];
    // Enhanced Graphics' effects over the 3D world (render/scenefx.rs, the screen pass).
    const ENHANCED_EFFECTS: &[SRow] = &[
        row(
            "Bloom",
            "Bright parts of the world, such as lamps, fires and sunlit clouds, glow softly. Menus and text are left alone (not retail).",
            Bloom,
            &[(0, "Off"), (1, "Subtle"), (2, "Strong")],
            Now,
        ),
        row(
            "Fog",
            "Retail keeps the game's own fog. Height adds low mist in the zone's fog colour that fills valleys and low ground; Dense adds more. Zones with close fog get more mist (not retail).",
            HeightFog,
            &[(0, "Retail"), (1, "Height"), (2, "Dense")],
            Now,
        ),
        row(
            "Volumetric Fog",
            "Light in the air: lamps glow with a soft halo, strongest at night, and a low mist drifts slowly over the ground around you, lit by the sun or moon when you look toward it. Both are thicker in fog and rain. Retail's own fog is kept (not retail).",
            VolumetricFog,
            &[(0, "Off"), (1, "Subtle"), (2, "Strong")],
            Now,
        ),
        row(
            "Light Shafts",
            "Sunlight streams through gaps in trees and buildings when you look toward the sun. Strong also gives faint moonlight shafts. Outdoors only (not retail).",
            GodRays,
            &[(0, "Off"), (1, "Subtle"), (2, "Strong")],
            Now,
        ),
        row(
            "Depth of Field",
            "What the camera looks at, usually your character, stays sharp and the scenery behind it softens with distance, like a camera lens. Higher softens it more (not retail).",
            Dof,
            DOF_AMOUNTS,
            Now,
        ),
        row(
            "Wet Ground",
            "While it rains, the ground outdoors darkens and takes a wet shine, with rain ripples and puddles near you. It dries off slowly after the rain stops. Strong is wetter, with more puddles (not retail).",
            WetGround,
            &[(0, "Off"), (1, "Subtle"), (2, "Strong")],
            Now,
        ),
        row(
            "Colour Grading",
            "Gives the 3D world a colour tint. Menus and text keep their colours (not retail).",
            Grading,
            &[(0, "Off"), (1, "Vivid"), (2, "Warm"), (3, "Cool"), (4, "Film")],
            Now,
        ),
    ];
    // Ours: drawing the world smaller and upscaling it to the window (render/fsr1.rs).
    const UPSCALING: &[SRow] = &[
        row(
            "Upscaling",
            "Draws the 3D world at a lower resolution and rebuilds the detail. FSR (AMD FidelityFX Super Resolution 3.1) rebuilds it from the frames before; where the graphics card can't run it, FSR 1 is used instead. FSR 1 only sharpens the frame back up, and runs on every graphics card. Quality draws at 67% of the window size, Balanced 59%, Performance 50%, Ultra Performance 33%; Native AA keeps the full size and only smooths edges. DLSS (NVIDIA Deep Learning Super Sampling) rebuilds the detail with NVIDIA's neural network, on NVIDIA RTX graphics cards; the first time it is chosen the client downloads NVIDIA's DLSS runtime (59 MB). DLSS Native AA is DLAA; NVIDIA and DLSS are trademarks of NVIDIA Corporation. External hands the frames to an upscaling engine installed beside the game. Menus and text stay sharp, and Background is not used while it is on (not retail).",
            Upscaler,
            &[
                (0, "Off"),
                (1, "FSR Native AA"),
                (2, "FSR Quality"),
                (3, "FSR Balanced"),
                (4, "FSR Performance"),
                (5, "FSR Ultra Perf."),
                (6, "External"),
                (7, "FSR 1 Quality"),
                (8, "FSR 1 Balanced"),
                (9, "FSR 1 Performance"),
                (10, "FSR 1 Ultra Perf."),
                (11, "DLSS Native AA"),
                (12, "DLSS Quality"),
                (13, "DLSS Balanced"),
                (14, "DLSS Performance"),
                (15, "DLSS Ultra Perf."),
            ],
            Now,
        ),
        row(
            "Upscaling Sharpness",
            "How much the upscaled picture is sharpened (AMD FidelityFX RCAS). Off leaves it soft (not retail).",
            UpscaleSharpness,
            &[(0, "Off"), (25, "25%"), (50, "50%"), (75, "75%"), (100, "100%")],
            Now,
        ),
        row(
            "Anti-aliasing",
            "Smooths jagged edges in the 3D world. Menus and text are left alone (not retail). For even smoother edges, set Background higher than the window.",
            Antialias,
            &[(0, "Off"), (1, "SMAA")],
            Now,
        ),
        row(
            "Tone Mapping",
            "Draws the 3D world with more range above white, so bright spells, glows and lights keep their colour instead of turning flat white, then fits it back to the screen. Neutral leaves everything else as it is and only softens the brightest parts; Filmic softens bright parts sooner and lets them fade towards white, as film does; darker parts stay as they are. Menus and text are unchanged. Turning it on or off shows from your next log-in; Neutral and Filmic swap at once (not retail).",
            ToneMapping,
            &[(0, "Off"), (1, "Neutral"), (2, "Filmic")],
            // On / off shows from the next log-in (the world's pipelines are made for its target; client World);
            // the description says so.
            Now,
        ),
        row(
            "Exposure",
            "With Tone Mapping on (from your next log-in if it was just turned on): how much light the 3D world is shown with. Above 100% brightens the whole picture, below darkens it; 100% is as drawn (not retail).",
            ToneExposure,
            TONE_EXPOSURES,
            Now,
        ),
        row(
            "White Point",
            "With Tone Mapping on (from your next log-in if it was just turned on): how bright a part of the 3D world must be to show as white, in steps of retail's white. Lower makes bright spells and lights reach white sooner; higher keeps more colour in them (not retail).",
            ToneWhite,
            TONE_WHITES,
            Now,
        ),
        row(
            "Neural Rendering",
            "Runs a neural network over the 3D world each frame, before the upscaling. Costs a lot of GPU time (not retail).",
            Neural,
            OFF_ON,
            Now,
        ),
    ];
    // A page holds 7 rows; the controls' (the gamepad, mouse look) have theirs.
    const GAMEPAD: &[SRow] = &[
        row(
            "Gamepad",
            "Lets you play with a game controller. The button layout follows the game's pad config tool.",
            Gamepad,
            OFF_ON,
            Now,
        ),
        row(
            "Stick Dead Zone",
            "How far you must push a stick before it moves you. Raise it if you drift with the stick let go. 33% matches retail (not retail).",
            PadDeadZone,
            &[(15, "15%"), (20, "20%"), (25, "25%"), (33, "33%"), (40, "40%"), (50, "50%")],
            Now,
        ),
        row(
            "Mouse Camera Speed",
            "How fast the camera turns when you hold a mouse button and move the mouse. Lower it if the camera spins too fast. Controllers are not affected (not retail).",
            MouseCamSpeed,
            &[(25, "25%"), (50, "50%"), (75, "75%"), (100, "100%"), (150, "150%"), (200, "200%")],
            Now,
        ),
        row(
            "Movement Rate",
            "How many times a second your character moves and turns, with a stick or the keyboard: 30 as the game runs, or 60 as it does with a frame rate add-on (not retail).",
            MoveRate,
            &[(super::ground::MOVE_RATE_GAME, "30"), (super::ground::MOVE_RATE_TICK, "60")],
            Now,
        ),
    ];
    const MAPS: &[SRow] = &[
        row(
            "Minimap Position",
            "Puts the minimap in the top right, moving aside for open menus, or in the top left below the cast bar.",
            MinimapDock,
            &[(0, "Top Right"), (1, "Top Left")],
            Now,
        ),
        row("Minimap Size", "How big the minimap is.", MinimapSize, &[(0, "Small"), (1, "Medium"), (2, "Large")], Now),
    ];
    const TIMERS: &[SRow] = &[row(
        "Timers Position",
        "Docks the timers window on the left, on the right above the party list, or at the top.",
        TimersDock,
        &[(0, "Left"), (1, "Right"), (2, "Top")],
        Now,
    )];
    const TIMERS_MODERN: &[SRow] = &[];
    // The modern UI places the minimap and the timers as edge windows.
    const MAPS_MODERN: &[SRow] = &[];
    // A page holds 7 rows: what touches battle has its page.
    const EXTRA_BATTLE: &[SRow] = &[];
    const EXTRA_MISC: &[SRow] = &[];
    match kind {
        Kind::Extras if modern => {
            [MAPS_MODERN, TIMERS_MODERN, EXTRA_BATTLE, EXTRA_MISC].get(tab).copied().unwrap_or(&[])
        }
        Kind::Extras => [MAPS, TIMERS, EXTRA_BATTLE, EXTRA_MISC].get(tab).copied().unwrap_or(&[]),
        Kind::Settings if in_game && tab == 4 => SOUND_GAME,
        Kind::Settings if tab >= PACKS => &[],
        // UI Setup (the last Linux row) is a character's: in game only.
        Kind::Settings if !in_game && tab == 6 => &CLIENT[..CLIENT.len() - 1],
        Kind::Settings => [
            GENERAL,
            SCREEN,
            TEXTURES,
            EFFECTS,
            SOUND,
            MISC,
            CLIENT,
            GAMEPAD,
            ENHANCED_WORLD,
            ENHANCED_EFFECTS,
            ENHANCED_SCENERY,
            GRASS_1,
            GRASS_2,
            GRASS_3,
            WEATHER,
            SKY,
            ENHANCED_DISTANCE,
            UPSCALING,
        ][tab.min(17)],
    }
}

/// Android's Background stops, smallest share first. 100% is stored as the window's own size so it keeps following
/// the screen. Every other stop is that percentage of the screen, in the same shape.
const PHONE_PERCENTS: &[(u32, &str)] =
    &[(33, "33%"), (50, "50%"), (67, "67%"), (75, "75%"), (100, "100%"), (125, "125%"), (150, "150%"), (200, "200%")];

fn phone_background(window: [u32; 2]) -> Vec<([u32; 2], &'static str)> {
    let [w, h] = [window[0].max(1), window[1].max(1)];
    let mut v = Vec::new();
    for (pct, name) in PHONE_PERCENTS {
        if *pct == 100 {
            v.push(([0, 0], *name));
            continue;
        }
        let size = [
            ((w as f32) * (*pct as f32) / 100.0).round().clamp(1.0, 8192.0) as u32,
            ((h as f32) * (*pct as f32) / 100.0).round().clamp(1.0, 8192.0) as u32,
        ];
        if size == [w, h] || v.iter().any(|s| s.0 == size) {
            continue;
        }
        v.push((size, *name));
    }
    v
}

const RESOLUTIONS: [[u32; 2]; 17] = [
    [640, 480],
    [800, 600],
    [1024, 768],
    [1280, 720],
    [1280, 800],
    [1280, 1024],
    [1366, 768],
    [1440, 900],
    [1600, 900],
    [1680, 1050],
    [1920, 1080],
    [1920, 1200],
    [2560, 1080],
    [2560, 1440],
    [2560, 1600],
    [3440, 1440],
    [3840, 2160],
];

/// The Config pages' size (conf2win and its siblings, 366 x 296 at (16, 48)).
const W: f32 = 366.0;
/// 4K's pixels: the most the Background row's warning advises (ours).
const BACKGROUND_MOST: [u32; 2] = [3840, 2160];
/// What the GPU row adds where Enhanced Graphics can't run (its pages are left out).
pub const NO_ENHANCED: &str = "Your graphics card can't run Enhanced Graphics, so the game keeps its original look.";
const H: f32 = 296.0;
/// A row's pitch: its heading, then its buttons or slider under it.
const PITCH: f32 = 34.0;
/// The rows a page shows at once (as the Mods page's list); a longer page scrolls, with the Config pages' bar.
const ROWS: usize = super::modsui::VISIBLE;
/// Button columns as conf2win (two 88-px) and conf3win (three 64-px) place them; a slider at the buttons' left.
const WIDE: [f32; 2] = [78.0, 190.0];
const NARROW: [f32; 3] = [78.0, 174.0, 270.0];
const SLIDER_X: f32 = 88.0;
/// Where buttons widened for their captions start.
const WIDE_X: f32 = 32.0;
const SLIDER_W: f32 = 192.0;
/// miss00's page arrows (children 9 / 10: menu frames 25 / 26, 18 x 9) and its page name (FUN_1022de70, game font).
const ARROWS: [f32; 2] = [9.0, 343.0];
const ARROW_Y: f32 = 11.0;
const NAME_XY: (f32, f32) = (60.0, 10.0);

pub struct SettingsUi {
    pub kind: Kind,
    pub s: Settings,
    /// Monitors as (name, "name  W x H") and GPU names, set by the app after opening.
    pub monitors: Vec<(String, String)>,
    pub gpus: Vec<String>,
    /// The other characters' and jobs' modern UI setups kept (client/uiconf.rs), for UI Setup's From.
    pub profiles: Vec<(String, String)>,
    /// The modern UI's themes by name.
    pub themes: Vec<String>,
    /// In game: the character and job (once known) a Lua mod's switch kept per character or job is for.
    pub scope_at: Option<(String, Option<String>)>,
    /// UI Setup's stop picked but not done yet (0 As Moved, 1 Reset, then From each of `profiles`). Both replace this
    /// job's windows, so stepping the slider only picks: Enter, a click or letting go of a drag does it (ui_done).
    ui_pick: usize,
    /// The pick came from the mouse: done when its button is let go (mouse_up).
    ui_mouse: bool,
    /// The window's pixels when opened (size lists).
    window: [u32; 2],
    /// Drawn where the in-game Config pages are (else centred, over the lobby).
    pub in_game: bool,
    /// The page: its place among those shown (`tabs`; Settings leaves out Enhanced Graphics' where it can't run).
    tab: usize,
    /// The adapter runs Enhanced Graphics (crate::enhanced::Caps): else its pages and rows are left out, and the GPU
    /// row says why.
    pub enhanced: bool,
    /// The cursor's row: 0 the page name (paged pages), then the rows from 1; the column within it.
    row: usize,
    col: usize,
    /// The first row shown (0-based) on a page longer than ROWS: it follows the cursor (view_top) and the bar.
    top: std::cell::Cell<usize>,
    /// The first row as last drawn: the pointer hits the controls where they were seen, though a key or the wheel
    /// this frame has scrolled the page since.
    drawn: std::cell::Cell<Option<usize>>,
    /// A slider being edited (Enter, then Left / Right, as the Config pages' sliders).
    edit: bool,
    pub sounds: Vec<Se>,
    /// Changed since the app last took it.
    pub dirty: bool,
    /// Android export buttons. The app takes these every frame; they are not settings.
    pub export_diag: bool,
    pub export_config: bool,
    /// A mod was installed or updated since the app last took it (its settings pages are rebuilt).
    pub installed: bool,
    /// The pointer is over a control (the hit cursor).
    pub hover: bool,
    /// The Mods page's archives and moves, opened the first time the page shows.
    pub mods_ui: Option<super::modsui::Mods>,
    /// The in-game file picker for Neural Rendering's DLL (modern UI), over the page while open.
    pub nr_browse: Option<super::modsui::Browse>,
    /// The folders in the mods folder that hold a Lua mod (the Mods page's; the rest are DAT packs).
    pub lua_names: std::collections::HashSet<String>,
    /// The modern DATs page's tab: 0 Installed, 1 Available.
    pub m_dat_tab: usize,
    /// The installed Lua mods' names by folder.
    pub lua_info: std::collections::HashMap<String, crate::modpack::LuaInfo>,
    /// The modern Mods page's cursor (stop, button) and a removal being asked (pack, Yes on the cursor).
    pub m_mods: (usize, usize),
    pub m_remove: Option<(usize, bool)>,
    /// The material pack's row switched Material Maps (the in-game Mods window hands only that and its list to the
    /// app).
    pub material_changed: bool,
    /// Extras: the Lua mods' pages after ours, and their changes for the app to apply (mod, key, value).
    pub mod_pages: Vec<ModPage>,
    pub mod_changes: Vec<(String, String, serde_json::Value)>,
    /// Mods' settings shown on our Extras tabs: (mod, row).
    tab_rows: Vec<(String, ModRow)>,
    pub catalogue_keys: Vec<String>,
    /// Login host-port row for `catalogue_keys` (hostname or IP); not inferred from key shape.
    pub catalogue_login_key: String,
}

/// What a row's controls are.
enum Ctl {
    Buttons(usize),
    Slider,
}

impl SettingsUi {
    pub fn open(c: &Config, window: [u32; 2]) -> Self {
        Self::open_kind(c, window, Kind::Settings)
    }

    pub fn open_kind(c: &Config, window: [u32; 2], kind: Kind) -> Self {
        let mut s = Self {
            kind,
            s: Settings::of(c),
            monitors: Vec::new(),
            gpus: Vec::new(),
            profiles: Vec::new(),
            themes: super::modern::theme_names(),
            scope_at: None,
            ui_pick: 0,
            ui_mouse: false,
            window,
            in_game: false,
            tab: 0,
            // Tests see every page, as on an adapter that runs it.
            enhanced: cfg!(test) || crate::enhanced::Caps::running().enhanced,
            row: 0,
            col: 0,
            top: std::cell::Cell::new(0),
            drawn: std::cell::Cell::new(None),
            edit: false,
            sounds: Vec::new(),
            dirty: false,
            export_diag: false,
            export_config: false,
            installed: false,
            hover: false,
            mods_ui: None,
            nr_browse: None,
            m_mods: (0, 0),
            m_remove: None,
            material_changed: false,
            mod_pages: Vec::new(),
            mod_changes: Vec::new(),
            tab_rows: Vec::new(),
            lua_names: crate::modpack::lua_folders(),
            m_dat_tab: 0,
            lua_info: crate::modpack::lua_info(),
            catalogue_keys: super::catalogue_cfg::catalogue_keys_for_cfg(c),
            catalogue_login_key: super::catalogue_cfg::login_key(c),
        };
        s.col = s.marked_col();
        // Not in tests: it loads the engine in the data folder.
        // Nor where Enhanced Graphics (Neural Rendering with it) can't run.
        if kind == Kind::Settings && !cfg!(test) && s.enhanced {
            super::neural::refresh(c.neural);
        }
        s
    }

    fn tabs(&self) -> Vec<String> {
        if self.kind == Kind::Extras {
            EXTRA_TABS.iter().map(|t| t.to_string()).chain(self.mod_pages.iter().map(|p| p.name.clone())).collect()
        } else {
            self.pages().into_iter().map(|t| TABS[t].to_string()).collect()
        }
    }

    /// Settings' pages shown, as indexes of TABS: all but Enhanced Graphics' where the adapter can't run it.
    fn pages(&self) -> Vec<usize> {
        (0..TABS.len()).filter(|t| self.enhanced || !ENHANCED.contains(t)).collect()
    }

    /// The page on screen as an index of TABS (Settings) or of the Extras pages.
    fn page(&self) -> usize {
        match self.kind {
            Kind::Settings => self.pages().get(self.tab).copied().unwrap_or(0),
            Kind::Extras => self.tab,
        }
    }

    /// The mods' Extras pages: rows that name one of our tabs go there, the rest make the mod's page.
    pub fn set_mod_pages(&mut self, pages: Vec<ModPage>) {
        self.tab_rows.clear();
        self.mod_pages.clear();
        for mut p in pages {
            // Text, colour and key settings are the Mods window's: these pages have only choices.
            p.rows.retain(|r| r.edit == Edit::Choice);
            let (tabbed, own): (Vec<ModRow>, Vec<ModRow>) =
                p.rows.into_iter().partition(|r| EXTRA_TABS.contains(&r.tab.as_str()));
            self.tab_rows.extend(tabbed.into_iter().map(|r| (p.id.clone(), r)));
            if !own.is_empty() {
                p.rows = own;
                self.mod_pages.push(p);
            }
        }
        // The pages can shift under an open screen: the cursor stays on one that is there.
        self.tab = self.tab.min(self.tabs().len() - 1);
        self.row = self.row.min(self.row_count());
        self.col = self.col.min(self.cols(self.row).saturating_sub(1));
        self.drawn.set(None);
    }

    /// A mod's setting on our Extras tabs as a row.
    fn tab_row(&self, i: usize) -> Row {
        let r = &self.tab_rows[i].1;
        Row {
            label: r.label.clone(),
            help: r.help.clone(),
            val: Val::Tabbed(i),
            choices: r.choices.iter().enumerate().map(|(k, c)| (k as u32, c.0.clone())).collect(),
            when: When::Now,
        }
    }

    /// The Lua mod page on screen (Extras, past our pages).
    fn mod_page(&self) -> Option<&ModPage> {
        if self.kind != Kind::Extras {
            return None;
        }
        self.mod_pages.get(self.tab.checked_sub(EXTRA_TABS.len())?)
    }

    fn rows(&self) -> Vec<Row> {
        if let Some(p) = self.mod_page() {
            return p
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| Row {
                    label: r.label.clone(),
                    help: r.help.clone(),
                    val: Val::Mod(i),
                    choices: r.choices.iter().enumerate().map(|(k, c)| (k as u32, c.0.clone())).collect(),
                    when: When::Now,
                })
                .collect();
        }
        let mut out: Vec<Row> =
            rows(self.kind, self.page(), self.in_game, self.s.modern_ui).iter().map(Row::from).collect();
        // Desktop's Screen slice stays inside the seven-row frame. The menu scrolls, so the companion
        // rows follow it here. Android's slice already holds them.
        if self.kind == Kind::Settings && self.page() == 1 {
            for r in COMPANION_ROWS {
                if out.iter().any(|e| e.label == r.label) {
                    continue;
                }
                out.push(Row::from(r));
            }
        }
        // Mods' settings on this Extras tab, at their places.
        if self.kind == Kind::Extras
            && let Some(tab) = EXTRA_TABS.get(self.tab)
        {
            let mut mine: Vec<(usize, Row)> = self
                .tab_rows
                .iter()
                .enumerate()
                .filter(|(_, (_, r))| r.tab == *tab)
                .map(|(i, (_, r))| {
                    (
                        (if self.s.modern_ui { r.place_modern.or(r.place) } else { r.place }).unwrap_or(usize::MAX),
                        self.tab_row(i),
                    )
                })
                .collect();
            mine.sort_by_key(|m| m.0);
            for (place, r) in mine {
                out.insert(place.min(out.len()), r);
            }
        }
        // Anti-aliasing and Neural Rendering are Enhanced Graphics' too, on the Upscaling page they work with.
        out.retain(|r| self.enhanced || !enhanced_row(&r.val));
        // Exposure and White Point only while Tone Mapping is on.
        out.retain(|r| !matches!(r.val, Val::ToneExposure | Val::ToneWhite) || self.s.tone_mapping != 0);
        for r in out.iter_mut().filter(|r| matches!(r.val, Val::Neural)) {
            neural_row(r, self.s.modern_ui);
        }
        out.iter_mut().for_each(|r| self.own_stop(r));
        if !self.s.thor_bestiary_tab {
            for r in out.iter_mut().filter(|r| matches!(r.val, Val::TargetCard)) {
                r.help = target_card_help(false).to_string();
            }
        }
        out
    }

    fn ctl(r: &Row) -> Ctl {
        match r.val {
            Val::Size(..)
            | Val::Gamma
            | Val::FrameLimit
            | Val::ResetPlaces
            | Val::Monitor
            | Val::ModernTheme
            | Val::Gpu
            | Val::Music
            | Val::Effects
            | Val::ModernOpacity => Ctl::Slider,
            _ if r.choices.len() <= 3 => Ctl::Buttons(r.choices.len()),
            _ => Ctl::Slider,
        }
    }

    fn sizes(&self, k: Sizes) -> Vec<[u32; 2]> {
        let [w, h] = self.window;
        let scaled = |f: f32| [(w as f32 * f).round() as u32, (h as f32 * f).round() as u32];
        match k {
            Sizes::Window => RESOLUTIONS.to_vec(),
            // 0 = the window's; then scales of it and the tool's squares.
            Sizes::Background => {
                if cfg!(target_os = "android") {
                    phone_background(self.window).into_iter().map(|(s, _)| s).collect()
                } else {
                    let mut v = vec![[0, 0], scaled(0.5), scaled(0.75), scaled(1.5), scaled(2.0)];
                    v.extend([[512, 512], [1024, 1024], [2048, 2048], [4096, 4096]]);
                    v
                }
            }
            // The v5 tool: the window, then 95 %, 90 % ... while the height stays 512 or more.
            Sizes::Ui => {
                std::iter::once([0, 0]).chain(crate::config::ui_steps(self.window).into_iter().map(|s| s.1)).collect()
            }
        }
    }

    fn get(&self, v: Val) -> u32 {
        match v {
            Val::Tool(n) => self.tool_get(n),
            Val::Size(..) | Val::Gamma | Val::Monitor | Val::ModernTheme | Val::Gpu => 0,
            Val::FrameLimit => self.s.frame_limit,
            Val::Aniso => self.s.anisotropy as u32,
            Val::Antialias => self.s.antialias,
            Val::Grading => self.s.grading,
            Val::ToneMapping => self.s.tone_mapping,
            Val::ToneExposure => self.s.tone_exposure,
            Val::ToneWhite => self.s.tone_white,
            // As the frame draws it: FSR 3.1 where it can't run is FSR 1 (client frame_targets), External where it
            // can't run is Off.
            Val::Upscaler => {
                use crate::render::upscale::status;
                match self.s.upscaler {
                    0 => 0,
                    1 if status(1).is_ok() => 1 + self.s.upscale_quality.min(4),
                    1 | crate::render::fsr1::FSR1 => 6 + self.s.upscale_quality.clamp(1, 4),
                    crate::render::upscale::dlss::DLSS if status(crate::render::upscale::dlss::DLSS).is_ok() => {
                        11 + self.s.upscale_quality.min(4)
                    }
                    crate::render::upscale::dlss::DLSS => 0,
                    _ if status(2).is_ok() => 6,
                    _ => 0,
                }
            }
            Val::UpscaleSharpness => self.s.upscale_sharpness,
            Val::Neural => self.s.neural as u32,
            Val::DrawDistance => self.s.draw_distance,
            Val::CharacterDistance => self.s.character_distance,
            Val::VoyageDistance => self.s.voyage_distance,
            Val::ModelDetail => self.s.model_detail,
            Val::SendRate => self.s.send_interval,
            Val::PlayOnlineAutomation => self.s.playonline_automation as u32,
            Val::MoveRate => self.s.move_rate,
            Val::PartyTp => self.s.party_tp as u32,
            Val::ModernUi => self.s.modern_ui as u32,
            Val::ModernScale => self.s.modern_scale,
            Val::ModernOpacity => self.s.modern_opacity,
            Val::ResetPlaces => self.s.reset_places as u32,
            Val::EditLayout => self.s.edit_layout as u32,
            Val::Gamepad => self.s.gamepad as u32,
            Val::PadDeadZone => self.s.gamepad_dead,
            Val::MouseCamSpeed => self.s.mouse_camera_speed,
            Val::WorldVolume => self.s.world_volume,
            Val::AmbientVolume => self.s.ambient_volume,
            Val::InterfaceVolume => self.s.interface_volume,
            Val::Quality => self.s.quality(),
            Val::Lighting => self.s.lighting,
            Val::MaterialMaps if !crate::material::gpu_supported() => 0,
            Val::MaterialMaps => self.s.material_maps,
            Val::Shadows => self.s.shadows,
            Val::NightShadows => self.s.night_shadows,
            Val::Ssao => self.s.ssao as u32,
            Val::Ps2Accuracy => self.s.ps2_accuracy as u32,
            Val::CalmFlashes => self.s.calm_flashes as u32,
            Val::IndirectLight => self.s.indirect_light as u32,
            Val::Grass => self.s.grass,
            Val::GrassHeight => self.s.grass_height,
            Val::GrassWidth => self.s.grass_width,
            Val::GrassRange => self.s.grass_range,
            Val::GrassPlant(i) => crate::grasslib::shares(&self.s.grass_plants)[i].into(),
            Val::Reflections => self.s.reflections as u32,
            Val::Water => self.s.water,
            Val::Bloom => self.s.bloom,
            Val::HeightFog => self.s.height_fog,
            Val::VolumetricFog => self.s.volumetric_fog,
            Val::GodRays => self.s.god_rays,
            Val::Dof => self.s.dof,
            Val::WetGround => self.s.wet_ground,
            Val::WeatherParticles => self.s.weather_particles,
            Val::WeatherKind(i) => self.s.weather_kinds >> i & 1,
            Val::SkyClouds => self.s.sky_clouds,
            Val::SkyCloudAmount => self.s.sky_cloud_amount,
            Val::SkyCloudSpeed => self.s.sky_cloud_speed,
            Val::CloudShadows => self.s.cloud_shadows,
            Val::TimersDock => self.s.timers_dock,
            Val::MinimapDock => self.s.minimap_dock,
            Val::MinimapSize => self.s.minimap_size,
            Val::Music => self.s.music,
            Val::Effects => self.s.effects,
            Val::RetailAspect => self.s.retail_aspect as u32,
            Val::CursorSize => self.s.cursor_size,
            Val::KeysHideCursor => self.s.keys_hide_cursor as u32,
            Val::SecondScreen => self.s.second_screen as u32,
            #[cfg(not(target_os = "android"))]
            Val::CompanionWindow => self.s.companion_window as u32,
            Val::GmTab => self.s.thor_gm_tab as u32,
            Val::TimeTab => self.s.thor_time_tab as u32,
            Val::ProgressTab => self.s.thor_progress_tab as u32,
            Val::TreasureTab => self.s.thor_treasure_tab as u32,
            Val::OpenTreasure => self.s.thor_open_treasure as u32,
            Val::TreasureAt => u32::from(self.s.thor_treasure_at.clamp(1, 10)),
            Val::LootBubbles => self.s.thor_loot_bubbles as u32,
            Val::BattleInAll => self.s.thor_battle_in_all as u32,
            Val::BestiaryTab => self.s.thor_bestiary_tab as u32,
            Val::PetsTab => self.s.thor_pets_tab as u32,
            Val::BlueTab => self.s.thor_blue_tab as u32,
            Val::BlueNotice => self.s.thor_blue_notice as u32,
            Val::FishingTab => self.s.thor_fishing_tab as u32,
            Val::PetsTap => self.s.thor_pets_tap as u32,
            Val::TargetCard => self.s.thor_target_card as u32,
            Val::CrossbarTop => self.s.thor_crossbar_top as u32,
            Val::MapNames => self.s.thor_map_names as u32,
            Val::MapHabitats => self.s.thor_map_habitats as u32,
            Val::HabitatReset => 0,
            Val::MapGuide => self.s.thor_map_guide as u32,
            Val::QuestPin => self.s.thor_quest_pin as u32,
            Val::FocusCombo => self.s.thor_focus_combo as u32,
            Val::Swipe => self.s.thor_swipe as u32,
            Val::AndroidKeyboard => self.s.thor_android_keyboard as u32,
            Val::UpdateCheck => self.s.thor_update_check as u32,
            Val::UpdatePre => self.s.thor_update_prerelease as u32,
            Val::Export => 0,
            Val::Mod(i) => self.mod_page().and_then(|p| p.rows.get(i)).map_or(0, |r| r.at as u32),
            Val::Tabbed(i) => self.tab_rows.get(i).map_or(0, |r| r.1.at as u32),
        }
    }

    /// A Neural Rendering button (neural_row): On fetches the engine when it is missing.
    fn neural_do(&mut self, x: u32) {
        match x {
            0 => self.s.neural = false,
            1 => {
                if super::neural::turn_on() {
                    self.s.neural = true;
                }
            }
            NR_USE => {
                if let Some(f) = super::neural::view().1.first() {
                    super::neural::make_model(f.path.clone());
                }
            }
            NR_PICK => self.nr_browse = Some(super::modsui::Browse::open_dll()),
            NR_FOLDER => super::neural::open_drop_folder(),
            _ => {}
        }
    }

    /// The DLL picker's entry `k` taken: a folder opened, or the file the model is made from.
    pub fn nr_pick(&mut self, k: usize) {
        let Some(b) = self.nr_browse.as_mut() else { return };
        b.cursor = k.min(b.entries.len().saturating_sub(1));
        if let Some(path) = b.enter() {
            self.nr_browse = None;
            super::neural::make_model(path);
        }
    }

    fn set(&mut self, v: Val, x: u32) {
        match v {
            Val::Tool(n) => self.tool_set(n, x),
            Val::Aniso => self.s.anisotropy = x as u16,
            Val::Antialias => self.s.antialias = x,
            Val::Grading => self.s.grading = x,
            Val::ToneMapping => self.s.tone_mapping = x,
            Val::ToneExposure => self.s.tone_exposure = x,
            Val::ToneWhite => self.s.tone_white = x,
            // A choice that can't run here is ignored; FSR 1 (7..10) runs everywhere.
            Val::Upscaler
                if match x {
                    1..=5 => crate::render::upscale::status(1).is_err(),
                    6 => crate::render::upscale::status(2).is_err(),
                    11..=15 => crate::render::upscale::status(crate::render::upscale::dlss::DLSS).is_err(),
                    _ => false,
                } => {}
            Val::Upscaler => match x {
                0 => self.s.upscaler = 0,
                1..=5 => (self.s.upscaler, self.s.upscale_quality) = (1, x - 1),
                7..=10 => (self.s.upscaler, self.s.upscale_quality) = (crate::render::fsr1::FSR1, x - 6),
                11..=15 => (self.s.upscaler, self.s.upscale_quality) = (crate::render::upscale::dlss::DLSS, x - 11),
                _ => self.s.upscaler = 2,
            },
            Val::UpscaleSharpness => self.s.upscale_sharpness = x,
            Val::Neural => self.neural_do(x),
            Val::DrawDistance => self.s.draw_distance = x,
            Val::CharacterDistance => self.s.character_distance = x,
            Val::VoyageDistance => self.s.voyage_distance = x,
            Val::ModelDetail => self.s.model_detail = x,
            Val::SendRate => self.s.send_interval = x,
            Val::PlayOnlineAutomation => self.s.playonline_automation = x != 0,
            Val::MoveRate => self.s.move_rate = x,
            Val::PartyTp => self.s.party_tp = x != 0,
            Val::ModernUi => self.s.modern_ui = x != 0,
            Val::ModernScale => self.s.modern_scale = x,
            Val::ModernOpacity => self.s.modern_opacity = x,
            Val::ResetPlaces => self.s.reset_places = x != 0,
            Val::EditLayout => self.s.edit_layout = x != 0,
            Val::Gamepad => self.s.gamepad = x != 0,
            Val::PadDeadZone => self.s.gamepad_dead = x,
            Val::MouseCamSpeed => self.s.mouse_camera_speed = x,
            Val::WorldVolume => self.s.world_volume = x.min(100),
            Val::AmbientVolume => self.s.ambient_volume = x.min(100),
            Val::InterfaceVolume => self.s.interface_volume = x.min(100),
            // Custom is shown, not picked: stepping onto it keeps the rows.
            Val::Quality => {
                if let Some(p) = crate::enhanced::PRESETS.get(x as usize) {
                    self.s.set_preset(*p);
                }
            }
            Val::Lighting => self.s.lighting = x,
            Val::MaterialMaps if !crate::material::gpu_supported() => {}
            Val::MaterialMaps => self.s.material_maps = x,
            Val::Shadows => self.s.shadows = x,
            Val::NightShadows => self.s.night_shadows = x,
            Val::Ssao => self.s.ssao = x != 0,
            Val::Ps2Accuracy => self.s.ps2_accuracy = x != 0,
            Val::CalmFlashes => self.s.calm_flashes = x != 0,
            Val::IndirectLight => self.s.indirect_light = x != 0,
            Val::Grass => self.s.grass = x,
            Val::GrassHeight => self.s.grass_height = x,
            Val::GrassWidth => self.s.grass_width = x,
            Val::GrassRange => self.s.grass_range = x,
            // The default's share is not kept.
            Val::GrassPlant(i) => {
                let key = crate::grasslib::PLANTS[i].key;
                if x == crate::grasslib::DEFAULT[i] as u32 {
                    self.s.grass_plants.remove(key);
                } else {
                    self.s.grass_plants.insert(key.into(), x);
                }
            }
            Val::Reflections => self.s.reflections = x != 0,
            Val::Water => self.s.water = x,
            Val::Bloom => self.s.bloom = x,
            Val::HeightFog => self.s.height_fog = x,
            Val::VolumetricFog => self.s.volumetric_fog = x,
            Val::GodRays => self.s.god_rays = x,
            Val::Dof => self.s.dof = x,
            Val::WetGround => self.s.wet_ground = x,
            Val::WeatherParticles => self.s.weather_particles = x,
            Val::WeatherKind(i) => self.s.weather_kinds = self.s.weather_kinds & !(1 << i) | u32::from(x != 0) << i,
            Val::SkyClouds => self.s.sky_clouds = x,
            Val::SkyCloudAmount => self.s.sky_cloud_amount = x,
            Val::SkyCloudSpeed => self.s.sky_cloud_speed = x,
            Val::CloudShadows => self.s.cloud_shadows = x,
            Val::TimersDock => self.s.timers_dock = x,
            Val::MinimapDock => self.s.minimap_dock = x,
            Val::MinimapSize => self.s.minimap_size = x,
            Val::RetailAspect => self.s.retail_aspect = x != 0,
            Val::CursorSize => self.s.cursor_size = x,
            Val::KeysHideCursor => self.s.keys_hide_cursor = x != 0,
            Val::SecondScreen => self.s.second_screen = x != 0,
            #[cfg(not(target_os = "android"))]
            Val::CompanionWindow => {
                self.s.companion_window = x != 0;
                self.s.companion_touched = true;
            }
            Val::GmTab => self.s.thor_gm_tab = x != 0,
            Val::TimeTab => self.s.thor_time_tab = x != 0,
            Val::ProgressTab => self.s.thor_progress_tab = x != 0,
            Val::TreasureTab => self.s.thor_treasure_tab = x != 0,
            Val::OpenTreasure => self.s.thor_open_treasure = x != 0,
            Val::TreasureAt => self.s.thor_treasure_at = x.clamp(1, 10) as u8,
            Val::LootBubbles => self.s.thor_loot_bubbles = x != 0,
            Val::BattleInAll => self.s.thor_battle_in_all = x != 0,
            Val::BestiaryTab => self.s.thor_bestiary_tab = x != 0,
            Val::PetsTab => self.s.thor_pets_tab = x != 0,
            Val::BlueTab => self.s.thor_blue_tab = x != 0,
            Val::BlueNotice => self.s.thor_blue_notice = x != 0,
            Val::FishingTab => self.s.thor_fishing_tab = x != 0,
            Val::PetsTap => self.s.thor_pets_tap = x != 0,
            Val::TargetCard => self.s.thor_target_card = x != 0,
            Val::CrossbarTop => self.s.thor_crossbar_top = x != 0,
            Val::MapNames => self.s.thor_map_names = x != 0,
            Val::MapHabitats => self.s.thor_map_habitats = x != 0,
            Val::HabitatReset => super::thor_map::ask_habitat_reset(x as u8),
            Val::MapGuide => self.s.thor_map_guide = x != 0,
            Val::QuestPin => {
                self.s.thor_quest_pin = x != 0;
                super::thor_quests::set_shown(x != 0);
            }
            Val::FocusCombo => self.s.thor_focus_combo = if x == 0 { 0 } else { 1 },
            Val::Swipe => self.s.thor_swipe = x != 0,
            Val::AndroidKeyboard => self.s.thor_android_keyboard = x != 0,
            Val::UpdateCheck => self.s.thor_update_check = x != 0,
            Val::UpdatePre => self.s.thor_update_prerelease = x != 0,
            Val::Export => {
                self.export_diag = x == 1;
                self.export_config = x == 2;
            }
            Val::Tabbed(i) => {
                if let Some((id, r)) = self.tab_rows.get_mut(i)
                    && let Some(c) = r.choices.get(x as usize)
                    && r.at != x as usize
                {
                    r.at = x as usize;
                    self.mod_changes.push((id.clone(), r.key.clone(), c.1.clone()));
                }
            }
            Val::Mod(i) => {
                let Some(k) = self.tab.checked_sub(EXTRA_TABS.len()) else { return };
                if let Some(p) = self.mod_pages.get_mut(k)
                    && let Some(r) = p.rows.get_mut(i)
                    && let Some(c) = r.choices.get(x as usize)
                    && r.at != x as usize
                {
                    r.at = x as usize;
                    self.mod_changes.push((p.id.clone(), r.key.clone(), c.1.clone()));
                }
            }
            _ => {}
        }
    }

    fn tool_get(&self, n: &str) -> u32 {
        self.s
            .tool
            .get(n)
            .copied()
            .or_else(|| crate::config::TOOL_DEFAULTS.iter().find(|d| d.0 == n).map(|d| d.1))
            .unwrap_or(0)
    }

    fn tool_set(&mut self, n: &str, x: u32) {
        if crate::config::TOOL_DEFAULTS.iter().any(|d| d.0 == n && d.1 == x) {
            self.s.tool.remove(n);
        } else {
            self.s.tool.insert(n.to_string(), x);
        }
    }

    /// A slider row's stops and the one it is at.
    fn stops(&self, r: &Row) -> (usize, usize) {
        let pos = |list: &[u32], cur: u32| list.iter().position(|&x| x == cur).unwrap_or(0);
        match r.val {
            Val::Size(a, b, k) => {
                let list = self.sizes(k);
                let cur = [self.tool_get(a), self.tool_get(b)];
                (list.len(), list.iter().position(|&x| x == cur).unwrap_or(0))
            }
            Val::Gamma => {
                (21, ((f32::from_bits(self.tool_get("0028")) + 1.0) * 10.0).round().clamp(0.0, 20.0) as usize)
            }
            Val::FrameLimit => (FRAME_LIMITS.len(), pos(&FRAME_LIMITS, self.s.frame_limit)),
            Val::Monitor => {
                (self.monitors.len().max(1), self.monitors.iter().position(|m| m.0 == self.s.monitor).unwrap_or(0))
            }
            Val::Gpu => (self.gpus.len() + 1, self.gpus.iter().position(|g| *g == self.s.gpu).map_or(0, |i| i + 1)),
            Val::ModernTheme => (
                self.themes.len().max(1),
                self.themes.iter().position(|t| t.eq_ignore_ascii_case(&self.s.modern_theme)).unwrap_or(0),
            ),
            // As Moved, Reset, then From each kept setup (the pick, not done yet).
            Val::ResetPlaces => (self.profiles.len() + 2, self.ui_pick),
            Val::Music => (21, (self.s.music / 5) as usize),
            Val::Effects => (21, (self.s.effects / 5) as usize),
            Val::ModernOpacity => (19, (self.s.modern_opacity.clamp(10, 100) / 5 - 2) as usize),
            v => {
                let list: Vec<u32> = r.choices.iter().map(|c| c.0).collect();
                (list.len(), pos(&list, self.get(v)))
            }
        }
    }

    /// Moves a slider row to stop `i`.
    fn set_stop(&mut self, r: &Row, i: usize) {
        let before = self.s.clone();
        match r.val {
            Val::Size(a, b, k) => {
                let list = self.sizes(k);
                let [x, y] = list[i.min(list.len() - 1)];
                let (old, ui) = ([self.tool_get(a), self.tool_get(b)], [self.tool_get("0037"), self.tool_get("0038")]);
                self.tool_set(a, x);
                self.tool_set(b, y);
                // A new Resolution resizes the window unless it is borderless at the desktop's size (0034 = 3): a Menu
                // Size step keeps its share of the window, and the lists follow the new size.
                if k == Sizes::Window && self.tool_get("0034") != 3 {
                    let moved = |from| crate::config::ui_step_moved(from, [x, y], ui);
                    if let Some([w, h]) = moved(self.window).or_else(|| moved(old)) {
                        self.tool_set("0037", w);
                        self.tool_set("0038", h);
                    }
                    self.window = [x, y];
                }
            }
            Val::Gamma => {
                let g = ((i.min(20) as f32 - 10.0) / 10.0 * 10.0).round() / 10.0;
                self.tool_set("0028", if g == 0.0 { 0 } else { g.to_bits() });
            }
            Val::FrameLimit => self.s.frame_limit = FRAME_LIMITS[i.min(FRAME_LIMITS.len() - 1)],
            Val::Monitor => {
                if let Some(m) = self.monitors.get(i) {
                    self.s.monitor = m.0.clone();
                }
            }
            Val::ModernTheme => {
                if let Some(t) = self.themes.get(i) {
                    self.s.modern_theme = t.clone();
                }
            }
            Val::Gpu => {
                self.s.gpu = if i == 0 { String::new() } else { self.gpus.get(i - 1).cloned().unwrap_or_default() }
            }
            Val::ResetPlaces => self.ui_pick = i.min(self.profiles.len() + 1),
            Val::Music => self.s.music = (i as u32 * 5).min(100),
            Val::Effects => self.s.effects = (i as u32 * 5).min(100),
            Val::ModernOpacity => self.s.modern_opacity = ((i as u32 + 2) * 5).clamp(10, 100),
            v => {
                if let Some(c) = r.choices.get(i) {
                    self.set(v, c.0);
                }
            }
        }
        if self.s != before {
            self.dirty = true;
        }
    }

    /// The row's value as a slider shows it.
    fn shown(&self, r: &Row) -> String {
        match r.val {
            Val::Size(a, b, k) => {
                let cur = [self.tool_get(a), self.tool_get(b)];
                if cfg!(target_os = "android")
                    && k == Sizes::Background
                    && let Some(name) = phone_background(self.window).iter().find(|(s, n)| *s == cur && !n.is_empty())
                {
                    return name.1.to_string();
                }
                match cur {
                    [0, _] | [_, 0] => {
                        if cfg!(target_os = "android") && k == Sizes::Background {
                            "100%".into()
                        } else {
                            "Window".into()
                        }
                    }
                    [x, y] => format!("{x}x{y}"),
                }
            }
            Val::Gamma => format!("{:+.1}", f32::from_bits(self.tool_get("0028"))),
            Val::FrameLimit if self.s.frame_limit == 0 => "Unlimited".into(),
            Val::FrameLimit => format!("{}", self.s.frame_limit),
            Val::Music => format!("{}%", self.s.music),
            Val::Effects => format!("{}%", self.s.effects),
            Val::ModernOpacity => format!("{}%", self.s.modern_opacity),
            Val::Monitor => self
                .monitors
                .iter()
                .find(|m| m.0 == self.s.monitor)
                .or(self.monitors.first())
                .map_or_else(|| "Default".into(), |m| m.0.clone()),
            // A pick not done yet asks.
            Val::ResetPlaces => match self.ui_pick {
                0 => "As Moved".into(),
                1 => "Reset?".into(),
                k => self.profiles.get(k - 2).map_or_else(
                    || "As Moved".into(),
                    |p| format!("From {}?", super::uiconf::label(&self.profiles, p)),
                ),
            },
            Val::ModernTheme => self.s.modern_theme.clone(),
            Val::Gpu if self.s.gpu.is_empty() => "Default".into(),
            // The name without the driver's part ("AMD Radeon RX 6800 XT (RADV NAVI21)").
            Val::Gpu => self.s.gpu.split(" (").next().unwrap_or_default().to_string(),
            v => {
                let x = self.get(v);
                r.choices.iter().find(|c| c.0 == x).map_or(x.to_string(), |c| c.1.to_string())
            }
        }
    }

    /// The column of a buttons row whose choice holds (the cursor's start on it).
    fn marked_col(&self) -> usize {
        if self.on_mods() {
            return self.mods_marked();
        }
        let Some(r) = self.row.checked_sub(1).and_then(|i| self.rows().get(i).cloned()) else { return 0 };
        match Self::ctl(&r) {
            Ctl::Buttons(_) => r.choices.iter().position(|c| c.0 == self.get(r.val)).unwrap_or(0),
            Ctl::Slider => 0,
        }
    }

    fn cols(&self, row: usize) -> usize {
        if self.on_mods() {
            return self.mods_cols(row);
        }
        match row.checked_sub(1).and_then(|i| self.rows().get(i).cloned()) {
            None => 1,
            Some(r) => match Self::ctl(&r) {
                Ctl::Buttons(n) => n,
                Ctl::Slider => 1,
            },
        }
    }

    /// Turns the page by `d`, the cursor kept on its row where the page shows it at its top; a slider being edited
    /// lets go.
    fn turn(&mut self, d: i32) {
        self.edit = false;
        self.tab = (self.tab as i32 + d).rem_euclid(self.tabs().len() as i32) as usize;
        let shown = if self.on_mods() {
            let keys = self.catalogue_keys.clone();
            let m = self.mods_ui.get_or_insert_with(|| super::modsui::Mods::open(keys));
            // An install's failure belongs to the page it was asked on; DAT Packs and Mods share the list's top.
            (m.error, m.top) = (None, 0);
            super::modsui::VISIBLE
        } else {
            ROWS
        };
        // Turning the page starts the next at its top.
        self.row = self.row.min(self.row_count()).min(shown);
        self.col = self.marked_col();
        self.top.set(0);
        self.drawn.set(None);
        self.sounds.push(Se::Cursor);
    }

    /// Enter on the cursor's control.
    fn enter(&mut self) {
        if self.on_mods() {
            return self.mods_enter();
        }
        let Some(r) = self.row.checked_sub(1).and_then(|i| self.rows().get(i).cloned()) else { return };
        match Self::ctl(&r) {
            Ctl::Buttons(_) => {
                let before = self.s.clone();
                if let Some(c) = r.choices.get(self.col) {
                    self.set(r.val, c.0);
                }
                self.dirty |= self.s != before;
                self.sounds.push(Se::Select);
            }
            Ctl::Slider => {
                self.edit = true;
                self.sounds.push(Se::Select);
            }
        }
    }

    /// A key; returns true when the page closes (Escape). Left / Right move between a row's buttons; on the page name
    /// (a stop of ours above the rows) or a slider row, or with Ctrl / Alt (the lists' page modifier), they turn the
    /// page.
    #[cfg(test)]
    pub fn key(&mut self, key: egui::Key) -> bool {
        self.key_mod(key, false)
    }

    /// Shift+Tab (the pad's LB): the previous tab.
    pub fn tab_back(&mut self) {
        self.sounds.clear();
        self.turn(-1);
    }

    pub fn key_mod(&mut self, key: egui::Key, page_mod: bool) -> bool {
        self.sounds.clear();
        if self.on_mods() {
            return self.mods_key(key, page_mod);
        }
        if self.edit {
            let Some(r) = self.row.checked_sub(1).and_then(|i| self.rows().get(i).cloned()) else {
                self.edit = false;
                return false;
            };
            let (n, i) = self.stops(&r);
            match key {
                egui::Key::ArrowRight if i + 1 < n => self.set_stop(&r, i + 1),
                egui::Key::ArrowLeft if i > 0 => self.set_stop(&r, i - 1),
                egui::Key::Enter | egui::Key::Escape => {
                    self.edit = false;
                    self.sounds.push(if key == egui::Key::Enter { Se::Select } else { Se::Cancel });
                    if matches!(r.val, Val::ResetPlaces) {
                        if key == egui::Key::Enter {
                            self.ui_done();
                        } else {
                            self.ui_pick = 0;
                        }
                    }
                }
                _ => {}
            }
            return false;
        }
        let span = self.rows().len() + 1;
        match key {
            egui::Key::ArrowDown | egui::Key::ArrowUp => {
                let d = if key == egui::Key::ArrowDown { 1 } else { span - 1 };
                self.row = (self.row + d) % span;
                self.col = self.marked_col().min(self.cols(self.row) - 1);
                self.sounds.push(Se::Cursor);
            }
            egui::Key::ArrowLeft | egui::Key::ArrowRight => {
                let c = self.cols(self.row);
                let d = if key == egui::Key::ArrowRight { 1 } else { -1 };
                if c > 1 && !page_mod {
                    self.col = (self.col as i32 + d).rem_euclid(c as i32) as usize;
                    self.sounds.push(Se::Cursor);
                } else {
                    self.turn(d);
                }
            }
            egui::Key::Enter => self.enter(),
            egui::Key::Tab => self.turn(1),
            egui::Key::Escape => return true,
            _ => {}
        }
        false
    }

    /// The page's top left.
    fn origin(&self, gu: &GameUi, sw: f32, sh: f32) -> (f32, f32) {
        if self.in_game
            && let Some(p) = gu.window_xy("menu    conf2win", sw, sh)
        {
            return p;
        }
        (((sw - W) / 2.0).round(), ((sh - H) / 2.0).round())
    }

    /// The first heading, under the arrows (miss00 starts its rows at y 40).
    const TOP: f32 = 36.0;

    /// The page arrows' rects relative to the page (a little larger than the sprites, for the pointer).
    fn arrow_rects(&self) -> [[f32; 4]; 2] {
        ARROWS.map(|x| [x - 4.0, ARROW_Y - 4.0, 26.0, 17.0])
    }

    /// The shown rows' controls relative to the page, (row, col, rect), the page scrolled to keep the cursor in view.
    fn controls(&self) -> Vec<(usize, usize, [f32; 4])> {
        if self.on_mods() {
            return self.mods_controls(self.mods_top());
        }
        self.controls_at(self.view_top())
    }

    /// The controls of the rows shown from `top`.
    fn controls_at(&self, top: usize) -> Vec<(usize, usize, [f32; 4])> {
        let mut out = Vec::new();
        for (i, r) in self.rows().iter().enumerate().skip(top).take(ROWS) {
            let y = Self::TOP + PITCH * (i - top) as f32 + 14.0;
            // conf2win's two 88-px and conf3win's three 64-px columns; a caption that does not fit (12 px of the
            // button are its ends) lays the row out from the bullets' column, each button as wide as its caption.
            let widths: Vec<f32> =
                r.choices.iter().map(|c| (super::super::render::screens::label_width(&c.1) + 12.0).ceil()).collect();
            let need = widths.iter().copied().fold(0.0, f32::max);
            match Self::ctl(r) {
                Ctl::Buttons(n) if n <= 2 && need <= 88.0 => {
                    for (c, x) in WIDE.iter().enumerate().take(n) {
                        out.push((i + 1, c, [*x, y, 88.0, 16.0]));
                    }
                }
                Ctl::Buttons(n) if n == 3 && need <= 64.0 => {
                    for (c, x) in NARROW.iter().enumerate().take(n) {
                        out.push((i + 1, c, [*x, y, 64.0, 16.0]));
                    }
                }
                Ctl::Buttons(n) => {
                    for (c, b) in Self::fit_row(&widths[..n.min(widths.len())]).into_iter().enumerate() {
                        out.push((i + 1, c, [b.0, y, b.1, 16.0]));
                    }
                }
                Ctl::Slider => out.push((i + 1, 0, [SLIDER_X, y, SLIDER_W, 16.0])),
            }
        }
        out
    }

    /// A row of buttons too wide for the columns, as (x, width): each at least 64 px and as wide as its caption, 8 px
    /// apart from the bullets' column; a row that would pass the scroll bar's column has its gaps, then its buttons,
    /// narrowed to fit.
    fn fit_row(widths: &[f32]) -> Vec<(f32, f32)> {
        let n = widths.len();
        if n == 0 {
            return Vec::new();
        }
        let room = W - 16.0 - WIDE_X;
        let mut ws: Vec<f32> = widths.iter().map(|w| w.max(64.0)).collect();
        let sum: f32 = ws.iter().sum();
        let gaps = (n - 1) as f32;
        let gap = if gaps > 0.0 { ((room - sum) / gaps).floor().clamp(2.0, 8.0) } else { 0.0 };
        let over = sum + gap * gaps - room;
        if over > 0.0 {
            let k = (sum - over) / sum;
            ws.iter_mut().for_each(|w| *w = (*w * k).floor());
        }
        let mut x = WIDE_X;
        ws.into_iter()
            .map(|w| {
                let b = (x, w);
                x += w + gap;
                b
            })
            .collect()
    }

    /// The pointer: controls follow it; a click is Enter, on a slider it sets the stop under the pointer.
    pub fn pointer(&mut self, gu: &GameUi, p: (f32, f32), moved: bool, clicked: bool, sw: f32, sh: f32) {
        self.sounds.clear();
        self.hover = false;
        let (x, y) = self.origin(gu, sw, sh);
        if let Some(k) = self
            .arrow_rects()
            .iter()
            .position(|r| p.0 >= x + r[0] && p.1 >= y + r[1] && p.0 < x + r[0] + r[2] && p.1 < y + r[1] + r[3])
        {
            self.hover = true;
            if clicked {
                self.edit = false;
                self.turn(if k == 0 { -1 } else { 1 });
            }
            return;
        }
        if self.on_mods() && self.mods_ui.as_ref().is_some_and(|m| m.held.is_some()) {
            return;
        }
        let shown = match self.drawn.get() {
            Some(t) if self.on_mods() => self.mods_controls(t),
            Some(t) => self.controls_at(t),
            None => self.controls(),
        };
        let hit = shown
            .into_iter()
            .find(|(_, _, r)| p.0 >= x + r[0] && p.1 >= y + r[1] && p.0 < x + r[0] + r[2] && p.1 < y + r[1] + r[3]);
        let Some((row, col, r)) = hit else { return };
        self.hover = true;
        if (moved || clicked) && (row, col) != (self.row, self.col) && !self.edit {
            self.row = row;
            self.col = col;
            self.sounds.push(Se::Cursor);
        }
        if !clicked {
            return;
        }
        if let Some(rw) = self.rows().get(row - 1).cloned()
            && matches!(Self::ctl(&rw), Ctl::Slider)
        {
            let (n, _) = self.stops(&rw);
            let f = ((p.0 - x - r[0]) / r[2]).clamp(0.0, 1.0);
            self.set_stop(&rw, (f * (n - 1) as f32).round() as usize);
            if matches!(rw.val, Val::ResetPlaces) {
                self.ui_done();
            }
            self.edit = false;
            self.sounds.push(Se::Select);
            return;
        }
        self.enter();
    }

    /// Draws the page; returns its rect.
    pub fn draw(&self, gu: &mut GameUi, sw: f32, sh: f32) -> [f32; 4] {
        const N: u32 = 0x8080_8080;
        const ON: u32 = 0x8080_5020;
        let (x, y) = self.origin(gu, sw, sh);
        gu.frame(x, y, W, H);
        // miss00: the arrows and the page's name.
        gu.sprite("menu    frames", 25, x + ARROWS[0], y + ARROW_Y, N);
        gu.sprite("menu    frames", 26, x + ARROWS[1], y + ARROW_Y, N);
        gu.text(&self.tabs()[self.tab], x + NAME_XY.0, y + NAME_XY.1, 0, [0x80; 4]);
        if self.row == 0 {
            gu.cursor(x + NAME_XY.0 - 4.0, y + NAME_XY.1);
        }
        if self.on_mods() {
            self.mods_draw(gu, x, y);
            return [x, y, W, H];
        }
        let ctls = self.controls();
        let focus = |row: usize, col: usize| self.row == row && self.col == col;
        let mut hand = None;
        let rows = self.rows();
        let top = self.view_top();
        self.drawn.set(Some(top));
        // A long page's headings stop short of the scroll bar.
        let head_room = if rows.len() > ROWS { W - 52.0 } else { f32::INFINITY };
        for (i, r) in rows.iter().enumerate().skip(top).take(ROWS) {
            let hy = y + Self::TOP + PITCH * (i - top) as f32;
            // The bullet (465 cell 2, drawn at its place (20, 27) on the page) moved to the heading.
            if let Some(b) = gu.cell_bounds("menu    windowps", 465, 2) {
                gu.sprite_cells("menu    windowps", 465, 2..3, x + 20.0 - b[0], hy + 2.0 - b[1], N);
            }
            let mut head = r.label.clone();
            let icon_w = if self.warns(r) { 16.0 } else { 0.0 };
            while gu.label_width(&head) > head_room - icon_w && head.pop().is_some() {}
            gu.label(&head, x + 32.0, hy, N, false);
            let icon =
                if self.warns(r) { gu.warning_icon(x + 32.0 + gu.label_width(&head) + 4.0, hy) + 4.0 } else { 0.0 };
            // A slider's value at the heading's end, right-aligned to the slider's (cut to the room left).
            if matches!(Self::ctl(r), Ctl::Slider) {
                let room = SLIDER_X + SLIDER_W - 32.0 - gu.label_width(&r.label) - icon - 16.0;
                let mut v = self.shown(r);
                while gu.label_width(&v) > room && v.pop().is_some() {}
                let vw = gu.label_width(&v);
                gu.label(&v, x + SLIDER_X + SLIDER_W - vw, hy, N, false);
            }
            for (_, c, b) in ctls.iter().filter(|c| c.0 == i + 1) {
                let on = focus(i + 1, *c) && !self.edit;
                match Self::ctl(r) {
                    Ctl::Buttons(_) => {
                        let d = if on { -1.0 } else { 0.0 };
                        button(gu, [x + b[0] + d, y + b[1] + d, b[2], b[3]], if on { ON } else { N });
                        // A caption cut to its button (a row narrowed to fit the frame).
                        let mut cap = r.choices[*c].1.clone();
                        while gu.label_width(&cap) > b[2] - 12.0 && cap.pop().is_some() {}
                        gu.label(&cap, x + b[0] + 5.0 + d, y + b[1] + 1.0 + d, if on { ON } else { N }, true);
                        if r.choices[*c].0 == self.get(r.val) {
                            marker(gu, x + b[0], y + b[1], b[2]);
                        }
                    }
                    Ctl::Slider => {
                        // The Config pages' slider: track windowps 383, fill 384 (brighter while edited).
                        let (n, k) = self.stops(r);
                        let f = if n > 1 { k as f32 / (n - 1) as f32 } else { 1.0 };
                        let editing = self.edit && focus(i + 1, 0);
                        // The track is baked into each page's backing (465 cells 8..10 under conf2win child 3 at (88, 80)).
                        gu.sprite_cells("menu    windowps", 465, 8..11, x + b[0] - 88.0, y + b[1] - 80.0, N);
                        if f > 0.0 {
                            gu.sprite_scaled(
                                "menu    windowps",
                                384,
                                x + b[0],
                                y + b[1],
                                f,
                                1.0,
                                if editing { 0xa0a0_a0a0 } else { N },
                            );
                        }
                    }
                }
                if focus(i + 1, *c) && !self.edit {
                    hand = Some((x + b[0], y + b[1]));
                }
            }
        }
        if let Some((hx, hy)) = hand {
            gu.cursor(hx, hy);
        }
        // A page longer than ROWS: the Config pages' bar at the right edge. In game the site is there on every page,
        // so the wheel stays with the screen (not the camera behind it); the title screen has no bar input.
        let (bx, by, bh) = (x + W - 12.0, y + Self::TOP, PITCH * ROWS as f32);
        if rows.len() > ROWS {
            gu.scroll_bar(bx, by, bh, rows.len(), ROWS, top);
        }
        if self.in_game {
            gu.bar_site(super::scrollbar::Owner::Settings, bx, by, bh, rows.len(), ROWS, top);
        }
        [x, y, W, H]
    }

    /// The first row shown, moved as little as it takes for the cursor's row to show (the page name keeps it).
    fn view_top(&self) -> usize {
        let n = self.rows().len();
        let mut top = self.top.get().min(n.saturating_sub(ROWS));
        if let Some(i) = self.row.checked_sub(1) {
            super::scrollbar::keep_in_view(&mut top, i.min(n.saturating_sub(1)), ROWS);
        }
        self.top.set(top);
        top
    }

    /// The DAT Packs / Mods list's first row: the shared top, inside this page's list and keeping the cursor in view.
    fn mods_top(&self) -> usize {
        let n = self.mods_total();
        let mut top = self.mods_ui.as_ref().map_or(0, |m| m.top).min(n.saturating_sub(super::modsui::VISIBLE));
        if let Some(i) = self.row.checked_sub(1) {
            super::scrollbar::keep_in_view(&mut top, i.min(n.saturating_sub(1)), super::modsui::VISIBLE);
        }
        top
    }

    /// The bar's message (a row, a page, the thumb's place) on a long page: the rows scroll and the hand stays on its
    /// screen line (scrollbar::rows_abs, the row lists' rule), moving to the row now there. True when the page moved.
    pub fn bar(&mut self, m: super::scrollbar::Msg) -> bool {
        if self.on_mods() {
            return self.mods_bar(m);
        }
        if self.edit {
            return false;
        }
        let n = self.rows().len();
        let mut top = self.view_top();
        let mut at = self.row.checked_sub(1).unwrap_or(top);
        let moved = super::scrollbar::rows_abs(m, &mut top, &mut at, n, ROWS);
        self.top.set(top);
        if moved && self.row != 0 {
            self.row = at + 1;
            self.col = self.marked_col().min(self.cols(self.row).saturating_sub(1));
        }
        moved
    }

    /// Puts the cursor on a page (an index of TABS for Settings; one left out here is the first) and row (offscreen
    /// shots; 0 the page name).
    pub fn goto(&mut self, tab: usize, row: usize) {
        self.tab = match self.kind {
            Kind::Settings => self.pages().iter().position(|t| *t == tab).unwrap_or(0),
            Kind::Extras => tab.min(self.tabs().len() - 1),
        };
        if self.on_mods() {
            let keys = self.catalogue_keys.clone();
            let m = self.mods_ui.get_or_insert_with(|| super::modsui::Mods::open(keys));
            m.wait_scan();
            let _ = m.tick(&mut self.s.mods);
        }
        self.row = row.min(self.row_count());
        self.col = self.marked_col();
        self.top.set(0);
        self.drawn.set(None);
        let mods = self.kind == Kind::Settings && self.page() >= PACKS;
        if let Some(m) = self.mods_ui.as_mut().filter(|_| mods) {
            m.top = 0;
            m.follow(self.row);
        }
    }

    /// Extras turned to a Lua mod's page (`/lua settings`).
    pub fn goto_mod(&mut self, id: &str) {
        if let Some(k) = self.mod_pages.iter().position(|p| p.id == id) {
            self.goto(EXTRA_TABS.len() + k, 1);
        }
    }

    fn warns(&self, r: &Row) -> bool {
        self.warning(r).is_some()
    }

    /// Ours, not retail: the Background row's warning while it draws more pixels than the window. The scene and every
    /// per-pixel pass after it (shadows' receive pass, ambient occlusion, sky, water, fog, bloom, ...) run at the
    /// Background size (client frame_targets), so the cost grows with its pixel count. An upscaler or Neural Rendering
    /// leaves Background unused (but with 3D LCD Mode, 0030, which neither runs with), so it never warns then; DLSS
    /// refusing a window size (dlss::usable) falls back to Background unwarned.
    fn warning(&self, r: &Row) -> Option<String> {
        if !matches!(r.val, Val::Size(_, _, Sizes::Background)) {
            return None;
        }
        let neural = self.enhanced && self.s.neural && crate::render::upscale::neural_status().is_ok();
        if self.tool_get("0030") == 0 && (self.get(Val::Upscaler) != 0 || neural) {
            return None;
        }
        let px = |s: [u32; 2]| u64::from(s[0]) * u64::from(s[1]);
        // As crate::config::Config::background: 0 is the window's size, the rest capped at 8192.
        let [w, h] = match [self.tool_get("0003"), self.tool_get("0004")] {
            [w, h] if w > 0 && h > 0 => [w.min(8192), h.min(8192)],
            _ => return None,
        };
        let times = px([w, h]) as f64 / px(self.window).max(1) as f64;
        if times <= 1.0 {
            return None;
        }
        // One decimal (half up), none on a whole number; just over the window's reads as such, not "1 times".
        let times = match format!("{:.1}", (times * 10.0).round() / 10.0) {
            n if n == "1.0" => "slightly more than".to_string(),
            n => format!("{} times", n.trim_end_matches(".0")),
        };
        let mut t = format!("Performance will drop: the 3D world is drawn at {w}x{h}, {times} the window's pixels.");
        if self.effects_on() {
            t += " Every Enhanced Graphics effect that is on is drawn at that size too.";
        }
        // 4K as the most only where the window is under it (else Window is already more).
        let [mw, mh] = BACKGROUND_MOST;
        t += &if px([w, h]) > px(BACKGROUND_MOST) && px(self.window) < px(BACKGROUND_MOST) {
            format!(" Use Window, or {mw}x{mh} (4K) at most.")
        } else {
            " Use Window for speed.".to_string()
        };
        Some(t)
    }

    /// Whether an Enhanced Graphics row whose cost grows with the pixels drawn is on: Draw Distance and Model Detail
    /// only reach farther and add detail far off, so they are left out.
    fn effects_on(&self) -> bool {
        use crate::enhanced::{PRESETS, Preset};
        let s = &self.s;
        let per_pixel = Preset { draw_distance: PRESETS[0].draw_distance, model_detail: 0, ..s.preset() };
        self.enhanced
            && (per_pixel != PRESETS[0]
                || s.dof != 0
                || s.grading != 0
                || s.tone_mapping != 0
                || s.material_maps != 0
                || s.cloud_shadows != 0)
    }

    /// The cursor's row on a page of ours (not the Mods pages, nor the page name).
    fn cursor_row(&self) -> Option<Row> {
        if self.on_mods() {
            return None;
        }
        self.row.checked_sub(1).and_then(|i| self.rows().get(i).cloned())
    }

    /// The help bar's text for the cursor's row, with when a change shows.
    pub fn help(&self) -> String {
        if self.on_mods() {
            return if self.s.modern_ui { self.modern_mods_help() } else { self.mods_help() };
        }
        let Some(r) = self.cursor_row() else {
            return format!("Left / Right: another page of {}.", self.title().to_lowercase());
        };
        self.row_help(&r)
    }

    /// `help` as the modern page shows it (`plain`), the warning first.
    fn modern_help(&self) -> String {
        match self.cursor_row() {
            Some(r) => self.modern_row_help(&r),
            None => plain(&self.help()),
        }
    }

    fn row_help(&self, r: &Row) -> String {
        self.warned(r, self.row_help_body(r))
    }

    fn modern_row_help(&self, r: &Row) -> String {
        self.warned(r, plain(&self.row_help_body(r)))
    }

    /// `body` behind the row's warning, if it has one.
    fn warned(&self, r: &Row, body: String) -> String {
        match self.warning(r) {
            Some(w) => format!("{w} {body}"),
            None => body,
        }
    }

    /// A row's help without the Background warning.
    fn row_help_body(&self, r: &Row) -> String {
        let when = match r.when {
            When::Now => "",
            When::NextZone => " Takes effect at the next zone load.",
            When::Restart => " Takes effect on restart.",
        };
        let why = match r.val {
            Val::Gpu if !self.enhanced => format!(" {NO_ENHANCED}"),
            Val::MaterialMaps if !crate::material::gpu_supported() => {
                " Unavailable here: the GPU (or the OpenGL backend) has no BC texture compression.".to_string()
            }
            Val::Upscaler => {
                use crate::render::upscale::dlss::{Fetch, fetch_state};
                let why = match (crate::render::upscale::status(1), crate::render::upscale::status(2)) {
                    (Err(e), _) => format!(" FSR 3.1 can't run here ({e}), so FSR 1 is offered."),
                    (Ok(()), Err(e)) => format!(" {e}."),
                    _ => String::new(),
                };
                let dlss = match fetch_state() {
                    Fetch::Running => {
                        " Downloading NVIDIA's DLSS runtime (59 MB); the picture is scaled plainly until it is in."
                            .to_string()
                    }
                    Fetch::Failed(e) => format!(" The DLSS runtime download failed ({e})."),
                    Fetch::Idle | Fetch::Done => String::new(),
                };
                why + &dlss
            }
            _ => String::new(),
        };
        format!("{}{when}{why}", r.help)
    }

    pub fn title(&self) -> &'static str {
        if self.kind == Kind::Extras { "Extras" } else { "Settings" }
    }
}

/// The Settings window's pages (client/modern/config.rs): any row of ours, Settings' or Extras', by its label, whatever
/// page this state is on. A row left out here (in game, or with the modern interface) is None.
impl SettingsUi {
    /// A plant's share the config holds between the stops is a stop of its own while it is kept.
    fn own_stop(&self, r: &mut Row) {
        // Graphics Quality reads Custom while the rows match no preset.
        if matches!(r.val, Val::Quality) && self.get(r.val) == CUSTOM {
            r.choices.push((CUSTOM, "Custom".into()));
        }
        if matches!(r.val, Val::GrassPlant(_) | Val::Dof | Val::ToneExposure | Val::ToneWhite) {
            let x = self.get(r.val);
            if let Err(i) = r.choices.binary_search_by_key(&x, |c| c.0) {
                let label =
                    if matches!(r.val, Val::ToneExposure | Val::ToneWhite) { format!("{x}%") } else { x.to_string() };
                r.choices.insert(i, (x, label));
            }
        }
    }

    fn find(&self, label: &str) -> Option<Row> {
        let pages = (0..PACKS)
            .filter(|t| self.enhanced || !ENHANCED.contains(t))
            .map(|t| (Kind::Settings, t))
            .chain((0..EXTRA_TABS.len()).map(|t| (Kind::Extras, t)));
        let ours = pages
            .flat_map(|(k, t)| rows(k, t, self.in_game, self.s.modern_ui).iter())
            .chain(MODERN_ONLY.iter().filter(|_| self.s.modern_ui))
            .chain(COMPANION_ROWS)
            .find(|r| r.label == label && (self.enhanced || !enhanced_row(&r.val)))
            // Exposure and White Point only while Tone Mapping is on (as on the Upscaling page).
            .filter(|r| !matches!(r.val, Val::ToneExposure | Val::ToneWhite) || self.s.tone_mapping != 0)
            .map(Row::from)
            .map(|mut r| {
                if matches!(r.val, Val::Neural) {
                    neural_row(&mut r, self.s.modern_ui);
                }
                self.own_stop(&mut r);
                r
            });
        // Else a bundled mod's, in its extra's place.
        ours.or_else(|| self.tab_rows.iter().position(|(_, r)| r.label == label).map(|i| self.tab_row(i)))
    }

    fn vrow(&self, r: &Row) -> VRow {
        let ctl = match Self::ctl(r) {
            Ctl::Buttons(_) if actions(r) => VCtl::Actions(r.choices.iter().map(|c| c.1.clone()).collect()),
            Ctl::Buttons(_) => {
                VCtl::Buttons(r.choices.iter().map(|c| (c.1.to_string(), c.0 == self.get(r.val))).collect())
            }
            Ctl::Slider => {
                let (n, at) = self.stops(r);
                if range(r) {
                    VCtl::Slider { n, at, shown: self.shown(r) }
                } else {
                    let labels = self.stop_labels(r, n);
                    let drop = listed(r) || labels.len() > PICK_MAX;
                    VCtl::Choice { labels, at, shown: self.shown(r), drop }
                }
            }
        };
        let label = if self.warns(r) { format!("{} \u{26a0}", r.label) } else { r.label.to_string() };
        VRow { label, ctl }
    }

    /// Whether the row named `label` holds a retail setting (a config-tool value, a size, Gamma Base, Party TP).
    pub fn retail(&self, label: &str) -> bool {
        self.find(label).is_some_and(|r| matches!(r.val, Val::Tool(_) | Val::Size(..) | Val::Gamma | Val::PartyTp))
    }

    /// The row named `label` as the modern layer draws it, and its help line.
    pub fn item(&self, label: &str) -> Option<(VRow, String)> {
        let r = self.find(label)?;
        Some((self.vrow(&r), self.modern_row_help(&r)))
    }

    /// The row named `label` set: its button `x` taken, or its slider to stop `x`.
    pub fn item_set(&mut self, label: &str, x: usize, click: bool) {
        let Some(r) = self.find(label) else { return };
        self.sounds.clear();
        match Self::ctl(&r) {
            Ctl::Buttons(_) => {
                let before = self.s.clone();
                if let Some(c) = r.choices.get(x) {
                    self.set(r.val, c.0);
                }
                self.dirty |= self.s != before;
                self.sounds.push(Se::Select);
            }
            Ctl::Slider => {
                if self.stops(&r).1 != x {
                    self.set_stop(&r, x);
                    if !click {
                        self.sounds.push(Se::Cursor);
                    }
                }
                self.ui_mouse |= click && matches!(r.val, Val::ResetPlaces);
            }
        }
    }

    /// UI Setup's pick done: Reset or From goes to the app, and the row reads As Moved again.
    fn ui_done(&mut self) {
        let pick = std::mem::take(&mut self.ui_pick);
        self.ui_mouse = false;
        self.s.reset_places = pick == 1;
        self.s.copy_ui = pick.checked_sub(2).filter(|k| *k < self.profiles.len());
        self.dirty |= self.s.reset_places || self.s.copy_ui.is_some();
    }

    /// Enter in the modern pages on UI Setup (the topic page's row `label`, else this page's cursor row): its pick
    /// done; true when there was one.
    pub fn ui_enter(&mut self, label: Option<&str>) -> bool {
        let row = match label {
            Some(l) => self.find(l),
            None => self.row.checked_sub(1).and_then(|i| self.rows().get(i).cloned()),
        };
        if self.ui_pick == 0 || !row.is_some_and(|r| matches!(r.val, Val::ResetPlaces)) {
            return false;
        }
        self.ui_done();
        self.sounds.push(Se::Select);
        true
    }

    /// Each frame the mouse's buttons are up: a UI Setup pick the mouse made (a click, a drag let go) is done.
    pub fn mouse_up(&mut self) {
        if self.ui_mouse {
            self.ui_done();
        }
    }

    /// Every label of ours, for the Settings window's test that each row has a place.
    #[cfg(test)]
    pub fn all_labels(in_game: bool, modern: bool) -> Vec<&'static str> {
        let pages = (0..PACKS).map(|t| (Kind::Settings, t)).chain((0..EXTRA_TABS.len()).map(|t| (Kind::Extras, t)));
        let extra = MODERN_ONLY.iter().filter(|_| modern).chain(COMPANION_ROWS);
        pages.flat_map(|(k, t)| rows(k, t, in_game, modern).iter()).chain(extra).map(|r| r.label).collect()
    }
}

/// The most options a modern page's ◀ Value ▶ picker holds; a row with more is a dropdown.
pub const PICK_MAX: usize = 6;

/// A row the modern pages draw as a slider: a real range (volumes, brightness, a size, a count), not a list of named
/// choices.
fn range(r: &Row) -> bool {
    matches!(
        r.val,
        Val::Gamma
            | Val::Music
            | Val::Effects
            | Val::ModernOpacity
            | Val::ModernScale
            | Val::PadDeadZone
            | Val::GrassPlant(_)
            | Val::Dof
            | Val::Tool("0029")
            | Val::WorldVolume
            | Val::AmbientVolume
            | Val::InterfaceVolume
    )
}

/// A row the modern pages draw as a dropdown however few its choices: sizes, the machine's monitors and graphics
/// cards, the upscalers, UI Setup's saved setups.
fn listed(r: &Row) -> bool {
    matches!(r.val, Val::Size(..) | Val::Monitor | Val::Gpu | Val::Upscaler | Val::ResetPlaces | Val::ModernTheme)
}

impl SettingsUi {
    /// The name of each of `n` stops of a row set by stop (what `shown` reads at each).
    fn stop_labels(&self, r: &Row, n: usize) -> Vec<String> {
        let size = |[x, y]: [u32; 2]| if x == 0 || y == 0 { "Window".to_string() } else { format!("{x}x{y}") };
        let out: Vec<String> = match r.val {
            Val::Size(_, _, k) => self.sizes(k).into_iter().map(size).collect(),
            Val::FrameLimit => {
                FRAME_LIMITS.iter().map(|&f| if f == 0 { "Unlimited".into() } else { f.to_string() }).collect()
            }
            Val::Monitor if self.monitors.is_empty() => vec!["Default".into()],
            Val::Monitor => self.monitors.iter().map(|m| m.0.clone()).collect(),
            Val::Gpu => std::iter::once("Default".to_string())
                .chain(self.gpus.iter().map(|g| g.split(" (").next().unwrap_or_default().to_string()))
                .collect(),
            Val::ResetPlaces => ["As Moved".to_string(), "Reset".to_string()]
                .into_iter()
                .chain(self.profiles.iter().map(|p| format!("From {}", super::uiconf::label(&self.profiles, p))))
                .collect(),
            Val::ModernTheme => self.themes.clone(),
            _ => r.choices.iter().map(|c| c.1.to_string()).collect(),
        };
        debug_assert_eq!(out.len(), n, "{}", r.label);
        out
    }
}

/// A row as the modern layer draws it: its heading and controls (its help is the page's line while it has the cursor).
pub struct VRow {
    pub label: String,
    pub ctl: VCtl,
}

/// Buttons (caption, the choice that holds), a slider (stops, the one it is at, the value shown), or a choice set by
/// stop.
pub enum VCtl {
    Buttons(Vec<(String, bool)>),
    Slider {
        n: usize,
        at: usize,
        shown: String,
    },
    /// A choice set by stop: the option names, the one held, what the row reads (UI Setup's pick asks), and whether
    /// it is a dropdown (many options, or the machine's) rather than a ◀ Value ▶ picker.
    Choice {
        labels: Vec<String>,
        at: usize,
        shown: String,
        drop: bool,
    },
    /// Buttons that do something when pressed (Neural Rendering's setup), not a choice: the cursor moves along them
    /// and Enter or a click presses one.
    Actions(Vec<String>),
}

/// The page as the modern layer draws it; the cursor's row (0 the page name) and column.
pub struct View {
    pub tabs: Vec<String>,
    pub tab: usize,
    pub rows: Vec<VRow>,
    pub row: usize,
    pub col: usize,
    pub help: String,
}

/// A help line for the modern page: without the Config tool's value numbers ("0034: ") and our "(not retail)" notes.
fn plain(help: &str) -> String {
    let body = match help.split_once(": ") {
        Some((head, rest))
            if head.starts_with(|c: char| c.is_ascii_digit())
                && head.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '/') =>
        {
            rest
        }
        _ => help,
    };
    let body = body.replace(" (not retail)", "");
    let mut c = body.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl SettingsUi {
    pub fn view(&self) -> View {
        let rows = if self.on_mods() {
            let offers = self.offers(self.lua_page(), false);
            let lua = self.lua_page();
            let installed = self.on_page().into_iter().enumerate().map(|(i, k)| {
                let (m, on) = (&self.s.mods[k], self.mod_on(k));
                let mut b = vec![("ON".into(), on), ("OFF".into(), !on)];
                if !lua {
                    b.push(("Move".into(), false));
                }
                VRow { label: format!("{}. {}", i + 1, m.name), ctl: VCtl::Buttons(b) }
            });
            let materials = self.material_name().map(|name| {
                let on = self.material_on();
                let label = format!("{}. {name}", self.on_page().len() + 1);
                VRow { label, ctl: VCtl::Buttons(vec![("ON".into(), on), ("OFF".into(), !on)]) }
            });
            installed
                .chain(materials)
                .chain(
                    offers
                        .into_iter()
                        .map(|o| VRow { label: o.label, ctl: VCtl::Buttons(vec![(o.button.into(), false)]) }),
                )
                .collect()
        } else {
            self.rows().iter().map(|r| self.vrow(r)).collect()
        };
        View { tabs: self.tabs(), tab: self.tab, rows, row: self.row, col: self.col, help: self.modern_help() }
    }

    /// The modern layer's mouse: page `t`.
    pub fn m_tab(&mut self, t: usize) {
        if t != self.tab {
            self.edit = false;
            self.turn(t as i32 - self.tab as i32);
        }
    }

    /// The cursor to a control (row from 1); true when it moved.
    pub fn m_point(&mut self, row: usize, col: usize) -> bool {
        if self.edit || self.mods_ui.as_ref().is_some_and(|m| m.held.is_some()) || (row, col) == (self.row, self.col) {
            return false;
        }
        (self.row, self.col) = (row, col);
        let (mods, row) = (self.on_mods(), self.row);
        if let Some(m) = self.mods_ui.as_mut().filter(|_| mods) {
            m.follow(row);
        }
        true
    }

    /// A click on a button: the cursor there and Enter.
    pub fn m_click(&mut self, row: usize, col: usize) {
        self.sounds.clear();
        self.m_point(row, col);
        if self.on_mods() {
            self.mods_enter();
        } else {
            self.enter();
        }
    }

    /// A slider set to stop `i` by the pointer.
    /// A slider row set to stop `i`, by the mouse (`mouse`) or the keys.
    pub fn m_slide(&mut self, row: usize, i: usize, mouse: bool) {
        self.sounds.clear();
        let Some(r) = row.checked_sub(1).and_then(|k| self.rows().get(k).cloned()) else { return };
        (self.row, self.col, self.edit) = (row, 0, false);
        let (_, at) = self.stops(&r);
        if at != i {
            self.set_stop(&r, i);
            self.sounds.push(Se::Cursor);
        }
        self.ui_mouse |= mouse && matches!(r.val, Val::ResetPlaces);
    }
}

/// The material pack's row on the DATs page: what its ON / OFF does.
const MATERIAL_TOGGLE_HELP: &str = "The material pack (not a DAT pack): ON / OFF turns the Material Maps setting on or off. Takes effect at the next zone load.";

/// The DAT Packs and Mods pages (client/modsui.rs): the installed DAT packs (ON / OFF / Move) or Lua mods (ON / OFF),
/// then the offers of that kind (Install / Update).
impl SettingsUi {
    fn on_mods(&self) -> bool {
        self.kind == Kind::Settings && (self.page() == PACKS || self.page() == MODS)
    }

    /// The Mods page (Lua mods), not DAT Packs.
    pub fn lua_page(&self) -> bool {
        self.kind == Kind::Settings && self.page() == MODS
    }

    /// The indexes in `s.mods` of the page's kind, in order.
    fn on_page(&self) -> Vec<usize> {
        let lua = self.lua_page();
        (0..self.s.mods.len()).filter(|&i| self.lua_names.contains(&self.s.mods[i].name) == lua).collect()
    }

    /// Rows below the page name.
    fn row_count(&self) -> usize {
        if self.on_mods() { self.mods_total() } else { self.rows().len() }
    }

    pub fn offers(&self, lua: bool, server: bool) -> Vec<super::modsui::Offer> {
        self.mods_ui.as_ref().map(|m| m.offers(lua, server)).unwrap_or_default()
    }

    fn mods_total(&self) -> usize {
        self.installed_len() + self.offers(self.lua_page(), false).len()
    }

    /// The installed rows: the page's packs or mods, then on DATs the material pack's (Material Maps) when installed.
    fn installed_len(&self) -> usize {
        self.on_page().len() + self.material_at().is_some() as usize
    }

    /// The material pack's row among the DATs page's installed (after the packs: it is not in their order), when it
    /// is installed.
    pub fn material_at(&self) -> Option<usize> {
        let installed = self.mods_ui.as_ref().is_some_and(|m| m.materials.is_some());
        (installed && !self.lua_page()).then(|| self.on_page().len())
    }

    /// The material pack's row name: the catalogue's entry's (else "Material Maps") and the version installed.
    fn material_name(&self) -> Option<String> {
        self.material_at()?;
        let m = self.mods_ui.as_ref()?;
        let name = m
            .entries
            .iter()
            .chain(m.server_entries.iter())
            .find(|e| e.0.kind == "materials")
            .map_or("Material Maps", |e| e.0.name.as_str());
        Some(match m.materials.as_deref() {
            Some(v) if !v.is_empty() => format!("{name} {v}"),
            _ => name.to_string(),
        })
    }

    /// The material pack's row is on: Settings' Material Maps is (and the GPU can show it).
    fn material_on(&self) -> bool {
        self.s.material_maps > 0 && self.material_runs()
    }

    /// Material Maps can draw here: the GPU has BC compression and runs Enhanced Graphics (its row is that menu's).
    fn material_runs(&self) -> bool {
        self.enhanced && crate::material::gpu_supported()
    }

    /// The material pack's row on or off: Material Maps with it. False where the GPU can't show them (the setting is
    /// Unavailable, or left out with Enhanced Graphics).
    fn set_material(&mut self, on: bool) -> bool {
        if !self.material_runs() {
            return false;
        }
        let to = u32::from(on);
        if self.s.material_maps != to {
            (self.dirty, self.material_changed) = (true, true);
        }
        self.s.material_maps = to;
        true
    }

    /// Buttons on a row: ON / OFF (and Move for a pack, Update for a mod with one), or an offer's one.
    fn mods_cols(&self, row: usize) -> usize {
        match row.checked_sub(1) {
            Some(i) if i < self.on_page().len() => {
                if self.lua_page() {
                    2 + self.mod_update(i).is_some() as usize
                } else {
                    3
                }
            }
            Some(i) if Some(i) == self.material_at() => 2,
            _ => 1,
        }
    }

    /// The newer version the catalogue has of the page's mod `i` (Lua mods only: a DAT pack's update is an offer).
    pub fn mod_update(&self, i: usize) -> Option<String> {
        let id = self.mod_id(i).filter(|_| self.lua_page())?;
        self.mods_ui.as_ref()?.update_for(&id).map(str::to_string)
    }

    /// The page's mod `i` updated from the catalogue (after the install running, if one is).
    pub fn mod_update_now(&mut self, i: usize) {
        let ok = match self.mod_id(i) {
            Some(id) => self.mods_ui.as_mut().is_some_and(|m| m.update(&id)),
            None => false,
        };
        self.sounds.push(if ok { Se::Select } else { Se::Error });
    }

    fn mods_marked(&self) -> usize {
        let sh = self.on_page();
        let i = self.row.checked_sub(1);
        match i.and_then(|i| sh.get(i)).copied() {
            Some(k) if !self.mod_on(k) => 1,
            None if i.is_some() && i == self.material_at() && !self.material_on() => 1,
            _ => 0,
        }
    }

    /// Whether mod `k` is on as its page shows it: a Lua mod kept per character or job by this one's switch.
    fn mod_on(&self, k: usize) -> bool {
        let m = &self.s.mods[k];
        if !self.lua_page() {
            return m.enabled;
        }
        let (c, j) = self.scope_at.as_ref().map_or((None, None), |(c, j)| (Some(c.as_str()), j.as_deref()));
        m.active(c, j).unwrap_or(m.enabled)
    }

    /// Mod `k` switched on or off as its page shows it: a Lua mod kept per character or job switches this one's,
    /// and starts or stops at once (in game). False when there is nothing to switch yet (ModRef::switch).
    fn set_mod(&mut self, k: usize, on: bool) -> bool {
        let was = self.mod_on(k);
        let (c, j) = self.scope_at.as_ref().map_or((None, None), |(c, j)| (Some(c.as_str()), j.as_deref()));
        let lua = self.lua_page();
        let m = &mut self.s.mods[k];
        if !lua {
            m.enabled = on;
        } else if !m.switch(c, j, on) {
            return false;
        } else {
            self.mod_changes.push((m.name.clone(), super::lua::ENABLED.into(), on.into()));
        }
        self.dirty |= was != on;
        true
    }

    /// Per frame: the archive scan, the catalogue and an install coming in.
    pub fn tick(&mut self) {
        if let Some(m) = self.mods_ui.as_mut()
            && m.tick(&mut self.s.mods)
        {
            self.dirty = true;
            // The rows moved under an Uninstall question (it names a row by its place): it is not asked any more.
            self.m_remove = None;
            // A Lua mod just installed starts at once (in game).
            let now = crate::modpack::lua_folders();
            for id in now.iter().filter(|id| !self.lua_names.contains(*id)) {
                if self.s.mods.iter().any(|m| &m.name == id && m.enabled) {
                    self.mod_changes.push((id.clone(), super::lua::ENABLED.into(), true.into()));
                }
            }
            // A Lua mod updated while on restarts on its new files.
            let (c, j) = self.scope_at.as_ref().map_or((None, None), |(c, j)| (Some(c.as_str()), j.as_deref()));
            let updated = self.mods_ui.as_mut().map(|m| std::mem::take(&mut m.updated)).unwrap_or_default();
            for id in updated.iter().filter(|id| self.lua_names.contains(*id)) {
                if self.s.mods.iter().any(|m| &m.name == id && m.active(c, j).unwrap_or(m.enabled)) {
                    self.mod_changes.push((id.clone(), super::lua::ENABLED.into(), false.into()));
                    self.mod_changes.push((id.clone(), super::lua::ENABLED.into(), true.into()));
                }
            }
            self.lua_names = now;
            self.lua_info = crate::modpack::lua_info();
            self.installed = true;
            // A row or its Update button gone: the cursor stays on one that is there.
            if self.on_mods() {
                self.row = self.row.min(self.mods_total());
                self.col = self.col.min(self.mods_cols(self.row).saturating_sub(1));
            }
        }
    }

    fn mods_key(&mut self, key: egui::Key, page_mod: bool) -> bool {
        use egui::Key as K;
        let sh = self.on_page();
        let n = sh.len();
        if let Some(before) = self.mods_ui.as_mut().and_then(|m| m.held.take()) {
            // Moving: Up / Down carry the pack, Enter places it, Escape puts the order back.
            let i = self.row - 1;
            let mut keep = Some(before);
            match key {
                K::ArrowUp if i > 0 => {
                    self.s.mods.swap(sh[i], sh[i - 1]);
                    self.row -= 1;
                    self.sounds.push(Se::Cursor);
                }
                K::ArrowDown if i + 1 < n => {
                    self.s.mods.swap(sh[i], sh[i + 1]);
                    self.row += 1;
                    self.sounds.push(Se::Cursor);
                }
                K::Enter => {
                    self.dirty |= keep.take().is_some_and(|b| b != self.s.mods);
                    self.sounds.push(Se::Select);
                }
                K::Escape => {
                    if let Some(b) = keep.take() {
                        let name = self.s.mods[sh[i]].name.clone();
                        self.s.mods = b;
                        self.row = self
                            .on_page()
                            .iter()
                            .position(|&k| self.s.mods[k].name == name)
                            .map_or(self.row, |k| k + 1);
                    }
                    self.sounds.push(Se::Cancel);
                }
                _ => {}
            }
            if let Some(m) = self.mods_ui.as_mut() {
                m.held = keep;
                m.follow(self.row);
            }
            return false;
        }
        match key {
            K::ArrowDown | K::ArrowUp => {
                let span = self.mods_total() + 1;
                let d = if key == K::ArrowDown { 1 } else { span - 1 };
                self.row = (self.row + d) % span;
                self.col = self.mods_marked().min(self.mods_cols(self.row) - 1);
                self.sounds.push(Se::Cursor);
            }
            K::ArrowLeft | K::ArrowRight => {
                let c = self.mods_cols(self.row);
                let d = if key == K::ArrowRight { 1 } else { -1 };
                if self.row > 0 && c > 1 && !page_mod {
                    self.col = (self.col as i32 + d).rem_euclid(c as i32) as usize;
                    self.sounds.push(Se::Cursor);
                } else {
                    self.turn(d);
                }
            }
            K::Enter => self.mods_enter(),
            K::Tab => self.turn(1),
            K::Escape => return true,
            _ => {}
        }
        if let Some(m) = self.mods_ui.as_mut() {
            m.follow(self.row);
        }
        false
    }

    fn mods_enter(&mut self) {
        let Some(i) = self.row.checked_sub(1) else { return };
        let sh = self.on_page();
        let lua = self.lua_page();
        let offer = i.wrapping_sub(self.installed_len());
        if let Some(&k) = sh.get(i) {
            if lua && self.col >= 2 {
                return self.mod_update_now(i);
            }
            if self.col < 2 && !self.set_mod(k, self.col == 0) {
                self.sounds.push(Se::Error);
                return;
            } else if self.col >= 2
                && let Some(m) = self.mods_ui.as_mut()
            {
                m.held = Some(self.s.mods.clone());
            }
            self.sounds.push(Se::Select);
        } else if Some(i) == self.material_at() {
            let ok = self.set_material(self.col == 0);
            self.sounds.push(if ok { Se::Select } else { Se::Error });
        } else if self.mods_ui.as_mut().is_some_and(|m| m.install_offer(offer, lua, false)) {
            self.sounds.push(Se::Select);
        } else {
            self.sounds.push(Se::Error);
        }
    }

    /// The shown rows' buttons, relative to the page: conf3win's three for a pack (two for a mod), conf2win's first
    /// for an offer.
    fn mods_controls(&self, top: usize) -> Vec<(usize, usize, [f32; 4])> {
        let n = self.installed_len();
        let mut out = Vec::new();
        for (vis, i) in (top..self.mods_total()).take(super::modsui::VISIBLE).enumerate() {
            let y = Self::TOP + PITCH * vis as f32 + 14.0;
            if i < n {
                for (c, bx) in NARROW.iter().enumerate().take(self.mods_cols(i + 1)) {
                    out.push((i + 1, c, [*bx, y, 64.0, 16.0]));
                }
            } else {
                out.push((i + 1, 0, [WIDE[0], y, 88.0, 16.0]));
            }
        }
        out
    }

    /// The DAT Packs and Mods pages' bar and the wheel: the list moves and the cursor with it (not while a pack is
    /// held for a move).
    fn mods_bar(&mut self, m: super::scrollbar::Msg) -> bool {
        let n = self.mods_total();
        let mut top = self.mods_top();
        let Some(ui) = self.mods_ui.as_mut().filter(|u| u.held.is_none()) else { return false };
        let mut at = self.row.checked_sub(1).unwrap_or(top);
        let moved = super::scrollbar::rows_abs(m, &mut top, &mut at, n, super::modsui::VISIBLE);
        ui.top = top;
        if moved && self.row != 0 {
            self.row = at + 1;
            self.col = self.mods_marked().min(self.mods_cols(self.row).saturating_sub(1));
        }
        moved
    }

    fn mods_draw(&self, gu: &mut GameUi, x: f32, y: f32) {
        const N: u32 = 0x8080_8080;
        const ON: u32 = 0x8080_5020;
        let m = self.mods_ui.as_ref();
        let (top, held) = (self.mods_top(), m.is_some_and(|m| m.held.is_some()));
        self.drawn.set(Some(top));
        let sh = self.on_page();
        let n = self.installed_len();
        let mat = self.material_at();
        let total = self.mods_total();
        let offers = self.offers(self.lua_page(), false);
        for (vis, i) in (top..total).take(super::modsui::VISIBLE).enumerate() {
            let hy = y + Self::TOP + PITCH * vis as f32;
            if let Some(b) = gu.cell_bounds("menu    windowps", 465, 2) {
                gu.sprite_cells("menu    windowps", 465, 2..3, x + 20.0 - b[0], hy + 2.0 - b[1], N);
            }
            let (mut label, tint) = match (sh.get(i), offers.get(i.wrapping_sub(n))) {
                (Some(&k), _) => {
                    let name = &self.s.mods[k].name;
                    match m.and_then(|m| m.progress(name)) {
                        // Being updated: its per cent, lit.
                        Some(pm) => (format!("{}%  {}. {name}", pm / 10, i + 1), ON),
                        None => (format!("{}. {name}", i + 1), if held && self.row == i + 1 { ON } else { N }),
                    }
                }
                (None, _) if Some(i) == mat => (format!("{}. {}", i + 1, self.material_name().unwrap_or_default()), N),
                // A row being installed shows its per cent, lit.
                (None, Some(o)) => (o.label.clone(), if o.label.contains("%  ") { ON } else { N }),
                _ => continue,
            };
            while gu.label_width(&label) > W - 52.0 && label.pop().is_some() {}
            gu.label(&label, x + 32.0, hy, tint, false);
        }
        let captions: [&str; 3] = ["ON", "OFF", if self.lua_page() { "Update" } else { "Move" }];
        let mut hand = None;
        for (row, c, b) in self.mods_controls(top) {
            let on = self.row == row && self.col == c;
            let d = if on && !held { -1.0 } else { 0.0 };
            let tint = if on { ON } else { N };
            button(gu, [x + b[0] + d, y + b[1] + d, b[2], b[3]], tint);
            let cap = if row - 1 < n { captions[c] } else { offers.get(row - 1 - n).map_or("Install", |o| o.button) };
            gu.label(cap, x + b[0] + 5.0 + d, y + b[1] + 1.0 + d, tint, true);
            let on_now = |i: usize| if Some(i) == mat { self.material_on() } else { self.mod_on(sh[i]) };
            if row - 1 < n && c < 2 && on_now(row - 1) == (c == 0) {
                marker(gu, x + b[0], y + b[1], b[2]);
            }
            if on {
                hand = Some((x + b[0], y + b[1]));
            }
        }
        if let Some((hx, hy)) = hand {
            gu.cursor(hx, hy);
        }
        let (bx, by, bh) = (x + W - 12.0, y + Self::TOP, PITCH * super::modsui::VISIBLE as f32);
        if total > super::modsui::VISIBLE {
            gu.scroll_bar(bx, by, bh, total, super::modsui::VISIBLE, top);
        }
        // As on the other pages: in game only, and on a short list too (the wheel stays with the screen).
        if self.in_game {
            gu.bar_site(super::scrollbar::Owner::Settings, bx, by, bh, total, super::modsui::VISIBLE, top);
        }
    }

    /// The DATs page (`lua` false) or the Mods page turned to.
    pub fn goto_page(&mut self, lua: bool) {
        self.goto(if lua { MODS } else { PACKS }, 0);
        self.m_mods = (0, 0);
    }

    /// The modern DAT Packs or Mods page is the one open.
    pub fn on_mods_page(&self) -> bool {
        self.on_mods()
    }

    /// The page's installed packs or mods (name, on) in order, then its offers: archives found and catalogue entries.
    /// A Lua mod goes by its mod.toml's name. `server` picks standard or server catalogue rows on DATs.
    pub fn mods_rows(&self, server: bool) -> (Vec<(String, bool)>, Vec<super::modsui::Offer>) {
        let name = |n: &String| self.lua_info.get(n).map_or_else(|| n.clone(), |i| i.name.clone());
        let mut packs: Vec<_> =
            self.on_page().into_iter().map(|k| (name(&self.s.mods[k].name), self.mod_on(k))).collect();
        packs.extend(self.material_name().map(|n| (n, self.material_on())));
        (packs, self.offers(self.lua_page(), server))
    }

    /// The page's installed pack or mod `i`'s folder (a Lua mod's id).
    pub fn mod_id(&self, i: usize) -> Option<String> {
        self.on_page().get(i).map(|&k| self.s.mods[k].name.clone())
    }

    /// The page's pack or mod `i` on or off.
    pub fn mod_enable(&mut self, i: usize, on: bool) {
        if let Some(&k) = self.on_page().get(i) {
            let done = self.set_mod(k, on);
            self.sounds.push(if done { Se::Select } else { Se::Error });
        } else if Some(i) == self.material_at() {
            let done = self.set_material(on);
            self.sounds.push(if done { Se::Select } else { Se::Error });
        }
    }

    /// The page's pack `i` a place up (higher priority) or down among the packs; true when it moved.
    pub fn mod_move(&mut self, i: usize, up: bool) -> bool {
        let sh = self.on_page();
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|&j| j < sh.len()) };
        let Some(j) = j.filter(|_| i < sh.len()) else {
            self.sounds.push(Se::Error);
            return false;
        };
        self.s.mods.swap(sh[i], sh[j]);
        self.dirty = true;
        self.sounds.push(Se::Select);
        true
    }

    /// The page's pack or mod `i` removed: its folder deleted and its entry dropped.
    pub fn mod_remove(&mut self, i: usize) {
        if Some(i) == self.material_at() {
            let done = self.mods_ui.as_mut().is_some_and(|m| m.remove_materials());
            self.sounds.push(if done { Se::Select } else { Se::Error });
            return;
        }
        let Some(&k) = self.on_page().get(i) else { return };
        if self.lua_page() {
            self.mod_changes.push((self.s.mods[k].name.clone(), super::lua::ENABLED.into(), false.into()));
        }
        if super::modsui::remove_folder(&self.s.mods[k].name) {
            let m = self.s.mods.remove(k);
            self.lua_names.remove(&m.name);
            self.dirty = true;
            self.sounds.push(Se::Select);
        } else {
            self.sounds.push(Se::Error);
        }
    }

    /// The page's offer `k` (an archive found, a catalogue entry) installed.
    pub fn archive_install(&mut self, k: usize, server: bool) {
        let lua = self.lua_page();
        let ok = self.mods_ui.as_mut().is_some_and(|m| m.install_offer(k, lua, server));
        self.sounds.push(if ok { Se::Select } else { Se::Error });
    }

    pub fn mods_mut(&mut self) -> Option<&mut super::modsui::Mods> {
        self.mods_ui.as_mut()
    }

    pub fn mods_state(&self) -> Option<&super::modsui::Mods> {
        self.mods_ui.as_ref()
    }

    /// The modern page's help for its cursor (m_mods: the tabs, Install from File, the installed, the offers).
    fn modern_mods_help(&self) -> String {
        let lua = self.lua_page();
        if self.mods_ui.as_ref().is_some_and(|m| m.browse.is_some()) {
            return if lua {
                "Enter: open the folder, or install the Lua mod's folder or archive (zip, 7z, rar). Escape: back."
            } else {
                "Enter: open the folder, or install the archive (zip, 7z, rar). Escape: back."
            }
            .into();
        }
        let n = self.installed_len();
        let mat = self.material_at().map(|i| i + 2);
        match self.m_mods {
            (0, _) => "Left / Right or Tab: another page of settings.".into(),
            (st, 0) if Some(st) == mat => MATERIAL_TOGGLE_HELP.into(),
            (st, _) if Some(st) == mat => "Deletes the material pack.".into(),
            (1, _) if lua => {
                "Pick a Lua mod's archive (zip, 7z, rar) or folder to install. It starts at the next login.".into()
            }
            (1, _) => "Pick a DAT pack archive (zip, 7z, rar) to install. Takes effect on restart.".into(),
            (st, b) if st >= 2 && st - 2 < n => match (b, lua) {
                (0, true) => "This mod on or off. Takes effect at the next login.",
                (0, false) => "This pack on or off. Takes effect on restart.",
                (1 | 2, _) => "A higher pack's textures win over a lower one's. Takes effect on restart.",
                (_, true) => "Deletes this mod's folder. Its settings and saved data are kept.",
                _ => "Deletes this pack's folder.",
            }
            .into(),
            (st, _) => self
                .offers(self.lua_page(), false)
                .into_iter()
                .nth(st.saturating_sub(2 + n))
                .map_or_else(String::new, |o| o.help),
        }
    }

    fn mods_help(&self) -> String {
        let n = self.on_page().len();
        let m = self.mods_ui.as_ref();
        match self.row.checked_sub(1) {
            None => "Left / Right: another page of settings.".into(),
            Some(_) if m.is_some_and(|m| m.held.is_some()) => {
                "Up / Down: move the pack. Enter: place it here. Escape: put it back.".into()
            }
            Some(_) if m.and_then(|m| m.error.as_ref()).is_some() => {
                format!("The last install failed: {}", m.and_then(|m| m.error.clone()).unwrap_or_default())
            }
            Some(i) if i < n && self.lua_page() => match self.mod_update(i) {
                Some(v) if self.col >= 2 => {
                    format!("Update downloads version {v} from GitHub. A mod that is on restarts on it.")
                }
                Some(v) => format!("A Lua mod: ON / OFF. Version {v} is out: Update gets it."),
                None => "A Lua mod: ON / OFF. Takes effect at the next login.".into(),
            },
            Some(i) if i < n => format!(
                "DAT pack {} of {n}: a higher one's textures win. ON / OFF, or Move it. Takes effect on restart.",
                i + 1
            ),
            Some(i) if Some(i) == self.material_at() => MATERIAL_TOGGLE_HELP.into(),
            Some(i) => self
                .offers(self.lua_page(), false)
                .into_iter()
                .nth(i - self.installed_len())
                .map_or_else(String::new, |o| o.help),
        }
    }
}

/// A blank Config page button: conf2win's 88-px "ON" (windowps 105) or conf3win's 64-px "Log" (379) without its
/// caption, over the dark copy at (+2, +2) that the windows' sprites bake in under each button (comwin 12 and
/// windowps 465: buttonto cells coloured (1, 1, 1, 169), alpha blended) and the additive body needs; other widths
/// stretch 105's two buttonto cells.
pub(super) fn button(gu: &mut GameUi, r: [f32; 4], tint: u32) {
    let k = match r[2] as u32 {
        88 => Some(105),
        64 => Some(379),
        _ => None,
    };
    if let Some(k) = k {
        // Tint 1 / 128 takes the cells' colour to about 0; blend word 0x44 = PS2 (Cs - Cd) * As + Cd.
        gu.sprite_base("menu    windowps", k, r[0] + 2.0, r[1] + 2.0, 0x8001_0101, 0x44);
        gu.sprite_base("menu    windowps", k, r[0], r[1], tint, 0);
        return;
    }
    // Other widths: 105's two buttonto cells stretched (the left one to all but the right end's 40 px), base first.
    let left = (r[2] - 40.0).max(8.0);
    for (dx, t, blend) in [(2.0, 0x8001_0101, 0x44), (0.0, tint, 0)] {
        gu.cell_stretch_blend("menu    windowps", 105, 0, r[0] + dx, r[1] + dx, left, r[3], t, blend);
        gu.cell_stretch_blend("menu    windowps", 105, 1, r[0] + dx + left, r[1] + dx, r[2] - left, r[3], t, blend);
    }
}

/// The chosen button's red underline: windowps 387 at (x + 37, y + 4) for an 88-px button, 412 for a 64-px one
/// (FUN_1018f4a0 / FUN_1018f510); other widths stretch 387's middle.
pub(super) fn marker(gu: &mut GameUi, x: f32, y: f32, w: f32) {
    match w as u32 {
        88 => {
            gu.sprite("menu    windowps", 387, x + 37.0, y + 4.0, 0x8080_8080);
        }
        64 => {
            gu.sprite("menu    windowps", 412, x + 37.0, y + 4.0, 0x8080_8080);
        }
        _ => {
            gu.cell_stretch("menu    windowps", 387, 0, x + 6.0, y + 17.0, 9.0, 3.0, 0x8080_8080);
            gu.cell_stretch("menu    windowps", 387, 2, x + 15.0, y + 17.0, w - 30.0, 3.0, 0x8080_8080);
            gu.cell_stretch("menu    windowps", 387, 1, x + w - 15.0, y + 17.0, 8.0, 3.0, 0x8080_8080);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_card_help_mentions_a_tap_only_while_the_bestiary_tab_is_on() {
        assert!(target_card_help(true).contains("A tap opens the Bestiary card."));
        assert!(!target_card_help(false).contains("A tap opens"));
    }

    /// A fresh config runs pet commands on tap. The help names the same off line the Pets page shows,
    /// the two-hour hold, and what Apply sends.
    #[test]
    fn pet_commands_on_tap_defaults_on_and_the_help_matches_the_page() {
        let ui = SettingsUi::open(&Config::default(), [1280, 800]);
        let (row, help) = ui.item("Pet commands on tap").expect("the row");
        match row.ctl {
            VCtl::Buttons(ref b) => {
                assert_eq!(b.iter().find(|(n, _)| n == "ON").map(|(_, on)| *on), Some(true));
            }
            _ => panic!("Pet commands on tap is an on/off row"),
        }
        let found = ui.find("Pet commands on tap").expect("the row");
        for line in [ui.row_help(&found), help] {
            assert!(line.contains("On by default"), "{line}");
            assert!(line.contains(super::super::thor_pets::TAP_HINT), "{line}");
            assert!(line.contains("need a hold"), "{line}");
            assert!(line.contains("automaton packets"), "{line}");
        }
        let off: Config = serde_json::from_str(r#"{"thor_pets_tap": false}"#).unwrap();
        let off_ui = SettingsUi::open(&off, [1280, 800]);
        let (row, _) = off_ui.item("Pet commands on tap").expect("the row");
        match row.ctl {
            VCtl::Buttons(ref b) => {
                assert_eq!(b.iter().find(|(n, _)| n == "OFF").map(|(_, on)| *on), Some(true));
            }
            _ => panic!("Pet commands on tap is an on/off row"),
        }
    }

    /// Upscaling offers FSR 3.1, External and DLSS only where they run; FSR 1 and Off always.
    #[test]
    fn upscaling_choices_by_device() {
        let shown =
            |fsr3, external, dlss| (0..=15).filter(|&x| offered_on(fsr3, external, dlss, x)).collect::<Vec<u32>>();
        assert_eq!(shown(true, true, true), (0..=15).collect::<Vec<u32>>());
        assert_eq!(shown(true, false, false), [0, 1, 2, 3, 4, 5, 7, 8, 9, 10]);
        // An NVIDIA RTX card in a `dlss` build, no engine.
        assert_eq!(shown(true, false, true), [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
        // GL / GLES: FSR 1 alone.
        assert_eq!(shown(false, false, false), [0, 7, 8, 9, 10]);
    }

    /// The modern pages' controls by row: sliders only for real ranges, a dropdown for long lists and the machine's
    /// lists, a ◀ Value ▶ picker for the rest; each choice names every stop and holds the one the row reads.
    #[test]
    fn modern_controls() {
        let mut ui = SettingsUi::open(&Config::default(), [1280, 800]);
        ui.gpus = vec!["AMD Radeon RX 6800 XT (RADV NAVI21)".into()];
        ui.profiles = vec![("W-Nine".into(), "WAR".into())];
        let ctl = |ui: &SettingsUi, label: &str| ui.item(label).unwrap_or_else(|| panic!("{label}")).0.ctl;
        let kind = |ui: &SettingsUi, label: &str| match ctl(ui, label) {
            VCtl::Slider { .. } => "slider",
            VCtl::Choice { drop: true, .. } => "dropdown",
            VCtl::Choice { drop: false, .. } | VCtl::Buttons(_) => "picker",
            VCtl::Actions(_) => "actions",
        };
        for l in [
            "Music Volume",
            "Sound Effects Volume",
            "Gamma Base",
            "Stick Dead Zone",
            "Interface Size",
            "Panel Opacity",
            "Sound Effect Channels",
        ] {
            assert_eq!(kind(&ui, l), "slider", "{l}");
        }
        // UI Setup is a character's: in game only (where the volumes are the Gameplay page's, and the mixer's shares
        // take their place).
        ui.in_game = true;
        for l in ["World Effects Volume", "Ambient Volume", "Interface Volume", "Sound Effect Channels"] {
            assert_eq!(kind(&ui, l), "slider", "{l}");
        }
        assert!(ui.item("Music Volume").is_none() && ui.item("World Effects Volume").is_some());
        for l in
            ["Resolution", "Monitor", "GPU", "Upscaling", "UI Setup", "Background", "Menu Size", "Frame Limit", "Theme"]
        {
            assert_eq!(kind(&ui, l), "dropdown", "{l}");
        }
        for l in ["Window Mode", "Draw Distance", "Anisotropic Filtering", "Mouse Camera Speed", "3D Aspect", "Sound"] {
            assert_eq!(kind(&ui, l), "picker", "{l}");
        }
        // Every choice names each of its stops, and holds the one the row reads.
        for label in SettingsUi::all_labels(true, true) {
            let Some(r) = ui.find(label) else { continue };
            if let VCtl::Choice { labels, at, shown, drop } = ui.vrow(&r).ctl {
                assert_eq!((labels.len(), at), ui.stops(&r), "{label}");
                assert!(drop || labels.len() <= PICK_MAX, "{label}");
                if !matches!(r.val, Val::ResetPlaces) {
                    assert_eq!(labels[at], shown, "{label}");
                }
            }
        }
        let VCtl::Choice { labels, .. } = ctl(&ui, "GPU") else { panic!("GPU") };
        assert_eq!(labels, ["Default", "AMD Radeon RX 6800 XT"]);
        let VCtl::Choice { labels, .. } = ctl(&ui, "UI Setup") else { panic!("UI Setup") };
        assert_eq!(labels.len(), 3);
        assert!(labels[2].starts_with("From "), "{labels:?}");
        // A dropdown is set by stop, as its slider was.
        ui.item_set("Frame Limit", 0, true);
        assert_eq!(ui.s.frame_limit, FRAME_LIMITS[0]);
    }

    /// Neural Rendering's row by its state: the buttons, and the help (the engine's sentences, the DLL's three points,
    /// no download link).
    #[test]
    fn neural_rows() {
        use crate::client::neural::{Found, State, set_for_test};
        let mut ui = SettingsUi::open(&Config::default(), [1280, 800]);
        ui.s.modern_ui = false;
        set_for_test(State::Downloading(3_100_000, 12_000_000), vec![]);
        assert_eq!(ui.find("Neural Rendering").unwrap().choices[0].1, "3.1 / 12.0 MB");
        ui.s.modern_ui = true;
        let row = |state: State, found: Vec<Found>| {
            set_for_test(state, found);
            ui.find("Neural Rendering").map(|r| (r.choices.iter().map(|c| c.1.clone()).collect::<Vec<_>>(), r.help))
        };
        let (c, h) = row(State::Absent, vec![]).unwrap();
        assert_eq!(c, ["ON", "OFF"]);
        assert!(h.contains("downloads the engine (12 MB)"), "{h}");
        let (c, _) = row(State::Downloading(3_100_000, 12_000_000), vec![]).unwrap();
        assert_eq!(c, ["Downloading 3.1 of 12.0 MB"]);
        let game =
            Found { path: "/g/nvngx_dlssnr.dll".into(), game: "Example Game".into(), note: "Usable: 310.9.16".into() };
        let (c, h) = row(State::NeedsDll, vec![game.clone()]).unwrap();
        assert_eq!(c[0], "Use the One in Example Game");
        assert!(c.iter().any(|c| c == "Open Folder"));
        assert!(h.contains("can't distribute") && h.contains("never run"), "{h}");
        assert!(h.contains("Usable: 310.9.16."), "{h}");
        assert!(!h.contains("http") && !h.contains(" own "), "{h}");
        let (c, _) = row(State::Making(0.4), vec![]).unwrap();
        assert_eq!(c, ["Making the Model: 40%"]);
        let (c, h) = row(State::Ready("Ready: the small and original models".into()), vec![]).unwrap();
        assert_eq!(c, ["ON", "OFF"]);
        assert!(h.ends_with("Ready: the small and original models."), "{h}");
        let v = ui.vrow(&ui.find("Neural Rendering").unwrap());
        assert!(matches!(v.ctl, VCtl::Buttons(_)));
        set_for_test(State::NeedsDll, vec![]);
        assert!(matches!(ui.vrow(&ui.find("Neural Rendering").unwrap()).ctl, VCtl::Actions(_)));
        // The classic page: short captions, the game in the help.
        ui.s.modern_ui = false;
        set_for_test(State::NeedsDll, vec![game]);
        let r = ui.find("Neural Rendering").unwrap();
        assert_eq!(r.choices.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["Use It", "Open Folder"]);
        assert!(r.help.contains("the one in Example Game"), "{}", r.help);
        set_for_test(State::Absent, vec![]);
    }

    /// Exposure and White Point show (on the Upscaling page and to the modern menu) only while Tone Mapping is on.
    #[test]
    fn tone_sliders_follow_the_row() {
        let ui = SettingsUi::open(&Config::default(), [1280, 800]);
        assert!(ui.find("Tone Mapping").is_some());
        assert!(ui.find("Exposure").is_none() && ui.find("White Point").is_none());
        let on = Config { tone_mapping: 1, tone_exposure: 120, ..Config::default() };
        let ui = SettingsUi::open(&on, [1280, 800]);
        assert!(ui.find("Exposure").is_some() && ui.find("White Point").is_some());
        assert_eq!((ui.s.tone_exposure, ui.s.tone_white), (120, 250));
        // A hand-edited value off the stops shows as its own, clamped; and is saved back.
        let odd = Config { tone_mapping: 1, tone_exposure: 115, tone_white: 9000, ..Config::default() };
        let ui = SettingsUi::open(&odd, [1280, 800]);
        let r = ui.find("Exposure").unwrap();
        assert!(r.choices.iter().any(|c| c.0 == 115 && c.1 == "115%"), "{:?}", r.choices);
        assert_eq!(ui.s.tone_white, 400);
        let mut c = Config::default();
        ui.s.store(&mut c);
        assert_eq!((c.tone_exposure, c.tone_white), (115, 400));
    }

    /// A page's frame holds 7 rows; at the title the Client page leaves out UI Setup and nothing else.
    #[test]
    fn pages_fit_their_frame() {
        for kind in [Kind::Settings, Kind::Extras] {
            for tab in 0..TABS.len() {
                for (in_game, modern) in [(false, false), (true, false), (false, true), (true, true)] {
                    assert!(rows(kind, tab, in_game, modern).len() <= 7, "{kind:?} page {tab}");
                }
            }
        }
        let (title, game) = (rows(Kind::Settings, 6, false, false), rows(Kind::Settings, 6, true, false));
        assert_eq!(title.len() + 1, game.len());
        assert!(
            !title.iter().any(|r| matches!(r.val, Val::ResetPlaces))
                && matches!(game.last().unwrap().val, Val::ResetPlaces)
        );
    }

    /// UI Setup's slider only picks: stepping onto Reset or From does nothing until Enter (Escape drops the pick),
    /// and a mouse pick is done when the button is let go.
    #[test]
    fn ui_setup_picks_then_does() {
        let mut ui = SettingsUi::open(&Config::default(), [1280, 800]);
        ui.in_game = true;
        ui.profiles = vec![("Asura-Tsetse".into(), "WHM".into()), ("Asura-Tsetse".into(), "WAR".into())];
        let row = rows(Kind::Settings, 6, true, false).len();
        ui.goto(6, row);
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::ArrowRight);
        assert!(!ui.dirty && !ui.s.reset_places && ui.s.copy_ui.is_none());
        let r = ui.rows()[row - 1].clone();
        assert_eq!(ui.shown(&r), "From Tsetse WHM?");
        ui.key(egui::Key::Escape);
        assert!(!ui.dirty && ui.s.copy_ui.is_none());
        assert_eq!(ui.shown(&r), "As Moved");
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert!(ui.dirty && ui.s.reset_places && ui.s.copy_ui.is_none());
        assert_eq!(ui.shown(&r), "As Moved");
        // The modern pages: a drag across the stops picks; letting go does the last one.
        (ui.dirty, ui.s.reset_places) = (false, false);
        ui.m_slide(row, 1, true);
        ui.m_slide(row, 3, true);
        assert!(!ui.dirty && !ui.s.reset_places);
        ui.mouse_up();
        assert!(ui.dirty && !ui.s.reset_places && ui.s.copy_ui == Some(1));
        // Their keys: Enter on the row does the pick.
        (ui.dirty, ui.s.copy_ui) = (false, None);
        ui.m_slide(row, 2, false);
        ui.mouse_up();
        assert!(!ui.dirty);
        assert!(ui.ui_enter(None) && ui.dirty && ui.s.copy_ui == Some(0));
    }

    /// A bundled mod's rows on our Extras tabs stand at their places; its other rows make its page; a choice there
    /// goes to the app as the mod's change.
    #[test]
    fn mod_rows_on_our_tabs() {
        let mut ui = SettingsUi::open_kind(&Config::default(), [1280, 800], Kind::Extras);
        let row = |key: &str, tab: &str, place| ModRow {
            preview: None,
            key: key.into(),
            label: key.into(),
            help: String::new(),
            choices: vec![("OFF".into(), 0.into()), ("3 s".into(), 3.into())],
            at: 0,
            tab: tab.into(),
            place,
            place_modern: None,
            edit: Edit::Choice,
        };
        ui.set_mod_pages(vec![ModPage {
            id: "m".into(),
            name: "M".into(),
            rows: vec![row("first", "Misc.", Some(0)), row("own", "", None), row("last", "Misc.", None)],
        }]);
        assert_eq!((ui.mod_pages.len(), ui.mod_pages[0].rows.len()), (1, 1));
        ui.tab = 3;
        let shown = ui.rows();
        assert_eq!((shown.first().unwrap().label.as_str(), shown.last().unwrap().label.as_str()), ("first", "last"));
        assert_eq!(shown.len(), rows(Kind::Extras, 3, false, false).len() + 2);
        ui.set(shown[0].val, 1);
        assert_eq!(ui.mod_changes, [("m".to_string(), "first".to_string(), serde_json::Value::from(3))]);
        assert_eq!(ui.get(shown[0].val), 1);
    }

    /// A mod page longer than ROWS: the rows shown follow the cursor, only they have controls (at the shown lines),
    /// and the bar's messages scroll it with the hand on its line.
    #[test]
    fn long_pages_scroll() {
        use super::super::scrollbar::Msg;
        let mut ui = SettingsUi::open_kind(&Config::default(), [1280, 800], Kind::Extras);
        let row = |k: usize| ModRow {
            preview: None,
            key: format!("k{k}"),
            label: format!("Row {k}"),
            help: String::new(),
            choices: vec![("ON".into(), true.into()), ("OFF".into(), false.into())],
            at: 0,
            tab: String::new(),
            place: None,
            place_modern: None,
            edit: Edit::Choice,
        };
        let page = |id: &str| ModPage { id: id.into(), name: id.to_uppercase(), rows: (0..20).map(row).collect() };
        ui.set_mod_pages(vec![page("l"), page("m")]);
        ui.tab = ui.tabs().len() - 1;
        assert_eq!(ui.rows().len(), 20);
        let shown = |ui: &SettingsUi| {
            let c = ui.controls();
            (c.iter().map(|c| c.0).min().unwrap(), c.iter().map(|c| c.0).max().unwrap())
        };
        // At the top: rows 1..=7, the last at the frame's last line.
        ui.row = 1;
        assert_eq!((ui.view_top(), shown(&ui)), (0, (1, ROWS)));
        assert!(ui.controls().iter().all(|c| c.2[1] + c.2[3] <= H));
        // Down past the last line scrolls one row.
        for _ in 0..ROWS {
            ui.key(egui::Key::ArrowDown);
        }
        assert_eq!((ui.row, ui.view_top(), shown(&ui)), (ROWS + 1, 1, (2, ROWS + 1)));
        // Up from the page name wraps to the last row, the page's end in view.
        ui.row = 0;
        ui.key(egui::Key::ArrowUp);
        assert_eq!((ui.row, ui.view_top()), (20, 20 - ROWS));
        // The bar: a page up moves the rows and the hand stays on its line; the thumb's place sets the top.
        ui.row = 20;
        assert!(ui.bar(Msg::PageUp));
        assert_eq!(ui.view_top(), 20 - 2 * ROWS);
        assert_eq!(ui.row - ui.view_top(), ROWS);
        assert!(ui.bar(Msg::Set(0)));
        assert_eq!(ui.view_top(), 0);
        assert!(!ui.bar(Msg::Up));
        // Turning from a deep row to another long page starts it at its top, the hand on the last line shown.
        ui.tab = ui.tabs().len() - 2;
        ui.row = 20;
        assert_eq!(ui.view_top(), 20 - ROWS);
        ui.key(egui::Key::Tab);
        assert_eq!((ui.tab, ui.row, ui.view_top()), (ui.tabs().len() - 1, ROWS, 0));
        // The pages shifting under the screen leave the cursor on a row that is there, and the page drawn.
        ui.row = 20;
        let short = ModPage { id: "s".into(), name: "S".into(), rows: (0..12).map(row).collect() };
        ui.set_mod_pages(vec![page("l"), short]);
        assert_eq!((ui.row, ui.view_top()), (12, 12 - ROWS));
        assert!(!ui.controls().is_empty());
        assert!(ui.bar(Msg::Up));
    }

    /// Shift+Tab (LB) while a slider is edited lets go of it: no key then reads a row from the page name.
    #[test]
    fn turning_ends_an_edit() {
        let mut ui = SettingsUi::open(&Config::default(), [1280, 800]);
        let slider = (1..=ui.rows().len())
            .find(|&r| matches!(SettingsUi::ctl(&ui.rows()[r - 1]), Ctl::Slider))
            .expect("a slider on the first page");
        ui.row = slider;
        ui.key(egui::Key::Enter);
        assert!(ui.edit);
        ui.tab_back();
        assert!(!ui.edit);
        // A stuck edit on the page name is let go, not read.
        (ui.edit, ui.row) = (true, 0);
        ui.key(egui::Key::ArrowRight);
        assert!(!ui.edit);
    }

    /// A row whose captions are too wide for the columns stays inside the frame, clear of the scroll bar.
    #[test]
    fn wide_rows_fit() {
        let right = W - 16.0;
        for widths in [vec![52.0, 70.0, 150.0], vec![160.0, 160.0, 160.0], vec![300.0, 40.0], vec![400.0]] {
            let row = SettingsUi::fit_row(&widths);
            assert_eq!(row.len(), widths.len());
            assert!(row.windows(2).all(|p| p[0].0 + p[0].1 < p[1].0), "{row:?}");
            assert!(row.iter().all(|b| b.0 >= WIDE_X && b.0 + b.1 <= right), "{row:?}");
            assert!(row.iter().all(|b| b.0.fract() == 0.0 && b.1.fract() == 0.0), "whole pixels: {row:?}");
        }
        // An odd room left splits into whole-pixel gaps.
        assert!(SettingsUi::fit_row(&[100.0, 100.0, 109.0]).iter().all(|b| b.0.fract() == 0.0));
        // Room enough: each button as wide as its caption (64 at least), 8 apart.
        assert_eq!(SettingsUi::fit_row(&[52.0, 70.0, 150.0]), vec![(32.0, 64.0), (104.0, 70.0), (182.0, 150.0)]);
    }

    /// The DAT Packs and Mods pages take the bar and the wheel: the list moves, the hand with it.
    #[test]
    fn mods_page_wheel() {
        use super::super::scrollbar::Msg;
        use crate::config::ModRef;
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.s.mods = (0..12).map(|k| ModRef::new(format!("p{k}"), true)).collect();
        ui.lua_names = std::collections::HashSet::new();
        ui.mods_ui = Some(super::super::modsui::Mods::empty());
        (ui.tab, ui.row, ui.col) = (PACKS, 1, 0);
        let top = |ui: &SettingsUi| ui.mods_ui.as_ref().unwrap().top;
        assert!(ui.bar(Msg::Down));
        assert_eq!((top(&ui), ui.row), (1, 2));
        assert!(ui.bar(Msg::Set(5)));
        assert_eq!(top(&ui), 5);
        assert!(!ui.bar(Msg::Down));
        assert!(ui.controls().iter().all(|c| c.0 > 5 && c.0 <= 12));
        // Scrolled from the page name, Enter there keeps the list where it is.
        ui.row = 0;
        assert!(ui.bar(Msg::Set(3)));
        ui.key(egui::Key::Enter);
        assert_eq!(top(&ui), 3);
        // The two pages share the list's top: turning to Mods (2 mods) starts it at the top, and the wheel there
        // neither panics nor leaves the cursor past the list.
        ui.s.mods.push(ModRef::new("clock", true));
        ui.s.mods.push(ModRef::new("map", true));
        ui.lua_names = ["clock".to_string(), "map".to_string()].into();
        assert!(ui.bar(Msg::Set(5)));
        ui.tab_back();
        ui.tab = MODS;
        ui.mods_ui.as_mut().unwrap().top = 9;
        assert!(!ui.bar(Msg::Up));
        let _ = ui.bar(Msg::PageUp);
        assert!(ui.row <= 2 && ui.controls().iter().all(|c| c.0 <= 2));
        ui.tab = PACKS;
        ui.key(egui::Key::Tab);
        assert_eq!((ui.tab, top(&ui)), (MODS, 0));
        ui.tab = PACKS;
        // Not while a pack is held for a move.
        ui.mods_ui.as_mut().unwrap().held = Some(ui.s.mods.clone());
        assert!(!ui.bar(Msg::Up));
    }

    #[test]
    fn plain_help() {
        assert_eq!(plain("0034: full screen or a window."), "Full screen or a window.");
        assert_eq!(plain("0001 / 0002: the window's size."), "The window's size.");
        assert_eq!(plain("The monitor to use (not retail)."), "The monitor to use.");
        assert_eq!(plain("Window: the window's shape."), "Window: the window's shape.");
    }

    /// The Background row warns (help and modern label) only while it draws more pixels than the window, saying how
    /// many times more, whether Enhanced Graphics effects are drawn at that size too, and what to use instead.
    #[test]
    fn background_warns_above_the_window() {
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1920, 1080]);
        let (tab, i) = (0..TABS.len())
            .find_map(|t| {
                ui.tab = t;
                ui.rows().iter().position(|r| r.label == "Background").map(|i| (t, i))
            })
            .expect("a Background row");
        ui.goto(tab, i + 1);
        let set = |ui: &mut SettingsUi, [w, h]: [u32; 2]| {
            ui.s.tool.insert("0003".into(), w);
            ui.s.tool.insert("0004".into(), h);
        };
        let lead = "Performance will drop:";
        let warned = |ui: &SettingsUi| {
            let (help, view) = (ui.help(), ui.view());
            let label = &view.rows[i].label;
            assert_eq!(help.starts_with(lead), label.contains('\u{26a0}'), "{help} / {label}");
            assert_eq!(view.help.starts_with(lead), help.starts_with(lead), "{}", view.help);
            // Other rows never warn.
            assert!(ui.rows().iter().filter(|r| r.label != "Background").all(|r| !ui.warns(r)));
            help.starts_with(lead)
        };
        // Window, its size, and fewer pixels (a square under the window's) don't warn, Enhanced effects on or off.
        for shadows in [0, 3] {
            ui.s.shadows = shadows;
            for size in [[0, 0], [1920, 1080], [1024, 1024], [960, 540]] {
                set(&mut ui, size);
                assert!(!warned(&ui), "{size:?}");
            }
        }
        ui.s.shadows = 0;
        // 4096 x 4096 on 1080p: about 8 times the pixels, past 4K.
        set(&mut ui, [4096, 4096]);
        assert!(warned(&ui));
        assert!(
            ui.help().starts_with(
                "Performance will drop: the 3D world is drawn at 4096x4096, 8.1 times the window's pixels. \
                 Use Window, or 3840x2160 (4K) at most. How sharp the 3D world is drawn."
            ),
            "{}",
            ui.help()
        );
        // The modern help drops nothing of the warning and keeps the row's help behind it.
        let help = ui.view().help;
        assert_eq!(help, ui.help(), "{help}");
        // Draw Distance and Model Detail add scenery, not per-pixel passes; a per-pixel row is named.
        let effects = "Every Enhanced Graphics effect that is on is drawn at that size too.";
        (ui.s.draw_distance, ui.s.model_detail) = (300, 3);
        assert!(!ui.help().contains(effects));
        for on in [
            |s: &mut Settings| s.shadows = 3,
            |s: &mut Settings| s.sky_clouds = 1,
            |s: &mut Settings| s.water = 2,
            |s: &mut Settings| s.dof = 50,
            |s: &mut Settings| s.cloud_shadows = 1,
        ] {
            let before = ui.s.clone();
            on(&mut ui.s);
            assert!(ui.help().contains(effects), "{}", ui.help());
            // Not on an adapter without Enhanced Graphics, where the effects don't run (it still warns).
            ui.enhanced = false;
            assert!(warned(&ui) && !ui.help().contains(effects));
            ui.enhanced = true;
            ui.s = before;
        }
        // Twice the window's width and height: four times the pixels, within 4K.
        set(&mut ui, [3840, 2160]);
        assert!(ui.help().contains(" 4 times the window's pixels. Use Window for speed."), "{}", ui.help());
        // 1440p on 1080p: 1.8 times.
        set(&mut ui, [2560, 1440]);
        assert!(ui.help().contains(" 1.8 times "), "{}", ui.help());
        // Just over the window's pixels.
        set(&mut ui, [1940, 1080]);
        assert!(ui.help().contains(", slightly more than the window's pixels."), "{}", ui.help());
        // An upscaler leaves Background unused: no warning, but with 3D LCD Mode, which no upscaler runs with.
        set(&mut ui, [4096, 4096]);
        ui.s.upscaler = crate::render::fsr1::FSR1;
        assert!(!warned(&ui));
        ui.s.tool.insert("0030".into(), 1);
        assert!(warned(&ui));
        ui.s.tool.remove("0030");
        ui.s.upscaler = 0;
        // A window above 4K: 4K is not offered as the most.
        let mut big = SettingsUi::open(&c, [5120, 2880]);
        big.s.tool.insert("0003".into(), 7680);
        big.s.tool.insert("0004".into(), 4320);
        let help = big.row_help(&big.find("Background").unwrap());
        assert!(help.contains(", 2.3 times the window's pixels. Use Window for speed."), "{help}");
    }

    #[test]
    fn phone_background_is_a_share_of_the_screen() {
        let wide = phone_background([2400, 1080]);
        assert!(wide.iter().any(|(s, n)| *s == [0, 0] && *n == "100%"));
        assert!(wide.iter().any(|(s, n)| *s == [1200, 540] && *n == "50%"));
        let tall = phone_background([1080, 2400]);
        assert!(tall.iter().any(|(s, n)| *s == [540, 1200] && *n == "50%"));
    }

    /// Interface Size's steps are config::MODERN_SCALE by 5, so a first start's size (client/screen.rs) is one of them.
    #[test]
    fn interface_sizes_span_the_range() {
        let (lo, hi) = crate::config::MODERN_SCALE;
        let want: Vec<u32> = (lo..=hi).step_by(5).collect();
        assert_eq!(MODERN_SCALES.iter().map(|c| c.0).collect::<Vec<_>>(), want);
        assert!(MODERN_SCALES.iter().all(|c| c.1 == format!("{}%", c.0)));
    }

    #[test]
    fn steps_and_store() {
        let mut c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        // Window mode (a slider of four): Windowed -> Borderless.
        ui.goto(0, 1);
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert_eq!(ui.s.tool.get("0034"), Some(&2));
        // Background (under Resolution, Monitor, Graphics Card): Same as window -> 640 x 400.
        ui.goto(1, 4);
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Escape);
        assert_eq!((ui.s.tool["0003"], ui.s.tool["0004"]), (640, 400));
        // Frame limit 300 -> 360 -> unlimited.
        ui.goto(6, 1);
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert_eq!(ui.s.frame_limit, 0);
        assert!(ui.dirty);
        ui.s.store(&mut c);
        assert_eq!((c.window_mode(), c.background([1280, 800]), c.frame_limit), (2, [640, 400], 0));
        let back: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(Settings::of(&back), ui.s);
    }

    /// Extras: pages as Settings (Maps, Timers, Battle, Misc.), opened on the page name; buttons pick with Left / Right
    /// and Enter; Up from the page name wraps to the last row.
    #[test]
    fn extras_buttons() {
        let c = Config::default();
        let mut ui = SettingsUi::open_kind(&c, [1280, 800], Kind::Extras);
        assert_eq!((ui.tab, ui.row), (0, 0));
        ui.key(egui::Key::ArrowLeft);
        assert_eq!(ui.tab, 3);
        ui.key(egui::Key::ArrowRight);
        // The first row is Minimap Position (the Map Overlay's rows are its mod's); Up from it to the page name, and Up
        // again wraps to the last row, Minimap Size (Small / Medium / Large): Large; then its place, top left.
        ui.key(egui::Key::ArrowDown);
        assert_eq!(ui.row, 1);
        ui.key(egui::Key::ArrowUp);
        ui.key(egui::Key::ArrowUp);
        assert_eq!(ui.row, 2);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert_eq!(ui.s.minimap_size, 2);
        ui.key(egui::Key::ArrowUp);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert_eq!(ui.s.minimap_dock, 1);
        // Timers: Timers Position (Left / Right / Top): the right dock.
        ui.goto(1, 1);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert_eq!(ui.s.timers_dock, 1);
    }

    /// Settings: Left / Right turn the page on a slider row, move between buttons on a buttons row, and always turn
    /// it with the page modifier; the page wraps.
    #[test]
    fn pages_turn() {
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.goto(0, 1);
        ui.key(egui::Key::ArrowLeft);
        assert_eq!(ui.tab, MODS);
        ui.goto(0, 2);
        ui.key(egui::Key::ArrowRight);
        assert_eq!((ui.tab, ui.col), (0, 1));
        ui.key_mod(egui::Key::ArrowRight, true);
        assert_eq!((ui.tab, ui.row), (1, 2));
        // The page name: opened on it, Up from the first row reaches it, Left / Right there turn the page.
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        assert_eq!(ui.row, 0);
        ui.goto(2, 1);
        ui.key(egui::Key::ArrowUp);
        assert_eq!(ui.row, 0);
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::ArrowRight);
        assert_eq!(ui.tab, 4);
    }

    /// The companion's rows are on the Screen page on desktop as well. Second screen stays on the device.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn the_screen_page_lists_the_companion_rows() {
        let c = Config::default();
        let ui = SettingsUi::open(&c, [1280, 800]);
        assert!(ui.item("Target card").is_some());
        assert!(ui.item("Bestiary tab").is_some());
        assert!(ui.item("Treasure tab").is_some());
        assert!(ui.item("Second screen").is_none());
        assert!(ui.item("Keyboard").is_none(), "the Android keyboard row stays on the device");
        assert!(ui.item("Export diagnostics").is_none(), "export stays on the device");
    }

    /// Turning Companion window on and back off in one visit stores both. After the window was closed this
    /// run the row reads Off; choosing Off again clears the saved switch. Leaving the row alone does not.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn companion_window_stores_each_change_once_the_row_is_touched() {
        let mut c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        assert!(!ui.s.companion_window && !ui.s.companion_touched);
        ui.s.store(&mut c);
        assert!(!c.companion_window, "an untouched row does not write the switch");
        // OFF_ON is ON then OFF.
        ui.item_set("Companion window", 0, true);
        assert!(ui.s.companion_window && ui.s.companion_touched && ui.dirty);
        ui.s.store(&mut c);
        assert!(c.companion_window);
        ui.item_set("Companion window", 1, true);
        ui.s.store(&mut c);
        assert!(!c.companion_window && !c.companion_suppressed);
        // Closed this run: the row shows Off while the saved switch is still on.
        c.companion_window = true;
        c.companion_suppressed = true;
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        assert!(!ui.s.companion_window);
        ui.s.store(&mut c);
        assert!(c.companion_window && c.companion_suppressed, "opening Settings does not clear a close");
        ui.item_set("Companion window", 1, true);
        ui.s.store(&mut c);
        assert!(!c.companion_window && !c.companion_suppressed);
    }

    /// The window's X while Settings stays open must stick. Changing another row afterwards does not clear the close.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn closing_the_companion_with_its_x_does_not_reopen_on_another_change() {
        let mut c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.item_set("Companion window", 0, true);
        ui.s.store(&mut c);
        assert!(c.companion_window && !c.companion_suppressed);
        // The X: off for this run, and this visit no longer rewrites that.
        c.companion_suppressed = true;
        ui.s.note_companion_closed();
        ui.s.second_screen = !ui.s.second_screen;
        ui.s.store(&mut c);
        assert!(c.companion_suppressed, "another row must not open the window again");
        assert!(c.companion_window, "the saved switch stays on");
        assert_eq!(c.second_screen, ui.s.second_screen);
    }

    /// DAT Packs: ON / OFF mark a pack; Move carries it with Up / Down, Enter places it, Escape puts the order back.
    /// Lua mods are on the Mods page only, and the packs' moves step over them.
    /// The Mods page's ON / OFF for a Lua mod kept per job shows and switches this job's (#218).
    #[test]
    fn mods_page_scoped() {
        use crate::config::ModRef;
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.s.mods = vec![ModRef { per_job: true, ..ModRef::new("clock", true) }];
        ui.s.mods[0].on.insert("WAR".into(), false);
        ui.lua_names = ["clock".to_string()].into();
        ui.mods_ui = Some(super::super::modsui::Mods::empty());
        ui.scope_at = Some(("W-Nine".into(), Some("WAR".into())));
        (ui.tab, ui.row, ui.col) = (MODS, 1, 0);
        let shown = |ui: &SettingsUi| match &ui.view().rows[0].ctl {
            VCtl::Buttons(b) => b[0].1,
            _ => panic!("buttons"),
        };
        assert!(!shown(&ui));
        ui.key(egui::Key::Enter);
        assert!(ui.dirty && shown(&ui));
        assert_eq!((ui.s.mods[0].on.get("WAR"), ui.s.mods[0].enabled), (Some(&true), true));
        ui.scope_at = Some(("W-Nine".into(), Some("WHM".into())));
        ui.col = 1;
        ui.key(egui::Key::Enter);
        assert_eq!((ui.s.mods[0].on.get("WHM"), ui.s.mods[0].enabled), (Some(&false), true));
        // Each switch starts or stops the mod at once.
        assert_eq!(ui.mod_changes.iter().filter(|c| c.1 == super::super::lua::ENABLED).count(), 2);
        // In game before the job is known there is nothing to switch: no change, the error sound.
        (ui.scope_at, ui.dirty, ui.col) = (Some(("W-Nine".into(), None)), false, 0);
        ui.mod_changes.clear();
        ui.sounds.clear();
        ui.key(egui::Key::Enter);
        assert!(!ui.dirty && ui.mod_changes.is_empty() && ui.s.mods[0].on.len() == 2);
        assert!(matches!(ui.sounds.last(), Some(Se::Error)));
    }

    #[test]
    fn mods_page() {
        use crate::config::ModRef;
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        let m = |n: &str, on: bool| ModRef::new(n, on);
        ui.s.mods = vec![m("a", true), m("b", false), m("c", true)];
        ui.lua_names = std::collections::HashSet::new();
        ui.mods_ui = Some(super::super::modsui::Mods::empty());
        (ui.tab, ui.row, ui.col) = (PACKS, 1, 0);
        let names = |ui: &SettingsUi| ui.s.mods.iter().map(|m| m.name.clone()).collect::<Vec<_>>().join("");
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert!(!ui.s.mods[0].enabled && ui.dirty);
        ui.dirty = false;
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowDown);
        ui.key(egui::Key::Enter);
        assert_eq!((names(&ui), ui.row, ui.dirty), ("bac".into(), 2, true));
        ui.key(egui::Key::Enter);
        ui.key(egui::Key::ArrowDown);
        assert_eq!(names(&ui), "bca");
        ui.key(egui::Key::Escape);
        assert_eq!((names(&ui), ui.row), ("bac".into(), 2));
        // Down past the last pack wraps to the page name; Left / Right there turn the page.
        ui.key(egui::Key::ArrowDown);
        ui.key(egui::Key::ArrowDown);
        assert_eq!(ui.row, 0);
        ui.key(egui::Key::ArrowRight);
        assert_eq!(ui.tab, MODS);
        // "a" a Lua mod: the Mods page holds it alone, with ON / OFF; on DAT Packs, "b" moves down past it.
        ui.lua_names.insert("a".into());
        assert_eq!((ui.mods_rows(false).0, ui.mods_cols(1)), (vec![("a".to_string(), false)], 2));
        ui.goto(PACKS, 1);
        assert_eq!(ui.mods_rows(false).0.iter().map(|r| r.0.as_str()).collect::<String>(), "bc");
        assert!(ui.mod_move(0, false));
        assert_eq!(names(&ui), "cab");
    }

    /// The update check's two switches are stored: Update check off, Test builds on.
    #[test]
    fn update_check_switches_are_stored() {
        let mut c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        assert!(ui.s.thor_update_check && !ui.s.thor_update_prerelease);
        #[cfg(target_os = "android")]
        {
            // The buttons read ON, OFF.
            ui.item_set("Update check", 1, true);
            ui.item_set("Test builds", 0, true);
            assert!(ui.dirty);
        }
        #[cfg(not(target_os = "android"))]
        {
            ui.s.thor_update_check = false;
            ui.s.thor_update_prerelease = true;
        }
        assert!(!ui.s.thor_update_check && ui.s.thor_update_prerelease);
        ui.s.store(&mut c);
        assert!(!c.thor_update_check && c.thor_update_prerelease);
        assert_eq!(Settings::of(&c), ui.s);
    }

    /// Off is stored, written, and read back. A flattened `second_screen: true` must not outrank the field,
    /// and the export copy keeps none of the login.
    #[test]
    fn second_screen_off_survives_save_and_load() {
        let mut c = Config::default();
        assert!(c.second_screen);
        c.server = "play.example.test".into();
        c.username = "MaatName".into();
        c.pol_id = "pol-id-value".into();
        c.saved_password = "s3cret-pass".into();
        c.trust_token = "trust-token-value".into();
        c.logins.push(crate::config::SavedLogin {
            server: "play.example.test".into(),
            username: "MaatName".into(),
            pol_id: "pol-id-value".into(),
            saved_password: "s3cret-pass".into(),
            trust_token: "trust-token-value".into(),
            ..Default::default()
        });
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        #[cfg(target_os = "android")]
        {
            ui.item_set("Second screen", 1, true);
            assert!(!ui.s.second_screen);
            assert!(ui.dirty);
            ui.dirty = false;
            ui.item_set("Export diagnostics", 0, true);
            assert!(ui.export_diag && !ui.export_config && !ui.dirty);
            ui.export_diag = false;
            ui.item_set("Export diagnostics", 1, true);
            assert!(ui.export_config && !ui.dirty);
        }
        #[cfg(not(target_os = "android"))]
        {
            ui.s.second_screen = false;
        }
        ui.s.store(&mut c);
        assert!(!c.second_screen);
        c.unknown.insert("second_screen".into(), serde_json::json!(true));
        let dir = std::env::temp_dir().join(format!("vana-thor-ss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        c.save_to(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("\"second_screen\"").count(), 1, "{text}");
        assert!(text.contains("\"second_screen\": false"), "{text}");
        let loaded = Config::load_from(&path);
        assert!(!loaded.second_screen);
        let red = c.redacted_json();
        for secret in ["s3cret-pass", "trust-token-value", "MaatName", "play.example.test", "pol-id-value"] {
            assert!(!red.contains(secret), "{secret} still in the export");
        }
        assert!(!red.contains("\"logins\""));
        assert!(red.contains("\"second_screen\": false"));
        let bare = dir.join("missing.json");
        std::fs::write(&bare, "{}\n").unwrap();
        assert!(Config::load_from(&bare).second_screen);
        let scrubbed = crate::config::redact_secrets("host 10.1.2.3 pw s3cret-pass", &c.secret_strings());
        assert!(!scrubbed.contains("10.1.2.3") && !scrubbed.contains("s3cret-pass"));
        assert!(scrubbed.contains("[redacted]"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Depth of Field is a slider of percents (Off, 10% .. 100%); a hand-set percent between them is a stop of its own,
    /// and it stores as `depth_of_field`.
    #[test]
    fn dof_slider() {
        let c = Config { depth_of_field: 45, ..Config::default() };
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.enhanced = true;
        let r = ui.find("Depth of Field").expect("row");
        assert!(matches!(SettingsUi::ctl(&r), Ctl::Slider) && range(&r));
        assert_eq!(r.choices.first().map(|c| c.0), Some(0));
        assert_eq!(r.choices.last().map(|c| c.0), Some(100));
        assert!(r.choices.iter().any(|c| c.0 == 45));
        ui.set(Val::Dof, 70);
        let mut back = c.clone();
        ui.s.store(&mut back);
        assert_eq!(back.depth_of_field, 70);
    }

    /// The installed material pack lists after the DAT packs (not on Mods), its ON / OFF the Material Maps setting,
    /// out of the packs' order.
    #[test]
    fn mods_page_material_pack() {
        use crate::config::ModRef;
        let c = Config { material_maps: 1, ..Config::default() };
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.s.mods = vec![ModRef::new("a", true)];
        ui.lua_names = std::collections::HashSet::new();
        let mut mods = super::super::modsui::Mods::empty();
        mods.materials = Some("1.0.0".into());
        ui.mods_ui = Some(mods);
        (ui.tab, ui.row, ui.col) = (PACKS, 2, 0);
        assert_eq!(ui.material_at(), Some(1));
        assert_eq!(ui.mods_rows(false).0, vec![("a".to_string(), true), ("Material Maps 1.0.0".to_string(), true)]);
        assert_eq!((ui.mods_total(), ui.mods_cols(2)), (2, 2));
        // OFF turns Material Maps off; ON turns it back on.
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert_eq!((ui.s.material_maps, ui.dirty, ui.material_changed), (0, true, true));
        assert!(!ui.mods_rows(false).0[1].1);
        // Stored off; a window opened anew (the in-game Mods window) turns it back on.
        let mut c = c.clone();
        ui.s.store(&mut c);
        assert_eq!(c.material_maps, 0);
        let mut ui2 = SettingsUi::open(&c, [1280, 800]);
        ui2.s.mods = ui.s.mods.clone();
        ui2.lua_names = std::collections::HashSet::new();
        let mut mods = super::super::modsui::Mods::empty();
        mods.materials = Some("1.0.0".into());
        ui2.mods_ui = Some(mods);
        ui2.tab = PACKS;
        ui2.mod_enable(1, true);
        assert_eq!(ui2.s.material_maps, 1);
        ui.mod_enable(1, true);
        assert_eq!(ui.s.material_maps, 1);
        // It stays last: no moving it, nor a pack past it.
        assert!(!ui.mod_move(1, true) && !ui.mod_move(0, false));
        assert_eq!(ui.s.mods.len(), 1);
        ui.goto(MODS, 1);
        assert_eq!((ui.material_at(), ui.mods_rows(false).0.len()), (None, 0));
    }

    /// Lighting is Enhanced World's second row (after Graphics Quality) and stores the `lighting` key alone; Lamp
    /// Lights and Light Shading are gone from the pages, an older config's keys kept as they were (config
    /// migrate_enhanced reads them).
    #[test]
    fn lighting_row() {
        let c: Config = serde_json::from_str(r#"{"lamp_lights": true, "smooth_lights": false}"#).unwrap();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        assert!(ui.find("Lamp Lights").is_none() && ui.find("Light Shading").is_none());
        ui.goto(ENHANCED[0], 2);
        let row = ui.rows()[1].clone();
        assert_eq!(row.label, "Lighting");
        assert_eq!(ui.stops(&row), (2, 0));
        // Enhanced picked on the row, as a player does.
        ui.key(egui::Key::ArrowRight);
        ui.key(egui::Key::Enter);
        assert!(ui.dirty && ui.s.lighting == 1);
        let mut back = c.clone();
        ui.s.store(&mut back);
        let old = |k: &str| back.unknown.get(k).and_then(|v| v.as_bool());
        assert_eq!((back.lighting, old("lamp_lights"), old("smooth_lights")), (1, Some(true), Some(false)));
    }

    /// Graphics Quality: Enhanced World's first row, Retail on a new config (whose values it leaves as they are).
    #[test]
    fn quality_row_retail_by_default() {
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        ui.goto(ENHANCED[0], 1);
        let row = ui.rows()[0].clone();
        assert_eq!(row.label, "Graphics Quality");
        let names: Vec<&str> = row.choices.iter().map(|c| c.1.as_str()).collect();
        assert_eq!(names, ["Retail", "Balanced", "High", "Ultra"]);
        assert_eq!(ui.stops(&row), (4, 0));
        ui.item_set("Graphics Quality", 0, true);
        assert!(!ui.dirty);
        let mut back = c.clone();
        ui.s.store(&mut back);
        assert!(crate::enhanced::Enhanced::saved(&back).is_retail());
    }

    /// Each preset sets its rows to the values listed, saved as their config keys.
    #[test]
    fn quality_presets_set_rows() {
        type Want = [u32; 17];
        // Lighting, Indirect Light, Shadows, Night Shadows, Ambient Occlusion, Reflections, Water, Bloom, Fog,
        // Volumetric Fog, Light Shafts, Wet Ground, Anti-aliasing, Grass, Draw Distance, Model Detail, Weather
        // Particles.
        let want: [Want; 4] = [
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100, 0, 0],
            [1, 1, 1, 1, 0, 1, 1, 1, 0, 0, 1, 1, 1, 1, 150, 1, 1],
            [1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 200, 2, 1],
            [1, 1, 3, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 3, 300, 3, 1],
        ];
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        let at = |ui: &SettingsUi, label: &str| {
            let r = ui.find(label).expect(label);
            ui.get(r.val)
        };
        // From Ultra down too, so each preset sets every row it names whatever was there.
        for k in [0usize, 1, 2, 3, 2, 1, 0, 3, 0] {
            ui.item_set("Graphics Quality", k, true);
            let got: Want = [
                at(&ui, "Lighting"),
                at(&ui, "Indirect Light"),
                at(&ui, "Shadows"),
                at(&ui, "Night Shadows"),
                at(&ui, "Ambient Occlusion"),
                at(&ui, "Reflections"),
                at(&ui, "Water"),
                at(&ui, "Bloom"),
                at(&ui, "Fog"),
                at(&ui, "Volumetric Fog"),
                at(&ui, "Light Shafts"),
                at(&ui, "Wet Ground"),
                at(&ui, "Anti-aliasing"),
                at(&ui, "Grass"),
                at(&ui, "Draw Distance"),
                at(&ui, "Model Detail"),
                at(&ui, "Weather Particles"),
            ];
            assert_eq!(got, want[k], "preset {k}");
            assert_eq!(at(&ui, "Graphics Quality"), k as u32);
            let mut back = c.clone();
            ui.s.store(&mut back);
            let e = crate::enhanced::Enhanced::saved(&back);
            assert_eq!(
                (e.shadows, e.grass, e.draw_distance, e.model_detail),
                (want[k][2], want[k][13], want[k][14], want[k][15])
            );
            assert_eq!(e.is_retail(), k == 0);
        }
    }

    /// A row changed on its own reads Custom (a stop shown after the presets, which picks nothing); picking a preset
    /// again sets the rows back to it.
    #[test]
    fn quality_custom_round_trip() {
        let mut ui = SettingsUi::open(&Config::default(), [1280, 800]);
        for k in 0..4usize {
            ui.item_set("Graphics Quality", k, true);
            let shadows = ui.s.shadows;
            // Any one row off the preset.
            ui.item_set("Shadows", if shadows == 3 { 0 } else { 3 }, true);
            let row = ui.find("Graphics Quality").unwrap();
            assert_eq!(ui.get(row.val), CUSTOM, "preset {k}");
            assert_eq!(row.choices.last().map(|c| c.1.as_str()), Some("Custom"));
            assert_eq!(ui.stops(&row), (5, 4));
            // Stepping onto Custom keeps the rows.
            let before = ui.s.clone();
            ui.item_set("Graphics Quality", 4, true);
            assert_eq!(ui.s, before);
            // The preset picked again puts the row back.
            ui.item_set("Graphics Quality", k, true);
            assert_eq!(ui.s.shadows, shadows);
            let row = ui.find("Graphics Quality").unwrap();
            assert_eq!((ui.get(row.val), ui.stops(&row)), (k as u32, (4, k)));
        }
    }

    /// The rows a preset leaves alone keep the player's values, and don't make it Custom; nor does the dropped
    /// `reflect_floors` key an older config may hold (kept unread in `unknown`).
    #[test]
    fn quality_keeps_taste_rows() {
        let c: Config = serde_json::from_str(r#"{"reflect_floors": true}"#).unwrap();
        assert_eq!(SettingsUi::open(&c, [1280, 800]).get(Val::Quality), 0);
        let c: Config = serde_json::from_str(r#"{"reflections": true, "reflect_floors": true}"#).unwrap();
        assert_eq!(SettingsUi::open(&c, [1280, 800]).get(Val::Reflections), 1);
        let c = Config { depth_of_field: 40, grading: 2, grass_height: 150, weather_kinds: 1, ..Config::default() };
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        assert_eq!(ui.get(Val::Quality), 0);
        for k in [3usize, 1, 0] {
            ui.item_set("Graphics Quality", k, true);
            assert_eq!((ui.s.dof, ui.s.grading, ui.s.grass_height, ui.s.weather_kinds), (40, 2, 150, 1));
            assert_eq!(ui.get(Val::Quality), k as u32);
        }
    }

    /// Character Distance and Voyage Distance: Same on a new config, each stop saved as its config key.
    #[test]
    fn distance_rows() {
        let c = Config::default();
        assert_eq!((c.character_distance, c.voyage_distance), (1, 1));
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        for (label, key) in [("Character Distance", 0), ("Voyage Distance", 1)] {
            let row = ui.find(label).expect("the row");
            assert_eq!(ui.stops(&row), (6, 0));
            for x in 0..6 {
                ui.item_set(label, x, true);
                let mut back = c.clone();
                ui.s.store(&mut back);
                assert_eq!([back.character_distance, back.voyage_distance][key], row.choices[x].0, "{label} {x}");
            }
        }
    }

    /// Model Detail: Retail on a new config, its four stops, saved as config `model_detail`.
    #[test]
    fn model_detail_row() {
        let c = Config::default();
        assert_eq!(c.model_detail, 0);
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        let row = ui.find("Model Detail").expect("the row");
        assert_eq!(ui.stops(&row), (4, 0));
        for x in 1..4 {
            ui.item_set("Model Detail", x, true);
            let mut back = c.clone();
            ui.s.store(&mut back);
            assert_eq!(back.model_detail, x as u32);
        }
        assert!(ui.dirty);
    }

    /// Night Shadows: As Day on a new config, Moonlit saved as config `night_shadows` 1.
    #[test]
    fn night_shadows_row() {
        let c = Config::default();
        assert_eq!(c.night_shadows, 0);
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        let row = ui.find("Night Shadows").expect("the row");
        assert_eq!(ui.stops(&row), (2, 0));
        ui.item_set("Night Shadows", 1, true);
        let mut back = c.clone();
        ui.s.store(&mut back);
        assert_eq!(back.night_shadows, 1);
        assert!(ui.dirty);
    }

    /// The Grass Library's pages: a plant a row, its share stored by its key, the default's not.
    #[test]
    fn grass_library_rows() {
        use crate::grasslib::{COUNT, DEFAULT, PLANTS, shares};
        let c = Config::default();
        let mut ui = SettingsUi::open(&c, [1280, 800]);
        let labels: Vec<String> = (11..14)
            .flat_map(|t| {
                ui.goto(t, 1);
                assert!(ui.rows().len() <= 7);
                ui.rows().into_iter().map(|r| r.label).collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(labels, PLANTS.iter().map(|p| p.name.to_string()).collect::<Vec<_>>());
        assert_eq!(labels.len(), COUNT);
        ui.item_set("Riverne Grass", 4, true);
        ui.item_set("Blades", 0, true);
        assert!(ui.dirty);
        let mut back = c.clone();
        ui.s.store(&mut back);
        let s = shares(&back.grass_plants);
        assert_eq!((s[0], s[6], back.grass_plants.len()), (0, 40, 2));
        ui.item_set("Riverne Grass", 0, true);
        ui.item_set("Blades", 10, true);
        ui.item_set("Grass Range", 4, true);
        ui.s.store(&mut back);
        assert_eq!((shares(&back.grass_plants), back.grass_plants.len(), back.grass_range), (DEFAULT, 0, 96));
        // A hand-set share between the stops is one of its own, so a step either way and every stop is one move off,
        // by the classic page's keys and the modern pages' stops.
        for (own, left, right) in [(35, 30, 40), (3, 0, 10), (97, 90, 100)] {
            for (key, want) in [(egui::Key::ArrowLeft, left), (egui::Key::ArrowRight, right)] {
                ui.s.grass_plants.insert("riverne".into(), own);
                let r = ui.find("Riverne Grass").unwrap();
                assert_eq!((ui.stops(&r).0, ui.shown(&r)), (12, own.to_string()));
                ui.goto(11, 7);
                assert_eq!(ui.rows()[6].label, "Riverne Grass");
                ui.key(egui::Key::Enter);
                ui.key(key);
                ui.key(egui::Key::Enter);
                assert_eq!(shares(&ui.s.grass_plants)[6] as u32, want, "{own} {key:?}");
            }
            for x in 0..12 {
                ui.s.grass_plants.insert("riverne".into(), own);
                let r = ui.find("Riverne Grass").unwrap();
                ui.item_set("Riverne Grass", x, true);
                assert_eq!(shares(&ui.s.grass_plants)[6] as u32, r.choices[x].0);
            }
        }
        // On a stop again: the list is the plain one.
        ui.item_set("Riverne Grass", 0, true);
        assert_eq!(ui.stops(&ui.find("Riverne Grass").unwrap()), (11, 0));
    }

    /// Where the adapter can't run Enhanced Graphics its pages and Neural Rendering are left out (the saved values
    /// kept), the pages after them turn as before, and the GPU row says why in plain words.
    #[test]
    fn enhanced_pages_by_adapter() {
        let c = Config { shadows: 3, bloom: 2, neural: true, ..Config::default() };
        let names = |ui: &SettingsUi| ui.tabs();
        let mut on = SettingsUi::open(&c, [1280, 800]);
        assert!(names(&on).contains(&"Enhanced World".to_string()) && on.find("Shadows").is_some());
        on.goto(ENHANCED[0], 1);
        assert_eq!(on.rows()[3].label, "Shadows");
        assert_eq!(on.stops(&on.rows()[3]), (4, 3));
        assert!(!on.item("GPU").unwrap().1.contains(NO_ENHANCED));
        let mut off = SettingsUi::open(&c, [1280, 800]);
        off.enhanced = false;
        assert_eq!(names(&off).len(), TABS.len() - ENHANCED.len());
        assert!(!names(&off).iter().any(|t| t.starts_with("Enhanced")));
        for label in [
            "Graphics Quality",
            "Lighting",
            "Shadows",
            "Bloom",
            "Water",
            "Draw Distance",
            "Model Detail",
            "Grass",
            "Grass Range",
            "Blades",
            "Riverne Grass",
            "Material Maps",
            "Anti-aliasing",
            "Neural Rendering",
        ] {
            assert!(off.item(label).is_none(), "{label}");
        }
        // Upscaling keeps its other rows; the Mods pages are where they were.
        off.goto(PACKS - 1, 1);
        assert_eq!(off.tabs()[off.tab], "Upscaling");
        assert!(off.rows().iter().all(|r| !matches!(r.val, Val::Neural)) && !off.rows().is_empty());
        off.goto(MODS, 1);
        assert!(off.lua_page() && off.on_mods());
        off.goto(ENHANCED[0], 1);
        assert_eq!(off.tab, 0);
        // Turning from Controls goes straight on to Upscaling.
        off.goto(7, 0);
        off.key(egui::Key::Tab);
        assert_eq!(off.tabs()[off.tab], "Upscaling");
        assert!(off.item("GPU").unwrap().1.ends_with(NO_ENHANCED));
        // Nothing is lost: storing keeps the saved values for an adapter that can.
        let mut back = c.clone();
        off.s.store(&mut back);
        assert_eq!((back.shadows, back.bloom, back.neural), (3, 2, true));
        // Background's warning still shows above the window's pixels, without the Enhanced Graphics sentence.
        assert!(!off.warns(&off.find("Background").unwrap()));
        off.s.tool.insert("0003".into(), 4096);
        off.s.tool.insert("0004".into(), 4096);
        let help = off.row_help(&off.find("Background").unwrap());
        assert!(help.starts_with("Performance will drop:") && !help.contains("Enhanced Graphics effect"), "{help}");
        // The DAT Packs page's material pack switch can't turn Material Maps off either; the setting stays.
        off.s.material_maps = 1;
        assert!(!off.material_on() && !off.set_material(false));
        assert_eq!(off.s.material_maps, 1);
    }
}
