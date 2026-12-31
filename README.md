<div align="center">

<img src="docs/assets/logo.svg" width="88" height="88" alt="Tubing Logo" />

# Tubing

**Modern Windows desktop video downloader, audio extractor, playlist tracker & FFmpeg media converter**  
Built with **Tauri v2**, **Rust**, and **React 19** — powered by bundled **yt-dlp**, **FFmpeg**, and **Deno** with zero external setup.

[![Latest Release](https://img.shields.io/github/v/release/Abdelrahman-711/Tubing?style=flat-square&logo=github&label=Release&color=ff4d4f)](https://github.com/Abdelrahman-711/Tubing/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-0078D4?style=flat-square&logo=windows)](https://github.com/Abdelrahman-711/Tubing/releases/latest)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-f74c00?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black)](https://react.dev/)
[![License: MIT](https://img.shields.io/badge/License-MIT-34d27b?style=flat-square)](LICENSE)

[**⬇ Download MSI Installer (v0.1.0)**](https://github.com/Abdelrahman-711/Tubing/releases/download/v0.1.0/Tubing_0.1.0_x64_en-US.msi) ·
[**All Releases**](https://github.com/Abdelrahman-711/Tubing/releases) ·
[**Features**](#-features) ·
[**Screenshots**](#-screenshots) ·
[**Installation**](#-installation) ·
[**Usage Guide**](#-usage-guide) ·
[**Build from Source**](#️-building-from-source) ·
[**Architecture**](#-architecture) ·
[**FAQ**](#-troubleshooting--faq)

</div>

---

![Tubing — Dark Glass Downloader](docs/screenshots/downloader-dark.png)

---

## ✨ Overview

**Tubing** brings the full power of [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) and [`FFmpeg`](https://ffmpeg.org/) into a fast, native Windows desktop application styled with **Windows DWM Acrylic glassmorphism**. Unlike Electron wrappers, Tubing runs on a lightweight **Rust + Tauri v2** core with native Win32 system integration — delivering instant startup, low memory usage, leak-free child process management, real-time clipboard monitoring, and hardware storage telemetry.

Every release installer is **100% self-contained**: `yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`, `deno.exe` (JavaScript challenge runtime), and the offline WebView2 bootstrapper are bundled directly out of the box.

---

## 🚀 Features

| Module | Highlights |
| :--- | :--- |
| **🎬 4K / 8K Video & Playlist Downloader** | Deep format analysis (`2160p60` 4K UHD, `1440p60` QHD, `1080p60`, HDR), selective playlist episode picker, live total size & duration calculator, embedded SRT subtitles (*English* or *All Languages*), embedded cover art, and original upload date preservation. |
| **⚡ Concurrent Queue & Speed Limiter** | Configurable `1–5` simultaneous `yt-dlp` workers, pause/resume with hidden `.tubing-part` staging folders, global & per-task bandwidth caps (`1 MB/s` – `50 MB/s` or `Unlimited`), one-click retry, and persistent queue state across app restarts. |
| **📺 Playlists & Channels Tracker** | Follow favorite YouTube playlists and channels, check feeds for `+N new` uploads, inspect available formats, or download entire collections into automatically organized playlist subfolders. |
| **🎵 Audio Extractor (Online & Local)** | Extract audio from online video/music links, entire playlists, or local video files (`MP4`, `MKV`, `MOV`, `WEBM`) to **MP3** (`320 / 192 / 128 kbps`), **M4A** (`256 kbps AAC`), **FLAC** (*Lossless*), or **WAV** (*Uncompressed PCM*) with album cover art. |
| **📋 Batch URL Downloader** | Paste multi-line link lists or import `.txt` files (with `#` / `;` comment support and automatic deduplication) to queue dozens of videos and playlists in one action. |
| **🔄 Local Video & Audio Converter** | Bundled **FFmpeg** media converter supporting instant lossless stream-copy remuxing (`MKV` ↔ `MP4` with zero re-encoding) and full transcoding (`MP4 H.264 + AAC`, `WEBM VP9 + Opus`, `MOV`, `MP3`, `WAV`) with resolution presets (`4K`, `1080p`, `720p`, `480p`). |
| **🌐 Built-in Browser & Discovery** | In-app YouTube video search & topic discovery grid, plus an interactive browser window (*YouTube*, *YouTube Music*, *Vimeo*, *Twitch*, *SoundCloud*, *Dailymotion*) with a floating **`⬇ Send to Tubing`** button injected onto every page. |
| **🪟 Native Windows 10 / 11 Integration** | Windows DWM Acrylic blur (**Dark Glass** & **Light Glass** themes with adjustable 0–100% desktop translucency), Win32 clipboard link auto-detection, SSD/HDD detection via `IOCTL_STORAGE_QUERY_PROPERTY`, live download speed sparkline, Win32 JobObjects (`KILL_ON_JOB_CLOSE`), and extended long-path (`\\?\`) Unicode support. |

---

## 📸 Screenshots

### Dark Glass & Light Glass Themes

| Dark Glass (Default) | Light Glass |
| :---: | :---: |
| ![Dark Glass Theme](docs/screenshots/downloader-dark.png) | ![Light Glass Theme](docs/screenshots/downloader-light.png) |

### Playlists & Channels Tracker

Follow playlists and channels, spot newly published videos (`+N new`), and queue full collections in one click.

![Playlists & Channels](docs/screenshots/playlists.png)

### Audio Extractor (Online URLs & Local Video Files)

Rip online music/playlists or extract lossless `FLAC` / `WAV` / `320 kbps MP3` / `256 kbps M4A` audio tracks from local videos using bundled FFmpeg.

![Audio Extractor](docs/screenshots/audio-extractor.png)

### Local Video & Audio Converter (Bundled FFmpeg)

Remux `MKV` / `MP4` containers instantaneously without quality loss, or transcode and downscale local media files.

![Video Converter](docs/screenshots/video-converter.png)

### Built-in Browser & Video Discovery

Search YouTube directly inside Tubing or launch the synced interactive browser window with one-click **`⬇ Send to Tubing`** page capture.

![Built-in Browser & Discovery](docs/screenshots/browser-discovery.png)

### Preferences & Bundled Engine Diagnostics

Customize Acrylic window translucency, concurrent worker slots, default formats, playlist subfolders, and inspect bundled binary versions.

![Preferences & Engine Diagnostics](docs/screenshots/preferences.png)

---

## 📦 Installation

### Option 1 — Prebuilt Windows Installer (Recommended)

1. Download [**`Tubing_0.1.0_x64_en-US.msi`**](https://github.com/Abdelrahman-711/Tubing/releases/download/v0.1.0/Tubing_0.1.0_x64_en-US.msi) (`476 MB`) directly — or browse all assets on the [**Releases**](https://github.com/Abdelrahman-711/Tubing/releases/tag/v0.1.0) page.
2. *(Optional)* Verify the installer SHA-256 checksum in PowerShell against the hash published in the release notes:
   ```powershell
   Get-FileHash -Algorithm SHA256 .\Tubing_0.1.0_x64_en-US.msi
   ```
3. Run **`Tubing_0.1.0_x64_en-US.msi`** and follow the setup wizard.
   > **Note on Windows SmartScreen:** Because open-source builds are not signed with a paid EV Authenticode certificate, Windows Defender SmartScreen may show *"Windows protected your PC"* on first launch. Click **More info** → **Run anyway**.
4. Launch **Tubing** from the Start Menu or Desktop shortcut — **no Python, FFmpeg, or CLI installation is needed**.

#### System Requirements
- **OS:** Windows 10 (version 1809 / build 17763 or newer) or Windows 11 (`x64`)
- **Disk Space:** ~500 MB installed (includes self-contained `yt-dlp`, `FFmpeg`, `FFprobe`, `Deno`, and offline WebView2 runtime)

---

## 📖 Usage Guide

### 1. Downloading a Video or Playlist
1. Paste any video or playlist URL into the **Downloader** link bar (or type keywords into the top **Search / link** bar and pick a result) and click **Analyze Link**.
2. Tubing inspects available resolutions, frame rates, audio streams, and subtitles:
   - Choose your **Video** resolution (e.g., `MP4 • 4K UHD (2160p60)`), **Audio** bitrate (`320 / 192 / 128 kbps`), and **Subtitles** mode (`English (SRT) • Embed`, `All Languages (SRT) • Embed`, or `No subtitles`).
   - For playlists, click **`Videos (N/M)`** in the top-right of the analysis card to cherry-pick individual episodes, or toggle **Download entire playlist**.
   - Optionally enable **Extract audio only**, **Include thumbnails**, or **Keep original upload date**.
3. Click **Download Video / Download Playlist** to begin immediately, or **+ Add to Queue** to stage tasks without starting them.

### 2. Automatic Clipboard Link Detection
- Click the **Auto-detect clipboard** chip inside the URL input bar (or enable it permanently in **Preferences**).
- Whenever you copy a supported media URL anywhere in Windows while Tubing is running, Tubing detects the Win32 clipboard sequence update, loads the URL, and begins format analysis automatically (without interrupting you if you are typing in an input field).

### 3. Speed Limiting & Queue Controls
- **Global Speed Limit:** Click **Speed limiter** in the top bar to throttle aggregate bandwidth across all active downloads (`1 MB/s`, `2 MB/s`, `5 MB/s`, `10 MB/s`, `25 MB/s`, `50 MB/s`, or `Unlimited`).
- **Per-Task Speed Limit:** Hover any active download row and click the **Gauge** icon to cap that single download independently.
- **Pause & Resume:** Pausing cleanly terminates the worker via Win32 JobObjects while keeping partial fragments inside a hidden `.tubing-part` subfolder so resuming picks up right where it left off.

### 4. Extracting Audio (Online & Local)
- Open **Audio Extractor (MP3)** in the sidebar:
  - **Online:** Paste a video, music track, or playlist link, select **MP3** (`320 / 192 / 128 kbps`), **M4A** (`256 kbps`), **FLAC** (`Lossless`), or **WAV** (`PCM`), and click **Extract Audio**.
  - **Local Files:** Click **Select Video Files...** to pick any `MP4`, `MKV`, `MOV`, or `WEBM` files on your PC and extract clean audio tracks via bundled FFmpeg.

### 5. Batch Downloading from URL Lists
- Open **Batch Download** in the sidebar.
- Paste multiple URLs (one per line), click **Paste Clipboard**, or click **Import .txt...** to load a text file (lines starting with `#` or `;` are ignored and duplicate links are filtered out automatically).
- Choose your target quality preset and click **Download All**.

### 6. Local Video Remuxing & Conversion
- Open **Video Converter** in the sidebar and click **Add Media Files...**.
- Choose an **Output** preset:
  - *Instant Lossless Remux:* `MKV • Instant Remux (No Re-encode)` or `MP4 • Instant Remux (Stream Copy)` repackages streams in seconds with zero quality loss.
  - *Full Transcode:* `MP4 • H.264 + AAC (Universal)`, `WEBM • VP9 + Opus`, `MOV • H.264 + AAC`, `MP3`, or `WAV`, with optional resolution downscaling (`2160p`, `1080p`, `720p`, `480p`).
- Click **Convert** and monitor real-time FFmpeg progress.

### 7. Built-in Browser & Floating Capture Button
- Open **Built-in Browser** in the sidebar to search YouTube topics directly in a 2-column grid with instant **Analyze**, **MP4**, **MP3**, and **Watch** actions.
- Click **Open Interactive Browser** (or any quick-launch chip: *YouTube*, *YouTube Music*, *Vimeo*, *Twitch*, *SoundCloud*, *Dailymotion*) to browse full sites in a synced secondary window. Click the floating **`⬇ Send to Tubing`** pill in the bottom-right corner of any webpage to send that media URL straight to Tubing's analyzer.

---

## 🛠️ Building from Source

### Prerequisites
- **Windows 10 / 11 (`x64`)**
- [**Node.js**](https://nodejs.org/) `v20+` and `npm`
- [**Rust**](https://rustup.rs/) stable toolchain (`x86_64-pc-windows-msvc`, Rust 2024 edition / `rustc 1.85+`)
- [**Visual Studio C++ Build Tools**](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (*"Desktop development with C++"* workload + Windows 10/11 SDK)
- [**Python 3.11+**](https://www.python.org/) *(used in `tauri dev` mode and if building standalone `yt-dlp.exe` from source)*

### Step-by-Step Setup (PowerShell)

1. **Clone Tubing (and optionally `yt-dlp` next to it for editable dev / source builds):**
   ```powershell
   git clone https://github.com/Abdelrahman-711/Tubing.git
   git clone https://github.com/yt-dlp/yt-dlp.git
   cd Tubing
   ```

2. **Fetch & SHA-256-verify bundled `ffmpeg.exe`, `ffprobe.exe`, and `deno.exe`:**
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\fetch-tools.ps1
   ```
   This downloads official builds from [`yt-dlp/FFmpeg-Builds`](https://github.com/yt-dlp/FFmpeg-Builds) and [`denoland/deno`](https://github.com/denoland/deno), verifies their SHA-256 checksums, and installs them into `src-tauri\binaries\`.

3. **Set up `yt-dlp` for Development & Production Bundling:**
   - **For `npm run tauri dev`** (creates `.venv` in the repo root with `yt-dlp[default]` installed from `..\yt-dlp`):
     ```powershell
     powershell -ExecutionPolicy Bypass -File .\scripts\setup-dev.ps1
     ```
     *(Tip: If you don't have a sibling `..\yt-dlp` clone, you can alternatively run `python -m venv .venv` and `.\.venv\Scripts\pip install "yt-dlp[default]"`.)*
   - **For `npm run tauri build`** (places standalone `yt-dlp.exe` in `src-tauri\binaries\yt-dlp.exe`):
     ```powershell
     # Option A: Build standalone yt-dlp.exe cleanly from sibling ..\yt-dlp source via PyInstaller
     powershell -ExecutionPolicy Bypass -File .\scripts\build-ytdlp.ps1

     # Option B: Or download the official prebuilt yt-dlp.exe release directly
     Invoke-WebRequest -Uri "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe" -OutFile "src-tauri\binaries\yt-dlp.exe"
     ```

4. **Install frontend packages:**
   ```powershell
   npm install
   ```

5. **Launch in hot-reload development mode:**
   ```powershell
   npm run tauri dev
   ```

6. **Compile the production Windows `.msi` installer:**
   ```powershell
   npm run tauri build
   ```
   The finished offline installer is output to:
   ```text
   src-tauri\target\release\bundle\msi\Tubing_0.1.0_x64_en-US.msi
   ```

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph UI["Frontend (React 19 + TypeScript + Tailwind v4)"]
        Store["StoreProvider\n(src/store.tsx)"]
        Pages["8 Feature Views\nDownloader • Playlists • Audio\nBatch • Completed • Converter\nBrowser • Preferences"]
        Pages <--> Store
    end

    subgraph IPC["Tauri v2 Bridge"]
        Cmd["#[tauri::command] RPC"]
        Evt["tubing://* Real-Time Events"]
    end

    subgraph Core["Rust Backend (src-tauri/src/)"]
        Engine["engine.rs\nFormat Analyzer & Async Queue"]
        Conv["converter.rs\nFFmpeg Remux & Transcode Pool"]
        Set["settings.rs\nAtomic JSON Persistence"]
        Win["win32.rs\nClipboard • IOCTL Disk • JobObjects\nIpHelper Net • Shell Explorer"]
    end

    subgraph Bin["Bundled Engine (src-tauri/binaries/)"]
        Y["yt-dlp.exe"]
        F["ffmpeg.exe / ffprobe.exe"]
        D["deno.exe"]
    end

    Store -- "invoke()" --> Cmd --> Engine & Conv & Set & Win
    Engine & Conv & Win -- "emit()" --> Evt --> Store
    Engine --> Y & F & D
    Conv --> F
```

### Project Layout

```text
Tubing/
├── docs/
│   ├── assets/logo.svg              # Vector application mark
│   └── screenshots/                 # High-resolution UI screenshots
├── scripts/
│   ├── fetch-tools.ps1              # Downloads & SHA-256 verifies FFmpeg, FFprobe & Deno
│   ├── setup-dev.ps1                # Bootstraps local .venv with yt-dlp[default] for dev mode
│   └── build-ytdlp.ps1              # Builds standalone yt-dlp.exe from clean git archive
├── src/                             # React 19 + TypeScript + Tailwind CSS v4 frontend
│   ├── components/                  # Modular views & custom frameless Windows chrome
│   │   ├── TitleBar.tsx             # Native Rust-driven window drag & Fluent caption controls
│   │   ├── Sidebar.tsx              # Navigation, SSD telemetry card & SVG speed sparkline
│   │   ├── TopBar.tsx               # YouTube search popover, global speed limiter & theme toggle
│   │   ├── UrlCard.tsx              # Link input, clipboard auto-detect toggle & cancelable analyzer
│   │   ├── PlaylistCard.tsx         # Format/audio/subtitle selectors & selective playlist picker
│   │   ├── DownloadsCard.tsx        # Active queue rows, per-task speed cap, pause/resume/retry
│   │   ├── PlaylistsPage.tsx        # Saved playlists & channels tracker
│   │   ├── AudioExtractorPage.tsx   # Online & local FFmpeg audio extractor
│   │   ├── BatchDownloadPage.tsx    # Multi-URL & .txt batch importer
│   │   ├── CompletedPage.tsx        # Searchable download history & missing-file cleaner
│   │   ├── ConverterPage.tsx        # Local FFmpeg remuxer & video/audio transcoder
│   │   ├── BrowserPage.tsx          # Video discovery grid & synced browser window controller
│   │   └── PreferencesPage.tsx      # Translucency slider, defaults & bundled engine diagnostics
│   ├── App.tsx                      # Root shell, modal dialog input guard & toast notifications
│   ├── store.tsx                    # Central state reducer, Tauri IPC actions & event listeners
│   ├── ui.tsx                       # Reusable glassmorphism Select, Popover, Checkbox & MediaThumb
│   └── styles.css                   # Dark/Light Glass design tokens & DWM Acrylic backdrop layers
└── src-tauri/                       # Rust native core (Tauri v2, Tokio, windows-sys)
    ├── binaries/                    # Bundled yt-dlp.exe, ffmpeg.exe, ffprobe.exe, deno.exe (gitignored)
    ├── icons/                       # Multi-DPI ICO, PNG, ICNS & Windows Store tile icons
    ├── src/
    │   ├── lib.rs                   # Tauri command handlers & injected browser "Send to Tubing" JS
    │   ├── engine.rs                # yt-dlp process orchestration, format sampling & queue semaphore
    │   ├── converter.rs             # FFprobe duration parser & live FFmpeg progress streaming
    │   ├── settings.rs              # Atomic state persistence (queue, feeds, history, preferences)
    │   └── win32.rs                 # Win32 APIs: JobObjects, Clipboard, IOCTL SSD, Shell, Long Paths
    ├── Cargo.toml                   # Rust crate manifest & LTO release optimizations
    └── tauri.conf.json              # Frameless Acrylic window config & offline MSI bundler settings
```

### Data & Storage Locations
- **Default Download Folder:** `%USERPROFILE%\Downloads\Tubing` (customizable anytime; playlists optionally create named subfolders).
- **In-Progress Fragments:** Stored inside a hidden `.tubing-part` subfolder within the target directory so Windows Explorer stays clean until final stream merging completes.
- **Persistent App State:** Saved atomically via write-then-rename in `%APPDATA%\com.tubing.app\` (preserves your download queue, completed history, followed playlists/channels, speed limits, and UI theme across sessions).

---

## ❓ Troubleshooting & FAQ

<details>
<summary><strong>Windows Defender SmartScreen shows a warning when running the MSI installer</strong></summary>

Tubing is a free, open-source project and its installer is not signed with a commercial EV code-signing certificate. Click **More info** → **Run anyway**, or verify the SHA-256 hash against the GitHub Release notes—or [build the MSI yourself from source](#️-building-from-source).
</details>

<details>
<summary><strong>How do I check or update the bundled <code>yt-dlp</code> / <code>FFmpeg</code> / <code>Deno</code> binaries?</strong></summary>

Open **Preferences** → scroll down to **Engine & Bundled Binaries** to inspect the active `yt-dlp`, `FFmpeg`, and `Deno` versions and engine path. Because video platforms evolve frequently, you can drop an updated official `yt-dlp.exe` into `<InstallDir>\binaries\yt-dlp.exe` at any time without waiting for a new Tubing release.
</details>

<details>
<summary><strong>What happens to running downloads if I close Tubing or restart Windows?</strong></summary>

All child `yt-dlp` and `ffmpeg` processes are bound to a Win32 JobObject (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), guaranteeing zero background zombie processes when Tubing closes. Active tasks are automatically transitioned to **Paused** in Tubing's persistent state, with partial fragments intact in `.tubing-part`, ready to resume on next launch.
</details>

<details>
<summary><strong>Why is the MSI installer ~476 MB?</strong></summary>

Tubing ships as a **true zero-dependency offline installer**: it bundles full GPL `ffmpeg.exe` + `ffprobe.exe` (with all codecs for 4K HDR/VP9/AV1/FLAC/MP3 muxing and transcoding), `deno.exe` (for modern JavaScript signature extraction), standalone `yt-dlp.exe`, and Microsoft's offline WebView2 installer so it works immediately on freshly installed Windows systems.
</details>

---

## 🤝 Contributing

Contributions, bug reports, and feature ideas are welcome! Please read [**CONTRIBUTING.md**](CONTRIBUTING.md) for development setup details and pull request guidelines, and check [**CHANGELOG.md**](CHANGELOG.md) for release history.

---

## 🙏 Acknowledgements

- [**yt-dlp**](https://github.com/yt-dlp/yt-dlp) — Media extraction engine
- [**FFmpeg**](https://ffmpeg.org/) & [**yt-dlp/FFmpeg-Builds**](https://github.com/yt-dlp/FFmpeg-Builds) — Audio/video muxing, remuxing, and transcoding
- [**Deno**](https://deno.com/) — JavaScript runtime used by `yt-dlp` extractors
- [**Tauri**](https://v2.tauri.app/) — Rust-powered native desktop framework

---

## 📄 License

Tubing's source code is licensed under the [**MIT License**](LICENSE).  
Prebuilt release installers bundle unmodified third-party binaries ([`yt-dlp`](https://github.com/yt-dlp/yt-dlp/blob/master/LICENSE) under The Unlicense, [`Deno`](https://github.com/denoland/deno/blob/main/LICENSE.md) under MIT, and [`FFmpeg`](https://github.com/yt-dlp/FFmpeg-Builds) under GPLv3), each governed by their respective upstream licenses.
