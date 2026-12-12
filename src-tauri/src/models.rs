use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_palette() -> String {
    "mono".to_string()
}

fn default_language() -> String {
    String::new()
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

fn default_right_list_count() -> u32 {
    6
}

fn default_glass_intensity() -> String {
    "normal".to_string()
}

fn default_hero_vignette() -> String {
    "normal".to_string()
}

fn default_sort() -> String {
    "recent".to_string()
}

fn default_poll_secs() -> u32 {
    3
}

fn default_boost_profile() -> String {
    "competitive".to_string()
}

fn default_sync_mode() -> String {
    "local".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub appid: Option<String>,
    pub name: String,
    pub source: String,
    pub size_on_disk: u64,
    pub last_played: u64,
    pub playtime_minutes: u64,
    pub playtime_2weeks_minutes: u64,
    pub exe_path: Option<String>,
    pub install_dir: Option<String>,
    pub hero_url: String,
    pub logo_url: String,
    pub cover_url: String,
    pub icon_url: String,
    pub is_favorite: bool,
    pub tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomGame {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    #[serde(default)]
    pub install_dir: Option<String>,
    /// Canonical executable path used for macOS process detection (the launch path can remain an .app bundle).
    #[serde(default)]
    pub process_path: Option<String>,
    /// Optional transparent game logo used on the launcher hero.
    #[serde(default)]
    pub logo_url: Option<String>,
    pub hero_url: Option<String>,
    pub cover_url: Option<String>,
    pub last_played: u64,
    #[serde(default)]
    pub playtime_minutes: u64,
    #[serde(default)]
    pub launch_args: Option<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub igdb_id: Option<u64>,
    #[serde(default)]
    pub igdb_summary: Option<String>,
    #[serde(default)]
    pub igdb_first_release_date: Option<u64>,
    #[serde(default)]
    pub igdb_genres: Vec<String>,
    #[serde(default)]
    pub igdb_platforms: Vec<String>,
    #[serde(default)]
    pub igdb_developers: Vec<String>,
    #[serde(default)]
    pub igdb_publishers: Vec<String>,
    #[serde(default)]
    pub igdb_url: Option<String>,
}

fn default_clip_hotkey() -> String {
    "F9".to_string()
}

fn default_screen_hotkey() -> String {
    "F8".to_string()
}

fn default_replay_duration() -> u32 {
    30
}

fn default_fps() -> u32 {
    60
}

fn default_quality() -> String {
    "medium".to_string()
}

fn default_resolution() -> String {
    "native".to_string()
}

fn default_cooldown_secs() -> u32 {
    25
}

fn default_audio_device() -> String {
    "auto".to_string()
}

fn default_codec() -> String {
    "h264".to_string()
}

fn default_mic_device() -> String {
    "none".to_string()
}

fn default_bookmark_hotkey() -> String {
    "F10".to_string()
}

fn default_overlay_position() -> String {
    "top-right".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureSettings {
    /// Master switch for all recording, screenshots, replay and capture hotkeys.
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_clip_hotkey")]
    pub clip_hotkey: String,
    #[serde(default = "default_screen_hotkey")]
    pub screenshot_hotkey: String,
    #[serde(default = "default_bookmark_hotkey")]
    pub bookmark_hotkey: String,
    #[serde(default = "default_replay_duration")]
    pub replay_duration: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_codec")]
    pub codec: String,
    #[serde(default = "default_quality")]
    pub quality: String,
    #[serde(default = "default_resolution")]
    pub resolution: String,
    #[serde(default = "default_true")]
    pub include_cursor: bool,
    #[serde(default)]
    pub auto_start_replay: bool,
    #[serde(default = "default_true")]
    pub auto_record_on_game: bool,
    #[serde(default = "default_true")]
    pub auto_clip_achievements: bool,
    #[serde(default)]
    pub auto_clip_cs2_gsi: bool,
    #[serde(default)]
    pub auto_clip_dota2_gsi: bool,
    #[serde(default = "default_true")]
    pub auto_clip_ocr: bool,
    #[serde(default = "default_true")]
    pub auto_clip_lol_api: bool,
    #[serde(default = "default_cooldown_secs")]
    pub auto_clip_cooldown_secs: u32,
    #[serde(default = "default_true")]
    pub sound_feedback: bool,
    #[serde(default)]
    pub custom_captures_dir: String,
    #[serde(default = "default_audio_device")]
    pub audio_device: String,
    #[serde(default = "default_mic_device")]
    pub mic_device: String,
    #[serde(default = "default_true")]
    pub mic_noise_suppression: bool,
    #[serde(default)]
    pub max_storage_gb: u32,
    #[serde(default = "default_true")]
    pub overlay_enabled: bool,
    #[serde(default = "default_overlay_position")]
    pub overlay_position: String,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            clip_hotkey: default_clip_hotkey(),
            screenshot_hotkey: default_screen_hotkey(),
            bookmark_hotkey: default_bookmark_hotkey(),
            replay_duration: default_replay_duration(),
            fps: default_fps(),
            codec: default_codec(),
            quality: default_quality(),
            resolution: default_resolution(),
            include_cursor: true,
            auto_start_replay: false,
            auto_record_on_game: true,
            auto_clip_achievements: true,
            auto_clip_cs2_gsi: false,
            auto_clip_dota2_gsi: false,
            auto_clip_ocr: true,
            auto_clip_lol_api: true,
            auto_clip_cooldown_secs: default_cooldown_secs(),
            sound_feedback: true,
            custom_captures_dir: String::new(),
            audio_device: default_audio_device(),
            mic_device: default_mic_device(),
            mic_noise_suppression: true,
            max_storage_gb: 0,
            overlay_enabled: true,
            overlay_position: default_overlay_position(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileCustomization {
    pub display_name: String,
    pub avatar_path: String,
    pub banner_path: String,
    pub status_mode: String,
    pub status_text: String,
    pub accent_ring: String,
}

impl Default for ProfileCustomization {
    fn default() -> Self {
        Self {
            display_name: String::new(),
            avatar_path: String::new(),
            banner_path: String::new(),
            status_mode: "auto".to_string(),
            status_text: String::new(),
            accent_ring: "none".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameDiscordRpcProfile { pub enabled: bool, pub application_id: String, pub details: String, pub state: String, pub large_image_url: String, pub large_text: String, pub small_image_url: String, pub small_text: String, pub show_elapsed_time: bool }
impl Default for GameDiscordRpcProfile { fn default() -> Self { Self { enabled:false, application_id:String::new(), details:String::new(), state:String::new(), large_image_url:String::new(), large_text:String::new(), small_image_url:String::new(), small_text:String::new(), show_elapsed_time:true } } }

fn default_enabled_plugins() -> Vec<String> {
    vec!["minecraft_prism".to_string()]
}

fn default_plugins_initialized() -> bool {
    false
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub steam_api_key: String,
    pub steam_id: String,
    pub favorites: Vec<String>,
    pub custom_games: Vec<CustomGame>,
    #[serde(default)]
    pub playnite_import_completed: bool,
    pub activity_log: HashMap<String, u32>,
    #[serde(default)]
    pub game_daily_playtime: HashMap<String, HashMap<String, u32>>,
    #[serde(default)]
    pub game_last_played: HashMap<String, u64>,
    #[serde(default)]
    pub tracked_sessions: Vec<PlaySession>,
    // Remote device data is cached separately and never contaminates this PC's local history.
    #[serde(default)]
    pub synced_sessions: Vec<PlaySession>,
    #[serde(default)]
    pub synced_game_stats: Vec<DeviceGameStat>,
    // Persistent lookup cache for Steam AppIDs found in local and remote playtime data.
    #[serde(default)]
    pub steam_app_name_cache: HashMap<String, String>,
    #[serde(default)]
    pub session_ownership_migrated: bool,
    #[serde(default = "default_sync_mode")]
    pub sync_mode: String,
    #[serde(default)]
    pub supabase_url: String,
    #[serde(default)]
    pub supabase_anon_key: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub profile_custom: ProfileCustomization,
    #[serde(default = "default_false")]
    pub discord_rpc_enabled: bool,
    #[serde(default)]
    pub discord_client_id: String,
    #[serde(default = "default_true")]
    pub discord_rpc_show_idle: bool,
    #[serde(default)]
    pub discord_rpc_only_selected_games: bool,
    #[serde(default)]
    pub discord_rpc_selected_games: Vec<String>,
    #[serde(default)]
    pub discord_webhook_url: String,
    #[serde(default = "default_palette")]
    pub accent_palette: String,
    #[serde(default = "default_true")]
    pub show_friends: bool,
    #[serde(default = "default_true")]
    pub show_favorites_bar: bool,
    #[serde(default = "default_true")]
    pub show_profile_pill: bool,
    #[serde(default = "default_true")]
    pub show_hero_teaser: bool,
    #[serde(default = "default_right_list_count")]
    pub right_list_count: u32,
    #[serde(default = "default_glass_intensity")]
    pub glass_intensity: String,
    #[serde(default = "default_hero_vignette")]
    pub hero_vignette: String,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_sort")]
    pub default_sort: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub hide_unplayed_quick: bool,
    #[serde(default)]
    pub minimize_on_launch: bool,
    #[serde(default = "default_poll_secs")]
    pub process_poll_secs: u32,
    #[serde(default)]
    pub custom_heroes: HashMap<String, String>,
    #[serde(default)]
    pub hero_shuffle_images: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub capture: CaptureSettings,
    #[serde(default)]
    pub boost: BoostSettings,
    #[serde(default)]
    pub game_boost_profiles: HashMap<String, String>,
    #[serde(default)]
    pub game_launch_args: HashMap<String, String>,
    #[serde(default)]
    pub game_discord_rpc_profiles: HashMap<String, GameDiscordRpcProfile>,
    /// Optional launcher plugins selected by the user. Prism is enabled by default.
    #[serde(default = "default_enabled_plugins")]
    pub enabled_plugins: Vec<String>,
    /// One-time migration marker for installations that predate the optional Prism plugin.
    #[serde(default = "default_plugins_initialized")]
    pub plugins_initialized: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            steam_api_key: String::new(),
            steam_id: String::new(),
            favorites: Vec::new(),
            custom_games: Vec::new(),
            playnite_import_completed: false,
            activity_log: HashMap::new(),
            game_daily_playtime: HashMap::new(),
            game_last_played: HashMap::new(),
            tracked_sessions: Vec::new(),
            synced_sessions: Vec::new(),
            synced_game_stats: Vec::new(),
            steam_app_name_cache: HashMap::new(),
            session_ownership_migrated: false,
            sync_mode: default_sync_mode(),
            supabase_url: String::new(),
            supabase_anon_key: String::new(),
            device_name: String::new(),
            profile_custom: ProfileCustomization::default(),
            discord_rpc_enabled: false,
            discord_client_id: String::new(),
            discord_rpc_show_idle: true,
            discord_rpc_only_selected_games: false,
            discord_rpc_selected_games: Vec::new(),
            discord_webhook_url: String::new(),
            accent_palette: default_palette(),
            show_friends: true,
            show_favorites_bar: true,
            show_profile_pill: true,
            show_hero_teaser: true,
            right_list_count: default_right_list_count(),
            glass_intensity: default_glass_intensity(),
            hero_vignette: default_hero_vignette(),
            reduced_motion: false,
            default_sort: default_sort(),
            language: default_language(),
            hide_unplayed_quick: false,
            minimize_on_launch: false,
            process_poll_secs: default_poll_secs(),
            custom_heroes: HashMap::new(),
            hero_shuffle_images: HashMap::new(),
            capture: CaptureSettings::default(),
            boost: BoostSettings::default(),
            game_boost_profiles: HashMap::new(),
            game_launch_args: HashMap::new(),
            game_discord_rpc_profiles: HashMap::new(),
            enabled_plugins: default_enabled_plugins(),
            plugins_initialized: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreferencesPayload {
    pub accent_palette: String,
    pub show_friends: bool,
    pub show_favorites_bar: bool,
    pub show_profile_pill: bool,
    pub show_hero_teaser: bool,
    pub right_list_count: u32,
    pub glass_intensity: String,
    pub hero_vignette: String,
    #[serde(default)]
    pub hero_shuffle_images: HashMap<String, Vec<String>>,
    pub reduced_motion: bool,
    pub default_sort: String,
    pub hide_unplayed_quick: bool,
    pub minimize_on_launch: bool,
    pub process_poll_secs: u32,
    #[serde(default = "default_language")]
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameDetails {
    pub appid: String,
    pub short_description: String,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub release_date: String,
    pub genres: Vec<String>,
    pub metacritic_score: Option<u32>,
    pub screenshots: Vec<String>,
    pub header_image: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamProfile {
    pub steam_id: String,
    pub persona_name: String,
    pub avatar_url: String,
    pub persona_state: u32,
    pub game_extra_info: Option<String>,
    pub game_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamSocialData {
    pub profile: SteamProfile,
    pub friends: Vec<SteamProfile>,
    #[serde(default)]
    pub all_friends: Vec<SteamProfile>,
    pub total_friends: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipMarker {
    pub time_sec: f64,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareLinkResult {
    pub url: String,
    pub direct_url: String,
    pub provider: String,
    pub expire_minutes: u32,
    pub expires_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureItem {
    pub id: String,
    pub filename: String,
    pub path: String,
    pub kind: String,
    pub created_at: u64,
    pub size_bytes: u64,
    #[serde(default)]
    pub game_name: Option<String>,
    #[serde(default)]
    pub auto_captured: bool,
    #[serde(default)]
    pub trigger_label: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub custom_title: Option<String>,
    #[serde(default)]
    pub markers: Vec<ClipMarker>,
    /// Source order of independent audio streams: "system", then "microphone".
    #[serde(default)]
    pub audio_tracks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayStatus {
    pub active: bool,
    pub encoder: String,
    pub ffmpeg_available: bool,
    pub replay_duration: u32,
    pub fps: u32,
    pub clip_hotkey: String,
    pub screenshot_hotkey: String,
    #[serde(default)]
    pub bookmark_hotkey: String,
    #[serde(default)]
    pub buffered_secs: u32,
    #[serde(default)]
    pub audio_active: bool,
    #[serde(default)]
    pub mic_active: bool,
    #[serde(default)]
    pub audio_device: String,
    #[serde(default)]
    pub active_game: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_event: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaySession {
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    pub game_id: String,
    pub game_name: String,
    #[serde(default)]
    pub hero_url: String,
    #[serde(default)]
    pub logo_url: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub icon_url: String,
    pub date: String,
    pub start_time: String,
    pub duration_mins: u32,
    pub started_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceGameStat {
    pub device_id: String,
    pub device_name: String,
    pub game_id: String,
    pub game_name: String,
    pub source: String,
    pub playtime_minutes: u64,
    pub playtime_2weeks_minutes: u64,
    pub last_played: u64,
    pub hero_url: String,
    pub logo_url: String,
    pub cover_url: String,
    pub icon_url: String,
    pub captured_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameActivityMetadata {
    pub game_name: String,
    pub source: String,
    pub hero_url: String,
    pub logo_url: String,
    pub cover_url: String,
    pub icon_url: String,
    pub last_played: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DevicePlaytimeAnalytics {
    pub device_id: String,
    pub device_name: String,
    pub daily_totals: HashMap<String, u32>,
    pub game_daily_minutes: HashMap<String, HashMap<String, u32>>,
    #[serde(default)]
    pub game_lifetime_minutes: HashMap<String, u64>,
    #[serde(default)]
    pub daily_session_counts: HashMap<String, u32>,
    pub hourly_matrix: [[u32; 7]; 4],
    pub total_sessions: usize,
    pub avg_session_mins: u32,
    pub recent_sessions: Vec<PlaySession>,
    #[serde(default)]
    pub longest_session_by_month: HashMap<String, PlaySession>,
    #[serde(default)]
    pub game_metadata: HashMap<String, GameActivityMetadata>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaytimeAnalytics {
    pub daily_totals: HashMap<String, u32>,
    pub game_daily_minutes: HashMap<String, HashMap<String, u32>>,
    #[serde(default)]
    pub game_lifetime_minutes: HashMap<String, u64>,
    #[serde(default)]
    pub daily_session_counts: HashMap<String, u32>,
    pub hourly_matrix: [[u32; 7]; 4],
    pub total_sessions: usize,
    pub avg_session_mins: u32,
    pub recent_sessions: Vec<PlaySession>,
    #[serde(default)]
    pub longest_session_by_month: HashMap<String, PlaySession>,
    #[serde(default)]
    pub device_analytics: Vec<DevicePlaytimeAnalytics>,
    #[serde(default)]
    pub game_metadata: HashMap<String, GameActivityMetadata>,
    #[serde(default)]
    pub current_device_id: String,
    #[serde(default)]
    pub current_device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordRpcStatus {
    pub connected: bool,
    pub status: String,
    pub active_game: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamAchievementItem {
    pub api_name: String,
    pub name: String,
    pub description: String,
    pub icon_url: String,
    pub unlocked: bool,
    pub unlock_time: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAchievementsSummary {
    pub appid: String,
    pub total: usize,
    pub unlocked: usize,
    pub percent: u32,
    pub achievements: Vec<SteamAchievementItem>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoostSettings {
    #[serde(default = "default_boost_profile")]
    pub profile: String,
    #[serde(default = "default_true")]
    pub realtime_boost: bool,
    #[serde(default = "default_true")]
    pub auto_boost_on_launch: bool,
    #[serde(default = "default_true")]
    pub high_performance_power: bool,
    #[serde(default = "default_true")]
    pub high_cpu_priority: bool,
    #[serde(default = "default_true")]
    pub cpu_sets_optimization: bool,
    #[serde(default = "default_true")]
    pub eco_qos_background: bool,
    #[serde(default = "default_true")]
    pub pro_balance_dynamic: bool,
    #[serde(default = "default_true")]
    pub high_res_timer: bool,
    #[serde(default = "default_true")]
    pub directx_gpu_optimizations: bool,
    #[serde(default = "default_true")]
    pub trim_ram_on_launch: bool,
    #[serde(default = "default_true")]
    pub throttle_background_apps: bool,
    #[serde(default = "default_true")]
    pub enable_windows_game_mode: bool,
    #[serde(default)]
    pub disable_game_dvr: bool,
    #[serde(default)]
    pub disable_mouse_accel: bool,
}

impl Default for BoostSettings {
    fn default() -> Self {
        Self {
            profile: default_boost_profile(),
            realtime_boost: true,
            auto_boost_on_launch: true,
            high_performance_power: true,
            high_cpu_priority: true,
            cpu_sets_optimization: true,
            eco_qos_background: true,
            pro_balance_dynamic: true,
            high_res_timer: true,
            directx_gpu_optimizations: true,
            trim_ram_on_launch: true,
            throttle_background_apps: true,
            enable_windows_game_mode: true,
            disable_game_dvr: false,
            disable_mouse_accel: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuTopologySummary {
    pub architecture_kind: String,
    pub label: String,
    pub physical_cores: usize,
    pub logical_threads: usize,
    pub p_core_threads: usize,
    pub e_core_threads: usize,
    pub l3_clusters: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoostStatus {
    pub active: bool,
    pub boosted_game: Option<String>,
    pub ram_freed_mb: u64,
    pub ram_used_pct: f32,
    pub ram_available_gb: f32,
    pub ram_total_gb: f32,
    pub cpu_usage_pct: f32,
    pub power_plan_name: String,
    pub boosted_pids_count: usize,
    pub protected_pids_count: usize,
    pub throttled_apps_count: usize,
    pub game_mode_enabled: bool,
    pub hags_enabled: bool,
    pub last_boost_summary: String,
    pub optimization_score: u32,
    pub timer_resolution_ms: f32,
    pub timer_boost_active: bool,
    pub direct_flip_enabled: bool,
    pub mouse_accel_disabled: bool,
    pub eco_qos_apps_count: usize,
    pub pro_balance_caught_count: usize,
    pub cpu_topology: CpuTopologySummary,
    pub contained_apps: Vec<String>,
    pub realtime_loop_active: bool,
    pub realtime_ticks: u64,
    pub foreground_boosted_app: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheCleanResult {
    pub files_removed: u64,
    pub freed_mb: f64,
    pub sources_cleaned: Vec<String>,
}
