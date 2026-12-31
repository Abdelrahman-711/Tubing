import { useMemo, useState } from "react";
import { ArrowDownToLine, FileText, ClipboardPaste, Trash2, Loader2, Plus } from "lucide-react";
import { useStore } from "../store";
import { Select, Checkbox } from "../ui";

const BATCH_QUALITIES = [
  { label: "MP4 • 4K UHD (up to 2160p)", height: 2160, short: "2160p", audioOnly: false },
  { label: "MP4 • QHD (up to 1440p)", height: 1440, short: "1440p", audioOnly: false },
  { label: "MP4 • Full HD (up to 1080p)", height: 1080, short: "1080p", audioOnly: false },
  { label: "MP4 • HD (up to 720p)", height: 720, short: "720p", audioOnly: false },
  { label: "MP4 • SD (up to 480p)", height: 480, short: "480p", audioOnly: false },
  { label: "Audio Only • MP3 (320 kbps)", height: 0, short: "MP3", audioOnly: true },
];

export function BatchDownloadPage() {
  const { s, d, act } = useStore();
  const [rawText, setRawText] = useState("");
  const [qLabel, setQLabel] = useState(BATCH_QUALITIES[0].label);
  const [embedSubs, setEmbedSubs] = useState(true);
  const [embedThumbs, setEmbedThumbs] = useState(true);
  const [expandPlaylists, setExpandPlaylists] = useState(true);
  const [keepDate, setKeepDate] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  const parsedUrls = useMemo(() => {
    const seen = new Set<string>();
    const list: string[] = [];
    for (const line of rawText.split(/\r?\n/)) {
      const t = line.trim();
      if (!t || t.startsWith("#") || t.startsWith(";")) continue;
      if (/^https?:\/\/\S+/i.test(t) && !seen.has(t)) {
        seen.add(t);
        list.push(t);
      }
    }
    return list;
  }, [rawText]);

  const pasteClipboard = async () => {
    try {
      const clip = await navigator.clipboard.readText();
      if (clip.trim()) {
        setRawText((prev) => (prev.trim() ? `${prev.trim()}\n${clip.trim()}` : clip.trim()));
      }
    } catch {
      d({ type: "toast", text: "Clipboard does not contain text" });
    }
  };

  const importTxt = async () => {
    const content = await act.pickBatchTextFile();
    if (content != null) {
      setRawText((prev) => (prev.trim() ? `${prev.trim()}\n${content.trim()}` : content.trim()));
    }
  };

  const runBatch = async (startNow: boolean) => {
    if (parsedUrls.length === 0 || submitting) return;
    setSubmitting(true);
    const preset = BATCH_QUALITIES.find((q) => q.label === qLabel) ?? BATCH_QUALITIES[0];
    try {
      const count = await act.enqueueUrlList(
        parsedUrls,
        {
          height: preset.audioOnly ? null : preset.height,
          qualityLabel: preset.short,
          audioOnly: preset.audioOnly,
          audioFormat: "mp3",
          audioKbps: 320,
          subsMode: !preset.audioOnly && embedSubs ? "embed" : "none",
          includeThumbnails: embedThumbs,
          keepUploadDate: keepDate,
          entirePlaylist: expandPlaylists,
        },
        startNow,
      );
      setRawText("");
      d({
        type: "toast",
        text: startNow
          ? `Started batch (${count} download task(s))`
          : `Added ${count} task(s) to queue`,
      });
      d({ type: "set", patch: { page: "downloader" } });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-[12px] pb-[12px]">
      <section className="glass flex min-h-0 flex-1 flex-col p-[14px]">
        <div className="flex items-center justify-between pb-2.5">
          <div className="flex items-center gap-2">
            <ArrowDownToLine size={17} className="text-[#ff6a55]" />
            <span className="text-[14.5px] font-semibold">Batch URL List</span>
            <span className="badge ml-1">{parsedUrls.length} valid links</span>
            <span className="ml-2 truncate text-[11.5px] text-[var(--text-2)]" title={s.folder}>
              Save to: {s.folder}
            </span>
          </div>
          <div className="flex items-center gap-2">
            <button className="btn-ghost flex h-[28px] items-center gap-1.5 px-2.5 text-[12px]" onClick={pasteClipboard}>
              <ClipboardPaste size={13} />
              Paste Clipboard
            </button>
            <button className="btn-ghost flex h-[28px] items-center gap-1.5 px-2.5 text-[12px]" onClick={importTxt}>
              <FileText size={13} />
              Import .txt...
            </button>
            <button
              className="btn-ghost flex h-[28px] items-center gap-1.5 px-2.5 text-[12px]"
              onClick={() => setRawText("")}
              disabled={!rawText}
            >
              <Trash2 size={13} />
              Clear
            </button>
          </div>
        </div>

        <textarea
          value={rawText}
          onChange={(e) => setRawText(e.target.value)}
          spellCheck={false}
          placeholder={
            "Paste multiple video or playlist links (one URL per line):\nhttps://www.youtube.com/watch?v=...\nhttps://www.youtube.com/playlist?list=...\n# Lines starting with # are ignored"
          }
          className="field scroll-thin min-h-0 flex-1 resize-none p-3 font-mono text-[12.5px] leading-relaxed text-[var(--text)] outline-none placeholder:text-[var(--text-3)]"
        />

        <div className="mt-3 flex flex-wrap items-center justify-between gap-3 pt-1">
          <div className="flex flex-wrap items-center gap-4">
            <div className="flex items-center gap-2">
              <span className="text-[12px] text-[var(--text-2)]">Quality:</span>
              <Select
                value={qLabel}
                options={BATCH_QUALITIES.map((q) => q.label)}
                onChange={setQLabel}
                className="w-[230px]"
              />
            </div>
            <Checkbox label="Embed English subtitles" checked={embedSubs} onChange={setEmbedSubs} />
            <Checkbox label="Embed cover thumbnails" checked={embedThumbs} onChange={setEmbedThumbs} />
            <Checkbox label="Expand playlists" checked={expandPlaylists} onChange={setExpandPlaylists} />
            <Checkbox label="Keep upload date" checked={keepDate} onChange={setKeepDate} />
          </div>

          <div className="flex items-center gap-2">
            <button
              disabled={parsedUrls.length === 0 || submitting}
              onClick={() => runBatch(false)}
              className="btn-ghost flex h-[34px] items-center gap-1.5 px-3 text-[12.5px] disabled:opacity-45"
            >
              <Plus size={14} />
              Add All to Queue
            </button>
            <button
              disabled={parsedUrls.length === 0 || submitting}
              onClick={() => runBatch(true)}
              className="btn-primary flex h-[34px] items-center gap-2 px-4 text-[13px]"
            >
              {submitting ? <Loader2 size={14} className="animate-spin" /> : <ArrowDownToLine size={15} />}
              <span>{submitting ? "Inspecting Links..." : `Download All (${parsedUrls.length})`}</span>
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
