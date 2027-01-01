use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Semaphore;

use crate::settings::{
    CompletedHistoryItem, DlStatus, DownloadOptions, DownloadTask, PersistedState, SavedFeed,
    UserPreferences,
};
use crate::win32::{
    apply_upload_date_mtime, clean_display_path, clipboard_sequence_number, disk_info,
    hide_directory, net_info, notify_shell_item_updated, read_clipboard_unicode_text,
    to_long_path, touch_file_now, user_info, DiskStats, JobObject, NetStats, UserStats,
    CREATE_NO_WINDOW,
};

const PLAYLIST_INSPECT_CONCURRENCY: usize = 3;
// Sample up to 2 representative videos during playlist analysis so standalone PyInstaller yt-dlp.exe finishes in ~3s instead of spawning 24 processes!
const PLAYLIST_DEEP_INSPECT_CAP: usize = 2;

const STOP_NONE: u8 = 0;
const STOP_PAUSED: u8 = 1;
const STOP_CANCELED: u8 = 2;
const STOP_RESTART_LIMIT: u8 = 3;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct EnginePaths {
    pub program: PathBuf,
    pub prefix_args: Vec<String>,
    pub binaries_dir: PathBuf,
    pub deno_exe: PathBuf,
    pub is_standalone_exe: bool,
}

impl EnginePaths {
    pub fn resolve(app: &AppHandle) -> Self {
        if cfg!(debug_assertions) {
            let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let tubing_root = manifest_dir.parent().unwrap_or(&manifest_dir);
            let venv_py = tubing_root.join(".venv").join("Scripts").join("python.exe");
            let bin_dir = manifest_dir.join("binaries");
            let deno_exe = bin_dir.join("deno.exe");
            return Self {
                program: venv_py,
                prefix_args: vec!["-X".into(), "utf8".into(), "-m".into(), "yt_dlp".into()],
                binaries_dir: bin_dir,
                deno_exe,
                is_standalone_exe: false,
            };
        }

        let mut candidates = Vec::new();
        if let Ok(res) = app.path().resource_dir() {
            candidates.push(res.join("binaries"));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("binaries"));
                candidates.push(dir.to_path_buf());
            }
        }
        for bin_dir in candidates {
            let ytdlp_exe = bin_dir.join("yt-dlp.exe");
            if ytdlp_exe.exists() {
                let deno_exe = bin_dir.join("deno.exe");
                return Self {
                    program: ytdlp_exe,
                    prefix_args: Vec::new(),
                    binaries_dir: bin_dir,
                    deno_exe,
                    is_standalone_exe: true,
                };
            }
        }

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let tubing_root = manifest_dir.parent().unwrap_or(&manifest_dir);
        let venv_py = tubing_root.join(".venv").join("Scripts").join("python.exe");
        let bin_dir = manifest_dir.join("binaries");
        let deno_exe = bin_dir.join("deno.exe");
        Self {
            program: venv_py,
            prefix_args: vec!["-X".into(), "utf8".into(), "-m".into(), "yt_dlp".into()],
            binaries_dir: bin_dir,
            deno_exe,
            is_standalone_exe: false,
        }
    }

    pub fn base_command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.current_dir(std::env::temp_dir());
        cmd.env("PYTHONUTF8", "1");
        cmd.env("PYTHONIOENCODING", "utf-8");
        for a in &self.prefix_args {
            cmd.arg(a);
        }
        cmd.arg("--ignore-config")
            .arg("--no-color")
            .arg("--socket-timeout")
            .arg("15")
            .arg("--encoding")
            .arg("utf-8");
        if self.binaries_dir.join("ffmpeg.exe").exists() {
            cmd.arg("--ffmpeg-location")
                .arg(clean_display_path(&self.binaries_dir));
        }
        if self.deno_exe.exists() {
            cmd.arg("--no-js-runtimes")
                .arg("--js-runtimes")
                .arg(format!("deno:{}", clean_display_path(&self.deno_exe)));
        }
        cmd
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineDiagnostics {
    pub ytdlp_mode: String,
    pub ytdlp_path: String,
    pub ytdlp_version: String,
    pub ffmpeg_version: String,
    pub deno_version: String,
}

pub async fn query_engine_diagnostics(paths: &EnginePaths) -> EngineDiagnostics {
    let mut ycmd = Command::new(&paths.program);
    ycmd.creation_flags(CREATE_NO_WINDOW);
    for a in &paths.prefix_args {
        ycmd.arg(a);
    }
    ycmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let yver = ycmd
        .output()
        .await
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unavailable".into());

    let ff = paths.binaries_dir.join("ffmpeg.exe");
    let ffver = if ff.exists() {
        let mut c = Command::new(&ff);
        c.creation_flags(CREATE_NO_WINDOW).arg("-version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        c.output()
            .await
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().to_string()))
            .unwrap_or_else(|| "Installed".into())
    } else {
        "Not found".into()
    };

    let dver = if paths.deno_exe.exists() {
        let mut c = Command::new(&paths.deno_exe);
        c.creation_flags(CREATE_NO_WINDOW).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        c.output()
            .await
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().to_string()))
            .unwrap_or_else(|| "Installed".into())
    } else {
        "Not found".into()
    };

    EngineDiagnostics {
        ytdlp_mode: if paths.is_standalone_exe {
            "Bundled yt-dlp.exe".into()
        } else {
            "Python .venv (python -m yt_dlp)".into()
        },
        ytdlp_path: clean_display_path(&paths.program),
        ytdlp_version: yver,
        ffmpeg_version: ffver,
        deno_version: dver,
    }
}

/* ---------- Analysis & Search types ---------- */
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoFormatOption {
    pub height: u32,
    pub fps: u32,
    pub label: String,
    pub short_quality: String,
    pub est_bytes: u64,
    pub single_est_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntryItem {
    pub index: usize,
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration_sec: u64,
    pub duration_label: String,
    pub thumbnail: Option<String>,
    pub max_height: Option<u32>,
    pub upload_date: Option<String>,
    pub height_bytes: HashMap<u32, u64>,
    pub audio_bytes: u64,
    pub en_sub_langs: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    pub url: String,
    pub single_url: String,
    pub id: String,
    pub single_id: String,
    pub is_playlist: bool,
    pub has_single_video: bool,
    pub title: String,
    pub single_title: String,
    pub channel: String,
    pub count: usize,
    pub duration_sec: u64,
    pub single_duration_sec: u64,
    pub duration_label: String,
    pub single_duration_label: String,
    pub thumbnail: Option<String>,
    pub single_thumbnail: Option<String>,
    pub video_options: Vec<VideoFormatOption>,
    pub audio_est_bytes: u64,
    pub single_audio_est_bytes: u64,
    pub has_en_subs: bool,
    pub has_any_subs: bool,
    pub en_sub_langs: Option<String>,
    pub all_sub_langs: Option<String>,
    pub upload_date: Option<String>,
    pub entries: Vec<PlaylistEntryItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeProgressEvent {
    pub current: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration_label: String,
    pub thumbnail: Option<String>,
}

pub async fn search_youtube(paths: &EnginePaths, query: &str) -> Result<Vec<SearchResultItem>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let mut cmd = paths.base_command();
    cmd.arg("-J")
        .arg("--flat-playlist")
        .arg("--no-warnings")
        .arg("--")
        .arg(format!("ytsearch10:{q}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let out = cmd.output().await.map_err(|e| format!("Failed to run search: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(clean_ytdlp_error(&stderr));
    }
    let root: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Failed to parse search results: {e}"))?;
    let mut items = Vec::new();
    if let Some(arr) = root.get("entries").and_then(|e| e.as_array()) {
        for e in arr {
            let Some(url) = entry_to_url(e) else { continue };
            let id = str_field(e, &["id"]).unwrap_or_default();
            let title = str_field(e, &["title"]).unwrap_or_else(|| "Untitled".into());
            let channel = str_field(e, &["channel", "uploader"]).unwrap_or_else(|| "YouTube".into());
            let dur = e.get("duration").and_then(val_u64).unwrap_or(0);
            items.push(SearchResultItem {
                id,
                url,
                title,
                channel,
                duration_label: if dur > 0 { fmt_duration_human(dur) } else { "LIVE / —".into() },
                thumbnail: pick_thumbnail(e),
            });
        }
    }
    Ok(items)
}

/// Fast flat inspection used by Playlists & Channels subscription cards & Batch Download URL lists.
pub async fn quick_flat_inspect(paths: &EnginePaths, raw_url: &str) -> Result<Value, String> {
    let url = raw_url.trim();
    let mut cmd = paths.base_command();
    cmd.arg("-J")
        .arg("--flat-playlist")
        .arg("--playlist-end")
        .arg("100")
        .arg("--no-warnings")
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = cmd.output().await.map_err(|e| format!("Failed to run yt-dlp: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(clean_ytdlp_error(&stderr));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid metadata JSON: {e}"))
}

pub async fn analyze_url(
    app: &AppHandle,
    core: &Arc<AppCore>,
    raw_url: &str,
) -> Result<AnalysisResult, String> {
    let paths = &core.paths;
    let url = raw_url.trim();
    if url.is_empty() {
        return Err("Please enter a video or playlist URL.".into());
    }
    if !paths.program.exists() {
        return Err(format!(
            "yt-dlp engine not found at {}. Run scripts\\setup-dev.ps1 first.",
            clean_display_path(&paths.program)
        ));
    }

    // Cancel any previous in-flight analysis job
    core.cancel_active_analyze();
    let analyze_token = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    core.analyze_token.store(analyze_token, Ordering::SeqCst);

    // Detect YouTube infinite Radio/Mix links (`watch?v=ABC&list=RD...` or `start_radio=1`)
    // and analyze them as single videos so yt-dlp doesn't paginate an infinite radio mix!
    let list_param = extract_query_param(url, "list").unwrap_or_default();
    let has_v_param = extract_query_param(url, "v").is_some();
    let is_radio_mix = has_v_param
        && (list_param.starts_with("RD")
            || list_param.starts_with("UL")
            || url.contains("start_radio=1"));

    let mut cmd = paths.base_command();
    cmd.arg("-J")
        .arg("--flat-playlist")
        .arg("--playlist-end")
        .arg("60")
        .arg("--no-warnings");
    if is_radio_mix {
        cmd.arg("--no-playlist");
    }
    cmd.arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let out = run_command_with_job_and_timeout(core, analyze_token, cmd, 35).await?;
    if core.analyze_token.load(Ordering::SeqCst) != analyze_token {
        return Err("Analysis canceled.".into());
    }
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(clean_ytdlp_error(&stderr));
    }

    let root: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Could not parse yt-dlp metadata: {e}"))?;

    let is_playlist_obj = root.get("_type").and_then(|t| t.as_str()) == Some("playlist")
        || root.get("entries").and_then(|e| e.as_array()).is_some();

    if !is_playlist_obj {
        return build_single_video_analysis(url, &root);
    }

    let entries_raw = root
        .get("entries")
        .and_then(|e| e.as_array())
        .cloned()
        .unwrap_or_default();

    let valid_raw: Vec<Value> = entries_raw
        .into_iter()
        .filter(|e| {
            if e.is_null() {
                return false;
            }
            let t = e.get("title").and_then(|x| x.as_str()).unwrap_or("");
            t != "[Deleted video]" && t != "[Private video]"
        })
        .collect();

    if valid_raw.is_empty() {
        return Err("This playlist is empty or contains no accessible videos.".into());
    }

    let count = valid_raw.len();
    let pl_title = str_field(&root, &["title"]).unwrap_or_else(|| "Playlist".into());
    let pl_channel = str_field(&root, &["channel", "uploader", "uploader_id"])
        .or_else(|| str_field(&valid_raw[0], &["channel", "uploader"]))
        .unwrap_or_else(|| "Unknown channel".into());
    let pl_id = str_field(&root, &["id"]).unwrap_or_default();
    let pl_thumb = pick_thumbnail(&root).or_else(|| pick_thumbnail(&valid_raw[0]));

    let url_v_param = extract_query_param(url, "v");
    let primary_idx = url_v_param
        .as_deref()
        .and_then(|vid| {
            valid_raw
                .iter()
                .position(|e| e.get("id").and_then(|x| x.as_str()) == Some(vid))
        })
        .unwrap_or(0);

    let mut inspect_indices: Vec<usize> = (0..count.min(PLAYLIST_DEEP_INSPECT_CAP)).collect();
    if !inspect_indices.contains(&primary_idx) {
        if let Some(last) = inspect_indices.last_mut() {
            *last = primary_idx;
        }
    }

    let inspect_total = inspect_indices.len();
    let _ = app.emit(
        "tubing://analyze-progress",
        &AnalyzeProgressEvent {
            current: 0,
            total: inspect_total,
        },
    );

    let sem = Arc::new(Semaphore::new(PLAYLIST_INSPECT_CONCURRENCY));
    let done_counter = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(inspect_total);

    for &idx in &inspect_indices {
        let entry_val = valid_raw[idx].clone();
        let entry_url = entry_to_url(&entry_val).unwrap_or_else(|| url.to_string());
        let core_c = Arc::clone(core);
        let sem_c = Arc::clone(&sem);
        let cnt_c = Arc::clone(&done_counter);
        let app_c = app.clone();

        handles.push(tokio::spawn(async move {
            let _permit = sem_c.acquire_owned().await.ok();
            let res = fetch_single_video_json(&core_c, analyze_token, &entry_url).await;
            let cur = cnt_c.fetch_add(1, Ordering::SeqCst) as usize + 1;
            let _ = app_c.emit(
                "tubing://analyze-progress",
                &AnalyzeProgressEvent {
                    current: cur,
                    total: inspect_total,
                },
            );
            (idx, entry_url, res)
        }));
    }

    let mut inspected_map: HashMap<usize, (String, ParsedSingleMeta)> = HashMap::new();
    let mut first_err: Option<String> = None;
    for h in handles {
        if let Ok((idx, eurl, res)) = h.await {
            match res {
                Ok(vjson) => {
                    let parsed = parse_single_meta(&eurl, &vjson);
                    inspected_map.insert(idx, (eurl, parsed));
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }
    }

    if inspected_map.is_empty() {
        return Err(first_err.unwrap_or_else(|| "Could not fetch formats for any video in this playlist.".into()));
    }

    let mut height_fps: BTreeMap<u32, u32> = BTreeMap::new();
    let mut height_bps_acc: HashMap<u32, (u64, u64)> = HashMap::new();
    let mut any_en_subs = false;
    let mut any_subs = false;
    let mut combined_en_langs: Option<String> = None;
    let mut combined_all_langs: Option<String> = None;

    for (_, meta) in inspected_map.values() {
        if meta.has_en_subs {
            any_en_subs = true;
            if combined_en_langs.is_none() {
                combined_en_langs = meta.en_sub_langs.clone();
            }
        }
        if meta.has_any_subs {
            any_subs = true;
            if combined_all_langs.is_none() {
                combined_all_langs = meta.all_sub_langs.clone();
            }
        }
        for opt in &meta.options {
            let entry = height_fps.entry(opt.height).or_insert(opt.fps);
            *entry = (*entry).max(opt.fps);
            if meta.duration_sec > 0 && opt.single_est_bytes > 0 {
                let acc = height_bps_acc.entry(opt.height).or_insert((0, 0));
                acc.0 = acc.0.saturating_add(opt.single_est_bytes);
                acc.1 = acc.1.saturating_add(meta.duration_sec);
            }
        }
    }

    let avg_inspected_dur: u64 = {
        let sum: u64 = inspected_map.values().map(|(_, m)| m.duration_sec).sum();
        (sum / inspected_map.len().max(1) as u64).max(180)
    };

    let mut playlist_entries: Vec<PlaylistEntryItem> = Vec::with_capacity(count);
    let mut total_dur_sec: u64 = 0;

    for (i, raw_e) in valid_raw.iter().enumerate() {
        if let Some((eurl, meta)) = inspected_map.get(&i) {
            let mut h_bytes = HashMap::new();
            for o in &meta.options {
                h_bytes.insert(o.height, o.single_est_bytes);
            }
            let max_h = meta.options.first().map(|o| o.height).filter(|&h| h > 0);
            total_dur_sec = total_dur_sec.saturating_add(meta.duration_sec);
            playlist_entries.push(PlaylistEntryItem {
                index: i + 1,
                id: if meta.id.is_empty() {
                    str_field(raw_e, &["id"]).unwrap_or_else(|| format!("item-{}", i + 1))
                } else {
                    meta.id.clone()
                },
                url: eurl.clone(),
                title: meta.title.clone(),
                channel: if meta.channel == "Unknown" { pl_channel.clone() } else { meta.channel.clone() },
                duration_sec: meta.duration_sec,
                duration_label: fmt_duration_human(meta.duration_sec),
                thumbnail: meta.thumbnail.clone().or_else(|| pick_thumbnail(raw_e)),
                max_height: max_h,
                upload_date: meta.upload_date.clone(),
                height_bytes: h_bytes,
                audio_bytes: meta.audio_est_bytes,
                en_sub_langs: meta.en_sub_langs.clone(),
            });
        } else {
            let eurl = entry_to_url(raw_e).unwrap_or_else(|| url.to_string());
            let dur = raw_e.get("duration").and_then(val_u64).unwrap_or(avg_inspected_dur);
            total_dur_sec = total_dur_sec.saturating_add(dur);
            let mut h_bytes = HashMap::new();
            for &h in height_fps.keys() {
                let est = if let Some(&(sb, sd)) = height_bps_acc.get(&h) {
                    if sd > 0 { (sb as u128 * dur as u128 / sd as u128) as u64 } else { 0 }
                } else {
                    approx_bitrate_for_height(h) * dur / 8
                };
                h_bytes.insert(h, est);
            }
            playlist_entries.push(PlaylistEntryItem {
                index: i + 1,
                id: str_field(raw_e, &["id"]).unwrap_or_else(|| format!("item-{}", i + 1)),
                url: eurl,
                title: str_field(raw_e, &["title"]).unwrap_or_else(|| format!("Video {}", i + 1)),
                channel: str_field(raw_e, &["channel", "uploader"]).unwrap_or_else(|| pl_channel.clone()),
                duration_sec: dur,
                duration_label: fmt_duration_human(dur),
                thumbnail: pick_thumbnail(raw_e),
                max_height: height_fps.keys().next_back().copied().filter(|&h| h > 0),
                upload_date: str_field(raw_e, &["upload_date"]),
                height_bytes: h_bytes,
                audio_bytes: dur * (320_000 / 8),
                en_sub_langs: combined_en_langs.clone(),
            });
        }
    }

    let primary_entry = &playlist_entries[primary_idx.min(playlist_entries.len() - 1)];

    let video_options: Vec<VideoFormatOption> = height_fps
        .into_iter()
        .rev()
        .map(|(height, fps)| {
            let playlist_sum: u64 = playlist_entries
                .iter()
                .map(|pe| best_bytes_at_or_below(&pe.height_bytes, height))
                .sum();
            let single_est = best_bytes_at_or_below(&primary_entry.height_bytes, height);
            let (label, short_quality) = format_height_labels(height, fps);
            VideoFormatOption {
                height,
                fps,
                label,
                short_quality,
                est_bytes: playlist_sum,
                single_est_bytes: single_est,
            }
        })
        .collect();

    let total_audio_est: u64 = playlist_entries.iter().map(|e| e.audio_bytes).sum();

    Ok(AnalysisResult {
        url: url.to_string(),
        single_url: primary_entry.url.clone(),
        id: if pl_id.is_empty() { primary_entry.id.clone() } else { pl_id },
        single_id: primary_entry.id.clone(),
        is_playlist: true,
        has_single_video: url_v_param.is_some(),
        title: pl_title,
        single_title: primary_entry.title.clone(),
        channel: pl_channel,
        count: playlist_entries.len(),
        duration_sec: total_dur_sec,
        single_duration_sec: primary_entry.duration_sec,
        duration_label: fmt_duration_human(total_dur_sec),
        single_duration_label: primary_entry.duration_label.clone(),
        thumbnail: pl_thumb.or_else(|| primary_entry.thumbnail.clone()),
        single_thumbnail: primary_entry.thumbnail.clone(),
        video_options,
        audio_est_bytes: total_audio_est,
        single_audio_est_bytes: primary_entry.audio_bytes,
        has_en_subs: any_en_subs,
        has_any_subs: any_subs,
        en_sub_langs: combined_en_langs,
        all_sub_langs: combined_all_langs,
        upload_date: primary_entry.upload_date.clone(),
        entries: playlist_entries,
    })
}

fn best_bytes_at_or_below(map: &HashMap<u32, u64>, target_h: u32) -> u64 {
    if target_h == 0 {
        return map.values().copied().max().unwrap_or(0);
    }
    if let Some(&exact) = map.get(&target_h) {
        return exact;
    }
    map.iter()
        .filter(|&(&h, _)| h <= target_h)
        .max_by_key(|&(&h, _)| h)
        .map(|(_, &b)| b)
        .or_else(|| map.values().copied().min())
        .unwrap_or(0)
}

async fn fetch_single_video_json(
    core: &Arc<AppCore>,
    token: u64,
    video_url: &str,
) -> Result<Value, String> {
    if core.analyze_token.load(Ordering::SeqCst) != token {
        return Err("Analysis canceled.".into());
    }
    let mut cmd = core.paths.base_command();
    cmd.arg("-J")
        .arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--")
        .arg(video_url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let out = run_command_with_job_and_timeout(core, token, cmd, 30).await?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(clean_ytdlp_error(&stderr));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid video metadata JSON: {e}"))
}

async fn run_command_with_job_and_timeout(
    core: &Arc<AppCore>,
    token: u64,
    mut cmd: Command,
    timeout_secs: u64,
) -> Result<std::process::Output, String> {
    let job = Arc::new(JobObject::new()?);
    {
        core.analyze_jobs.lock().unwrap().push(Arc::clone(&job));
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;
    if let Some(pid) = child.id() {
        let _ = job.assign_pid(pid);
    }
    let res = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs),
        child.wait_with_output(),
    )
    .await;
    job.kill();
    core.analyze_jobs
        .lock()
        .unwrap()
        .retain(|j| !Arc::ptr_eq(j, &job));

    if core.analyze_token.load(Ordering::SeqCst) != token {
        return Err("Analysis canceled.".into());
    }
    match res {
        Ok(Ok(out)) => Ok(out),
        Ok(Err(e)) => Err(format!("yt-dlp execution error: {e}")),
        Err(_) => Err("Link analysis timed out. Please check the URL or your connection and try again.".into()),
    }
}

struct ParsedSingleMeta {
    id: String,
    webpage_url: String,
    title: String,
    channel: String,
    duration_sec: u64,
    thumbnail: Option<String>,
    upload_date: Option<String>,
    has_en_subs: bool,
    has_any_subs: bool,
    en_sub_langs: Option<String>,
    all_sub_langs: Option<String>,
    options: Vec<VideoFormatOption>,
    audio_est_bytes: u64,
}

fn parse_single_meta(fallback_url: &str, v: &Value) -> ParsedSingleMeta {
    let id = str_field(v, &["id"]).unwrap_or_default();
    let webpage_url = str_field(v, &["webpage_url"]).unwrap_or_else(|| fallback_url.to_string());
    let title = str_field(v, &["title", "fulltitle"]).unwrap_or_else(|| "Untitled Video".into());
    let channel = str_field(v, &["channel", "uploader", "creator", "extractor_key"])
        .unwrap_or_else(|| "Unknown".into());
    let duration_sec = v.get("duration").and_then(val_u64).unwrap_or(0);
    let thumbnail = pick_thumbnail(v);
    let upload_date = str_field(v, &["upload_date"]);
    let (has_en_subs, has_any_subs, en_sub_langs, all_sub_langs) = inspect_subtitles(v);
    let (options, audio_est_bytes) = extract_available_formats(v, duration_sec);

    ParsedSingleMeta {
        id,
        webpage_url,
        title,
        channel,
        duration_sec,
        thumbnail,
        upload_date,
        has_en_subs,
        has_any_subs,
        en_sub_langs,
        all_sub_langs,
        options,
        audio_est_bytes,
    }
}

fn build_single_video_analysis(url: &str, v: &Value) -> Result<AnalysisResult, String> {
    let m = parse_single_meta(url, v);
    let dur_label = fmt_duration_human(m.duration_sec);
    let mut h_bytes = HashMap::new();
    for o in &m.options {
        h_bytes.insert(o.height, o.single_est_bytes);
    }
    let entry = PlaylistEntryItem {
        index: 1,
        id: m.id.clone(),
        url: m.webpage_url.clone(),
        title: m.title.clone(),
        channel: m.channel.clone(),
        duration_sec: m.duration_sec,
        duration_label: dur_label.clone(),
        thumbnail: m.thumbnail.clone(),
        max_height: m.options.first().map(|o| o.height).filter(|&h| h > 0),
        upload_date: m.upload_date.clone(),
        height_bytes: h_bytes,
        audio_bytes: m.audio_est_bytes,
        en_sub_langs: m.en_sub_langs.clone(),
    };

    Ok(AnalysisResult {
        url: url.to_string(),
        single_url: m.webpage_url,
        id: m.id.clone(),
        single_id: m.id,
        is_playlist: false,
        has_single_video: true,
        title: m.title.clone(),
        single_title: m.title,
        channel: m.channel,
        count: 1,
        duration_sec: m.duration_sec,
        single_duration_sec: m.duration_sec,
        duration_label: dur_label.clone(),
        single_duration_label: dur_label,
        thumbnail: m.thumbnail.clone(),
        single_thumbnail: m.thumbnail,
        video_options: m.options,
        audio_est_bytes: m.audio_est_bytes,
        single_audio_est_bytes: m.audio_est_bytes,
        has_en_subs: m.has_en_subs,
        has_any_subs: m.has_any_subs,
        en_sub_langs: m.en_sub_langs,
        all_sub_langs: m.all_sub_langs,
        upload_date: m.upload_date,
        entries: vec![entry],
    })
}

struct HeightBucket {
    fps: u32,
    best_video_bytes: u64,
    has_muxed_audio: bool,
}

fn format_height_labels(height: u32, fps: u32) -> (String, String) {
    if height == 0 {
        return ("MP4 • Best Available".into(), "Best".into());
    }
    let tier = match height {
        4320 => "8K UHD (4320p)".to_string(),
        2160 => "4K UHD (2160p)".to_string(),
        1440 => "QHD (1440p)".to_string(),
        1080 => "Full HD (1080p)".to_string(),
        720 => "HD (720p)".to_string(),
        480 => "SD (480p)".to_string(),
        360 => "Low (360p)".to_string(),
        h => format!("{h}p"),
    };
    let label = if fps > 0 {
        format!("MP4 • {tier} • {fps}fps")
    } else {
        format!("MP4 • {tier}")
    };
    let short_quality = if fps >= 48 {
        format!("{height}p{fps}")
    } else {
        format!("{height}p")
    };
    (label, short_quality)
}

fn extract_available_formats(v: &Value, duration_sec: u64) -> (Vec<VideoFormatOption>, u64) {
    let formats = v.get("formats").and_then(|f| f.as_array());
    let mut best_audio_bytes: u64 = 0;
    let mut buckets: BTreeMap<u32, HeightBucket> = BTreeMap::new();
    let mut saw_any_video = false;

    if let Some(arr) = formats {
        for f in arr {
            let vcodec = f.get("vcodec").and_then(|x| x.as_str()).unwrap_or("none");
            let acodec = f.get("acodec").and_then(|x| x.as_str()).unwrap_or("none");
            let has_v = vcodec != "none" && !vcodec.is_empty();
            let has_a = acodec != "none" && !acodec.is_empty();

            let est = format_size_bytes(f, duration_sec);

            if !has_v && has_a {
                best_audio_bytes = best_audio_bytes.max(est);
                continue;
            }
            if !has_v {
                continue;
            }
            saw_any_video = true;
            let height = f.get("height").and_then(val_u64).unwrap_or(0) as u32;
            if height == 0 {
                continue;
            }
            let fps = f
                .get("fps")
                .and_then(|x| x.as_f64())
                .map(|x| x.round() as u32)
                .unwrap_or(0);

            let entry = buckets.entry(height).or_insert(HeightBucket {
                fps,
                best_video_bytes: est,
                has_muxed_audio: has_a,
            });
            if fps > entry.fps {
                entry.fps = fps;
            }
            if est > entry.best_video_bytes {
                entry.best_video_bytes = est;
                entry.has_muxed_audio = has_a;
            }
        }
    }

    let mp3_320_est = if duration_sec > 0 {
        duration_sec * (320_000 / 8)
    } else {
        best_audio_bytes.max(5_000_000)
    };
    if best_audio_bytes == 0 && duration_sec > 0 {
        best_audio_bytes = duration_sec * (160_000 / 8);
    }

    let mut options: Vec<VideoFormatOption> = buckets
        .into_iter()
        .rev()
        .map(|(height, b)| {
            let total_est = if b.best_video_bytes > 0 {
                if b.has_muxed_audio {
                    b.best_video_bytes
                } else {
                    b.best_video_bytes + best_audio_bytes
                }
            } else if duration_sec > 0 {
                approx_bitrate_for_height(height) * duration_sec / 8
            } else {
                0
            };
            let (label, short_quality) = format_height_labels(height, b.fps);
            VideoFormatOption {
                height,
                fps: b.fps,
                label,
                short_quality,
                est_bytes: total_est,
                single_est_bytes: total_est,
            }
        })
        .collect();

    if options.is_empty() && (saw_any_video || formats.is_none()) {
        let fallback_bytes = v
            .get("filesize")
            .and_then(val_u64)
            .or_else(|| v.get("filesize_approx").and_then(val_u64))
            .unwrap_or(duration_sec * 350_000);
        options.push(VideoFormatOption {
            height: 0,
            fps: 0,
            label: "MP4 • Best Available".into(),
            short_quality: "Best".into(),
            est_bytes: fallback_bytes,
            single_est_bytes: fallback_bytes,
        });
    }

    (options, mp3_320_est)
}

fn format_size_bytes(f: &Value, duration_sec: u64) -> u64 {
    if let Some(fs) = f.get("filesize").and_then(val_u64) {
        if fs > 0 {
            return fs;
        }
    }
    if let Some(fsa) = f.get("filesize_approx").and_then(val_u64) {
        if fsa > 0 {
            return fsa;
        }
    }
    if duration_sec > 0 {
        let kbps = f
            .get("tbr")
            .and_then(|x| x.as_f64())
            .or_else(|| f.get("vbr").and_then(|x| x.as_f64()))
            .or_else(|| f.get("abr").and_then(|x| x.as_f64()))
            .unwrap_or(0.0);
        if kbps > 0.0 {
            return ((kbps * 1000.0 / 8.0) * duration_sec as f64) as u64;
        }
    }
    0
}

fn approx_bitrate_for_height(h: u32) -> u64 {
    match h {
        h if h >= 2160 => 18_000_000,
        h if h >= 1440 => 9_000_000,
        h if h >= 1080 => 4_500_000,
        h if h >= 720 => 2_200_000,
        h if h >= 480 => 1_100_000,
        _ => 600_000,
    }
}

fn is_machine_translated_track(track_val: &Value) -> bool {
    if let Some(arr) = track_val.as_array() {
        if !arr.is_empty() {
            return arr.iter().any(|item| {
                item.get("url")
                    .and_then(|u| u.as_str())
                    .map(|u| u.contains("tlang="))
                    .unwrap_or(false)
            });
        }
    }
    false
}

fn inspect_subtitles(v: &Value) -> (bool, bool, Option<String>, Option<String>) {
    let manual_keys: Vec<String> = v
        .get("subtitles")
        .and_then(|o| o.as_object())
        .map(|m| m.keys().filter(|k| *k != "live_chat").cloned().collect())
        .unwrap_or_default();

    // Ignore YouTube's ~150 `tlang=` machine-translated auto-caption entries, which are not
    // genuine subtitles for the video and frequently trigger HTTP 429 rate-limit errors.
    let auto_keys: Vec<String> = v
        .get("automatic_captions")
        .and_then(|o| o.as_object())
        .map(|m| {
            m.iter()
                .filter(|(k, val)| *k != "live_chat" && !is_machine_translated_track(val))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();

    let has_any = !manual_keys.is_empty() || !auto_keys.is_empty();
    let mut all_real: Vec<String> = manual_keys.clone();
    for k in &auto_keys {
        if !all_real.iter().any(|m| m.eq_ignore_ascii_case(k)) {
            all_real.push(k.clone());
        }
    }
    let all_langs = if all_real.is_empty() {
        None
    } else {
        Some(all_real.join(","))
    };

    let is_en = |k: &str| k == "en" || k.starts_with("en-") || k.starts_with("en_");
    let preferred_manual = ["en", "en-orig", "en-US", "en-GB", "en-CA", "en-AU"];
    let preferred_auto = ["en-orig", "en", "en-US", "en-GB", "en-CA", "en-AU"];

    for p in preferred_manual {
        if let Some(exact) = manual_keys.iter().find(|k| k.eq_ignore_ascii_case(p)) {
            return (true, has_any, Some(exact.clone()), all_langs);
        }
    }
    if let Some(custom_en) = manual_keys.iter().find(|k| is_en(k)) {
        return (true, has_any, Some(custom_en.clone()), all_langs);
    }
    for p in preferred_auto {
        if let Some(exact) = auto_keys.iter().find(|k| k.eq_ignore_ascii_case(p)) {
            return (true, has_any, Some(exact.clone()), all_langs);
        }
    }
    if let Some(auto_en) = auto_keys.iter().find(|k| is_en(k)) {
        return (true, has_any, Some(auto_en.clone()), all_langs);
    }

    (false, has_any, None, all_langs)
}

pub fn pick_thumbnail(v: &Value) -> Option<String> {
    if let Some(arr) = v.get("thumbnails").and_then(|t| t.as_array()) {
        let mut best: Option<(i64, &str)> = None;
        for item in arr {
            if let Some(u) = item.get("url").and_then(|x| x.as_str()) {
                if !u.starts_with("http") {
                    continue;
                }
                let w = item.get("width").and_then(|x| x.as_i64()).unwrap_or(0);
                let score = if (320..=1280).contains(&w) { 10_000 + w } else { w };
                if best.map(|(bs, _)| score >= bs).unwrap_or(true) {
                    best = Some((score, u));
                }
            }
        }
        if let Some((_, u)) = best {
            return Some(u.to_string());
        }
    }
    str_field(v, &["thumbnail"]).filter(|u| u.starts_with("http"))
}

pub fn entry_to_url(e: &Value) -> Option<String> {
    if let Some(u) = str_field(e, &["webpage_url", "url"]) {
        if u.starts_with("http://") || u.starts_with("https://") {
            return Some(u);
        }
    }
    if let Some(id) = str_field(e, &["id"]) {
        return Some(format!("https://www.youtube.com/watch?v={id}"));
    }
    None
}

fn extract_query_param(url: &str, param: &str) -> Option<String> {
    let q = url.split_once('?')?.1.split('#').next()?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == param && !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

pub fn str_field(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(|x| x.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() && trimmed != "NA" {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn val_u64(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().filter(|&f| f >= 0.0).map(|f| f as u64))
}

pub fn fmt_duration_human(sec: u64) -> String {
    if sec == 0 {
        return "0m".into();
    }
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

fn clean_ytdlp_error(stderr: &str) -> String {
    for line in stderr.lines().rev() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("ERROR:") {
            return rest.trim().to_string();
        }
    }
    let last = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("yt-dlp failed to process this link.");
    last.to_string()
}

/* ---------- Live App State & Queue Manager ---------- */
pub struct ActiveJob {
    pub job: Arc<JobObject>,
    pub stop_reason: Arc<AtomicU8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsEvent {
    pub global_speed: u64,
    pub history: Vec<u64>,
    pub disk: DiskStats,
    pub net: NetStats,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub folder: String,
    pub theme: String,
    pub auto_clipboard: bool,
    pub global_limit: Option<u64>,
    pub downloads: Vec<DownloadTask>,
    pub saved_feeds: Vec<SavedFeed>,
    pub completed_history: Vec<CompletedHistoryItem>,
    pub preferences: UserPreferences,
    pub disk: DiskStats,
    pub net: NetStats,
    pub user: UserStats,
    pub history: Vec<u64>,
    pub badges: BadgesPayload,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BadgesPayload {
    pub playlists: usize,
    pub completed: usize,
}

pub struct AppCore {
    pub state_file: PathBuf,
    pub paths: EnginePaths,
    pub persisted: Mutex<PersistedState>,
    pub active: Mutex<HashMap<String, ActiveJob>>,
    pub analyze_jobs: Mutex<Vec<Arc<JobObject>>>,
    pub analyze_token: AtomicU64,
    pub clip_seq: AtomicU64,
    pub history: Mutex<Vec<u64>>,
    pub cached_disk: Mutex<DiskStats>,
    pub cached_net: Mutex<NetStats>,
    pub user: UserStats,
    pub folder_dialog_open: AtomicBool,
}

impl AppCore {
    pub fn new(app: &AppHandle) -> Arc<Self> {
        let app_data = app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from(std::env::temp_dir()).join("Tubing"));
        let state_file = app_data.join("state.json");
        let persisted = PersistedState::load(&state_file);
        let disk = disk_info(Path::new(&persisted.download_folder));
        let net = net_info();
        let user = user_info();
        let paths = EnginePaths::resolve(app);

        Arc::new(Self {
            state_file,
            paths,
            persisted: Mutex::new(persisted),
            active: Mutex::new(HashMap::new()),
            analyze_jobs: Mutex::new(Vec::new()),
            analyze_token: AtomicU64::new(0),
            clip_seq: AtomicU64::new(clipboard_sequence_number() as u64),
            history: Mutex::new(vec![0; 40]),
            cached_disk: Mutex::new(disk),
            cached_net: Mutex::new(net),
            user,
            folder_dialog_open: AtomicBool::new(false),
        })
    }

    pub fn cancel_active_analyze(&self) {
        self.analyze_token.fetch_add(1, Ordering::SeqCst);
        let mut jobs = self.analyze_jobs.lock().unwrap();
        for j in jobs.drain(..) {
            j.kill();
        }
    }

    pub fn prime_clipboard_seq(&self) {
        self.clip_seq
            .store(clipboard_sequence_number() as u64, Ordering::SeqCst);
    }

    pub fn save_persisted(&self) {
        let st = self.persisted.lock().unwrap().clone();
        st.save(&self.state_file);
    }

    pub fn compute_badges(st: &PersistedState) -> BadgesPayload {
        let completed_active = st.downloads.iter().filter(|d| d.status == DlStatus::Completed).count();
        BadgesPayload {
            playlists: st.saved_feeds.len(),
            completed: st.completed_history.len().max(completed_active),
        }
    }

    pub fn emit_downloads(&self, app: &AppHandle) {
        let (downloads, history, feeds, badges) = {
            let st = self.persisted.lock().unwrap();
            (
                st.downloads.clone(),
                st.completed_history.clone(),
                st.saved_feeds.clone(),
                Self::compute_badges(&st),
            )
        };
        let _ = app.emit("tubing://downloads", &downloads);
        let _ = app.emit("tubing://history", &history);
        let _ = app.emit("tubing://feeds", &feeds);
        let _ = app.emit("tubing://badges", &badges);
    }

    pub fn bootstrap(&self) -> BootstrapPayload {
        let st = self.persisted.lock().unwrap();
        let badges = Self::compute_badges(&st);
        BootstrapPayload {
            folder: st.download_folder.clone(),
            theme: st.theme.clone(),
            auto_clipboard: st.auto_clipboard,
            global_limit: st.global_limit,
            downloads: st.downloads.clone(),
            saved_feeds: st.saved_feeds.clone(),
            completed_history: st.completed_history.clone(),
            preferences: st.preferences.clone(),
            disk: self.cached_disk.lock().unwrap().clone(),
            net: self.cached_net.lock().unwrap().clone(),
            user: self.user.clone(),
            history: self.history.lock().unwrap().clone(),
            badges,
        }
    }

    pub fn enqueue_batch(
        self: &Arc<Self>,
        app: &AppHandle,
        reqs: Vec<StartDownloadRequest>,
        start_now: bool,
        _is_playlist_batch: bool,
    ) -> usize {
        if reqs.is_empty() {
            return 0;
        }
        let now_ms = now_epoch_ms();
        let mut should_schedule = start_now;

        let count = {
            let mut st = self.persisted.lock().unwrap();
            let save_folder = st.download_folder.clone();
            let use_pl_subfolders = st.preferences.playlist_subfolders;
            let any_active = st
                .downloads
                .iter()
                .any(|d| matches!(d.status, DlStatus::Downloading | DlStatus::Converting | DlStatus::Queued));

            let initial_status = if start_now || any_active {
                should_schedule = true;
                DlStatus::Queued
            } else {
                DlStatus::Paused
            };

            let mut new_tasks = Vec::with_capacity(reqs.len());
            for req in reqs {
                let seq = NEXT_ID.fetch_add(1, Ordering::SeqCst);
                let id = format!("dl-{now_ms}-{seq}");
                let afmt = if req.options.audio_format.is_empty() {
                    "mp3".to_string()
                } else {
                    req.options.audio_format.to_uppercase()
                };
                let quality = if req.options.audio_only {
                    if matches!(afmt.as_str(), "FLAC" | "WAV") {
                        format!("{afmt} (Lossless)")
                    } else {
                        format!("{afmt} ({} kbps)", req.options.audio_kbps)
                    }
                } else {
                    req.options.quality_label.clone()
                };
                new_tasks.push(DownloadTask {
                    id,
                    url: req.url,
                    video_id: req.video_id,
                    playlist_title: if use_pl_subfolders { req.playlist_title } else { None },
                    channel: req.channel,
                    title: req.title,
                    thumbnail: req.thumbnail,
                    status: initial_status.clone(),
                    progress: 0.0,
                    speed: 0,
                    eta: 0,
                    downloaded: 0,
                    total: req.est_bytes,
                    quality,
                    phase_label: None,
                    error: None,
                    limit: None,
                    save_folder: save_folder.clone(),
                    final_path: None,
                    upload_date: req.upload_date,
                    options: req.options,
                    created_at: now_ms,
                });
            }

            let c = new_tasks.len();
            if start_now {
                let insert_at = st
                    .downloads
                    .iter()
                    .take_while(|d| matches!(d.status, DlStatus::Downloading | DlStatus::Converting))
                    .count();
                st.downloads.splice(insert_at..insert_at, new_tasks);
            } else {
                let insert_at = st
                    .downloads
                    .iter()
                    .rposition(|d| {
                        matches!(
                            d.status,
                            DlStatus::Downloading | DlStatus::Converting | DlStatus::Queued | DlStatus::Paused
                        )
                    })
                    .map(|idx| idx + 1)
                    .unwrap_or(0);
                st.downloads.splice(insert_at..insert_at, new_tasks);
            }
            c
        };

        self.save_persisted();
        self.emit_downloads(app);
        if should_schedule {
            self.schedule(app);
        }
        count
    }

    pub fn schedule(self: &Arc<Self>, app: &AppHandle) {
        let mut to_spawn: Vec<String> = Vec::new();
        {
            let active = self.active.lock().unwrap();
            let mut st = self.persisted.lock().unwrap();
            let max_conc = st.preferences.max_concurrent.clamp(1, 5);
            let mut slots = max_conc.saturating_sub(active.len());
            if slots == 0 {
                return;
            }
            for d in &mut st.downloads {
                if slots == 0 {
                    break;
                }
                if d.status == DlStatus::Queued && !active.contains_key(&d.id) {
                    d.status = DlStatus::Downloading;
                    d.error = None;
                    d.phase_label = None;
                    to_spawn.push(d.id.clone());
                    slots -= 1;
                }
            }
        }
        if !to_spawn.is_empty() {
            self.emit_downloads(app);
            let has_global = self.persisted.lock().unwrap().global_limit.is_some();
            if has_global {
                let active = self.active.lock().unwrap();
                for aj in active.values() {
                    aj.stop_reason.store(STOP_RESTART_LIMIT, Ordering::SeqCst);
                    aj.job.kill();
                }
            }
            for task_id in to_spawn {
                let core = Arc::clone(self);
                let app_h = app.clone();
                tauri::async_runtime::spawn(async move {
                    run_download_worker(core, app_h, task_id).await;
                });
            }
        }
    }

    pub fn pause_task(self: &Arc<Self>, app: &AppHandle, id: &str) {
        let killed = if let Some(aj) = self.active.lock().unwrap().get(id) {
            aj.stop_reason.store(STOP_PAUSED, Ordering::SeqCst);
            aj.job.kill();
            true
        } else {
            false
        };
        {
            let mut st = self.persisted.lock().unwrap();
            if let Some(d) = st.downloads.iter_mut().find(|d| d.id == id) {
                if matches!(d.status, DlStatus::Downloading | DlStatus::Converting | DlStatus::Queued) {
                    d.status = DlStatus::Paused;
                    d.speed = 0;
                    d.eta = 0;
                    d.phase_label = None;
                }
            }
        }
        if !killed {
            self.save_persisted();
            self.schedule(app);
        }
        self.emit_downloads(app);
    }

    pub fn resume_task(self: &Arc<Self>, app: &AppHandle, id: &str) {
        {
            let mut st = self.persisted.lock().unwrap();
            if let Some(d) = st.downloads.iter_mut().find(|d| d.id == id) {
                if matches!(d.status, DlStatus::Paused | DlStatus::Error) {
                    d.status = DlStatus::Queued;
                    d.error = None;
                    d.phase_label = None;
                }
            }
        }
        self.save_persisted();
        self.emit_downloads(app);
        self.schedule(app);
    }

    pub fn cancel_or_remove_task(self: &Arc<Self>, app: &AppHandle, id: &str) {
        let active_hit = if let Some(aj) = self.active.lock().unwrap().get(id) {
            aj.stop_reason.store(STOP_CANCELED, Ordering::SeqCst);
            aj.job.kill();
            true
        } else {
            false
        };

        let removed = {
            let mut st = self.persisted.lock().unwrap();
            if let Some(pos) = st.downloads.iter().position(|d| d.id == id) {
                Some(st.downloads.remove(pos))
            } else {
                None
            }
        };

        if !active_hit {
            if let Some(task) = removed {
                if task.status != DlStatus::Completed {
                    cleanup_partial_files(&task);
                }
            }
        }
        self.save_persisted();
        self.emit_downloads(app);
        self.schedule(app);
    }

    pub fn pause_all(&self, app: &AppHandle) {
        {
            let active = self.active.lock().unwrap();
            for aj in active.values() {
                aj.stop_reason.store(STOP_PAUSED, Ordering::SeqCst);
                aj.job.kill();
            }
        }
        {
            let mut st = self.persisted.lock().unwrap();
            for d in &mut st.downloads {
                if matches!(d.status, DlStatus::Downloading | DlStatus::Converting | DlStatus::Queued) {
                    d.status = DlStatus::Paused;
                    d.speed = 0;
                    d.eta = 0;
                    d.phase_label = None;
                }
            }
        }
        self.save_persisted();
        self.emit_downloads(app);
    }

    pub fn resume_all(self: &Arc<Self>, app: &AppHandle) {
        {
            let mut st = self.persisted.lock().unwrap();
            for d in &mut st.downloads {
                if matches!(d.status, DlStatus::Paused | DlStatus::Error) {
                    d.status = DlStatus::Queued;
                    d.error = None;
                }
            }
        }
        self.save_persisted();
        self.emit_downloads(app);
        self.schedule(app);
    }

    pub fn remove_finished(&self, app: &AppHandle) {
        {
            let mut st = self.persisted.lock().unwrap();
            st.downloads.retain(|d| d.status != DlStatus::Completed);
        }
        self.save_persisted();
        self.emit_downloads(app);
    }

    pub fn set_task_limit(&self, app: &AppHandle, id: &str, limit: Option<u64>) {
        {
            let mut st = self.persisted.lock().unwrap();
            if let Some(d) = st.downloads.iter_mut().find(|d| d.id == id) {
                d.limit = limit;
            }
        }
        self.save_persisted();
        self.emit_downloads(app);
        if let Some(aj) = self.active.lock().unwrap().get(id) {
            aj.stop_reason.store(STOP_RESTART_LIMIT, Ordering::SeqCst);
            aj.job.kill();
        }
    }

    pub fn set_global_limit(&self, app: &AppHandle, limit: Option<u64>) {
        {
            let mut st = self.persisted.lock().unwrap();
            st.global_limit = limit;
        }
        self.save_persisted();
        let _ = app.emit("tubing://global-limit", &limit);
        let active = self.active.lock().unwrap();
        for aj in active.values() {
            aj.stop_reason.store(STOP_RESTART_LIMIT, Ordering::SeqCst);
            aj.job.kill();
        }
    }

    pub fn effective_limit_for(&self, task_id: &str) -> Option<u64> {
        let active_count = self.active.lock().unwrap().len().max(1) as u64;
        let st = self.persisted.lock().unwrap();
        let task_lim = st
            .downloads
            .iter()
            .find(|d| d.id == task_id)
            .and_then(|d| d.limit);
        let global_share = st.global_limit.map(|g| (g / active_count).max(64_000));
        match (task_lim, global_share) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartDownloadRequest {
    pub url: String,
    pub video_id: Option<String>,
    #[serde(default)]
    pub playlist_title: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
    pub title: String,
    pub thumbnail: Option<String>,
    pub est_bytes: u64,
    pub upload_date: Option<String>,
    pub options: DownloadOptions,
}

async fn run_download_worker(core: Arc<AppCore>, app: AppHandle, task_id: String) {
    let mut skip_subs_fallback = false;
    loop {
        let task_snapshot = {
            let st = core.persisted.lock().unwrap();
            match st.downloads.iter().find(|d| d.id == task_id).cloned() {
                Some(t) => t,
                None => return,
            }
        };

        let target_dir = resolve_task_output_dir(&task_snapshot);
        let temp_dir = target_dir.join(".tubing-part");
        if let Err(e) = std::fs::create_dir_all(to_long_path(&target_dir)) {
            mark_task_error(
                &core,
                &app,
                &task_id,
                format!("Cannot create folder {}: {e}", clean_display_path(&target_dir)),
            );
            core.schedule(&app);
            return;
        }
        if std::fs::create_dir_all(to_long_path(&temp_dir)).is_ok() {
            hide_directory(&temp_dir);
        }

        let job = match JobObject::new() {
            Ok(j) => Arc::new(j),
            Err(e) => {
                mark_task_error(&core, &app, &task_id, e);
                core.schedule(&app);
                return;
            }
        };
        let stop_reason = Arc::new(AtomicU8::new(STOP_NONE));
        {
            core.active.lock().unwrap().insert(
                task_id.clone(),
                ActiveJob {
                    job: Arc::clone(&job),
                    stop_reason: Arc::clone(&stop_reason),
                },
            );
        }

        let eff_limit = core.effective_limit_for(&task_id);
        let mut cmd = build_download_command(
            &core.paths,
            &task_snapshot,
            &target_dir,
            &temp_dir,
            eff_limit,
            skip_subs_fallback,
        );
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                core.active.lock().unwrap().remove(&task_id);
                mark_task_error(&core, &app, &task_id, format!("Failed to launch yt-dlp: {e}"));
                core.schedule(&app);
                return;
            }
        };

        if let Some(pid) = child.id() {
            let _ = job.assign_pid(pid);
        }

        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let tx_out = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = tx_out.send(line);
            }
        });
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = tx.send(line);
            }
        });

        let mut current_fmt = String::new();
        let mut prior_stream_bytes: u64 = 0;
        let mut cur_stream_max: u64 = 0;
        let mut final_filepath: Option<String> = None;
        let mut printed_upload_date: Option<String> = None;
        let mut last_error_line: Option<String> = None;
        let mut last_diag_line: Option<String> = None;
        let initial_progress = task_snapshot.progress;

        while let Some(raw_line) = rx.recv().await {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("TUBING_DL|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() >= 7 {
                    let status_s = parts[0];
                    let dl_b = parse_num_u64(parts[1]);
                    let tot_b = parse_num_u64(parts[2]);
                    let est_b = parse_num_u64(parts[3]);
                    let spd = parse_num_u64(parts[4]);
                    let eta = parse_num_u64(parts[5]);
                    let fmt_id = parts[6];

                    if !fmt_id.is_empty() && fmt_id != current_fmt {
                        if !current_fmt.is_empty() {
                            prior_stream_bytes = prior_stream_bytes.saturating_add(cur_stream_max);
                            cur_stream_max = 0;
                        }
                        current_fmt = fmt_id.to_string();
                    }
                    cur_stream_max = cur_stream_max.max(dl_b).max(tot_b);

                    let stream_tot = if tot_b > 0 { tot_b } else { est_b };
                    let cum_dl = prior_stream_bytes.saturating_add(dl_b);
                    let mut cum_tot = prior_stream_bytes.saturating_add(stream_tot);

                    {
                        let mut st = core.persisted.lock().unwrap();
                        if let Some(d) = st.downloads.iter_mut().find(|d| d.id == task_id) {
                            if d.total > cum_tot {
                                cum_tot = d.total;
                            } else if cum_tot > 0 {
                                d.total = cum_tot;
                            }
                            d.downloaded = cum_dl;
                            if cum_tot > 0 {
                                let p = (cum_dl as f64 / cum_tot as f64).clamp(0.0, 0.99);
                                d.progress = p.max(initial_progress.min(0.98));
                            }
                            if status_s == "downloading" {
                                d.status = DlStatus::Downloading;
                                d.speed = spd;
                                d.eta = eta;
                                d.phase_label = None;
                            } else if status_s == "finished" {
                                d.speed = 0;
                                d.eta = 0;
                            }
                        }
                    }
                    core.emit_downloads(&app);
                }
            } else if let Some(rest) = line.strip_prefix("TUBING_PP|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() >= 2 && parts[0] == "started" {
                    let pp = parts[1];
                    let afmt = if task_snapshot.options.audio_format.is_empty() {
                        "MP3".to_string()
                    } else {
                        task_snapshot.options.audio_format.to_uppercase()
                    };
                    let label = match pp {
                        "ExtractAudio" => format!(
                            "Converting to {afmt} ({} kbps)",
                            task_snapshot.options.audio_kbps
                        ),
                        "Merger" => "Merging video & audio (MP4)".to_string(),
                        "VideoRemuxer" => "Remuxing container (MP4)".to_string(),
                        "EmbedSubtitle" => "Embedding subtitles into video".to_string(),
                        "SubtitlesConvertor" => "Converting subtitles (SRT)".to_string(),
                        "EmbedThumbnail" => "Embedding cover thumbnail".to_string(),
                        "ThumbnailsConvertor" => "Converting cover thumbnail".to_string(),
                        "MoveFiles" => continue,
                        _ => "Finalizing media...".to_string(),
                    };
                    {
                        let mut st = core.persisted.lock().unwrap();
                        if let Some(d) = st.downloads.iter_mut().find(|d| d.id == task_id) {
                            d.status = DlStatus::Converting;
                            d.speed = 0;
                            d.eta = 0;
                            d.progress = d.progress.max(0.95);
                            d.phase_label = Some(label);
                        }
                    }
                    core.emit_downloads(&app);
                }
            } else if let Some(rest) = line.strip_prefix("TUBING_DONE|") {
                let mut split = rest.splitn(2, '|');
                if let Some(fp) = split.next() {
                    let fp_clean = fp.trim();
                    if !fp_clean.is_empty() && fp_clean != "NA" {
                        final_filepath = Some(clean_display_path(Path::new(fp_clean)));
                    }
                }
                if let Some(ud) = split.next() {
                    let ud_clean = ud.trim();
                    if ud_clean.len() == 8 && ud_clean != "NA" {
                        printed_upload_date = Some(ud_clean.to_string());
                    }
                }
            } else if let Some(err) = line.strip_prefix("ERROR:") {
                last_error_line = Some(err.trim().to_string());
            } else if !line.starts_with("WARNING:") && !line.starts_with("[") {
                last_diag_line = Some(line.to_string());
            }
        }

        let status = child.wait().await;
        core.active.lock().unwrap().remove(&task_id);
        drop(job);

        let reason = stop_reason.load(Ordering::SeqCst);
        if reason == STOP_RESTART_LIMIT {
            continue;
        }
        if reason == STOP_PAUSED {
            {
                let mut st = core.persisted.lock().unwrap();
                if let Some(d) = st.downloads.iter_mut().find(|d| d.id == task_id) {
                    d.status = DlStatus::Paused;
                    d.speed = 0;
                    d.eta = 0;
                    d.phase_label = None;
                }
            }
            core.save_persisted();
            core.emit_downloads(&app);
            core.schedule(&app);
            return;
        }
        if reason == STOP_CANCELED {
            cleanup_partial_files(&task_snapshot);
            core.save_persisted();
            core.emit_downloads(&app);
            core.schedule(&app);
            return;
        }

        let ok = status.map(|s| s.success()).unwrap_or(false) || final_filepath.is_some();
        if ok {
            if let Some(ref fp) = final_filepath {
                let fp_path = Path::new(fp);
                if task_snapshot.options.keep_upload_date {
                    if let Some(ud) = printed_upload_date.as_deref().or(task_snapshot.upload_date.as_deref()) {
                        let _ = apply_upload_date_mtime(fp_path, ud);
                    }
                } else {
                    // Refresh mtime so Explorer never reuses a pre-cover cached thumbnail
                    touch_file_now(fp_path);
                }
                // Notify Windows Shell that this item's cover/metadata is ready
                notify_shell_item_updated(fp_path);
            }
            // Remove `.tubing-part` staging dir if empty
            let _ = std::fs::remove_dir(to_long_path(&temp_dir));

            let disk_size = final_filepath
                .as_deref()
                .and_then(|fp| std::fs::metadata(to_long_path(Path::new(fp))).ok())
                .map(|m| m.len())
                .unwrap_or(0);

            {
                let mut st = core.persisted.lock().unwrap();
                st.completed_history_count = st.completed_history_count.saturating_add(1);
                let mut completed_entry: Option<CompletedHistoryItem> = None;
                if let Some(d) = st.downloads.iter_mut().find(|d| d.id == task_id) {
                    d.status = DlStatus::Completed;
                    d.progress = 1.0;
                    d.speed = 0;
                    d.eta = 0;
                    d.phase_label = None;
                    d.error = None;
                    if let Some(ref fp) = final_filepath {
                        d.final_path = Some(fp.clone());
                    }
                    if disk_size > 0 {
                        d.total = disk_size;
                        d.downloaded = disk_size;
                    }
                    if let Some(ref fp) = d.final_path {
                        completed_entry = Some(CompletedHistoryItem {
                            id: d.id.clone(),
                            url: d.url.clone(),
                            title: d.title.clone(),
                            channel: d.channel.clone(),
                            playlist_title: d.playlist_title.clone(),
                            thumbnail: d.thumbnail.clone(),
                            quality: d.quality.clone(),
                            audio_only: d.options.audio_only,
                            size_bytes: d.total,
                            final_path: fp.clone(),
                            completed_at_ms: now_epoch_ms(),
                        });
                    }
                }
                if let Some(item) = completed_entry {
                    st.completed_history.retain(|h| h.final_path != item.final_path);
                    st.completed_history.insert(0, item);
                }
            }
            core.save_persisted();
            core.emit_downloads(&app);
        } else {
            let err_msg = last_error_line
                .or(last_diag_line)
                .unwrap_or_else(|| "Download failed. Check your connection and retry.".into());

            // If subtitle fetching failed (e.g. YouTube HTTP 429 on timedtext captions),
            // automatically retry immediately without subtitles so the video still downloads cleanly.
            let is_sub_err = err_msg.to_ascii_lowercase().contains("subtitles")
                || err_msg.to_ascii_lowercase().contains("timedtext");
            if !skip_subs_fallback && task_snapshot.options.subs_mode != "none" && is_sub_err {
                if let Ok(entries) = std::fs::read_dir(to_long_path(&temp_dir)) {
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                        if name.ends_with(".vtt") || name.ends_with(".srt") {
                            let _ = std::fs::remove_file(entry.path());
                        }
                    }
                }
                skip_subs_fallback = true;
                continue;
            }

            mark_task_error(&core, &app, &task_id, err_msg);
        }

        core.schedule(&app);
        return;
    }
}

fn resolve_task_output_dir(task: &DownloadTask) -> PathBuf {
    let base = PathBuf::from(&task.save_folder);
    if let Some(ref pl) = task.playlist_title {
        let sanitized = sanitize_windows_component(pl);
        if !sanitized.is_empty() {
            return base.join(sanitized);
        }
    }
    base
}

fn sanitize_windows_component(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_end_matches('.').trim().to_string();
    if out.chars().count() > 80 {
        out = out.chars().take(80).collect::<String>().trim().trim_end_matches('.').to_string();
    }
    out
}

fn build_download_command(
    paths: &EnginePaths,
    task: &DownloadTask,
    target_dir: &Path,
    temp_dir: &Path,
    effective_limit: Option<u64>,
    skip_subs: bool,
) -> Command {
    let mut cmd = paths.base_command();
    if target_dir.exists() {
        cmd.current_dir(target_dir);
    }
    cmd.arg("--windows-filenames")
        .arg("--continue")
        .arg("--part")
        .arg("--no-mtime");

    if task.options.entire_playlist && task.playlist_title.is_none() && task.video_id.is_none() {
        cmd.arg("--yes-playlist");
    } else {
        cmd.arg("--no-playlist");
    }

    // Stage all intermediate downloads, merges, subtitles, and thumbnail embedding inside hidden `temp_dir`
    // before MoveFiles atomically moves the final file into `target_dir` — preventing Windows Explorer
    // from ever caching a random pre-cover video frame!
    cmd.arg("-P")
        .arg(clean_display_path(target_dir))
        .arg("-P")
        .arg(format!("temp:{}", clean_display_path(temp_dir)))
        .arg("-o")
        .arg("%(title).180B [%(id)s].%(ext)s");

    if task.options.audio_only {
        let afmt = if task.options.audio_format.trim().is_empty() {
            "mp3"
        } else {
            task.options.audio_format.trim()
        };
        cmd.arg("-x")
            .arg("--audio-format")
            .arg(afmt)
            .arg("--audio-quality")
            .arg(format!("{}K", task.options.audio_kbps));
    } else {
        // Fresh Windows 10/11 installs ship inbox H.264 (`msmpeg2vdec.dll`), VP9 (`MSVP9DEC.dll`),
        // and AAC (`msauddecft.dll`) decoders in System32, but do NOT ship an AV1 (`av01`) decoder
        // without the optional Microsoft Store AV1 extension, and standard MP4 players expect AAC
        // (`mp4a`) rather than Opus audio inside `.mp4` containers.
        if let Some(h) = task.options.height.filter(|&h| h > 0) {
            cmd.arg("-f").arg(format!(
                "bv*[height<={h}][vcodec!^=av01]+ba[acodec^=mp4a]/bv*[height<={h}][vcodec!^=av01]+ba[acodec^=aac]/bv*[height<={h}][vcodec!^=av01]+ba/bv*[height<={h}]+ba[acodec^=mp4a]/bv*[height<={h}]+ba/b[height<={h}]/b"
            ));
        } else {
            cmd.arg("-f").arg(
                "bv*[vcodec!^=av01]+ba[acodec^=mp4a]/bv*[vcodec!^=av01]+ba[acodec^=aac]/bv*[vcodec!^=av01]+ba/bv*+ba[acodec^=mp4a]/bv*+ba/b",
            );
        }
        cmd.arg("-S")
            .arg("res,fps,vcodec:h264,acodec:aac,proto:https")
            .arg("--merge-output-format")
            .arg("mp4")
            .arg("--remux-video")
            .arg("mp4");

        if !skip_subs && task.options.subs_mode != "none" {
            let langs = if task.options.subs_mode == "embed_all" {
                task.options
                    .sub_langs
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| ".*-orig,en-US,en-GB".to_string())
            } else {
                task.options
                    .sub_langs
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "en-orig,en-US,en-GB".to_string())
            };
            cmd.arg("--write-subs")
                .arg("--write-auto-subs")
                .arg("--sub-langs")
                .arg(langs)
                .arg("--convert-subs")
                .arg("srt")
                .arg("--embed-subs")
                .arg("--compat-options")
                .arg("no-keep-subs");
        }
    }

    // Convert thumbnail to standard JPEG and embed directly into MP4 (`covr`) / MP3 (`ID3v2.3 APIC`)
    if task.options.include_thumbnails {
        cmd.arg("--convert-thumbnails")
            .arg("jpg")
            .arg("--embed-thumbnail");
    }

    if let Some(lim) = effective_limit {
        cmd.arg("--limit-rate").arg(lim.to_string());
    }

    cmd.arg("--progress")
        .arg("--newline")
        .arg("--progress-delta")
        .arg("0.2")
        .arg("--progress-template")
        .arg("download:TUBING_DL|%(progress.status)s|%(progress.downloaded_bytes|0)s|%(progress.total_bytes|0)s|%(progress.total_bytes_estimate|0)s|%(progress.speed|0)s|%(progress.eta|0)s|%(info.format_id|)s")
        .arg("--progress-template")
        .arg("postprocess:TUBING_PP|%(progress.status)s|%(progress.postprocessor|)s")
        .arg("--no-simulate")
        .arg("--print")
        .arg("after_move:TUBING_DONE|%(filepath)s|%(upload_date|)s")
        .arg("--")
        .arg(&task.url);

    cmd
}

fn mark_task_error(core: &Arc<AppCore>, app: &AppHandle, task_id: &str, msg: String) {
    {
        let mut st = core.persisted.lock().unwrap();
        if let Some(d) = st.downloads.iter_mut().find(|d| d.id == task_id) {
            d.status = DlStatus::Error;
            d.speed = 0;
            d.eta = 0;
            d.phase_label = None;
            d.error = Some(msg);
        }
    }
    core.save_persisted();
    core.emit_downloads(app);
}

fn parse_num_u64(s: &str) -> u64 {
    let t = s.trim();
    if t.is_empty() || t == "NA" || t == "None" {
        return 0;
    }
    t.parse::<u64>()
        .or_else(|_| t.parse::<f64>().map(|f| if f.is_finite() && f > 0.0 { f as u64 } else { 0 }))
        .unwrap_or(0)
}

fn cleanup_partial_files(task: &DownloadTask) {
    let Some(ref vid) = task.video_id else { return };
    if vid.is_empty() {
        return;
    }
    let needle = format!("[{vid}]");
    let out_dir = resolve_task_output_dir(task);
    for dir in [out_dir.clone(), out_dir.join(".tubing-part")] {
        if let Ok(entries) = std::fs::read_dir(to_long_path(&dir)) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.contains(&needle)
                    && (name.contains(".part")
                        || name.ends_with(".ytdl")
                        || name.ends_with(".temp.mp4")
                        || name.ends_with(".srt")
                        || name.ends_with(".vtt")
                        || name.ends_with(".webp")
                        || name.ends_with(".jpg")
                        || name.ends_with(".png"))
                {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
}

/* ---------- 1 Hz Unified Stats Ticker ---------- */
pub fn spawn_stats_ticker(core: Arc<AppCore>, app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick: u64 = 0;
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            interval.tick().await;
            tick = tick.wrapping_add(1);

            if tick % 3 == 0 {
                let folder = {
                    let st = core.persisted.lock().unwrap();
                    PathBuf::from(&st.download_folder)
                };
                if let Ok((d, n)) = tokio::task::spawn_blocking(move || (disk_info(&folder), net_info())).await {
                    *core.cached_disk.lock().unwrap() = d;
                    *core.cached_net.lock().unwrap() = n;
                }
            }

            let global_speed: u64 = {
                let st = core.persisted.lock().unwrap();
                st.downloads
                    .iter()
                    .filter(|d| d.status == DlStatus::Downloading)
                    .map(|d| d.speed)
                    .sum()
            };

            let history = {
                let mut h = core.history.lock().unwrap();
                if !h.is_empty() {
                    h.remove(0);
                }
                h.push(global_speed);
                h.clone()
            };

            let payload = StatsEvent {
                global_speed,
                history,
                disk: core.cached_disk.lock().unwrap().clone(),
                net: core.cached_net.lock().unwrap().clone(),
            };
            let _ = app.emit("tubing://stats", &payload);

            // Win32 hardware sequence-number clipboard watcher:
            // Only fires when the user copies something NEW (`cur_seq != prev_seq`) while auto_clipboard is enabled!
            let auto_clip = core.persisted.lock().unwrap().auto_clipboard;
            let cur_seq = clipboard_sequence_number() as u64;
            let prev_seq = core.clip_seq.swap(cur_seq, Ordering::SeqCst);
            if auto_clip
                && cur_seq != prev_seq
                && !core.folder_dialog_open.load(Ordering::SeqCst)
            {
                if let Some(raw_clip) = read_clipboard_unicode_text() {
                    let trimmed = raw_clip.trim();
                    if is_supported_clipboard_url(trimmed) {
                        let _ = app.emit("tubing://clipboard-url", &trimmed.to_string());
                    }
                }
            }
        }
    });
}

fn is_supported_clipboard_url(s: &str) -> bool {
    if !(s.starts_with("http://") || s.starts_with("https://")) {
        return false;
    }
    if s.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    [
        "youtube.com/",
        "youtu.be/",
        "vimeo.com/",
        "twitch.tv/",
        "tiktok.com/",
        "soundcloud.com/",
        "dailymotion.com/",
        "twitter.com/",
        "x.com/",
        "instagram.com/",
        "facebook.com/",
        "reddit.com/",
        "bilibili.com/",
    ]
    .iter()
    .any(|d| lower.contains(d))
}
