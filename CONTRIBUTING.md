# Contributing to Tubing

Thank you for your interest in contributing to **Tubing**! Whether you are fixing a bug, improving documentation, or proposing a new media workflow, this guide will help you get started smoothly.

---

## Development Environment Setup

### 1. Prerequisites
- **Windows 10 (1809+) or Windows 11 (`x64`)**
- **Node.js `20+`** and `npm`
- **Rust stable** (`x86_64-pc-windows-msvc`, Rust 2024 edition / `rustc 1.85+`)
- **Visual Studio C++ Build Tools** (*Desktop development with C++* + Windows SDK)
- **Python `3.11+`** (used to run `yt-dlp` inside `.venv` during `tauri dev`)

### 2. Bootstrapping Local Binaries & Virtual Environment

Clone Tubing and fetch the required media binaries (`ffmpeg.exe`, `ffprobe.exe`, `deno.exe`):

```powershell
git clone https://github.com/Abdelrahman-711/Tubing.git
cd Tubing

# Downloads & SHA-256-verifies FFmpeg, FFprobe, and Deno into src-tauri/binaries/
powershell -ExecutionPolicy Bypass -File .\scripts\fetch-tools.ps1
```

Next, set up the Python `.venv` used by debug builds (`npm run tauri dev`):

```powershell
# If you have a sibling ../yt-dlp repository cloned:
powershell -ExecutionPolicy Bypass -File .\scripts\setup-dev.ps1

# Or directly from PyPI without a sibling yt-dlp clone:
python -m venv .venv
.\.venv\Scripts\pip install -U pip "yt-dlp[default]"
```

For production builds (`npm run tauri build`), ensure `src-tauri\binaries\yt-dlp.exe` exists:

```powershell
# Build from a clean git archive of ../yt-dlp:
powershell -ExecutionPolicy Bypass -File .\scripts\build-ytdlp.ps1

# Or download the official standalone yt-dlp.exe binary:
Invoke-WebRequest -Uri "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe" -OutFile "src-tauri\binaries\yt-dlp.exe"
```

### 3. Running & Verifying Changes

```powershell
# Install frontend packages
npm install

# Run full desktop app with Vite HMR + Rust debug core
npm run tauri dev

# Verify frontend TypeScript & Vite bundle
npm run build

# Verify Rust backend compilation
cargo check --manifest-path src-tauri/Cargo.toml
```

---

## Coding Guidelines

- **Frontend (`src/`):**
  - TypeScript strict mode (`noUnusedLocals`, `noUnusedParameters`) must pass cleanly via `npm run build`.
  - Use CSS theme tokens (`var(--panel)`, `var(--border)`, `var(--text)`, `var(--text-2)`) from `src/styles.css` so components look crisp in both **Dark Glass** and **Light Glass** themes.
- **Rust Backend (`src-tauri/src/`):**
  - Spawned external processes (`yt-dlp`, `ffmpeg`, `ffprobe`) must always set `.creation_flags(CREATE_NO_WINDOW)` and attach long-lived download/conversion workers to a `win32::JobObject` so closing Tubing never leaves orphaned background processes.
  - File system helpers touching user download paths should normalize through `win32::to_long_path` (`\\?\`) to avoid Windows `MAX_PATH` (260-character) failures on long video titles.
  - Never commit `.exe` binaries under `src-tauri/binaries/` to git.

---

## Pull Request Process

1. Fork the repository and create a descriptive feature or fix branch (`feat/opus-preset`, `fix/playlist-subfolder-sanitize`).
2. Test your changes in both **Dark Glass** and **Light Glass** themes if modifying the UI.
3. Ensure `npm run build` and `cargo check --manifest-path src-tauri/Cargo.toml` succeed with zero errors.
4. Open a Pull Request describing what changed, why, and include screenshots for visual changes.
