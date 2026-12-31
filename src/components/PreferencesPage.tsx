import { useEffect, useState } from "react";
import { Settings, FolderOpen, Cpu, Sliders } from "lucide-react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { useStore } from "../store";
import { Select, Checkbox } from "../ui";
import { LIMIT_PRESETS, limitLabel } from "./TopBar";

interface EngineDiag {
  ytdlpMode: string;
  ytdlpPath: string;
  ytdlpVersion: string;
  ffmpegVersion: string;
  denoVersion: string;
}

const RES_DEFAULTS = [
  { label: "4K UHD (2160p)", h: 2160 },
  { label: "QHD (1440p)", h: 1440 },
  { label: "Full HD (1080p)", h: 1080 },
  { label: "HD (720p)", h: 720 },
  { label: "SD (480p)", h: 480 },
];

const AUDIO_DEFAULTS = [
  { label: "320 kbps (High Quality)", kbps: 320 },
  { label: "192 kbps (Standard)", kbps: 192 },
  { label: "128 kbps (Compact)", kbps: 128 },
];

export function PreferencesPage() {
  const { s, act } = useStore();
  const p = s.preferences;
  const [diag, setDiag] = useState<EngineDiag | null>(null);

  useEffect(() => {
    if (isTauri()) {
      invoke<EngineDiag>("get_engine_info").then(setDiag).catch(() => {});
    }
  }, []);

  // Convert backdrop opacity (0.00 = 100% translucent .. 1.00 = 0% translucent) into intuitive "Translucency %"
  const translucencyPct = Math.round((1 - p.glassOpacity) * 100);

  return (
    <div className="scroll-thin flex min-h-0 flex-1 flex-col gap-[12px] overflow-y-auto pb-[14px] pr-1">
      {/* Appearance & Desktop Glass Translucency */}
      <section className="glass flex flex-col gap-3.5 p-[16px]">
        <div className="flex items-center gap-2 text-[14.5px] font-semibold">
          <Sliders size={16} className="text-[#ff6a55]" />
          <span>Appearance & Desktop Translucency</span>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="flex items-center justify-between gap-3">
            <div>
              <div className="text-[12.5px] font-medium">Theme</div>
              <div className="text-[11.5px] text-[var(--text-2)]">Glassmorphism color palette</div>
            </div>
            <Select
              value={s.theme === "dark" ? "Dark Glass (Default)" : "Light Glass"}
              options={["Dark Glass (Default)", "Light Glass"]}
              onChange={(v) => act.setTheme(v.startsWith("Light") ? "light" : "dark")}
              className="w-[185px]"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between text-[12.5px]">
              <span className="font-medium">Window Translucency (Acrylic Glass)</span>
              <span className="tabular-nums text-[#ff8a70]">{translucencyPct}% desktop visible</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              step={1}
              value={translucencyPct}
              onChange={(e) => {
                const pct = Number(e.target.value);
                const alpha = Math.max(0, Math.min(1, Number((1 - pct / 100).toFixed(2))));
                act.updatePreferences({ glassOpacity: alpha });
              }}
              className="accent-[#ff5a4a]"
            />
            <div className="flex justify-between text-[10.5px] text-[var(--text-3)]">
              <span>More solid</span>
              <span>More desktop blur</span>
            </div>
          </div>
        </div>
      </section>

      {/* Downloads, Folder & Queue */}
      <section className="glass flex flex-col gap-3.5 p-[16px]">
        <div className="flex items-center gap-2 text-[14.5px] font-semibold">
          <FolderOpen size={16} className="text-[#ff6a55]" />
          <span>Storage, Queue & Speed</span>
        </div>

        <div className="flex items-center gap-2.5">
          <span className="w-[140px] shrink-0 text-[12.5px] text-[var(--text-2)]">Download folder:</span>
          <div className="field flex h-[30px] min-w-0 flex-1 items-center px-3 text-[12.5px]">
            <span className="truncate">{s.folder}</span>
          </div>
          <button className="btn-ghost h-[30px] px-3 text-[12px]" onClick={act.pickFolder}>
            Change...
          </button>
        </div>

        <div className="grid grid-cols-1 gap-4 pt-1 md:grid-cols-2">
          <div className="flex items-center justify-between gap-3">
            <div>
              <div className="text-[12.5px] font-medium">Concurrent Downloads</div>
              <div className="text-[11.5px] text-[var(--text-2)]">Simultaneous active yt-dlp workers</div>
            </div>
            <Select
              value={`${p.maxConcurrent} concurrent`}
              options={["1 concurrent", "2 concurrent", "3 concurrent", "4 concurrent", "5 concurrent"]}
              onChange={(v) => act.updatePreferences({ maxConcurrent: parseInt(v, 10) || 3 })}
              className="w-[155px]"
            />
          </div>

          <div className="flex items-center justify-between gap-3">
            <div>
              <div className="text-[12.5px] font-medium">Global Speed Limit</div>
              <div className="text-[11.5px] text-[var(--text-2)]">Shared across active downloads</div>
            </div>
            <Select
              value={limitLabel(s.globalLimit)}
              options={LIMIT_PRESETS.map(limitLabel)}
              onChange={(lbl) => {
                const idx = LIMIT_PRESETS.findIndex((l) => limitLabel(l) === lbl);
                act.setGlobalLimit(idx >= 0 ? LIMIT_PRESETS[idx] : null);
              }}
              className="w-[155px]"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-6 pt-1">
          <Checkbox
            label="Save playlists into named subfolders"
            checked={p.playlistSubfolders}
            onChange={(v) => act.updatePreferences({ playlistSubfolders: v })}
          />
          <Checkbox
            label="Auto-detect newly copied links in clipboard"
            checked={s.autoClipboard}
            onChange={(v) => act.setAutoClipboard(v)}
          />
        </div>
      </section>

      {/* Default Format Options */}
      <section className="glass flex flex-col gap-3.5 p-[16px]">
        <div className="flex items-center gap-2 text-[14.5px] font-semibold">
          <Settings size={16} className="text-[#ff6a55]" />
          <span>Default Media Preferences</span>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="flex items-center justify-between gap-3">
            <span className="text-[12.5px]">Preferred Video Resolution</span>
            <Select
              value={RES_DEFAULTS.find((r) => r.h === p.defaultHeight)?.label ?? RES_DEFAULTS[0].label}
              options={RES_DEFAULTS.map((r) => r.label)}
              onChange={(lbl) => {
                const r = RES_DEFAULTS.find((x) => x.label === lbl);
                if (r) act.updatePreferences({ defaultHeight: r.h });
              }}
              className="w-[180px]"
            />
          </div>

          <div className="flex items-center justify-between gap-3">
            <span className="text-[12.5px]">Preferred MP3 Bitrate</span>
            <Select
              value={AUDIO_DEFAULTS.find((a) => a.kbps === p.defaultAudioKbps)?.label ?? AUDIO_DEFAULTS[0].label}
              options={AUDIO_DEFAULTS.map((a) => a.label)}
              onChange={(lbl) => {
                const a = AUDIO_DEFAULTS.find((x) => x.label === lbl);
                if (a) act.updatePreferences({ defaultAudioKbps: a.kbps });
              }}
              className="w-[195px]"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-6 pt-1">
          <Checkbox
            label="Embed subtitles into video by default"
            checked={p.defaultEmbedSubs}
            onChange={(v) => act.updatePreferences({ defaultEmbedSubs: v })}
          />
          <Checkbox
            label="Embed cover thumbnail into video/MP3 by default"
            checked={p.defaultEmbedThumbnail}
            onChange={(v) => act.updatePreferences({ defaultEmbedThumbnail: v })}
          />
          <Checkbox
            label="Keep original upload date by default"
            checked={p.defaultKeepDate}
            onChange={(v) => act.updatePreferences({ defaultKeepDate: v })}
          />
        </div>
      </section>

      {/* Bundled Engine Diagnostics */}
      <section className="glass flex flex-col gap-2.5 p-[16px]">
        <div className="flex items-center gap-2 text-[14.5px] font-semibold">
          <Cpu size={16} className="text-[#34d27b]" />
          <span>Engine & Bundled Binaries</span>
        </div>
        {diag ? (
          <div className="grid grid-cols-1 gap-1.5 text-[12px] text-[var(--text-2)] md:grid-cols-2">
            <div>
              <span className="text-[var(--text)]">yt-dlp Engine:</span> {diag.ytdlpMode} (v{diag.ytdlpVersion})
            </div>
            <div className="truncate" title={diag.ytdlpPath}>
              <span className="text-[var(--text)]">Engine Path:</span> {diag.ytdlpPath}
            </div>
            <div className="truncate" title={diag.ffmpegVersion}>
              <span className="text-[var(--text)]">FFmpeg:</span> {diag.ffmpegVersion}
            </div>
            <div className="truncate" title={diag.denoVersion}>
              <span className="text-[var(--text)]">Deno JS Runtime:</span> {diag.denoVersion}
            </div>
          </div>
        ) : (
          <div className="text-[12px] text-[var(--text-2)]">Checking bundled tool versions...</div>
        )}
      </section>
    </div>
  );
}
