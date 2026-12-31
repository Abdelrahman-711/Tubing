import { useEffect, useState } from "react";
import {
  ArrowDownToLine,
  ListPlus,
  Music,
  Download,
  CircleCheck,
  RefreshCw,
  Globe,
  Settings,
  type LucideIcon,
} from "lucide-react";
import { isTauri } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { useStore, fmtSpeed, fmtBytes, type Page } from "../store";
import { Logo } from "../ui";

export const MENU: { id: Page; label: string; icon: LucideIcon; badge?: "playlists" | "completed" }[] = [
  { id: "downloader", label: "Downloader", icon: Download },
  { id: "playlists", label: "Playlists & Channels", icon: ListPlus, badge: "playlists" },
  { id: "audio", label: "Audio Extractor (MP3)", icon: Music },
  { id: "batch", label: "Batch Download", icon: ArrowDownToLine },
  { id: "completed", label: "Completed", icon: CircleCheck, badge: "completed" },
  { id: "converter", label: "Video Converter", icon: RefreshCw },
  { id: "browser", label: "Built-in Browser", icon: Globe },
  { id: "preferences", label: "Preferences", icon: Settings },
];

export function Sidebar() {
  const { s, d } = useStore();
  const [version, setVersion] = useState("0.1.0");
  useEffect(() => {
    if (isTauri()) getVersion().then(setVersion);
  }, []);

  const usedPct = s.disk.total > 0 ? Math.max(0, Math.min(100, (1 - s.disk.free / s.disk.total) * 100)) : 0;

  return (
    <aside className="relative z-10 flex w-[208px] shrink-0 flex-col border-r border-[var(--divider)] bg-[var(--chrome)]">
      {/* Brand */}
      <div className="flex h-[58px] shrink-0 items-center gap-[10px] border-b border-[var(--divider)] px-[16px]">
        <Logo size={34} />
        <div className="leading-tight">
          <div className="text-[15px] font-semibold tracking-[0.01em]">Tubing</div>
          <div className="mt-[2px] inline-block rounded-[5px] bg-[var(--panel-2)] px-[5px] py-[1px] text-[9.5px] text-[var(--text-2)]">
            v{version}
          </div>
        </div>
      </div>

      {/* Menu */}
      <nav className="flex flex-col gap-[3px] px-[8px] pt-[16px]">
        {MENU.map((m) => {
          const Icon = m.icon;
          const active = s.page === m.id;
          const badgeVal = m.badge ? s.badges[m.badge] : 0;
          return (
            <button
              key={m.id}
              onClick={() => d({ type: "set", patch: { page: m.id } })}
              className={`menu-item text-[12px] ${active ? "active font-medium" : ""}`}
            >
              <Icon size={17} strokeWidth={1.5} className={active ? "text-[#ff6a55]" : "text-[var(--text-2)]"} />
              <span className="flex-1 truncate text-left">{m.label}</span>
              {m.badge && badgeVal > 0 && <span className="badge">{badgeVal}</span>}
            </button>
          );
        })}
      </nav>

      <div className="flex-1" />

      {/* Storage */}
      <div className="mx-[12px] mb-[10px] rounded-[10px] border border-[var(--border)] bg-[var(--panel)] px-[10px] py-[9px] text-[11px]">
        <div className="text-[var(--text-2)]">
          Storage: {s.disk.kind} ({s.disk.drive})
        </div>
        <div className="track my-[7px]">
          <div className="fill" style={{ width: `${usedPct}%` }} />
        </div>
        <div className="text-[var(--text)]">
          {fmtBytes(s.disk.free).replace(".0", "")} / {fmtBytes(s.disk.total).replace(".0", "")} available
        </div>
        <div className="mt-[6px] text-[var(--text-2)]">Download folder:</div>
        <div className="truncate text-[var(--text)]" title={s.folder}>
          {s.folder}
        </div>
      </div>

      {/* Live speed graph (exact same s.globalSpeed source as Footer) */}
      <div className="mx-[12px] mb-[12px] flex h-[46px] items-center gap-2 rounded-[10px] border border-[var(--border)] bg-[var(--panel)] px-[10px]">
        <SpeedGraph data={s.history} />
        <div className="shrink-0 text-[11.5px] font-medium tabular-nums">{fmtSpeed(s.globalSpeed)}</div>
      </div>
    </aside>
  );
}

function SpeedGraph({ data }: { data: number[] }) {
  const W = 100,
    H = 30;
  const samples = data.length >= 2 ? data : [0, 0];
  const max = Math.max(...samples, 1_000_000) * 1.2;
  const pts = samples.map((v, i) => [(i / (samples.length - 1)) * W, H - 1 - (v / max) * (H - 3)] as const);
  let line = `M${pts[0][0]},${pts[0][1].toFixed(2)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i - 1] ?? pts[i],
      p1 = pts[i],
      p2 = pts[i + 1],
      p3 = pts[i + 2] ?? p2;
    const c1x = p1[0] + (p2[0] - p0[0]) / 6,
      c1y = Math.min(H, Math.max(0, p1[1] + (p2[1] - p0[1]) / 6));
    const c2x = p2[0] - (p3[0] - p1[0]) / 6,
      c2y = Math.min(H, Math.max(0, p2[1] - (p3[1] - p1[1]) / 6));
    line += ` C${c1x.toFixed(2)},${c1y.toFixed(2)} ${c2x.toFixed(2)},${c2y.toFixed(2)} ${p2[0].toFixed(2)},${p2[1].toFixed(2)}`;
  }
  return (
    <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="h-[30px] min-w-0 flex-1">
      <defs>
        <linearGradient id="sg-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ff3b4e" stopOpacity="0.45" />
          <stop offset="1" stopColor="#ff3b4e" stopOpacity="0" />
        </linearGradient>
        <linearGradient id="sg-line" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#ff3b4e" />
          <stop offset="1" stopColor="#ff7a45" />
        </linearGradient>
      </defs>
      {[0.25, 0.5, 0.75].map((g) => (
        <line
          key={g}
          x1="0"
          x2={W}
          y1={H * g}
          y2={H * g}
          stroke="currentColor"
          strokeOpacity="0.08"
          strokeWidth="0.5"
          vectorEffect="non-scaling-stroke"
        />
      ))}
      {Array.from({ length: 9 }, (_, i) => (
        <line
          key={i}
          y1="0"
          y2={H}
          x1={(i + 1) * 10}
          x2={(i + 1) * 10}
          stroke="currentColor"
          strokeOpacity="0.06"
          strokeWidth="0.5"
          vectorEffect="non-scaling-stroke"
        />
      ))}
      <path d={`${line} L${W},${H} L0,${H} Z`} fill="url(#sg-fill)" />
      <path d={line} fill="none" stroke="url(#sg-line)" strokeWidth="1.5" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  );
}
