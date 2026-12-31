import { useRef, useState } from "react";
import { Plus, Sparkles, Loader2, FolderOpen, ListChecks } from "lucide-react";
import {
  useStore,
  fmtBytes,
  fmtDurationSec,
  bestEntryBytesForHeight,
  AUDIO_OPTIONS,
  SUB_OPTIONS,
  type State,
} from "../store";
import { Select, Checkbox, MediaThumb, Popover } from "../ui";

const Label = ({ children }: { children: string }) => (
  <span className="text-[11.5px] text-[var(--text-2)]">{children}</span>
);

export function PlaylistCard() {
  const { s, d, act } = useStore();
  const [pickerOpen, setPickerOpen] = useState(false);
  const pickerRef = useRef<HTMLButtonElement>(null);
  const set = (patch: Partial<State>) => d({ type: "set", patch });
  const a = s.analysis;
  const prog = s.analyzeProgress;

  if (!a) {
    return (
      <section className="glass flex h-[112px] shrink-0 items-center justify-between gap-[16px] px-[18px]">
        <div className="flex min-w-0 items-center gap-[14px]">
          <div className="flex h-[54px] w-[54px] shrink-0 items-center justify-center rounded-[12px] border border-[var(--border)] bg-[var(--panel-2)]">
            {s.analyzing ? (
              <Loader2 size={22} strokeWidth={1.6} className="animate-spin text-[#ff7a5f]" />
            ) : (
              <Sparkles size={22} strokeWidth={1.5} className="text-[#ff7a5f]" />
            )}
          </div>
          <div className="min-w-0">
            <div className="text-[14px] font-semibold">
              {s.analyzing
                ? prog && prog.total > 1
                  ? `Inspecting playlist formats (${prog.current} of ${prog.total} videos)...`
                  : "Inspecting link & fetching available formats with yt-dlp..."
                : "Ready to Analyze"}
            </div>
            <div className="mt-[3px] text-[12px] text-[var(--text-2)]">
              {s.analyzing
                ? "Checking per-video resolutions, frame rates, audio streams, and embedded subtitles."
                : "Paste any video or playlist link above (or search in the top bar) and press Analyze Link."}
            </div>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-[8px]">
          <FolderOpen size={15} strokeWidth={1.6} className="text-[var(--text-2)]" />
          <Label>Save to:</Label>
          <div className="field flex h-[28px] w-[240px] items-center px-[10px] text-[12px]" title={s.folder}>
            <span className="truncate">{s.folder}</span>
          </div>
          <button className="btn-ghost h-[28px] shrink-0 px-[11px] text-[12px]" onClick={act.pickFolder}>
            Change...
          </button>
        </div>
      </section>
    );
  }

  const videoLabels = a.videoOptions.map((o) => o.label);
  const selectedOpt =
    a.videoOptions.find((o) => o.height === s.selectedHeight) ?? a.videoOptions[0];
  const audioMeta =
    AUDIO_OPTIONS.find((o) => o.label === s.audioFmt) ?? AUDIO_OPTIONS[0];

  const usePlaylist = a.isPlaylist && s.entirePlaylist;
  const selectedSet = new Set(s.selectedEntries);
  const activeEntries = usePlaylist
    ? a.entries.filter((e) => selectedSet.has(e.index))
    : [];

  const totalEst = usePlaylist
    ? activeEntries.reduce((sum, e) => {
        if (s.audioOnly) return sum + Math.round((e.audioBytes * audioMeta.kbps) / 320);
        return sum + bestEntryBytesForHeight(e.heightBytes, selectedOpt?.height ?? null);
      }, 0)
    : s.audioOnly
      ? Math.round((a.singleAudioEstBytes * audioMeta.kbps) / 320)
      : (selectedOpt?.singleEstBytes ?? selectedOpt?.estBytes ?? 0);

  const selectedDurSec = usePlaylist
    ? activeEntries.reduce((sum, e) => sum + e.durationSec, 0)
    : a.singleDurationSec;

  const countBadge =
    activeEntries.length === a.count
      ? `${a.count} Videos`
      : `${activeEntries.length} of ${a.count} Videos`;

  const displayTitle = usePlaylist
    ? `Playlist: ${a.title} (${countBadge})`
    : a.singleTitle;

  const overlayText = usePlaylist
    ? `Total: ${fmtDurationSec(selectedDurSec)} • ${activeEntries.length} videos`
    : `Duration: ${a.singleDurationLabel}`;

  const toggleEntry = (idx: number) => {
    const next = selectedSet.has(idx)
      ? s.selectedEntries.filter((x) => x !== idx)
      : [...s.selectedEntries, idx].sort((x, y) => x - y);
    set({ selectedEntries: next });
  };

  return (
    <section className="glass flex h-[158px] shrink-0 items-center gap-[12px] px-[14px]">
      {/* Thumbnail */}
      <div className="relative h-[116px] w-[152px] shrink-0">
        <MediaThumb
          src={usePlaylist ? a.thumbnail : (a.singleThumbnail ?? a.thumbnail)}
          audio={s.audioOnly}
          className="h-full w-full !rounded-[9px]"
          iconSize={30}
        />
        <div className="absolute bottom-[7px] left-[7px] whitespace-nowrap rounded-[5px] bg-black/65 px-[6px] py-[2.5px] text-[10.5px] text-white backdrop-blur-sm">
          {overlayText}
        </div>
      </div>

      {/* Info + options */}
      <div className="flex min-w-0 flex-1 flex-col self-stretch overflow-hidden pt-[14px]">
        <div className="flex items-center gap-2">
          <div className="min-w-0 flex-1 truncate text-[15px] font-semibold leading-tight" title={displayTitle}>
            {displayTitle}
          </div>
          {a.isPlaylist && usePlaylist && (
            <>
              <button
                ref={pickerRef}
                onClick={() => setPickerOpen((o) => !o)}
                className="chip flex h-[22px] shrink-0 items-center gap-1.5 px-2 text-[11px] text-[var(--text-2)] hover:text-[var(--text)]"
                title="Choose which videos in this playlist to download"
              >
                <ListChecks size={13} strokeWidth={1.7} />
                <span>
                  Videos ({activeEntries.length}/{a.count})
                </span>
              </button>
              <Popover
                anchor={pickerRef}
                open={pickerOpen && !s.modalBlocked}
                onClose={() => setPickerOpen(false)}
                width={440}
                align="right"
              >
                <div className="flex items-center justify-between border-b border-[var(--divider)] px-3 py-1.5">
                  <span className="text-[11px] font-medium text-[var(--text-2)]">
                    Select playlist videos ({activeEntries.length} / {a.count})
                  </span>
                  <div className="flex items-center gap-2 text-[11px]">
                    <button
                      className="text-[#ff8a70] hover:underline"
                      onClick={() => set({ selectedEntries: a.entries.map((e) => e.index) })}
                    >
                      Select All
                    </button>
                    <span className="text-[var(--text-3)]">•</span>
                    <button
                      className="text-[var(--text-2)] hover:underline"
                      onClick={() => set({ selectedEntries: [] })}
                    >
                      Clear
                    </button>
                  </div>
                </div>
                <div className="scroll-thin max-h-[280px] overflow-y-auto py-1">
                  {a.entries.map((entry) => {
                    const checked = selectedSet.has(entry.index);
                    return (
                      <button
                        type="button"
                        key={entry.index}
                        onClick={() => toggleEntry(entry.index)}
                        className="flex w-full items-center gap-2.5 px-3 py-1.5 text-left hover:bg-[var(--hover)]"
                      >
                        <span
                          className={`flex h-[15px] w-[15px] shrink-0 items-center justify-center rounded-[4px] border transition-colors ${
                            checked
                              ? "border-transparent bg-gradient-to-br from-[#ff3b4e] to-[#ff7a45] text-white"
                              : "border-[var(--border)] bg-[var(--field)]"
                          }`}
                        >
                          {checked && "✓"}
                        </span>
                        <MediaThumb src={entry.thumbnail} className="h-[28px] w-[50px] shrink-0" iconSize={12} />
                        <div className="min-w-0 flex-1">
                          <div className="truncate text-[12px] text-[var(--text)]">
                            {entry.index}. {entry.title}
                          </div>
                          <div className="text-[10.5px] text-[var(--text-2)]">
                            {entry.durationLabel}
                            {entry.maxHeight ? ` • up to ${entry.maxHeight}p` : ""}
                          </div>
                        </div>
                      </button>
                    );
                  })}
                </div>
              </Popover>
            </>
          )}
        </div>
        <div className="mt-[3px] truncate text-[12px] text-[var(--text-2)]">
          Channel: {a.channel}
          {totalEst > 0 ? ` • ${fmtBytes(totalEst)} ${usePlaylist ? "total estimate" : "estimate"}` : ""}
          {!a.hasEnSubs && !a.hasAnySubs && !s.audioOnly ? " • No subtitles available" : ""}
        </div>

        <div className="mt-[11px] grid grid-cols-[auto_minmax(150px,212px)_minmax(0,auto)_minmax(0,auto)] items-center gap-x-[8px] gap-y-[7px]">
          {/* Row 1 */}
          <Label>Video:</Label>
          <Select
            value={selectedOpt?.label ?? "No video formats"}
            options={videoLabels}
            onChange={(lbl) => {
              const found = a.videoOptions.find((o) => o.label === lbl);
              if (found) set({ selectedHeight: found.height });
            }}
            disabled={s.audioOnly || videoLabels.length === 0}
          />
          <div className="min-w-0 pl-[4px]">
            <Checkbox
              label="Download entire playlist"
              checked={usePlaylist}
              disabled={!a.isPlaylist}
              onChange={(v) => set({ entirePlaylist: v })}
            />
          </div>
          <div className="min-w-0 pl-[4px]">
            <Checkbox
              label="Extract audio only"
              checked={s.audioOnly}
              onChange={(v) => set({ audioOnly: v })}
            />
          </div>

          {/* Row 2 */}
          <Label>Audio:</Label>
          <Select
            value={s.audioFmt}
            options={AUDIO_OPTIONS.map((o) => o.label)}
            onChange={(v) => set({ audioFmt: v })}
          />
          <div className="min-w-0 pl-[4px]">
            <Checkbox
              label="Include thumbnails"
              checked={s.thumbnails}
              onChange={(v) => set({ thumbnails: v })}
            />
          </div>
          <div className="min-w-0 pl-[4px]">
            <Checkbox
              label="Keep original upload date"
              checked={s.keepDate}
              onChange={(v) => set({ keepDate: v })}
            />
          </div>

          {/* Row 3 */}
          <Label>Subtitles:</Label>
          <Select
            value={s.subsFmt}
            options={SUB_OPTIONS.map((o) => o.label)}
            onChange={(v) => set({ subsFmt: v })}
            disabled={s.audioOnly}
          />
          <div className="col-span-2 flex min-w-0 items-center gap-[8px] pl-[4px]">
            <Label>Save to:</Label>
            <div className="field flex h-[27px] min-w-0 flex-1 items-center px-[10px] text-[12px]" title={s.folder}>
              <span className="truncate">{s.folder}</span>
            </div>
            <button className="btn-ghost h-[27px] shrink-0 px-[10px] text-[12px]" onClick={act.pickFolder}>
              Change...
            </button>
          </div>
        </div>
      </div>

      {/* Actions */}
      <div className="flex w-[136px] shrink-0 flex-col gap-[10px]">
        <button
          disabled={usePlaylist && activeEntries.length === 0}
          className="btn-primary flex h-[46px] flex-col items-center justify-center leading-tight"
          onClick={() => act.startDownload(true)}
        >
          <span className="text-[13.5px]">{usePlaylist ? "Download Playlist" : "Download Video"}</span>
          {totalEst > 0 && <span className="text-[11px] font-normal opacity-85">{fmtBytes(totalEst)}</span>}
        </button>
        <button
          disabled={usePlaylist && activeEntries.length === 0}
          className="btn-ghost flex h-[28px] items-center justify-center gap-[6px] text-[12.5px] disabled:opacity-45"
          onClick={() => act.startDownload(false)}
        >
          <Plus size={14} strokeWidth={1.8} />
          Add to Queue
        </button>
      </div>
    </section>
  );
}
