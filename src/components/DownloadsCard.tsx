import { useRef, useState, type ReactNode } from "react";
import {
  Pause,
  Play,
  Trash2,
  X,
  Gauge,
  Loader,
  CircleCheck,
  RotateCcw,
  AlertTriangle,
} from "lucide-react";
import { useStore, counts, fmtBytes, fmtEta, fmtSpeed, type Download } from "../store";
import { MediaThumb, Popover, MenuOption } from "../ui";
import { LIMIT_PRESETS, limitLabel } from "./TopBar";

export function DownloadsCard() {
  const { s, act } = useStore();
  const c = counts(s);

  const summaryParts = [`${c.running} running`];
  if (c.queued > 0) summaryParts.push(`${c.queued} queued`);
  summaryParts.push(`${c.paused} paused`, `${c.completed} completed`);
  if (c.failed > 0) summaryParts.push(`${c.failed} failed`);

  return (
    <section className="glass flex min-h-0 flex-1 flex-col !rounded-b-none !border-b-0">
      <div className="flex h-[40px] shrink-0 items-center gap-[8px] border-b border-[var(--divider)] pl-[14px] pr-[12px]">
        <div className="flex-1 truncate text-[14px]">
          <span className="font-semibold">Active Downloads</span>{" "}
          <span className="text-[var(--text-2)]">({summaryParts.join(", ")})</span>
        </div>
        <HeaderBtn icon={<Pause size={13} strokeWidth={2} fill="currentColor" />} onClick={act.pauseAll}>
          Pause All
        </HeaderBtn>
        <HeaderBtn icon={<Play size={13} strokeWidth={2} fill="currentColor" />} onClick={act.resumeAll}>
          Resume All
        </HeaderBtn>
        <HeaderBtn icon={<Trash2 size={13} strokeWidth={1.7} />} onClick={act.removeFinished}>
          Remove Finished
        </HeaderBtn>
      </div>

      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
        {s.downloads.length === 0 && (
          <div className="flex h-full flex-col items-center justify-center gap-1.5 text-[12.5px] text-[var(--text-3)]">
            <span>No downloads yet. Paste a video or playlist link above and press Analyze Link.</span>
          </div>
        )}
        {s.downloads.map((dl, i) => (
          <Row key={dl.id} dl={dl} index={i + 1} />
        ))}
      </div>
    </section>
  );
}

function HeaderBtn({ icon, children, onClick }: { icon: ReactNode; children: ReactNode; onClick: () => void }) {
  return (
    <button onClick={onClick} className="btn-ghost flex h-[26px] items-center gap-[6px] px-[9px] text-[12px]">
      {icon}
      {children}
    </button>
  );
}

function RowBtn({
  title,
  onClick,
  children,
  active,
}: {
  title: string;
  onClick: () => void;
  children: ReactNode;
  active?: boolean;
}) {
  return (
    <button
      title={title}
      aria-label={title}
      onClick={onClick}
      className={`btn-ghost flex h-[27px] w-[27px] items-center justify-center ${
        active ? "!border-[#ff7a45]/45 text-[#ff8a70]" : "text-[var(--text)]"
      }`}
    >
      {children}
    </button>
  );
}

function Row({ dl, index }: { dl: Download; index: number }) {
  const { s, act } = useStore();
  const [limOpen, setLimOpen] = useState(false);
  const limRef = useRef<HTMLDivElement>(null);
  const pct = Math.round(dl.progress * 100);
  const plTag = dl.playlistTitle ? ` • ${dl.playlistTitle}` : "";

  let meta: ReactNode;
  switch (dl.status) {
    case "queued":
      meta = `Queued • Waiting for slot (3 max) • ${dl.quality}${dl.total > 0 ? ` • ~${fmtBytes(dl.total)}` : ""}${plTag}`;
      break;
    case "downloading": {
      const sizeStr =
        dl.total > 0
          ? `${fmtBytes(dl.downloaded)} / ${fmtBytes(dl.total)}`
          : dl.downloaded > 0
            ? fmtBytes(dl.downloaded)
            : "Starting...";
      const etaStr = dl.eta > 0 ? ` • ETA ${fmtEta(dl.eta)}` : "";
      meta = `Downloading • ${pct}% • ${fmtSpeed(dl.speed)}${etaStr} • ${sizeStr} • ${dl.quality}`;
      break;
    }
    case "converting":
      meta = `${dl.phaseLabel || "Processing media..."} • ${pct}%${dl.total > 0 ? ` • ${fmtBytes(dl.total)}` : ""}`;
      break;
    case "paused":
      meta = `Paused • ${pct}%${dl.downloaded > 0 && dl.total > 0 ? ` • ${fmtBytes(dl.downloaded)} / ${fmtBytes(dl.total)}` : ""} • ${dl.quality}${plTag}`;
      break;
    case "completed":
      meta = (
        <>
          <span className="text-[var(--green)]">Completed</span> • {dl.quality}
          {dl.total > 0 ? ` • ${fmtBytes(dl.total)}` : ""}
          {plTag}
        </>
      );
      break;
    case "error":
      meta = (
        <span className="inline-flex items-center gap-1 text-[#ff7a6b]" title={dl.error ?? "Download failed"}>
          <AlertTriangle size={12} className="shrink-0" />
          <span className="truncate">{dl.error || "Download failed"}</span>
        </span>
      );
      break;
  }

  return (
    <div className="group grid h-[54px] grid-cols-[minmax(0,1.27fr)_minmax(0,1fr)] items-center gap-[16px] border-b border-[var(--divider)] pl-[14px] pr-[12px] last:border-b-0 hover:bg-white/[0.025]">
      <div className="flex min-w-0 items-center gap-[12px]">
        <MediaThumb
          src={dl.thumbnail}
          audio={dl.options?.audioOnly}
          className="h-[36px] w-[64px] shrink-0"
        />
        <div className="min-w-0">
          <div className="truncate text-[13px] font-medium" title={dl.title}>
            {index}. {dl.title}
          </div>
          <div className="mt-[2px] truncate text-[11.5px] tabular-nums text-[var(--text-2)]">{meta}</div>
        </div>
      </div>

      <div className="flex min-w-0 items-center justify-end gap-[8px]">
        {dl.status !== "completed" && dl.status !== "error" && (
          <div className="track mr-[8px] min-w-0 flex-1">
            <div
              className={`fill ${dl.status === "paused" || dl.status === "queued" ? "paused" : ""}`}
              style={{ width: `${pct}%` }}
            />
          </div>
        )}

        {(dl.status === "downloading" || dl.status === "queued") && (
          <>
            <RowBtn title="Pause" onClick={() => act.pauseTask(dl.id)}>
              <Pause size={14} strokeWidth={2} fill="currentColor" />
            </RowBtn>
            <RowBtn title="Cancel" onClick={() => act.removeTask(dl.id)}>
              <X size={15} strokeWidth={1.8} />
            </RowBtn>
            {dl.limit != null || limOpen ? (
              <div ref={limRef}>
                <RowBtn
                  title={dl.limit ? `Speed limit: ${limitLabel(dl.limit)}` : "Speed limit"}
                  active={dl.limit != null}
                  onClick={() => setLimOpen((o) => !o)}
                >
                  <Gauge size={15} strokeWidth={1.6} />
                </RowBtn>
              </div>
            ) : (
              <div ref={limRef} className="hidden group-hover:block">
                <RowBtn title="Speed limit" onClick={() => setLimOpen((o) => !o)}>
                  <Gauge size={15} strokeWidth={1.6} />
                </RowBtn>
              </div>
            )}
            <Popover
              anchor={limRef}
              open={limOpen && !s.modalBlocked}
              onClose={() => setLimOpen(false)}
              width={160}
              align="right"
            >
              <div className="px-3 pb-1 pt-[5px] text-[10.5px] uppercase tracking-wider text-[var(--text-3)]">
                This download
              </div>
              {LIMIT_PRESETS.map((l) => (
                <MenuOption
                  key={String(l)}
                  selected={dl.limit === l}
                  onClick={() => {
                    act.setTaskLimit(dl.id, l);
                    setLimOpen(false);
                  }}
                >
                  {limitLabel(l)}
                </MenuOption>
              ))}
              {s.globalLimit != null && (
                <div className="px-3 pb-1 pt-1 text-[10.5px] text-[var(--text-3)]">
                  Global limit: {limitLabel(s.globalLimit)}
                </div>
              )}
            </Popover>
          </>
        )}

        {dl.status === "converting" && (
          <div className="flex h-[27px] w-[27px] items-center justify-center text-[var(--text-2)]" title="Processing">
            <Loader size={18} strokeWidth={1.6} className="animate-[spin_1.6s_linear_infinite]" />
          </div>
        )}

        {dl.status === "paused" && (
          <>
            <RowBtn title="Resume" onClick={() => act.resumeTask(dl.id)}>
              <Play size={14} strokeWidth={2} fill="currentColor" />
            </RowBtn>
            <RowBtn title="Delete" onClick={() => act.removeTask(dl.id)}>
              <Trash2 size={14} strokeWidth={1.7} />
            </RowBtn>
          </>
        )}

        {dl.status === "error" && (
          <>
            <button
              className="btn-ghost flex h-[27px] items-center gap-[5px] !border-[#ff7a45]/40 px-[10px] text-[12px] text-[#ff8a70]"
              onClick={() => act.resumeTask(dl.id)}
              title="Retry download"
            >
              <RotateCcw size={13} strokeWidth={1.8} />
              Retry
            </button>
            <RowBtn title="Remove" onClick={() => act.removeTask(dl.id)}>
              <Trash2 size={14} strokeWidth={1.7} />
            </RowBtn>
          </>
        )}

        {dl.status === "completed" && (
          <>
            <CircleCheck size={20} strokeWidth={1.8} className="mr-[4px] text-[var(--green)]" />
            <button className="btn-ghost h-[27px] px-[10px] text-[12px]" onClick={() => act.openFile(dl.id)}>
              Open File
            </button>
            <button className="btn-ghost h-[27px] px-[10px] text-[12px]" onClick={() => act.showInFolder(dl.id)}>
              Show in Folder
            </button>
          </>
        )}
      </div>
    </div>
  );
}
