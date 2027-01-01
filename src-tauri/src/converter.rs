use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::win32::{clean_display_path, to_long_path, JobObject, CREATE_NO_WINDOW};

static NEXT_CONV_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConvStatus {
    Running,
    Completed,
    Error,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionJob {
    pub id: String,
    pub input_path: String,
    pub file_name: String,
    pub target_format: String, // "mp4" | "mkv" | "webm" | "mov" | "mp3" | "m4a" | "flac" | "wav"
    pub preset_label: String,
    pub progress: f64,
    pub status: ConvStatus,
    pub output_path: Option<String>,
    pub output_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartConversionReq {
    pub input_paths: Vec<String>,
    pub target_format: String,
    pub video_mode: String, // "h264" | "copy" | "vp9"
    pub max_height: Option<u32>,
    pub audio_kbps: u32,
    pub output_dir: Option<String>,
}

pub struct ActiveConv {
    pub job: Arc<JobObject>,
    pub canceled: Arc<AtomicBool>,
}

pub struct ConverterManager {
    pub binaries_dir: PathBuf,
    pub jobs: Mutex<Vec<ConversionJob>>,
    pub active: Mutex<HashMap<String, ActiveConv>>,
}

impl ConverterManager {
    pub fn new(binaries_dir: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            binaries_dir,
            jobs: Mutex::new(Vec::new()),
            active: Mutex::new(HashMap::new()),
        })
    }

    pub fn list(&self) -> Vec<ConversionJob> {
        self.jobs.lock().unwrap().clone()
    }

    pub fn emit(&self, app: &AppHandle) {
        let list = self.list();
        let _ = app.emit("tubing://conversions", &list);
    }

    pub fn start_batch(self: &Arc<Self>, app: &AppHandle, req: StartConversionReq) {
        let mut ids = Vec::new();
        {
            let mut jobs = self.jobs.lock().unwrap();
            for input in &req.input_paths {
                let seq = NEXT_CONV_ID.fetch_add(1, Ordering::SeqCst);
                let id = format!("conv-{seq}");
                let p = Path::new(input);
                let file_name = p
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| input.clone());
                let is_audio_out = matches!(req.target_format.as_str(), "mp3" | "m4a" | "flac" | "wav");
                let preset_label = if is_audio_out {
                    if matches!(req.target_format.as_str(), "flac" | "wav") {
                        format!("{} • Lossless", req.target_format.to_uppercase())
                    } else {
                        format!("{} • {} kbps", req.target_format.to_uppercase(), req.audio_kbps)
                    }
                } else if req.video_mode == "copy" {
                    format!("{} • Stream Copy (Remux)", req.target_format.to_uppercase())
                } else if let Some(h) = req.max_height.filter(|&h| h > 0) {
                    format!("{} • up to {h}p", req.target_format.to_uppercase())
                } else {
                    format!("{} • Original Resolution", req.target_format.to_uppercase())
                };

                jobs.insert(
                    0,
                    ConversionJob {
                        id: id.clone(),
                        input_path: clean_display_path(p),
                        file_name,
                        target_format: req.target_format.clone(),
                        preset_label,
                        progress: 0.0,
                        status: ConvStatus::Running,
                        output_path: None,
                        output_bytes: 0,
                        error: None,
                    },
                );
                ids.push((id, clean_display_path(p)));
            }
        }
        self.emit(app);

        let mgr = Arc::clone(self);
        let app_h = app.clone();
        tauri::async_runtime::spawn(async move {
            for (id, in_path) in ids {
                run_single_conversion(&mgr, &app_h, &id, &in_path, &req).await;
            }
        });
    }

    pub fn cancel(&self, app: &AppHandle, id: &str) {
        if let Some(ac) = self.active.lock().unwrap().get(id) {
            ac.canceled.store(true, Ordering::SeqCst);
            ac.job.kill();
        }
        {
            let mut jobs = self.jobs.lock().unwrap();
            if let Some(j) = jobs.iter_mut().find(|x| x.id == id) {
                if j.status == ConvStatus::Running {
                    j.status = ConvStatus::Canceled;
                }
            }
        }
        self.emit(app);
    }

    pub fn clear_finished(&self, app: &AppHandle) {
        {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.retain(|j| j.status == ConvStatus::Running);
        }
        self.emit(app);
    }
}

async fn run_single_conversion(
    mgr: &Arc<ConverterManager>,
    app: &AppHandle,
    id: &str,
    input_path: &str,
    req: &StartConversionReq,
) {
    // Check if canceled before starting
    {
        let jobs = mgr.jobs.lock().unwrap();
        if !jobs.iter().any(|j| j.id == id && j.status == ConvStatus::Running) {
            return;
        }
    }

    let ffmpeg = mgr.binaries_dir.join("ffmpeg.exe");
    let ffprobe = mgr.binaries_dir.join("ffprobe.exe");
    if !ffmpeg.exists() {
        set_conv_err(mgr, app, id, "Bundled ffmpeg.exe not found.");
        return;
    }

    let in_p = Path::new(input_path);
    let stem = in_p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "converted".into());
    let out_dir = req
        .output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| in_p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(to_long_path(&out_dir));

    let ext = req.target_format.to_lowercase();
    let mut out_path = out_dir.join(format!("{stem}.{ext}"));
    if clean_display_path(&out_path).eq_ignore_ascii_case(&clean_display_path(in_p)) || out_path.exists() {
        out_path = out_dir.join(format!("{stem} (Converted).{ext}"));
        let mut n = 2u32;
        while out_path.exists() {
            out_path = out_dir.join(format!("{stem} (Converted {n}).{ext}"));
            n += 1;
        }
    }

    let duration_sec = probe_duration_sec(&ffprobe, in_p).await.unwrap_or(0.0);

    let job = match JobObject::new() {
        Ok(j) => Arc::new(j),
        Err(e) => {
            set_conv_err(mgr, app, id, &e);
            return;
        }
    };
    let canceled = Arc::new(AtomicBool::new(false));
    mgr.active.lock().unwrap().insert(
        id.to_string(),
        ActiveConv {
            job: Arc::clone(&job),
            canceled: Arc::clone(&canceled),
        },
    );

    let mut cmd = Command::new(&ffmpeg);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .current_dir(&out_dir)
        .arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(clean_display_path(in_p));

    let is_audio_out = matches!(ext.as_str(), "mp3" | "m4a" | "flac" | "wav");
    if is_audio_out {
        cmd.arg("-vn");
        match ext.as_str() {
            "mp3" => {
                cmd.arg("-c:a")
                    .arg("libmp3lame")
                    .arg("-b:a")
                    .arg(format!("{}k", req.audio_kbps));
            }
            "m4a" => {
                cmd.arg("-c:a")
                    .arg("aac")
                    .arg("-b:a")
                    .arg(format!("{}k", req.audio_kbps));
            }
            "flac" => {
                cmd.arg("-c:a").arg("flac");
            }
            "wav" => {
                cmd.arg("-c:a").arg("pcm_s16le");
            }
            _ => {}
        }
    } else if req.video_mode == "copy" {
        cmd.arg("-c").arg("copy");
    } else {
        if let Some(h) = req.max_height.filter(|&h| h > 0) {
            cmd.arg("-vf")
                .arg(format!("scale=-2:'min({h},ih)'"));
        }
        if ext == "webm" || req.video_mode == "vp9" {
            cmd.arg("-c:v")
                .arg("libvpx-vp9")
                .arg("-crf")
                .arg("30")
                .arg("-b:v")
                .arg("0")
                .arg("-c:a")
                .arg("libopus")
                .arg("-b:a")
                .arg("160k");
        } else {
            cmd.arg("-c:v")
                .arg("libx264")
                .arg("-preset")
                .arg("veryfast")
                .arg("-crf")
                .arg("20")
                .arg("-pix_fmt")
                .arg("yuv420p")
                .arg("-c:a")
                .arg("aac")
                .arg("-b:a")
                .arg(format!("{}k", req.audio_kbps.max(192)));
            if ext == "mp4" || ext == "mov" {
                cmd.arg("-movflags").arg("+faststart");
            }
        }
    }

    cmd.arg("-progress")
        .arg("pipe:1")
        .arg("-nostats")
        .arg(clean_display_path(&out_path))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            mgr.active.lock().unwrap().remove(id);
            set_conv_err(mgr, app, id, &format!("Failed to start ffmpeg: {e}"));
            return;
        }
    };
    if let Some(pid) = child.id() {
        let _ = job.assign_pid(pid);
    }

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let err_handle = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut last = String::new();
        while let Ok(Some(l)) = lines.next_line().await {
            if !l.trim().is_empty() {
                last = l.trim().to_string();
            }
        }
        last
    });

    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Some(us_str) = line.trim().strip_prefix("out_time_us=") {
            if duration_sec > 0.0 {
                if let Ok(us) = us_str.trim().parse::<i64>() {
                    if us > 0 {
                        let pct = ((us as f64 / 1_000_000.0) / duration_sec).clamp(0.0, 0.99);
                        {
                            let mut jobs = mgr.jobs.lock().unwrap();
                            if let Some(j) = jobs.iter_mut().find(|x| x.id == id) {
                                j.progress = pct;
                            }
                        }
                        mgr.emit(app);
                    }
                }
            }
        }
    }

    let status = child.wait().await;
    let last_err = err_handle.await.unwrap_or_default();
    mgr.active.lock().unwrap().remove(id);
    drop(job);

    if canceled.load(Ordering::SeqCst) {
        let _ = std::fs::remove_file(to_long_path(&out_path));
        return;
    }

    if status.map(|s| s.success()).unwrap_or(false) && out_path.exists() {
        let bytes = std::fs::metadata(to_long_path(&out_path))
            .map(|m| m.len())
            .unwrap_or(0);
        {
            let mut jobs = mgr.jobs.lock().unwrap();
            if let Some(j) = jobs.iter_mut().find(|x| x.id == id) {
                j.status = ConvStatus::Completed;
                j.progress = 1.0;
                j.output_path = Some(clean_display_path(&out_path));
                j.output_bytes = bytes;
            }
        }
        mgr.emit(app);
    } else {
        let _ = std::fs::remove_file(to_long_path(&out_path));
        let msg = if last_err.is_empty() {
            "FFmpeg conversion failed.".into()
        } else {
            last_err
        };
        set_conv_err(mgr, app, id, &msg);
    }
}

fn set_conv_err(mgr: &ConverterManager, app: &AppHandle, id: &str, msg: &str) {
    {
        let mut jobs = mgr.jobs.lock().unwrap();
        if let Some(j) = jobs.iter_mut().find(|x| x.id == id) {
            j.status = ConvStatus::Error;
            j.error = Some(msg.to_string());
        }
    }
    mgr.emit(app);
}

async fn probe_duration_sec(ffprobe: &Path, input: &Path) -> Option<f64> {
    if !ffprobe.exists() {
        return None;
    }
    let mut cmd = Command::new(ffprobe);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-v")
        .arg("error")
        .arg("-show_entries")
        .arg("format=duration")
        .arg("-of")
        .arg("default=noprint_wrappers=1:nokey=1")
        .arg(clean_display_path(input))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let out = cmd.output().await.ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.trim().parse::<f64>().ok().filter(|&d| d.is_finite() && d > 0.0)
}
