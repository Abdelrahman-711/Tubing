use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use crate::win32::{clean_display_path, default_downloads_folder};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DlStatus {
    Queued,
    Downloading,
    Converting,
    Paused,
    Completed,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOptions {
    pub height: Option<u32>,
    pub quality_label: String,
    pub audio_only: bool,
    #[serde(default = "default_audio_format")]
    pub audio_format: String,      // "mp3" | "m4a" | "flac" | "wav" | "opus"
    pub audio_kbps: u32,           // 320, 192, 128
    pub subs_mode: String,         // "embed" | "embed_all" | "none"
    #[serde(default)]
    pub sub_langs: Option<String>,
    pub include_thumbnails: bool,
    pub keep_upload_date: bool,
    pub entire_playlist: bool,
}

fn default_audio_format() -> String {
    "mp3".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub video_id: Option<String>,
    #[serde(default)]
    pub playlist_title: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
    pub title: String,
    pub thumbnail: Option<String>,
    pub status: DlStatus,
    pub progress: f64,
    pub speed: u64,
    pub eta: u64,
    pub downloaded: u64,
    pub total: u64,
    pub quality: String,
    pub phase_label: Option<String>,
    pub error: Option<String>,
    pub limit: Option<u64>,
    pub save_folder: String,
    pub final_path: Option<String>,
    pub upload_date: Option<String>,
    pub options: DownloadOptions,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFeed {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub is_playlist: bool,
    pub video_count: usize,
    pub new_count: usize,
    pub duration_label: String,
    pub thumbnail: Option<String>,
    pub last_checked_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedHistoryItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: Option<String>,
    pub playlist_title: Option<String>,
    pub thumbnail: Option<String>,
    pub quality: String,
    pub audio_only: bool,
    pub size_bytes: u64,
    pub final_path: String,
    pub completed_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPreferences {
    pub max_concurrent: usize,        // 1..=5, default 3
    pub playlist_subfolders: bool,    // default true
    pub glass_opacity: f64,           // 0.15 ..= 0.92, default 0.40
    pub default_height: u32,          // 2160, 1440, 1080, 720, 480
    pub default_audio_kbps: u32,      // 320, 192, 128
    pub default_embed_subs: bool,     // true
    pub default_embed_thumbnail: bool,// true
    pub default_keep_date: bool,      // false
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            max_concurrent: 3,
            playlist_subfolders: true,
            glass_opacity: 0.40,
            default_height: 2160,
            default_audio_kbps: 320,
            default_embed_subs: true,
            default_embed_thumbnail: true,
            default_keep_date: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    pub download_folder: String,
    pub theme: String,
    pub auto_clipboard: bool,
    pub global_limit: Option<u64>,
    pub downloads: Vec<DownloadTask>,
    #[serde(default)]
    pub saved_feeds: Vec<SavedFeed>,
    #[serde(default)]
    pub completed_history: Vec<CompletedHistoryItem>,
    #[serde(default)]
    pub preferences: UserPreferences,
    #[serde(default)]
    pub saved_playlists_count: usize,
    #[serde(default)]
    pub completed_history_count: usize,
}

impl Default for PersistedState {
    fn default() -> Self {
        let folder = clean_display_path(&default_downloads_folder());
        Self {
            download_folder: folder,
            theme: "dark".into(),
            auto_clipboard: false,
            global_limit: None,
            downloads: Vec::new(),
            saved_feeds: Vec::new(),
            completed_history: Vec::new(),
            preferences: UserPreferences::default(),
            saved_playlists_count: 0,
            completed_history_count: 0,
        }
    }
}

impl PersistedState {
    pub fn load(state_file: &Path) -> Self {
        if let Ok(bytes) = std::fs::read(state_file) {
            if let Ok(mut st) = serde_json::from_slice::<PersistedState>(&bytes) {
                for d in &mut st.downloads {
                    if matches!(d.status, DlStatus::Downloading | DlStatus::Converting | DlStatus::Queued) {
                        d.status = DlStatus::Paused;
                        d.speed = 0;
                        d.eta = 0;
                        d.phase_label = None;
                    }
                    if d.options.subs_mode == "separate" {
                        d.options.subs_mode = "embed".into();
                    }
                }
                if st.download_folder.trim().is_empty() {
                    st.download_folder = clean_display_path(&default_downloads_folder());
                }
                st.preferences.max_concurrent = st.preferences.max_concurrent.clamp(1, 5);
                st.preferences.glass_opacity = st.preferences.glass_opacity.clamp(0.0, 1.0);
                return st;
            }
        }
        Self::default()
    }

    pub fn save(&self, state_file: &Path) {
        if let Some(parent) = state_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = PathBuf::from(format!("{}.tmp", state_file.to_string_lossy()));
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, state_file);
            }
        }
    }
}
