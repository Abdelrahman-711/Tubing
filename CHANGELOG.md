# Changelog

All notable changes to **Tubing** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.1] - 2027-01-01

### Fixed
- **Fresh Windows 10/11 MP4 Codec Compatibility:** Excluded `AV1` (`av01`) video and `Opus`-in-MP4 audio when muxing `.mp4` downloads, preferring `H.264` (`avc1`) + `AAC` (`mp4a`) over direct HTTPS (and inbox-decodable `VP9` + `AAC` for `1440p`/`2160p` 4K). Fixes `.mp4` files appearing as corrupted/unplayable (`0xC00D5212`) in Windows Media Player on fresh Windows PCs without Microsoft Store codec packs.
- **Subtitle `HTTP Error 429` Download Abort:** Filtered out YouTube's ~150 `tlang=` machine-translated `automatic_captions` entries during link analysis, prevented non-English videos from auto-selecting `All Languages` auto-caption blasts, and added an automatic retry-without-subtitles fallback if `timedtext` rate-limits caption fetching.
- **Bundled `curl_cffi` TLS Browser Impersonation:** Packaged `curl_cffi` inside standalone `yt-dlp.exe` (`scripts/build-ytdlp.ps1`) so extractors requiring Chrome/Safari TLS impersonation succeed on fresh machines.
- **Safe Subprocess Working Directories:** Explicitly set writable working directories (`%TEMP%` / output directory) on spawned `yt-dlp` and `ffmpeg` child processes when installed under read-only `C:\Program Files\Tubing`.

## [0.1.0] - 2026-12-31

### Added
- **Downloader & Smart Format Analyzer:** Deep link & playlist analysis up to 4K UHD (`2160p60`), selective playlist episode picker, live size & duration calculator, embedded SRT subtitles (*English* or *All Languages*), embedded cover thumbnails, and original upload date preservation.
- **Concurrent Download Engine:** Multi-worker async Tokio queue (`1–5` concurrent workers), pause/resume with hidden `.tubing-part` fragment staging, global & per-task speed limiters (`1 MB/s` – `50 MB/s`), error retry, and atomic JSON state persistence.
- **Playlists & Channels Tracker:** Follow YouTube playlists and channels, check all feeds for `+N new` uploads, and download entire lists into organized playlist subfolders.
- **Audio Extractor (Online & Local):** Extract audio from URLs, playlists, or local video files to `MP3` (`320 / 192 / 128 kbps`), `M4A` (`256 kbps AAC`), `FLAC` (*Lossless*), and `WAV` (*PCM*) with embedded album art.
- **Batch URL Downloader:** Multi-line URL pasting and `.txt` list importing with `#` / `;` comment filtering, URL deduplication, and playlist expansion.
- **Local Video & Audio Converter:** Bundled `FFmpeg` lossless container remuxing (`MKV` / `MP4` stream copy) and transcoding (`MP4 H.264+AAC`, `WEBM VP9+Opus`, `MOV`, `MP3`, `WAV`) with resolution downscaling presets.
- **Built-in Browser & Video Discovery:** In-app YouTube search & topic discovery grid plus an interactive secondary browser window with an injected floating `⬇ Send to Tubing` capture button.
- **Native Windows 10/11 Integration:** Custom frameless Windows DWM Acrylic UI (**Dark Glass** & **Light Glass** themes with adjustable translucency slider), Win32 clipboard sequence link auto-detection, SSD/HDD storage bar via `IOCTL_STORAGE_QUERY_PROPERTY`, live download throughput sparkline, Win32 JobObjects child process cleanup, and extended long-path (`\\?\`) Unicode support.
- **Self-Contained Offline MSI Installer:** Bundled `yt-dlp` (`2026.12.12`), `FFmpeg` / `FFprobe` (`N-131221-gcf5d3bd7cd-20261230`), `Deno` (`2.9.10`), and offline WebView2 bootstrapper.

[0.1.0]: https://github.com/Abdelrahman-711/Tubing/releases/tag/v0.1.0
