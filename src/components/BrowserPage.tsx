import { useEffect, useState } from "react";
import {
  Globe,
  Search,
  ExternalLink,
  Sparkles,
  Download,
  Music,
  Loader2,
  ArrowLeft,
  ArrowRight,
  RotateCw,
} from "lucide-react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { useStore, type SearchResultItem } from "../store";
import { MediaThumb } from "../ui";

const SITES = [
  { label: "YouTube", url: "https://www.youtube.com" },
  { label: "YouTube Music", url: "https://music.youtube.com" },
  { label: "Vimeo", url: "https://vimeo.com/watch" },
  { label: "Twitch", url: "https://www.twitch.tv" },
  { label: "SoundCloud", url: "https://soundcloud.com/discover" },
  { label: "Dailymotion", url: "https://www.dailymotion.com" },
];

const TOPICS = [
  "4K HDR Nature Aerial",
  "Tech Reviews 2026",
  "Lofi Hip Hop Beats",
  "Travel Documentaries 4K",
  "Coding Tutorials",
  "Science Explained",
];

export function BrowserPage() {
  const { s, d, act } = useStore();
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(false);
  const [items, setItems] = useState<SearchResultItem[]>([]);
  const [busyId, setBusyId] = useState<string | null>(null);

  const runDiscovery = async (term: string) => {
    const t = term.trim();
    if (!t || loading) return;
    if (/^https?:\/\//i.test(t)) {
      if (isTauri()) {
        await invoke("open_browser_window", { url: t });
      }
      return;
    }
    setQuery(t);
    setLoading(true);
    try {
      const res = await act.searchVideos(t);
      setItems(res);
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (items.length === 0 && !loading) {
      runDiscovery(TOPICS[0]);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const launchBrowserWindow = async (targetUrl?: string) => {
    if (!isTauri()) return;
    try {
      await invoke("open_browser_window", { url: targetUrl ?? s.browserUrl });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    }
  };

  const quickQueue = async (videoUrl: string, idKey: string, audioOnly: boolean) => {
    setBusyId(idKey);
    try {
      await act.enqueueUrlList(
        [videoUrl],
        {
          height: audioOnly ? null : s.preferences.defaultHeight,
          qualityLabel: audioOnly ? "MP3" : `${s.preferences.defaultHeight}p`,
          audioOnly,
          audioFormat: "mp3",
          audioKbps: s.preferences.defaultAudioKbps,
          subsMode: !audioOnly && s.preferences.defaultEmbedSubs ? "embed" : "none",
          includeThumbnails: s.preferences.defaultEmbedThumbnail,
          keepUploadDate: s.preferences.defaultKeepDate,
          entirePlaylist: false,
        },
        true,
      );
      d({
        type: "toast",
        text: audioOnly ? "Started MP3 download" : "Started video download",
      });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-[12px] pb-[12px]">
      {/* Interactive Web Browser Launcher & Live Synced URL Bar */}
      <section className="glass flex shrink-0 flex-col gap-2.5 p-[14px]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Globe size={17} className="text-[#ff6a55]" />
            <span className="text-[14.5px] font-semibold">Built-in Browser & Video Discovery</span>
            {s.browserOpen && (
              <span className="rounded-full bg-[#34d27b]/20 px-2 py-0.5 text-[10.5px] font-medium text-[#34d27b]">
                Browser Window Active
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            {SITES.map((site) => (
              <button
                type="button"
                key={site.label}
                onClick={() => launchBrowserWindow(site.url)}
                className="chip px-2.5 py-1 text-[11px] hover:bg-white/15"
                title={`Open ${site.label} in Tubing Browser window`}
              >
                {site.label}
              </button>
            ))}
            <button
              type="button"
              onClick={() => launchBrowserWindow()}
              className="btn-primary ml-1 flex h-[28px] items-center gap-1.5 px-3 text-[12px]"
            >
              <ExternalLink size={13} />
              {s.browserOpen ? "Focus Browser Window" : "Open Interactive Browser"}
            </button>
          </div>
        </div>

        {s.browserOpen ? (
          <div className="flex items-center gap-2 rounded-[9px] border border-[var(--border)] bg-[var(--field)] px-2.5 py-1.5">
            <button
              type="button"
              className="icon-btn h-6 w-6"
              title="Back"
              onClick={() => invoke("browser_window_action", { action: "back" })}
            >
              <ArrowLeft size={13.5} />
            </button>
            <button
              type="button"
              className="icon-btn h-6 w-6"
              title="Forward"
              onClick={() => invoke("browser_window_action", { action: "forward" })}
            >
              <ArrowRight size={13.5} />
            </button>
            <button
              type="button"
              className="icon-btn h-6 w-6"
              title="Reload"
              onClick={() => invoke("browser_window_action", { action: "reload" })}
            >
              <RotateCw size={13} />
            </button>
            <span className="min-w-0 flex-1 truncate text-[12px] text-[var(--text-2)]" title={s.browserUrl}>
              Live URL: <span className="text-[var(--text)]">{s.browserUrl}</span>
            </span>
            <button
              type="button"
              onClick={() => {
                d({ type: "set", patch: { url: s.browserUrl, page: "downloader" } });
                act.analyzeUrl(s.browserUrl);
              }}
              className="btn-primary flex h-[26px] shrink-0 items-center gap-1 px-2.5 text-[11.5px]"
            >
              <Sparkles size={12} />
              Analyze Current Page
            </button>
            <button
              type="button"
              onClick={() => quickQueue(s.browserUrl, "live-dl", false)}
              className="btn-ghost flex h-[26px] shrink-0 items-center gap-1 px-2 text-[11.5px]"
            >
              <Download size={12} />
              Download
            </button>
            <button
              type="button"
              onClick={() => quickQueue(s.browserUrl, "live-mp3", true)}
              className="btn-ghost flex h-[26px] shrink-0 items-center gap-1 px-2 text-[11.5px]"
            >
              <Music size={12} />
              MP3
            </button>
          </div>
        ) : (
          <div className="text-[11.5px] text-[var(--text-2)]">
            Tip: Click <span className="text-[var(--text)]">Open Interactive Browser</span> (or any site button above) to browse full websites with a floating{" "}
            <span className="text-[#ff8a70]">⬇ Send to Tubing</span> button on every page, or search YouTube directly below.
          </div>
        )}
      </section>

      {/* In-App Video Search & 1-Click Downloader Grid */}
      <section className="glass flex min-h-0 flex-1 flex-col">
        <div className="flex h-[48px] shrink-0 items-center gap-2.5 border-b border-[var(--divider)] px-[14px]">
          <div className="field flex h-[31px] w-[320px] items-center gap-2 px-3">
            <Search size={14} className="shrink-0 text-[var(--text-2)]" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && runDiscovery(query)}
              placeholder="Search YouTube videos or paste URL..."
              spellCheck={false}
              className="min-w-0 flex-1 bg-transparent text-[12.5px] outline-none placeholder:text-[var(--text-3)]"
            />
          </div>
          <button
            type="button"
            disabled={!query.trim() || loading}
            onClick={() => runDiscovery(query)}
            className="btn-primary flex h-[31px] items-center gap-1.5 px-3 text-[12px]"
          >
            {loading ? <Loader2 size={13} className="animate-spin" /> : <Search size={13} />}
            Search
          </button>

          <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto pl-2">
            {TOPICS.map((t) => (
              <button
                type="button"
                key={t}
                onClick={() => runDiscovery(t)}
                className={`chip shrink-0 px-2.5 py-1 text-[11px] ${
                  query === t ? "!border-[#ff7a45]/50 text-[#ff8a70]" : "text-[var(--text-2)] hover:text-[var(--text)]"
                }`}
              >
                {t}
              </button>
            ))}
          </div>
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-3">
          {loading ? (
            <div className="flex h-full items-center justify-center gap-2 text-[12.5px] text-[var(--text-2)]">
              <Loader2 size={18} className="animate-spin text-[#ff7a5f]" />
              <span>Searching YouTube...</span>
            </div>
          ) : items.length === 0 ? (
            <div className="flex h-full items-center justify-center text-[12.5px] text-[var(--text-2)]">
              Search above or choose a topic to browse videos.
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-2.5 lg:grid-cols-2">
              {items.map((item) => (
                <div
                  key={item.id || item.url}
                  className="flex items-center gap-3 rounded-[10px] border border-[var(--border)] bg-[var(--panel-2)] p-2.5"
                >
                  <div className="relative h-[66px] w-[116px] shrink-0">
                    <MediaThumb src={item.thumbnail} className="h-full w-full" iconSize={20} />
                    <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1.5 py-0.5 text-[10px] text-white">
                      {item.durationLabel}
                    </span>
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13px] font-semibold" title={item.title}>
                      {item.title}
                    </div>
                    <div className="mt-0.5 truncate text-[11.5px] text-[var(--text-2)]">{item.channel}</div>
                    <div className="mt-2 flex flex-wrap items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => {
                          d({ type: "set", patch: { url: item.url, page: "downloader" } });
                          act.analyzeUrl(item.url);
                        }}
                        className="btn-primary flex h-[25px] items-center gap-1 px-2.5 text-[11.5px]"
                      >
                        <Sparkles size={11.5} />
                        Analyze
                      </button>
                      <button
                        type="button"
                        disabled={busyId === `${item.id}-v`}
                        onClick={() => quickQueue(item.url, `${item.id}-v`, false)}
                        className="btn-ghost flex h-[25px] items-center gap-1 px-2 text-[11.5px]"
                      >
                        <Download size={11.5} />
                        MP4
                      </button>
                      <button
                        type="button"
                        disabled={busyId === `${item.id}-a`}
                        onClick={() => quickQueue(item.url, `${item.id}-a`, true)}
                        className="btn-ghost flex h-[25px] items-center gap-1 px-2 text-[11.5px]"
                      >
                        <Music size={11.5} />
                        MP3
                      </button>
                      <button
                        type="button"
                        onClick={() => launchBrowserWindow(item.url)}
                        className="btn-ghost flex h-[25px] items-center gap-1 px-2 text-[11.5px]"
                        title="Watch inside Tubing Browser window"
                      >
                        <ExternalLink size={11.5} />
                        Watch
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
