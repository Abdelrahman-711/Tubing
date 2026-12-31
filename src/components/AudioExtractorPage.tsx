import { useState } from "react";
import { Music, Link2, FolderUp, Loader2, CircleCheck, X } from "lucide-react";
import { useStore, fmtBytes } from "../store";
import { Select, Checkbox } from "../ui";

const FORMATS = [
  { label: "MP3 • 320 kbps (High Quality)", fmt: "mp3", kbps: 320 },
  { label: "MP3 • 192 kbps (Standard)", fmt: "mp3", kbps: 192 },
  { label: "MP3 • 128 kbps (Compact)", fmt: "mp3", kbps: 128 },
  { label: "M4A • 256 kbps (AAC)", fmt: "m4a", kbps: 256 },
  { label: "FLAC • Lossless Audio", fmt: "flac", kbps: 320 },
  { label: "WAV • Uncompressed PCM", fmt: "wav", kbps: 320 },
];

export function AudioExtractorPage() {
  const { s, d, act } = useStore();
  const [url, setUrl] = useState("");
  const [fmtLabel, setFmtLabel] = useState(FORMATS[0].label);
  const [embedCover, setEmbedCover] = useState(true);
  const [keepDate, setKeepDate] = useState(false);
  const [entirePlaylist, setEntirePlaylist] = useState(true);
  const [busy, setBusy] = useState(false);

  const chosen = FORMATS.find((f) => f.label === fmtLabel) ?? FORMATS[0];

  const extractOnline = async (startNow: boolean) => {
    const v = url.trim();
    if (!v || busy) return;
    setBusy(true);
    try {
      const count = await act.enqueueUrlList(
        [v],
        {
          height: null,
          qualityLabel: chosen.fmt.toUpperCase(),
          audioOnly: true,
          audioFormat: chosen.fmt,
          audioKbps: chosen.kbps,
          subsMode: "none",
          includeThumbnails: embedCover,
          keepUploadDate: keepDate,
          entirePlaylist,
        },
        startNow,
      );
      setUrl("");
      d({
        type: "toast",
        text: startNow
          ? `Extracting ${count} audio track(s) in Downloader`
          : `Queued ${count} audio track(s)`,
      });
      if (startNow) d({ type: "set", patch: { page: "downloader" } });
    } catch (e) {
      d({ type: "toast", text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const extractFromLocalFiles = async () => {
    const files = await act.pickMediaFiles();
    if (files.length === 0) return;
    await act.startConversions({
      inputPaths: files,
      targetFormat: chosen.fmt,
      videoMode: "h264",
      maxHeight: null,
      audioKbps: chosen.kbps,
      outputDir: s.folder,
    });
    d({ type: "toast", text: `Extracting audio from ${files.length} local file(s)` });
  };

  const audioConvs = s.conversions.filter((c) =>
    ["mp3", "m4a", "flac", "wav"].includes(c.targetFormat),
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-[12px] pb-[12px]">
      {/* Online URL Audio Extractor */}
      <section className="glass flex shrink-0 flex-col gap-3 p-[14px]">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-[14.5px] font-semibold">
            <Music size={17} className="text-[#ff6a55]" />
            <span>Extract Audio from Online Video or Playlist</span>
          </div>
          <span className="text-[11.5px] text-[var(--text-2)]">Save to: {s.folder}</span>
        </div>

        <div className="flex items-center gap-2.5">
          <div className="field flex h-[34px] min-w-0 flex-1 items-center gap-2 px-3">
            <Link2 size={15} className="-rotate-45 text-[var(--text-2)]" />
            <input
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && extractOnline(true)}
              placeholder="Paste a YouTube video, music link, or playlist URL..."
              spellCheck={false}
              className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-[var(--text-3)]"
            />
          </div>
          <button
            disabled={!url.trim() || busy}
            onClick={() => extractOnline(true)}
            className="btn-primary flex h-[34px] items-center gap-2 px-4 text-[12.5px]"
          >
            {busy ? <Loader2 size={14} className="animate-spin" /> : <Music size={14} />}
            <span>{busy ? "Preparing..." : "Extract Audio"}</span>
          </button>
          <button
            disabled={!url.trim() || busy}
            onClick={() => extractOnline(false)}
            className="btn-ghost h-[34px] px-3 text-[12.5px] disabled:opacity-45"
          >
            + Add to Queue
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-5 pt-0.5">
          <div className="flex items-center gap-2">
            <span className="text-[12px] text-[var(--text-2)]">Format:</span>
            <Select
              value={fmtLabel}
              options={FORMATS.map((f) => f.label)}
              onChange={setFmtLabel}
              className="w-[235px]"
            />
          </div>
          <Checkbox label="Embed album cover art" checked={embedCover} onChange={setEmbedCover} />
          <Checkbox label="Extract entire playlist" checked={entirePlaylist} onChange={setEntirePlaylist} />
          <Checkbox label="Keep original upload date" checked={keepDate} onChange={setKeepDate} />
        </div>
      </section>

      {/* Local Video -> Audio Extractor */}
      <section className="glass flex min-h-0 flex-1 flex-col">
        <div className="flex h-[44px] shrink-0 items-center justify-between border-b border-[var(--divider)] px-[14px]">
          <div>
            <span className="text-[14px] font-semibold">Extract Audio from Local Video Files</span>{" "}
            <span className="text-[12px] text-[var(--text-2)]">(powered by bundled FFmpeg)</span>
          </div>
          <div className="flex items-center gap-2">
            {audioConvs.some((c) => c.status !== "running") && (
              <button className="btn-ghost h-[28px] px-2.5 text-[12px]" onClick={act.clearFinishedConversions}>
                Clear Finished
              </button>
            )}
            <button
              onClick={extractFromLocalFiles}
              className="btn-primary flex h-[29px] items-center gap-1.5 px-3 text-[12px]"
            >
              <FolderUp size={13.5} />
              Select Video Files...
            </button>
          </div>
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
          {audioConvs.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-1.5 text-[12.5px] text-[var(--text-2)]">
              <span>Pick any MP4, MKV, MOV, or WEBM file on your PC to extract {chosen.fmt.toUpperCase()} audio.</span>
            </div>
          ) : (
            audioConvs.map((job) => {
              const pct = Math.round(job.progress * 100);
              return (
                <div
                  key={job.id}
                  className="grid h-[52px] grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)] items-center gap-4 border-b border-[var(--divider)] px-[14px]"
                >
                  <div className="min-w-0">
                    <div className="truncate text-[13px] font-medium">{job.fileName}</div>
                    <div className="truncate text-[11.5px] text-[var(--text-2)]">
                      {job.status === "running" && `Extracting ${job.presetLabel} • ${pct}%`}
                      {job.status === "completed" && (
                        <>
                          <span className="text-[var(--green)]">Completed</span> • {job.presetLabel} •{" "}
                          {fmtBytes(job.outputBytes)}
                        </>
                      )}
                      {job.status === "error" && <span className="text-[#ff7a6b]">{job.error}</span>}
                      {job.status === "canceled" && "Canceled"}
                    </div>
                  </div>
                  <div className="flex items-center justify-end gap-2">
                    {job.status === "running" && (
                      <>
                        <div className="track mr-2 flex-1">
                          <div className="fill" style={{ width: `${pct}%` }} />
                        </div>
                        <button
                          className="btn-ghost flex h-[27px] w-[27px] items-center justify-center"
                          onClick={() => act.cancelConversion(job.id)}
                          title="Cancel"
                        >
                          <X size={14} />
                        </button>
                      </>
                    )}
                    {job.status === "completed" && job.outputPath && (
                      <>
                        <CircleCheck size={19} className="mr-1 text-[var(--green)]" />
                        <button
                          className="btn-ghost h-[27px] px-2.5 text-[12px]"
                          onClick={() => act.openFile(undefined, job.outputPath!)}
                        >
                          Open File
                        </button>
                        <button
                          className="btn-ghost h-[27px] px-2.5 text-[12px]"
                          onClick={() => act.showInFolder(undefined, job.outputPath!)}
                        >
                          Show in Folder
                        </button>
                      </>
                    )}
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
