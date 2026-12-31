import { Link2, Clipboard, ClipboardCheck, X, Loader2, AlertCircle } from "lucide-react";
import { useStore } from "../store";

export function UrlCard() {
  const { s, d, act } = useStore();
  const prog = s.analyzeProgress;

  return (
    <div className="flex shrink-0 flex-col gap-[8px]">
      <section className="glass flex h-[56px] shrink-0 items-center gap-[12px] px-[13px]">
        <div className="field flex h-[33px] min-w-0 flex-1 items-center gap-[9px] pl-[11px] pr-[5px]">
          <Link2 size={16} strokeWidth={1.6} className="shrink-0 -rotate-45 text-[var(--text-2)]" />
          <input
            value={s.url}
            onChange={(e) => d({ type: "set", patch: { url: e.target.value, analyzeError: null } })}
            onPaste={(e) => {
              const pasted = e.clipboardData.getData("text").trim();
              if (/^https?:\/\/\S+/i.test(pasted)) {
                e.preventDefault();
                d({ type: "set", patch: { url: pasted, analyzeError: null } });
                if (s.autoClipboard) {
                  act.analyzeUrl(pasted);
                }
              }
            }}
            onKeyDown={(e) => e.key === "Enter" && !s.analyzing && act.analyzeUrl()}
            placeholder="Paste a video or playlist link (e.g. https://www.youtube.com/watch?v=...)"
            spellCheck={false}
            className="min-w-0 flex-1 bg-transparent text-[13.5px] text-[var(--text)] outline-none placeholder:text-[var(--text-3)]"
          />
          <button
            type="button"
            onClick={() => act.setAutoClipboard(!s.autoClipboard)}
            aria-pressed={s.autoClipboard}
            title="Automatically detect newly copied media links in the Windows clipboard"
            className={`chip flex h-[23px] shrink-0 items-center gap-[6px] px-[8px] text-[11.5px] transition-colors ${
              s.autoClipboard
                ? "!border-[#ff7a45]/50 !bg-[#ff3b4e]/15 text-[#ff8a70]"
                : "text-[var(--text-2)] hover:text-[var(--text)]"
            }`}
          >
            {s.autoClipboard ? <ClipboardCheck size={13} strokeWidth={1.7} /> : <Clipboard size={13} strokeWidth={1.7} />}
            Auto-detect clipboard
          </button>
          <button
            type="button"
            className="icon-btn h-[24px] w-[24px] shrink-0"
            title="Clear"
            onClick={() => {
              if (s.analyzing) act.cancelAnalyze();
              d({ type: "set", patch: { url: "", analyzeError: null } });
            }}
          >
            <X size={15} strokeWidth={1.6} />
          </button>
        </div>

        {s.analyzing ? (
          <button
            type="button"
            onClick={act.cancelAnalyze}
            title="Click to cancel analysis"
            className="btn-ghost flex h-[33px] w-[116px] shrink-0 items-center justify-center gap-1.5 !border-[#ff7a45]/45 text-[12.5px] text-[#ff8a70]"
          >
            <Loader2 size={14} className="shrink-0 animate-spin" />
            <span className="tabular-nums">
              {prog && prog.total > 1 ? `${prog.current}/${prog.total} • Stop` : "Cancel"}
            </span>
          </button>
        ) : (
          <button
            type="button"
            onClick={() => act.analyzeUrl()}
            disabled={!s.url.trim()}
            className="btn-primary flex h-[33px] w-[116px] shrink-0 items-center justify-center gap-1.5 text-[12.5px]"
          >
            Analyze Link
          </button>
        )}
      </section>

      {s.analyzeError && (
        <div className="glass flex items-center gap-2.5 !border-[#ff5a4a]/40 !bg-[#ff3b4e]/12 px-3.5 py-2 text-[12px] text-[#ffb4ab]">
          <AlertCircle size={15} className="shrink-0 text-[#ff6a55]" />
          <span className="min-w-0 flex-1 truncate" title={s.analyzeError}>
            {s.analyzeError}
          </span>
          <button
            type="button"
            className="icon-btn h-5 w-5 shrink-0 text-[#ffb4ab]"
            onClick={() => d({ type: "set", patch: { analyzeError: null } })}
            title="Dismiss"
          >
            <X size={13} />
          </button>
        </div>
      )}
    </div>
  );
}
