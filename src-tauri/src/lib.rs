mod converter;
mod engine;
mod settings;
mod win32;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, Window};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use converter::{ConversionJob, ConverterManager, StartConversionReq};
use engine::{
    analyze_url, entry_to_url, fmt_duration_human, now_epoch_ms, pick_thumbnail,
    query_engine_diagnostics, quick_flat_inspect, search_youtube, spawn_stats_ticker, str_field,
    val_u64, AnalysisResult, AppCore, BootstrapPayload, EngineDiagnostics, SearchResultItem,
    StartDownloadRequest,
};
use settings::{DownloadOptions, SavedFeed, UserPreferences};
use win32::{
    clean_display_path, disk_info, file_exists, open_file_foreground, show_in_folder_foreground,
};

const BROWSER_INJECT_JS: &str = r#"
(function() {
  if (window.__TUBING_INJECTED__) return;
  window.__TUBING_INJECTED__ = true;
  function mountBtn() {
    if (!document.body || document.getElementById('__tubing_send_btn__')) return;
    var wrap = document.createElement('div');
    wrap.id = '__tubing_send_btn__';
    wrap.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483647;display:flex;gap:8px;font-family:Segoe UI,system-ui,sans-serif;';

    var btn = document.createElement('button');
    btn.type = 'button';
    btn.textContent = '\u2B07 Send to Tubing';
    btn.style.cssText = 'padding:10px 16px;border:1px solid rgba(255,255,255,0.25);border-radius:999px;background:linear-gradient(90deg,#ff3b4e,#ff7a45);color:#fff;font-size:13px;font-weight:600;cursor:pointer;box-shadow:0 8px 24px rgba(0,0,0,0.45);';
    btn.addEventListener('click', function(e) {
      e.preventDefault();
      e.stopPropagation();
      btn.textContent = '\u2713 Sent to Tubing!';
      setTimeout(function() { btn.textContent = '\u2B07 Send to Tubing'; }, 1400);
      history.replaceState(null, '', location.pathname + location.search + '#__tubing_send__=' + Date.now());
    });
    wrap.appendChild(btn);
    document.body.appendChild(wrap);
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mountBtn);
  } else {
    mountBtn();
  }
  setInterval(mountBtn, 1500);
})();
"#;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserStatusEvent {
    pub open: bool,
    pub url: String,
}

#[tauri::command]
fn window_control(app: AppHandle, action: String) -> Result<bool, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "Main window not found".to_string())?;
    match action.as_str() {
        "minimize" => {
            win.minimize().map_err(|e| e.to_string())?;
            Ok(false)
        }
        "toggle_maximize" => {
            let max = win.is_maximized().map_err(|e| e.to_string())?;
            if max {
                win.unmaximize().map_err(|e| e.to_string())?;
                Ok(false)
            } else {
                win.maximize().map_err(|e| e.to_string())?;
                Ok(true)
            }
        }
        "is_maximized" => win.is_maximized().map_err(|e| e.to_string()),
        "start_dragging" => {
            win.start_dragging().map_err(|e| e.to_string())?;
            Ok(false)
        }
        "close" => {
            if let Some(bw) = app.get_webview_window("tubing-browser") {
                let _ = bw.close();
            }
            win.close().map_err(|e| e.to_string())?;
            Ok(false)
        }
        _ => Ok(false),
    }
}

#[tauri::command]
fn get_bootstrap(core: State<'_, Arc<AppCore>>) -> BootstrapPayload {
    core.bootstrap()
}

#[tauri::command]
async fn get_engine_info(core: State<'_, Arc<AppCore>>) -> Result<EngineDiagnostics, String> {
    let paths = core.paths.clone();
    Ok(query_engine_diagnostics(&paths).await)
}

#[tauri::command]
async fn analyze_link(
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    url: String,
) -> Result<AnalysisResult, String> {
    let core_arc = Arc::clone(&core);
    analyze_url(&app, &core_arc, &url).await
}

#[tauri::command]
fn cancel_analyze(core: State<'_, Arc<AppCore>>) {
    core.cancel_active_analyze();
}

#[tauri::command]
async fn search_videos(
    core: State<'_, Arc<AppCore>>,
    query: String,
) -> Result<Vec<SearchResultItem>, String> {
    let paths = core.paths.clone();
    search_youtube(&paths, &query).await
}

#[tauri::command]
fn enqueue_downloads(
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    reqs: Vec<StartDownloadRequest>,
    start_now: bool,
    is_playlist_batch: bool,
) -> usize {
    core.enqueue_batch(&app, reqs, start_now, is_playlist_batch)
}

#[tauri::command]
async fn enqueue_url_list(
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    urls: Vec<String>,
    options: DownloadOptions,
    start_now: bool,
) -> Result<usize, String> {
    let paths = core.paths.clone();
    let sem = Arc::new(tokio::sync::Semaphore::new(4));
    let mut handles = Vec::new();

    for raw in urls {
        let u = raw.trim().to_string();
        if u.is_empty() {
            continue;
        }
        let p = paths.clone();
        let s = Arc::clone(&sem);
        let opts = options.clone();
        handles.push(tokio::spawn(async move {
            let _permit = s.acquire_owned().await.ok();
            let mut reqs = Vec::new();
            match quick_flat_inspect(&p, &u).await {
                Ok(v) => {
                    let is_pl = v.get("_type").and_then(|t| t.as_str()) == Some("playlist")
                        || v.get("entries").and_then(|e| e.as_array()).is_some();
                    if is_pl && opts.entire_playlist {
                        let pl_title = str_field(&v, &["title"]).unwrap_or_else(|| "Playlist".into());
                        let pl_chan = str_field(&v, &["channel", "uploader"]);
                        if let Some(arr) = v.get("entries").and_then(|e| e.as_array()) {
                            for e in arr {
                                let t = str_field(e, &["title"]).unwrap_or_default();
                                if t == "[Deleted video]" || t == "[Private video]" {
                                    continue;
                                }
                                let Some(eu) = entry_to_url(e) else { continue };
                                let dur = e.get("duration").and_then(val_u64).unwrap_or(0);
                                let est = if opts.audio_only {
                                    dur * (opts.audio_kbps as u64 * 1000 / 8)
                                } else {
                                    dur * 450_000
                                };
                                let mut eo = opts.clone();
                                eo.entire_playlist = false;
                                reqs.push(StartDownloadRequest {
                                    url: eu,
                                    video_id: str_field(e, &["id"]),
                                    playlist_title: Some(pl_title.clone()),
                                    channel: str_field(e, &["channel", "uploader"]).or_else(|| pl_chan.clone()),
                                    title: if t.is_empty() { u.clone() } else { t },
                                    thumbnail: pick_thumbnail(e).or_else(|| pick_thumbnail(&v)),
                                    est_bytes: est,
                                    upload_date: str_field(e, &["upload_date"]),
                                    options: eo,
                                });
                            }
                        }
                    } else {
                        let dur = v.get("duration").and_then(val_u64).unwrap_or(0);
                        let est = if opts.audio_only {
                            dur * (opts.audio_kbps as u64 * 1000 / 8)
                        } else {
                            dur * 450_000
                        };
                        let mut eo = opts.clone();
                        eo.entire_playlist = false;
                        reqs.push(StartDownloadRequest {
                            url: str_field(&v, &["webpage_url"]).unwrap_or_else(|| u.clone()),
                            video_id: str_field(&v, &["id"]),
                            playlist_title: None,
                            channel: str_field(&v, &["channel", "uploader"]),
                            title: str_field(&v, &["title"]).unwrap_or_else(|| u.clone()),
                            thumbnail: pick_thumbnail(&v),
                            est_bytes: est,
                            upload_date: str_field(&v, &["upload_date"]),
                            options: eo,
                        });
                    }
                }
                Err(_) => {
                    let mut eo = opts.clone();
                    eo.entire_playlist = false;
                    reqs.push(StartDownloadRequest {
                        url: u.clone(),
                        video_id: None,
                        playlist_title: None,
                        channel: None,
                        title: u,
                        thumbnail: None,
                        est_bytes: 0,
                        upload_date: None,
                        options: eo,
                    });
                }
            }
            reqs
        }));
    }

    let mut all_reqs = Vec::new();
    for h in handles {
        if let Ok(mut r) = h.await {
            all_reqs.append(&mut r);
        }
    }
    if all_reqs.is_empty() {
        return Err("No valid links found to enqueue.".into());
    }
    Ok(core.enqueue_batch(&app, all_reqs, start_now, false))
}

#[tauri::command]
fn pause_download(app: AppHandle, core: State<'_, Arc<AppCore>>, id: String) {
    core.pause_task(&app, &id);
}

#[tauri::command]
fn resume_download(app: AppHandle, core: State<'_, Arc<AppCore>>, id: String) {
    core.resume_task(&app, &id);
}

#[tauri::command]
fn remove_download(app: AppHandle, core: State<'_, Arc<AppCore>>, id: String) {
    core.cancel_or_remove_task(&app, &id);
}

#[tauri::command]
fn pause_all_downloads(app: AppHandle, core: State<'_, Arc<AppCore>>) {
    core.pause_all(&app);
}

#[tauri::command]
fn resume_all_downloads(app: AppHandle, core: State<'_, Arc<AppCore>>) {
    core.resume_all(&app);
}

#[tauri::command]
fn remove_finished_downloads(app: AppHandle, core: State<'_, Arc<AppCore>>) {
    core.remove_finished(&app);
}

#[tauri::command]
fn set_download_limit(app: AppHandle, core: State<'_, Arc<AppCore>>, id: String, limit: Option<u64>) {
    core.set_task_limit(&app, &id, limit);
}

#[tauri::command]
fn set_global_speed_limit(app: AppHandle, core: State<'_, Arc<AppCore>>, limit: Option<u64>) {
    core.set_global_limit(&app, limit);
}

#[tauri::command]
fn set_ui_prefs(
    core: State<'_, Arc<AppCore>>,
    theme: Option<String>,
    auto_clipboard: Option<bool>,
) {
    if auto_clipboard == Some(true) {
        core.prime_clipboard_seq();
    }
    {
        let mut st = core.persisted.lock().unwrap();
        if let Some(t) = theme {
            st.theme = t;
        }
        if let Some(ac) = auto_clipboard {
            st.auto_clipboard = ac;
        }
    }
    core.save_persisted();
}

#[tauri::command]
fn update_preferences(
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    prefs: UserPreferences,
) {
    {
        let mut st = core.persisted.lock().unwrap();
        st.preferences = UserPreferences {
            max_concurrent: prefs.max_concurrent.clamp(1, 5),
            glass_opacity: prefs.glass_opacity.clamp(0.0, 1.0),
            ..prefs
        };
    }
    core.save_persisted();
    core.schedule(&app);
}

/* ---------- Playlists & Channels Subscriptions ---------- */
#[tauri::command]
async fn add_saved_feed(
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    url: String,
) -> Result<SavedFeed, String> {
    let trimmed = url.trim().to_string();
    if trimmed.is_empty() {
        return Err("Enter a playlist or channel URL.".into());
    }
    let paths = core.paths.clone();
    let v = quick_flat_inspect(&paths, &trimmed).await?;
    let feed = build_feed_from_json(&trimmed, &v, None);
    {
        let mut st = core.persisted.lock().unwrap();
        st.saved_feeds.retain(|f| !f.url.eq_ignore_ascii_case(&trimmed) && f.id != feed.id);
        st.saved_feeds.insert(0, feed.clone());
    }
    core.save_persisted();
    core.emit_downloads(&app);
    Ok(feed)
}

#[tauri::command]
async fn refresh_saved_feed(
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    id: String,
) -> Result<SavedFeed, String> {
    let existing = {
        let st = core.persisted.lock().unwrap();
        st.saved_feeds.iter().find(|f| f.id == id).cloned()
    }
    .ok_or_else(|| "Saved playlist/channel not found.".to_string())?;

    let paths = core.paths.clone();
    let v = quick_flat_inspect(&paths, &existing.url).await?;
    let mut updated = build_feed_from_json(&existing.url, &v, Some(existing.video_count));
    updated.id = existing.id;

    {
        let mut st = core.persisted.lock().unwrap();
        if let Some(slot) = st.saved_feeds.iter_mut().find(|f| f.id == updated.id) {
            *slot = updated.clone();
        }
    }
    core.save_persisted();
    core.emit_downloads(&app);
    Ok(updated)
}

#[tauri::command]
fn remove_saved_feed(app: AppHandle, core: State<'_, Arc<AppCore>>, id: String) {
    {
        let mut st = core.persisted.lock().unwrap();
        st.saved_feeds.retain(|f| f.id != id);
    }
    core.save_persisted();
    core.emit_downloads(&app);
}

fn build_feed_from_json(url: &str, v: &Value, prev_count: Option<usize>) -> SavedFeed {
    let entries = v.get("entries").and_then(|e| e.as_array());
    let is_pl = entries.is_some();
    let valid_count = entries
        .map(|arr| {
            arr.iter()
                .filter(|e| {
                    let t = e.get("title").and_then(|x| x.as_str()).unwrap_or("");
                    !e.is_null() && t != "[Deleted video]" && t != "[Private video]"
                })
                .count()
        })
        .unwrap_or(1);
    let total_dur: u64 = entries
        .map(|arr| arr.iter().map(|e| e.get("duration").and_then(val_u64).unwrap_or(0)).sum())
        .unwrap_or_else(|| v.get("duration").and_then(val_u64).unwrap_or(0));
    let thumb = pick_thumbnail(v).or_else(|| entries.and_then(|arr| arr.first()).and_then(pick_thumbnail));
    let new_count = prev_count.map(|old| valid_count.saturating_sub(old)).unwrap_or(0);
    let raw_id = str_field(v, &["id"]).unwrap_or_else(|| format!("feed-{}", now_epoch_ms()));

    SavedFeed {
        id: raw_id,
        url: url.to_string(),
        title: str_field(v, &["title"]).unwrap_or_else(|| "Saved Playlist".into()),
        channel: str_field(v, &["channel", "uploader", "uploader_id"]).unwrap_or_else(|| "YouTube".into()),
        is_playlist: is_pl,
        video_count: valid_count,
        new_count,
        duration_label: fmt_duration_human(total_dur),
        thumbnail: thumb,
        last_checked_ms: now_epoch_ms(),
    }
}

/* ---------- Completed History Actions ---------- */
#[tauri::command]
fn remove_history_item(app: AppHandle, core: State<'_, Arc<AppCore>>, id: String) {
    {
        let mut st = core.persisted.lock().unwrap();
        st.completed_history.retain(|h| h.id != id);
    }
    core.save_persisted();
    core.emit_downloads(&app);
}

#[tauri::command]
fn clear_completed_history(app: AppHandle, core: State<'_, Arc<AppCore>>, missing_only: bool) {
    {
        let mut st = core.persisted.lock().unwrap();
        if missing_only {
            st.completed_history
                .retain(|h| file_exists(Path::new(&h.final_path)));
        } else {
            st.completed_history.clear();
            st.completed_history_count = 0;
        }
    }
    core.save_persisted();
    core.emit_downloads(&app);
}

/* ---------- Video Converter Commands ---------- */
#[tauri::command]
fn get_conversions(conv: State<'_, Arc<ConverterManager>>) -> Vec<ConversionJob> {
    conv.list()
}

#[tauri::command]
fn start_conversions(
    app: AppHandle,
    conv: State<'_, Arc<ConverterManager>>,
    req: StartConversionReq,
) {
    conv.start_batch(&app, req);
}

#[tauri::command]
fn cancel_conversion(app: AppHandle, conv: State<'_, Arc<ConverterManager>>, id: String) {
    conv.cancel(&app, &id);
}

#[tauri::command]
fn clear_finished_conversions(app: AppHandle, conv: State<'_, Arc<ConverterManager>>) {
    conv.clear_finished(&app);
}

/* ---------- Modal Native Pickers ---------- */
struct DialogGuard<'a> {
    core: &'a AppCore,
    app: &'a AppHandle,
}
impl Drop for DialogGuard<'_> {
    fn drop(&mut self) {
        self.core.folder_dialog_open.store(false, Ordering::SeqCst);
        let _ = self.app.emit("tubing://modal-blocked", &false);
    }
}

#[tauri::command]
async fn pick_download_folder(
    window: Window,
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
) -> Result<Option<String>, String> {
    if core
        .folder_dialog_open
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(None);
    }
    let _guard = DialogGuard {
        core: &core,
        app: &app,
    };
    let _ = app.emit("tubing://modal-blocked", &true);

    let current_dir = {
        let st = core.persisted.lock().unwrap();
        PathBuf::from(&st.download_folder)
    };
    let mut start_dir = current_dir.clone();
    while !start_dir.exists() {
        if let Some(p) = start_dir.parent() {
            start_dir = p.to_path_buf();
        } else {
            break;
        }
    }

    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut builder = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Select Download Folder");
    if start_dir.exists() {
        builder = builder.set_directory(&start_dir);
    }
    builder.pick_folder(move |picked| {
        let _ = tx.send(picked);
    });

    let picked = rx.await.ok().flatten();
    if let Some(file_path) = picked {
        let pb = file_path.into_path().map_err(|e| e.to_string())?;
        let cleaned = clean_display_path(&pb);
        let new_disk = disk_info(&pb);
        {
            let mut st = core.persisted.lock().unwrap();
            st.download_folder = cleaned.clone();
        }
        *core.cached_disk.lock().unwrap() = new_disk.clone();
        core.save_persisted();
        let _ = app.emit("tubing://disk", &new_disk);
        return Ok(Some(cleaned));
    }
    Ok(None)
}

#[tauri::command]
async fn pick_media_files(
    window: Window,
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
) -> Result<Vec<String>, String> {
    if core
        .folder_dialog_open
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(Vec::new());
    }
    let _guard = DialogGuard {
        core: &core,
        app: &app,
    };
    let _ = app.emit("tubing://modal-blocked", &true);

    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_parent(&window)
        .set_title("Select Media Files")
        .add_filter(
            "Video & Audio Files",
            &["mp4", "mkv", "webm", "mov", "avi", "flv", "m4v", "ts", "mp3", "m4a", "wav", "flac", "ogg", "opus"],
        )
        .pick_files(move |picked| {
            let _ = tx.send(picked);
        });

    let mut out = Vec::new();
    if let Some(files) = rx.await.ok().flatten() {
        for fp in files {
            if let Ok(pb) = fp.into_path() {
                out.push(clean_display_path(&pb));
            }
        }
    }
    Ok(out)
}

#[tauri::command]
async fn pick_batch_text_file(
    window: Window,
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
) -> Result<Option<String>, String> {
    if core
        .folder_dialog_open
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(None);
    }
    let _guard = DialogGuard {
        core: &core,
        app: &app,
    };
    let _ = app.emit("tubing://modal-blocked", &true);

    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_parent(&window)
        .set_title("Import URL List (.txt)")
        .add_filter("Text Files", &["txt", "lst"])
        .pick_file(move |picked| {
            let _ = tx.send(picked);
        });

    if let Some(fp) = rx.await.ok().flatten() {
        let pb = fp.into_path().map_err(|e| e.to_string())?;
        let text = std::fs::read_to_string(&pb).map_err(|e| format!("Could not read file: {e}"))?;
        return Ok(Some(text));
    }
    Ok(None)
}

/* ---------- Open File & Show in Folder ---------- */
#[tauri::command]
async fn open_downloaded_file(
    window: Window,
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    id: Option<String>,
    direct_path: Option<String>,
) -> Result<(), String> {
    let path_opt = resolve_requested_path(&core, id.as_deref(), direct_path);
    let Some(fp) = path_opt else {
        show_file_not_found_dialog(&window, &app, None).await;
        return Ok(());
    };
    let fp_clone = fp.clone();
    let res = tokio::task::spawn_blocking(move || open_file_foreground(Path::new(&fp_clone)))
        .await
        .map_err(|e| e.to_string())?;

    if let Err(err) = res {
        if err == "FILE_NOT_FOUND" {
            show_file_not_found_dialog(&window, &app, Some(&fp)).await;
            return Ok(());
        }
        return Err(err);
    }
    Ok(())
}

#[tauri::command]
async fn show_downloaded_in_folder(
    window: Window,
    app: AppHandle,
    core: State<'_, Arc<AppCore>>,
    id: Option<String>,
    direct_path: Option<String>,
) -> Result<(), String> {
    let path_opt = resolve_requested_path(&core, id.as_deref(), direct_path);
    let Some(fp) = path_opt else {
        show_file_not_found_dialog(&window, &app, None).await;
        return Ok(());
    };
    let fp_clone = fp.clone();
    let res = tokio::task::spawn_blocking(move || show_in_folder_foreground(Path::new(&fp_clone)))
        .await
        .map_err(|e| e.to_string())?;

    if let Err(err) = res {
        if err == "FILE_NOT_FOUND" {
            show_file_not_found_dialog(&window, &app, Some(&fp)).await;
            return Ok(());
        }
        return Err(err);
    }
    Ok(())
}

fn resolve_requested_path(
    core: &AppCore,
    id: Option<&str>,
    direct_path: Option<String>,
) -> Option<String> {
    if let Some(dp) = direct_path.filter(|s| !s.trim().is_empty()) {
        return Some(dp);
    }
    let id = id?;
    let st = core.persisted.lock().unwrap();
    st.downloads
        .iter()
        .find(|d| d.id == id)
        .and_then(|d| d.final_path.clone())
        .or_else(|| {
            st.completed_history
                .iter()
                .find(|h| h.id == id)
                .map(|h| h.final_path.clone())
        })
}

async fn show_file_not_found_dialog(window: &Window, app: &AppHandle, path: Option<&str>) {
    let msg = match path {
        Some(p) => format!("The file could not be found. It may have been moved or deleted:\n\n{p}"),
        None => "The file could not be found. It may have been moved or deleted.".to_string(),
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .message(msg)
        .title("File not found")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::Ok)
        .parent(window)
        .show(move |_| {
            let _ = tx.send(());
        });
    let _ = rx.await;
}

/* ---------- Dedicated Interactive Browser Window (Stable WebviewWindow) ---------- */
#[tauri::command]
async fn open_browser_window(app: AppHandle, url: Option<String>) -> Result<String, String> {
    let target_str = url
        .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        .unwrap_or_else(|| "https://www.youtube.com".into());
    let parsed: tauri::Url = target_str.parse().map_err(|e| format!("Invalid URL: {e}"))?;

    if let Some(bw) = app.get_webview_window("tubing-browser") {
        let _ = bw.navigate(parsed);
        let _ = bw.unminimize();
        let _ = bw.show();
        let _ = bw.set_focus();
        return Ok(target_str);
    }

    let bw = WebviewWindowBuilder::new(&app, "tubing-browser", WebviewUrl::External(parsed))
        .title("Tubing Browser — Browse & Click 'Send to Tubing' on Any Video")
        .inner_size(1120.0, 740.0)
        .min_inner_size(720.0, 480.0)
        .center()
        .initialization_script(BROWSER_INJECT_JS)
        .build()
        .map_err(|e| e.to_string())?;

    let _ = bw.set_focus();
    Ok(target_str)
}

#[tauri::command]
fn browser_window_action(app: AppHandle, action: String) -> Result<Option<String>, String> {
    let Some(bw) = app.get_webview_window("tubing-browser") else {
        return Ok(None);
    };
    match action.as_str() {
        "focus" => {
            let _ = bw.unminimize();
            let _ = bw.show();
            let _ = bw.set_focus();
        }
        "close" => {
            let _ = bw.close();
            return Ok(None);
        }
        "reload" => {
            let _ = bw.eval("window.location.reload()");
        }
        "back" => {
            let _ = bw.eval("window.history.back()");
        }
        "forward" => {
            let _ = bw.eval("window.history.forward()");
        }
        _ => {}
    }
    Ok(bw.url().ok().map(|u| strip_tubing_hash(u.as_str())))
}

fn strip_tubing_hash(u: &str) -> String {
    if let Some((before, _)) = u.split_once("#__tubing_send__=") {
        before.to_string()
    } else {
        u.to_string()
    }
}

fn spawn_browser_window_poller(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut was_open = false;
        let mut last_url = String::new();
        let mut iv = tokio::time::interval(std::time::Duration::from_millis(400));
        loop {
            iv.tick().await;
            if let Some(bw) = app.get_webview_window("tubing-browser") {
                let raw_url = bw.url().ok().map(|u| u.to_string()).unwrap_or_default();
                if raw_url.contains("#__tubing_send__=") {
                    let clean = strip_tubing_hash(&raw_url);
                    let _ = bw.eval("history.replaceState(null, '', location.pathname + location.search)");
                    if let Some(main_w) = app.get_webview_window("main") {
                        let _ = main_w.unminimize();
                        let _ = main_w.set_focus();
                    }
                    let _ = app.emit("tubing://browser-send", &clean);
                }
                let clean = strip_tubing_hash(&raw_url);
                if !was_open || (clean != last_url && clean.starts_with("http")) {
                    was_open = true;
                    if clean.starts_with("http") {
                        last_url = clean.clone();
                    }
                    let _ = app.emit(
                        "tubing://browser-status",
                        &BrowserStatusEvent {
                            open: true,
                            url: last_url.clone(),
                        },
                    );
                }
            } else if was_open {
                was_open = false;
                let _ = app.emit(
                    "tubing://browser-status",
                    &BrowserStatusEvent {
                        open: false,
                        url: last_url.clone(),
                    },
                );
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let core = AppCore::new(app.handle());
            let conv = ConverterManager::new(core.paths.binaries_dir.clone());
            spawn_stats_ticker(Arc::clone(&core), app.handle().clone());
            spawn_browser_window_poller(app.handle().clone());
            app.manage(core);
            app.manage(conv);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window_control,
            get_bootstrap,
            get_engine_info,
            analyze_link,
            cancel_analyze,
            search_videos,
            enqueue_downloads,
            enqueue_url_list,
            pause_download,
            resume_download,
            remove_download,
            pause_all_downloads,
            resume_all_downloads,
            remove_finished_downloads,
            set_download_limit,
            set_global_speed_limit,
            set_ui_prefs,
            update_preferences,
            add_saved_feed,
            refresh_saved_feed,
            remove_saved_feed,
            remove_history_item,
            clear_completed_history,
            get_conversions,
            start_conversions,
            cancel_conversion,
            clear_finished_conversions,
            pick_download_folder,
            pick_media_files,
            pick_batch_text_file,
            open_downloaded_file,
            show_downloaded_in_folder,
            open_browser_window,
            browser_window_action,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tubing");
}
