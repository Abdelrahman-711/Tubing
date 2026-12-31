import { useState } from "react";
import { RefreshCw, FolderUp, Play, X, CircleCheck, Trash2 } from "lucide-react";
import { useStore, fmtBytes } from "../store";
import { Select, Checkbox } from "../ui";

const TARGETS = [
  { label: "MP4 • H.264 + AAC (Universal)", fmt: "mp4", mode: "h264" },
  { label: "MKV • Instant Remux (No Re-encode)", fmt: "mkv", mode: "copy" },
  { label: "MP4 • Instant Remux (Stream Copy)", fmt: "mp4", mode: "copy" },
  { label: "WEBM • VP9 + Opus", fmt: "webm", mode: "vp9" },
  { label: "MOV • H.264 + AAC", fmt: "mov", mode: "h264" },
  { label: "MP3 • Audio Only (320 kbps)", fmt: "mp3", mode: "h264" },
  { label: "WAV • Lossless PCM Audio", fmt: "wav", mode: "h264" },
];

const RESOLUTIONS = [
  { label: "Keep Original Resolution", height: null },
  { label: "4K UHD (max 2160p)", height: 2160 },
  { label: "Full HD (max 1080p)", height: 1080 },
  { label: "HD (max 720p)", height: 720 },
  { label: "SD (max 480p)", height: 480 },
];

export function ConverterPage() {
  const { s, d, act } = useStore();
  const [staged, setStaged] = useState<string[]>([]);
  const [targetLbl, setTargetLbl] = useState(TARGETS[0].label);
  const [resLbl, setResLbl] = useState(RESOLUTIONS[0].label);
  const [saveInDownloadFolder, setSaveInDownloadFolder] = useState(false);

  const chosenTarget = TARGETS.find((t) => t.label === targetLbl) ?? TARGETS[0];
  const chosenRes = RESOLUTIONS.find((r) => r.label === resLbl) ?? RESOLUTIONS[0];
  const disableScale = chosenTarget.mode === "copy" || ["mp3", "wav"].includes(chosenTarget.fmt);

  const addFiles = async () => {
    const files = await act.pickMediaFiles();
    if (files.length === 0) return;
    setStaged((prev) => Array.from(new Set([...prev, ...files])));
  };

  const startNow = async () => {
    if (staged.length === 0) return;
    const files = staged;
    setStaged([]);
    await act.startConversions({
      inputPaths: files,
      targetFormat: chosenTarget.fmt,
      videoMode: chosenTarget.mode,
      maxHeight: disableScale ? null : chosenRes.height,
      audioKbps: 320,
      outputDir: saveInDownloadFolder ? s.folder : null,
    });
    d({ type: "toast", text: `Started converting ${files.length} file(s) with FFmpeg` });
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-[12px] pb-[12px]">
      <section className="glass flex shrink-0 flex-col gap-3 p-[14px]">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-[14.5px] font-semibold">
            <RefreshCw size={16} className="text-[#ff6a55]" />
            <span>Video & Audio Converter (Bundled FFmpeg)</span>
          </div>
          <div className="flex items-center gap-2">
            <button onClick={addFiles} className="btn-ghost flex h-[30px] items-center gap-1.5 px-3 text-[12px]">
              <FolderUp size={13.5} />
              Add Media Files...
            </button>
            <button
              disabled={staged.length === 0}
              onClick={startNow}
              className="btn-primary flex h-[30px] items-center gap-1.5 px-3.5 text-[12.5px]"
            >
              <Play size={13} fill="currentColor" />
              Convert {staged.length > 0 ? `(${staged.length})` : ""}
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-4">
          <div className="flex items-center gap-2">
            <span className="text-[12px] text-[var(--text-2)]">Output:</span>
            <Select
              value={targetLbl}
              options={TARGETS.map((t) => t.label)}
              onChange={setTargetLbl}
              className="w-[245px]"
            />
          </div>
          <div className="flex items-center gap-2">
            <span className="text-[12px] text-[var(--text-2)]">Resolution:</span>
            <Select
              value={resLbl}
              options={RESOLUTIONS.map((r) => r.label)}
              onChange={setResLbl}
              disabled={disableScale}
              className="w-[195px]"
            />
          </div>
          <Checkbox
            label={`Save to Tubing download folder (${s.folder})`}
            checked={saveInDownloadFolder}
            onChange={setSaveInDownloadFolder}
          />
        </div>

        {staged.length > 0 && (
          <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
            {staged.map((p) => {
              const base = p.split(/[\\/]/).pop() ?? p;
              return (
                <span key={p} className="chip flex items-center gap-1.5 px-2.5 py-1 text-[11.5px]" title={p}>
                  <span className="max-w-[200px] truncate">{base}</span>
                  <button
                    onClick={() => setStaged((prev) => prev.filter((x) => x !== p))}
                    className="text-[var(--text-2)] hover:text-white"
                  >
                    <X size={12} />
                  </button>
                </span>
              );
            })}
          </div>
        )}
      </section>

      <section className="glass flex min-h-0 flex-1 flex-col">
        <div className="flex h-[40px] shrink-0 items-center justify-between border-b border-[var(--divider)] px-[14px]">
          <div className="text-[14px] font-semibold">
            Conversion Queue{" "}
            <span className="font-normal text-[var(--text-2)]">({s.conversions.length})</span>
          </div>
          {s.conversions.some((c) => c.status !== "running") && (
            <button
              className="btn-ghost flex h-[26px] items-center gap-1.5 px-2.5 text-[12px]"
              onClick={act.clearFinishedConversions}
            >
              <Trash2 size={12.5} />
              Clear Finished
            </button>
          )}
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
          {s.conversions.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-1.5 text-[12.5px] text-[var(--text-2)]">
              <span>Click "Add Media Files..." above to convert or remux local videos with zero quality loss.</span>
            </div>
          ) : (
            s.conversions.map((job, idx) => {
              const pct = Math.round(job.progress * 100);
              return (
                <div
                  key={job.id}
                  className="grid h-[54px] grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)] items-center gap-4 border-b border-[var(--divider)] px-[14px]"
                >
                  <div className="min-w-0">
                    <div className="truncate text-[13px] font-medium" title={job.inputPath}>
                      {idx + 1}. {job.fileName}
                    </div>
                    <div className="mt-0.5 truncate text-[11.5px] tabular-nums text-[var(--text-2)]">
                      {job.status === "running" && `Converting to ${job.presetLabel} • ${pct}%`}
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
                          title="Cancel conversion"
                        >
                          <X size={14} />
                        </button>
                      </>
                    )}
                    {job.status === "completed" && job.outputPath && (
                      <>
                        <CircleCheck size={19} className="mr-1 text-[var(--green)]" />
                        <button
                          className="btn-ghost h-[27px] px-[10px] text-[12px]"
                          onClick={() => act.openFile(undefined, job.outputPath!)}
                        >
                          Open File
                        </button>
                        <button
                          className="btn-ghost h-[27px] px-[10px] text-[12px]"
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
