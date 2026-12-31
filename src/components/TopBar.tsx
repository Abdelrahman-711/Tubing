import { useRef, useState } from "react";
import { Search, Gauge, Sun, Moon, Settings, Loader2 } from "lucide-react";
import { useStore, fmtSpeed, type SearchResultItem } from "../store";
import { Popover, MenuOption, MediaThumb } from "../ui";

const MB = 1e6;
export const LIMIT_PRESETS: (number | null)[] = [null, 1 * MB, 2 * MB, 5 * MB, 10 * MB, 25 * MB, 50 * MB];
export const limitLabel = (l: number | null) => (l == null ? "Unlimited" : fmtSpeed(l).replace(".0", ""));

export function TopBar() {
  const { s, d, act } = useStore();
  const [q, setQ] = useState("");
  const [searching, setSearching] = useState(false);
  const [results, setResults] = useState<SearchResultItem[]>([]);
  const [searchOpen, setSearchOpen] = useState(false);
  const searchBoxRef = useRef<HTMLDivElement>(null);

  const [limOpen, setLimOpen] = useState(false);
  const limRef = useRef<HTMLButtonElement>(null);

  const submit = async () => {
    const v = q.trim();
    if (!v || searching) return;
    if (/^https?:\/\//i.test(v)) {
      d({ type: "set", patch: { url: v, page: "downloader" } });
      setQ("");
      setSearchOpen(false);
      act.analyzeUrl(v);
      return;
    }
    setSearching(true);
    setSearchOpen(true);
    try {
      const items = await act.searchVideos(v);
      setResults(items);
    } catch (e) {
      setResults([]);
      d({ type: "toast", text: String(e) });
      setSearchOpen(false);
    } finally {
      setSearching(false);
    }
  };

  return (
    <header className="relative z-10 flex h-[58px] shrink-0 items-center gap-[10px] border-b border-[var(--divider)] px-[18px]">
      {/* Search / link */}
      <div ref={searchBoxRef} className="field flex h-[32px] w-[360px] items-center gap-2 pl-[10px] pr-[4px]">
        {searching ? (
          <Loader2 size={14} className="shrink-0 animate-spin text-[#ff7a5f]" />
        ) : (
          <Search size={15} strokeWidth={1.6} className="shrink-0 text-[var(--text-2)]" />
        )}
        <input
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onFocus={() => {
            if (results.length > 0) setSearchOpen(true);
          }}
          onKeyDown={(e) => e.key === "Enter" && submit()}
          placeholder="Search / link"
          spellCheck={false}
          className="min-w-0 flex-1 bg-transparent text-[12.5px] text-[var(--text)] outline-none placeholder:text-[var(--text-2)]"
        />
        <span className="chip shrink-0 px-[8px] py-[3px] text-[11px]">YouTube Downloader</span>
      </div>

      <Popover
        anchor={searchBoxRef}
        open={searchOpen && !s.modalBlocked}
        onClose={() => setSearchOpen(false)}
        width={430}
        align="left"
      >
        <div className="px-3 pb-1 pt-[5px] text-[10.5px] uppercase tracking-wider text-[var(--text-3)]">
          {searching ? "Searching YouTube via yt-dlp..." : `YouTube Results (${results.length})`}
        </div>
        {searching && (
          <div className="flex items-center justify-center gap-2 py-6 text-[12px] text-[var(--text-2)]">
            <Loader2 size={15} className="animate-spin text-[#ff7a5f]" />
            <span>Fetching videos...</span>
          </div>
        )}
        {!searching && results.length === 0 && (
          <div className="px-3 py-4 text-center text-[12px] text-[var(--text-2)]">No matching videos found.</div>
        )}
        {!searching && (
          <div className="scroll-thin max-h-[320px] overflow-y-auto">
            {results.map((item) => (
              <button
                type="button"
                key={item.id || item.url}
                onClick={() => {
                  setSearchOpen(false);
                  d({ type: "set", patch: { url: item.url, page: "downloader" } });
                  act.analyzeUrl(item.url);
                }}
                className="flex w-full items-center gap-2.5 px-3 py-1.5 text-left hover:bg-[var(--hover)]"
              >
                <MediaThumb src={item.thumbnail} className="h-[34px] w-[60px] shrink-0" iconSize={14} />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[12px] font-medium text-[var(--text)]">{item.title}</div>
                  <div className="truncate text-[11px] text-[var(--text-2)]">
                    {item.channel} • {item.durationLabel}
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}
      </Popover>

      <div className="flex-1" />

      {/* Speed limiter */}
      <button
        ref={limRef}
        type="button"
        onClick={() => setLimOpen((o) => !o)}
        className={`btn-ghost flex h-[30px] items-center gap-[7px] px-[10px] text-[12px] ${s.globalLimit ? "text-[var(--coral)]" : ""}`}
        title="Limit total download speed"
      >
        <Gauge size={15} strokeWidth={1.6} />
        <span>{s.globalLimit ? `Limit: ${limitLabel(s.globalLimit)}` : "Speed limiter"}</span>
      </button>
      <Popover anchor={limRef} open={limOpen && !s.modalBlocked} onClose={() => setLimOpen(false)} width={170} align="right">
        <div className="px-3 pb-1 pt-[5px] text-[10.5px] uppercase tracking-wider text-[var(--text-3)]">Global speed limit</div>
        {LIMIT_PRESETS.map((l) => (
          <MenuOption
            key={String(l)}
            selected={s.globalLimit === l}
            onClick={() => {
              act.setGlobalLimit(l);
              setLimOpen(false);
            }}
          >
            {limitLabel(l)}
          </MenuOption>
        ))}
      </Popover>

      {/* Theme toggle */}
      <button
        type="button"
        className="icon-btn h-[30px] w-[30px]"
        title={s.theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
        onClick={() => act.setTheme(s.theme === "dark" ? "light" : "dark")}
      >
        {s.theme === "dark" ? <Sun size={18} strokeWidth={1.5} /> : <Moon size={18} strokeWidth={1.5} />}
      </button>

      {/* Settings */}
      <button
        type="button"
        className="icon-btn h-[30px] w-[30px]"
        title="Preferences"
        onClick={() => d({ type: "set", patch: { page: "preferences" } })}
      >
        <Settings size={18} strokeWidth={1.5} />
      </button>
    </header>
  );
}
