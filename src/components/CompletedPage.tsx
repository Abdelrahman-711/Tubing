import { useMemo, useState } from "react";
import { CircleCheck, Search, Trash2 } from "lucide-react";
import { useStore, fmtBytes } from "../store";
import { MediaThumb } from "../ui";

export function CompletedPage() {
  const { s, act } = useStore();
  const [filter, setFilter] = useState<"all" | "video" | "audio">("all");
  const [query, setQuery] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return s.completedHistory.filter((item) => {
      if (filter === "video" && item.audioOnly) return false;
      if (filter === "audio" && !item.audioOnly) return false;
      if (!q) return true;
      return (
        item.title.toLowerCase().includes(q) ||
        (item.channel ?? "").toLowerCase().includes(q) ||
        (item.playlistTitle ?? "").toLowerCase().includes(q) ||
        item.finalPath.toLowerCase().includes(q)
      );
    });
  }, [s.completedHistory, filter, query]);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-[12px] pb-[12px]">
      <section className="glass flex min-h-0 flex-1 flex-col">
        <div className="flex h-[48px] shrink-0 items-center gap-3 border-b border-[var(--divider)] px-[14px]">
          <div className="flex items-center gap-2 text-[14px] font-semibold">
            <CircleCheck size={17} className="text-[var(--green)]" />
            <span>Completed Downloads</span>
            <span className="font-normal text-[var(--text-2)]">({filtered.length})</span>
          </div>

          <div className="flex items-center gap-1 rounded-[8px] border border-[var(--border)] bg-[var(--field)] p-0.5 text-[11.5px]">
            {(["all", "video", "audio"] as const).map((k) => (
              <button
                key={k}
                onClick={() => setFilter(k)}
                className={`rounded-[6px] px-2.5 py-1 capitalize transition-colors ${
                  filter === k ? "bg-[var(--panel-2)] font-medium text-[var(--text)]" : "text-[var(--text-2)]"
                }`}
              >
                {k === "all" ? "All" : k === "video" ? "Videos" : "Audio"}
              </button>
            ))}
          </div>

          <div className="field flex h-[29px] w-[230px] items-center gap-2 px-2.5">
            <Search size={13.5} className="text-[var(--text-2)]" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filter completed files..."
              className="min-w-0 flex-1 bg-transparent text-[12px] outline-none placeholder:text-[var(--text-3)]"
            />
          </div>

          <div className="flex-1" />

          {s.completedHistory.length > 0 && (
            <>
              <button
                className="btn-ghost h-[28px] px-2.5 text-[11.5px]"
                onClick={() => act.clearCompletedHistory(true)}
                title="Remove entries whose files were moved or deleted from disk"
              >
                Clean Missing
              </button>
              <button
                className="btn-ghost flex h-[28px] items-center gap-1.5 px-2.5 text-[11.5px]"
                onClick={() => act.clearCompletedHistory(false)}
              >
                <Trash2 size={12.5} />
                Clear History
              </button>
            </>
          )}
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
          {filtered.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-1.5 text-[12.5px] text-[var(--text-2)]">
              <span>No completed downloads match this view yet.</span>
            </div>
          ) : (
            filtered.map((item, i) => {
              const dateStr = new Date(item.completedAtMs).toLocaleString();
              return (
                <div
                  key={`${item.id}-${item.completedAtMs}`}
                  className="grid h-[58px] grid-cols-[minmax(0,1.4fr)_auto] items-center gap-4 border-b border-[var(--divider)] px-[14px] hover:bg-white/[0.025]"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <MediaThumb
                      src={item.thumbnail}
                      audio={item.audioOnly}
                      className="h-[38px] w-[66px] shrink-0"
                    />
                    <div className="min-w-0">
                      <div className="truncate text-[13px] font-medium" title={item.title}>
                        {i + 1}. {item.title}
                      </div>
                      <div className="mt-0.5 truncate text-[11.5px] text-[var(--text-2)]" title={item.finalPath}>
                        <span className="text-[var(--green)]">Completed</span> • {item.quality} •{" "}
                        {fmtBytes(item.sizeBytes)} • {dateStr}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    <button
                      className="btn-ghost h-[27px] px-[10px] text-[12px]"
                      onClick={() => act.openFile(undefined, item.finalPath)}
                    >
                      Open File
                    </button>
                    <button
                      className="btn-ghost h-[27px] px-[10px] text-[12px]"
                      onClick={() => act.showInFolder(undefined, item.finalPath)}
                    >
                      Show in Folder
                    </button>
                    <button
                      className="btn-ghost flex h-[27px] w-[27px] items-center justify-center text-[var(--text-2)] hover:text-[#ff6a55]"
                      title="Remove from history"
                      onClick={() => act.removeHistoryItem(item.id)}
                    >
                      <Trash2 size={13.5} />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
