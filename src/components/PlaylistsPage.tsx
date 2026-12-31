import { useState } from "react";
import { ListPlus, RefreshCw, Download, Trash2, ArrowUpRight, Loader2, Link2 } from "lucide-react";
import { useStore } from "../store";
import { MediaThumb } from "../ui";

export function PlaylistsPage() {
  const { s, d, act } = useStore();
  const [url, setUrl] = useState("");
  const [adding, setAdding] = useState(false);
  const [refreshingId, setRefreshingId] = useState<string | null>(null);
  const [queueingId, setQueueingId] = useState<string | null>(null);

  const onAdd = async () => {
    const v = url.trim();
    if (!v || adding) return;
    setAdding(true);
    try {
      await act.addSavedFeed(v);
      setUrl("");
      d({ type: "toast", text: "Saved playlist / channel" });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setAdding(false);
    }
  };

  const onRefresh = async (id: string) => {
    setRefreshingId(id);
    try {
      await act.refreshSavedFeed(id);
      d({ type: "toast", text: "Checked for new videos" });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setRefreshingId(null);
    }
  };

  const onDownloadAll = async (feedUrl: string, id: string) => {
    setQueueingId(id);
    try {
      const count = await act.enqueueUrlList(
        [feedUrl],
        {
          height: s.preferences.defaultHeight,
          qualityLabel: `${s.preferences.defaultHeight}p`,
          audioOnly: false,
          audioFormat: "mp3",
          audioKbps: s.preferences.defaultAudioKbps,
          subsMode: s.preferences.defaultEmbedSubs ? "embed" : "none",
          includeThumbnails: s.preferences.defaultEmbedThumbnail,
          keepUploadDate: s.preferences.defaultKeepDate,
          entirePlaylist: true,
        },
        true,
      );
      d({ type: "toast", text: `Queued ${count} video(s) into Downloader` });
      d({ type: "set", patch: { page: "downloader" } });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setQueueingId(null);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-[12px] pb-[12px]">
      <section className="glass flex h-[56px] shrink-0 items-center gap-[12px] px-[13px]">
        <div className="field flex h-[33px] min-w-0 flex-1 items-center gap-[9px] pl-[11px] pr-[10px]">
          <Link2 size={16} strokeWidth={1.6} className="shrink-0 -rotate-45 text-[var(--text-2)]" />
          <input
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && onAdd()}
            placeholder="Paste a YouTube playlist or channel URL to follow & download..."
            spellCheck={false}
            className="min-w-0 flex-1 bg-transparent text-[13px] text-[var(--text)] outline-none placeholder:text-[var(--text-3)]"
          />
        </div>
        <button
          onClick={onAdd}
          disabled={!url.trim() || adding}
          className="btn-primary flex h-[33px] shrink-0 items-center gap-2 px-4 text-[12.5px]"
        >
          {adding ? <Loader2 size={14} className="animate-spin" /> : <ListPlus size={15} />}
          <span>{adding ? "Inspecting..." : "Save Playlist / Channel"}</span>
        </button>
      </section>

      <section className="glass flex min-h-0 flex-1 flex-col">
        <div className="flex h-[40px] shrink-0 items-center justify-between border-b border-[var(--divider)] px-[14px]">
          <div className="text-[14px] font-semibold">
            Saved Playlists & Channels{" "}
            <span className="font-normal text-[var(--text-2)]">({s.savedFeeds.length})</span>
          </div>
          {s.savedFeeds.length > 0 && (
            <button
              className="btn-ghost flex h-[26px] items-center gap-1.5 px-2.5 text-[12px]"
              onClick={async () => {
                for (const f of s.savedFeeds) {
                  await onRefresh(f.id);
                }
              }}
            >
              <RefreshCw size={12} />
              Check All for Updates
            </button>
          )}
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-3">
          {s.savedFeeds.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-[var(--text-2)]">
              <ListPlus size={28} strokeWidth={1.4} className="text-[#ff7a5f]" />
              <div className="text-[13.5px] font-medium text-[var(--text)]">No saved playlists or channels yet</div>
              <div className="max-w-[380px] text-[12px]">
                Paste any playlist or channel link above to track new uploads, inspect qualities, or download entire lists in one click.
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-2.5 lg:grid-cols-2">
              {s.savedFeeds.map((f) => (
                <div
                  key={f.id}
                  className="flex items-center gap-3 rounded-[10px] border border-[var(--border)] bg-[var(--panel-2)] p-2.5"
                >
                  <MediaThumb src={f.thumbnail} className="h-[64px] w-[112px] shrink-0" iconSize={20} />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-[13.5px] font-semibold" title={f.title}>
                        {f.title}
                      </span>
                      {f.newCount > 0 && (
                        <span className="rounded-full bg-[#34d27b]/20 px-2 py-0.5 text-[10.5px] font-semibold text-[#34d27b]">
                          +{f.newCount} new
                        </span>
                      )}
                    </div>
                    <div className="mt-0.5 truncate text-[11.5px] text-[var(--text-2)]">
                      {f.channel} • {f.videoCount} videos • {f.durationLabel}
                    </div>
                    <div className="mt-2 flex flex-wrap items-center gap-1.5">
                      <button
                        className="btn-primary flex h-[25px] items-center gap-1 px-2.5 text-[11.5px]"
                        disabled={queueingId === f.id}
                        onClick={() => onDownloadAll(f.url, f.id)}
                      >
                        {queueingId === f.id ? <Loader2 size={12} className="animate-spin" /> : <Download size={12} />}
                        Download All
                      </button>
                      <button
                        className="btn-ghost flex h-[25px] items-center gap-1 px-2 text-[11.5px]"
                        onClick={() => {
                          d({ type: "set", patch: { url: f.url, page: "downloader" } });
                          act.analyzeUrl(f.url);
                        }}
                      >
                        <ArrowUpRight size={12} />
                        Inspect
                      </button>
                      <button
                        className="btn-ghost flex h-[25px] w-[25px] items-center justify-center"
                        title="Check for new videos"
                        onClick={() => onRefresh(f.id)}
                      >
                        <RefreshCw size={12} className={refreshingId === f.id ? "animate-spin" : ""} />
                      </button>
                      <button
                        className="btn-ghost flex h-[25px] w-[25px] items-center justify-center text-[var(--text-2)] hover:text-[#ff6a55]"
                        title="Remove"
                        onClick={() => act.removeSavedFeed(f.id)}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
