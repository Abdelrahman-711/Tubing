import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useReducer,
  useRef,
  type Dispatch,
  type ReactNode,
} from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Page =
  | "downloader"
  | "playlists"
  | "audio"
  | "batch"
  | "completed"
  | "converter"
  | "browser"
  | "preferences";

export type DlStatus = "queued" | "downloading" | "converting" | "paused" | "completed" | "error";

export interface DownloadOptions {
  height: number | null;
  qualityLabel: string;
  audioOnly: boolean;
  audioFormat?: string;
  audioKbps: number;
  subsMode: string;
  subLangs?: string | null;
  includeThumbnails: boolean;
  keepUploadDate: boolean;
  entirePlaylist: boolean;
}

export interface Download {
  id: string;
  url: string;
  videoId?: string | null;
  playlistTitle?: string | null;
  channel?: string | null;
  title: string;
  thumbnail?: string | null;
  status: DlStatus;
  progress: number;
  speed: number;
  eta: number;
  downloaded: number;
  total: number;
  quality: string;
  phaseLabel?: string | null;
  error?: string | null;
  limit: number | null;
  saveFolder: string;
  finalPath?: string | null;
  uploadDate?: string | null;
  options: DownloadOptions;
  createdAt: number;
}

export interface SavedFeed {
  id: string;
  url: string;
  title: string;
  channel: string;
  isPlaylist: boolean;
  videoCount: number;
  newCount: number;
  durationLabel: string;
  thumbnail?: string | null;
  lastCheckedMs: number;
}

export interface CompletedHistoryItem {
  id: string;
  url: string;
  title: string;
  channel?: string | null;
  playlistTitle?: string | null;
  thumbnail?: string | null;
  quality: string;
  audioOnly: boolean;
  sizeBytes: number;
  finalPath: string;
  completedAtMs: number;
}

export interface UserPreferences {
  maxConcurrent: number;
  playlistSubfolders: boolean;
  glassOpacity: number;
  defaultHeight: number;
  defaultAudioKbps: number;
  defaultEmbedSubs: boolean;
  defaultEmbedThumbnail: boolean;
  defaultKeepDate: boolean;
}

export interface ConversionJob {
  id: string;
  inputPath: string;
  fileName: string;
  targetFormat: string;
  presetLabel: string;
  progress: number;
  status: "running" | "completed" | "error" | "canceled";
  outputPath?: string | null;
  outputBytes: number;
  error?: string | null;
}

export interface VideoFormatOption {
  height: number;
  fps: number;
  label: string;
  shortQuality: string;
  estBytes: number;
  singleEstBytes: number;
}

export interface PlaylistEntryItem {
  index: number;
  id: string;
  url: string;
  title: string;
  channel: string;
  durationSec: number;
  durationLabel: string;
  thumbnail?: string | null;
  maxHeight?: number | null;
  uploadDate?: string | null;
  heightBytes: Record<string, number>;
  audioBytes: number;
  enSubLangs?: string | null;
}

export interface AnalysisResult {
  url: string;
  singleUrl: string;
  id: string;
  singleId: string;
  isPlaylist: boolean;
  hasSingleVideo: boolean;
  title: string;
  singleTitle: string;
  channel: string;
  count: number;
  durationSec: number;
  singleDurationSec: number;
  durationLabel: string;
  singleDurationLabel: string;
  thumbnail?: string | null;
  singleThumbnail?: string | null;
  videoOptions: VideoFormatOption[];
  audioEstBytes: number;
  singleAudioEstBytes: number;
  hasEnSubs: boolean;
  hasAnySubs: boolean;
  enSubLangs?: string | null;
  allSubLangs?: string | null;
  uploadDate?: string | null;
  entries: PlaylistEntryItem[];
}

export interface SearchResultItem {
  id: string;
  url: string;
  title: string;
  channel: string;
  durationLabel: string;
  thumbnail?: string | null;
}

export interface DiskStats {
  kind: string;
  drive: string;
  free: number;
  total: number;
}

export interface NetStats {
  connected: boolean;
  link_bps: number;
}

export interface State {
  ready: boolean;
  modalBlocked: boolean;
  page: Page;
  theme: "dark" | "light";
  url: string;
  autoClipboard: boolean;
  analyzing: boolean;
  analyzeProgress: { current: number; total: number } | null;
  analyzeError: string | null;
  analysis: AnalysisResult | null;
  selectedEntries: number[];
  selectedHeight: number | null;
  audioFmt: string;
  subsFmt: string;
  entirePlaylist: boolean;
  thumbnails: boolean;
  audioOnly: boolean;
  keepDate: boolean;
  folder: string;
  globalLimit: number | null;
  globalSpeed: number;
  downloads: Download[];
  savedFeeds: SavedFeed[];
  completedHistory: CompletedHistoryItem[];
  conversions: ConversionJob[];
  preferences: UserPreferences;
  browserUrl: string;
  browserOpen: boolean;
  history: number[];
  toast: { id: number; text: string } | null;
  disk: DiskStats;
  net: NetStats;
  user: { name: string };
  badges: { playlists: number; completed: number };
}

const MB = 1e6;
const GB = 1e9;

export const AUDIO_OPTIONS = [
  { label: "MP3 • High Quality (320 kbps)", kbps: 320 },
  { label: "MP3 • Standard (192 kbps)", kbps: 192 },
  { label: "MP3 • Small (128 kbps)", kbps: 128 },
];

export const SUB_OPTIONS = [
  { label: "English (SRT) • Embed", mode: "embed" },
  { label: "All Languages (SRT) • Embed", mode: "embed_all" },
  { label: "No subtitles", mode: "none" },
];

const DEFAULT_PREFS: UserPreferences = {
  maxConcurrent: 3,
  playlistSubfolders: true,
  glassOpacity: 0.4,
  defaultHeight: 2160,
  defaultAudioKbps: 320,
  defaultEmbedSubs: true,
  defaultEmbedThumbnail: true,
  defaultKeepDate: false,
};

const initial: State = {
  ready: false,
  modalBlocked: false,
  page: "downloader",
  theme: "dark",
  url: "",
  autoClipboard: false,
  analyzing: false,
  analyzeProgress: null,
  analyzeError: null,
  analysis: null,
  selectedEntries: [],
  selectedHeight: null,
  audioFmt: AUDIO_OPTIONS[0].label,
  subsFmt: SUB_OPTIONS[0].label,
  entirePlaylist: true,
  thumbnails: true,
  audioOnly: false,
  keepDate: false,
  folder: "C:\\Users\\Downloads\\Tubing",
  globalLimit: null,
  globalSpeed: 0,
  downloads: [],
  savedFeeds: [],
  completedHistory: [],
  conversions: [],
  preferences: DEFAULT_PREFS,
  browserUrl: "https://www.youtube.com",
  browserOpen: false,
  history: Array.from({ length: 40 }, () => 0),
  toast: null,
  disk: { kind: "SSD", drive: "C:", free: 0, total: 1 },
  net: { connected: true, link_bps: 1_000_000_000 },
  user: { name: "User" },
  badges: { playlists: 0, completed: 0 },
};

export type Action =
  | { type: "set"; patch: Partial<State> }
  | { type: "toast"; text: string }
  | { type: "clearToast"; id: number };

function reducer(s: State, a: Action): State {
  switch (a.type) {
    case "set":
      return { ...s, ...a.patch };
    case "toast":
      return { ...s, toast: { id: Date.now(), text: a.text } };
    case "clearToast":
      return s.toast?.id === a.id ? { ...s, toast: null } : s;
  }
}

export function counts(s: State) {
  const activeRunning = s.downloads.filter(
    (d) => d.status === "downloading" || d.status === "converting",
  ).length;
  const queued = s.downloads.filter((d) => d.status === "queued").length;
  const paused = s.downloads.filter((d) => d.status === "paused").length;
  const completed = s.downloads.filter((d) => d.status === "completed").length;
  const failed = s.downloads.filter((d) => d.status === "error").length;
  return { running: activeRunning, queued, paused, completed, failed };
}

export function bestEntryBytesForHeight(
  heightBytes: Record<string, number>,
  targetH: number | null,
): number {
  const entries = Object.entries(heightBytes).map(([k, v]) => [Number(k), v] as const);
  if (entries.length === 0) return 0;
  if (!targetH || targetH <= 0) {
    return Math.max(...entries.map(([, b]) => b));
  }
  const exact = heightBytes[String(targetH)];
  if (exact != null) return exact;
  const below = entries.filter(([h]) => h <= targetH).sort((a, b) => b[0] - a[0]);
  if (below.length > 0) return below[0][1];
  return Math.min(...entries.map(([, b]) => b));
}

export interface StoreActions {
  analyzeUrl: (overrideUrl?: string) => Promise<void>;
  cancelAnalyze: () => Promise<void>;
  searchVideos: (query: string) => Promise<SearchResultItem[]>;
  startDownload: (startNow: boolean) => Promise<void>;
  enqueueUrlList: (urls: string[], options: DownloadOptions, startNow: boolean) => Promise<number>;
  pickFolder: () => Promise<void>;
  pickMediaFiles: () => Promise<string[]>;
  pickBatchTextFile: () => Promise<string | null>;
  pauseTask: (id: string) => Promise<void>;
  resumeTask: (id: string) => Promise<void>;
  removeTask: (id: string) => Promise<void>;
  pauseAll: () => Promise<void>;
  resumeAll: () => Promise<void>;
  removeFinished: () => Promise<void>;
  setTaskLimit: (id: string, limit: number | null) => Promise<void>;
  setGlobalLimit: (limit: number | null) => Promise<void>;
  openFile: (id?: string, directPath?: string) => Promise<void>;
  showInFolder: (id?: string, directPath?: string) => Promise<void>;
  setTheme: (theme: "dark" | "light") => void;
  setAutoClipboard: (enabled: boolean) => void;
  updatePreferences: (patch: Partial<UserPreferences>) => Promise<void>;
  addSavedFeed: (url: string) => Promise<void>;
  refreshSavedFeed: (id: string) => Promise<void>;
  removeSavedFeed: (id: string) => Promise<void>;
  removeHistoryItem: (id: string) => Promise<void>;
  clearCompletedHistory: (missingOnly: boolean) => Promise<void>;
  startConversions: (req: {
    inputPaths: string[];
    targetFormat: string;
    videoMode: string;
    maxHeight: number | null;
    audioKbps: number;
    outputDir: string | null;
  }) => Promise<void>;
  cancelConversion: (id: string) => Promise<void>;
  clearFinishedConversions: () => Promise<void>;
}

const Ctx = createContext<{ s: State; d: Dispatch<Action>; act: StoreActions } | null>(null);

export function StoreProvider({ children }: { children: ReactNode }) {
  const [s, d] = useReducer(reducer, initial);

  // Sync translucent backdrop opacity CSS variable whenever preferences change
  useEffect(() => {
    document.documentElement.style.setProperty(
      "--glass-alpha",
      String(s.preferences.glassOpacity ?? 0.4),
    );
  }, [s.preferences.glassOpacity]);

  useEffect(() => {
    if (!isTauri()) return;
    let mounted = true;

    Promise.all([
      invoke<{
        folder: string;
        theme: string;
        autoClipboard: boolean;
        globalLimit: number | null;
        downloads: Download[];
        savedFeeds: SavedFeed[];
        completedHistory: CompletedHistoryItem[];
        preferences: UserPreferences;
        disk: DiskStats;
        net: NetStats;
        user: { name: string };
        history: number[];
        badges: { playlists: number; completed: number };
      }>("get_bootstrap"),
      invoke<ConversionJob[]>("get_conversions"),
    ]).then(([b, convs]) => {
      if (!mounted) return;
      const prefs = b.preferences ?? DEFAULT_PREFS;
      const defAudio =
        AUDIO_OPTIONS.find((o) => o.kbps === prefs.defaultAudioKbps)?.label ?? AUDIO_OPTIONS[0].label;
      d({
        type: "set",
        patch: {
          ready: true,
          folder: b.folder,
          theme: b.theme === "light" ? "light" : "dark",
          autoClipboard: b.autoClipboard,
          globalLimit: b.globalLimit,
          downloads: b.downloads,
          savedFeeds: b.savedFeeds ?? [],
          completedHistory: b.completedHistory ?? [],
          conversions: convs ?? [],
          preferences: prefs,
          audioFmt: defAudio,
          thumbnails: prefs.defaultEmbedThumbnail,
          keepDate: prefs.defaultKeepDate,
          disk: b.disk,
          net: b.net,
          user: b.user,
          history: b.history.length > 0 ? b.history : initial.history,
          badges: b.badges,
        },
      });
    });

    const unsubs: Promise<() => void>[] = [
      listen<{ globalSpeed: number; history: number[]; disk: DiskStats; net: NetStats }>(
        "tubing://stats",
        (ev) => {
          d({
            type: "set",
            patch: {
              globalSpeed: ev.payload.globalSpeed,
              history: ev.payload.history,
              disk: ev.payload.disk,
              net: ev.payload.net,
            },
          });
        },
      ),
      listen<Download[]>("tubing://downloads", (ev) => {
        const downloads = ev.payload;
        const liveSpeed = downloads.reduce(
          (sum, x) => sum + (x.status === "downloading" ? x.speed : 0),
          0,
        );
        d({ type: "set", patch: { downloads, globalSpeed: liveSpeed } });
      }),
      listen<CompletedHistoryItem[]>("tubing://history", (ev) => {
        d({ type: "set", patch: { completedHistory: ev.payload } });
      }),
      listen<SavedFeed[]>("tubing://feeds", (ev) => {
        d({ type: "set", patch: { savedFeeds: ev.payload } });
      }),
      listen<ConversionJob[]>("tubing://conversions", (ev) => {
        d({ type: "set", patch: { conversions: ev.payload } });
      }),
      listen<{ playlists: number; completed: number }>("tubing://badges", (ev) => {
        d({ type: "set", patch: { badges: ev.payload } });
      }),
      listen<DiskStats>("tubing://disk", (ev) => {
        d({ type: "set", patch: { disk: ev.payload } });
      }),
      listen<number | null>("tubing://global-limit", (ev) => {
        d({ type: "set", patch: { globalLimit: ev.payload } });
      }),
      listen<boolean>("tubing://modal-blocked", (ev) => {
        d({ type: "set", patch: { modalBlocked: ev.payload } });
      }),
      listen<{ current: number; total: number }>("tubing://analyze-progress", (ev) => {
        d({ type: "set", patch: { analyzeProgress: ev.payload } });
      }),
      listen<{ open: boolean; url: string }>("tubing://browser-status", (ev) => {
        d({
          type: "set",
          patch: {
            browserOpen: ev.payload.open,
            ...(ev.payload.url ? { browserUrl: ev.payload.url } : {}),
          },
        });
      }),
    ];

    return () => {
      mounted = false;
      unsubs.forEach((p) => p.then((u) => u()));
    };
  }, []);

  useEffect(() => {
    if (!s.toast) return;
    const id = s.toast.id;
    const t = setTimeout(() => d({ type: "clearToast", id }), 2800);
    return () => clearTimeout(t);
  }, [s.toast]);

  const prefsRef = useRef(s.preferences);
  prefsRef.current = s.preferences;
  const analyzingRef = useRef(s.analyzing);
  analyzingRef.current = s.analyzing;
  const modalRef = useRef(s.modalBlocked);
  modalRef.current = s.modalBlocked;
  const urlRef = useRef(s.url);
  urlRef.current = s.url;

  const analyzeUrl = useCallback(async (overrideUrl?: string) => {
    const target = (overrideUrl ?? urlRef.current).trim();
    if (!target) return;
    d({
      type: "set",
      patch: { url: target, analyzing: true, analyzeProgress: null, analyzeError: null },
    });
    try {
      const res = await invoke<AnalysisResult>("analyze_link", { url: target });
      const prefH = prefsRef.current.defaultHeight;
      const preferredOpt =
        res.videoOptions.find((o) => o.height <= prefH) ?? res.videoOptions[0];
      const bestHeight = preferredOpt?.height ?? null;
      const defaultSubs = !prefsRef.current.defaultEmbedSubs
        ? SUB_OPTIONS[2].label
        : res.hasEnSubs
          ? SUB_OPTIONS[0].label
          : SUB_OPTIONS[2].label;
      d({
        type: "set",
        patch: {
          analyzing: false,
          analyzeProgress: null,
          analyzeError: null,
          analysis: res,
          selectedEntries: res.entries.map((e) => e.index),
          selectedHeight: bestHeight,
          entirePlaylist: res.isPlaylist && !res.hasSingleVideo,
          subsFmt: defaultSubs,
        },
      });
    } catch (err) {
      const msg = String(err);
      if (msg.includes("Analysis canceled")) return;
      d({
        type: "set",
        patch: {
          analyzing: false,
          analyzeProgress: null,
          analyzeError: msg,
        },
      });
    }
  }, []);

  const cancelAnalyze = useCallback(async () => {
    d({ type: "set", patch: { analyzing: false, analyzeProgress: null } });
    if (isTauri()) {
      await invoke("cancel_analyze").catch(() => {});
    }
  }, []);

  // Listen to Win32 native clipboard-url events (GetClipboardSequenceNumber) and Browser "Send to Tubing" events
  useEffect(() => {
    if (!isTauri()) return;
    const unClip = listen<string>("tubing://clipboard-url", (ev) => {
      const clipUrl = ev.payload.trim();
      if (!clipUrl || clipUrl === urlRef.current || modalRef.current) return;
      // Don't hijack focus if the user is actively typing inside an input/textarea
      const activeTag = document.activeElement?.tagName.toLowerCase();
      if (activeTag === "input" || activeTag === "textarea") return;
      d({ type: "set", patch: { url: clipUrl, page: "downloader" } });
      d({ type: "toast", text: "Auto-detected copied media link" });
      analyzeUrl(clipUrl);
    });
    const unBrowserSend = listen<string>("tubing://browser-send", (ev) => {
      const sentUrl = ev.payload.trim();
      if (!sentUrl) return;
      d({ type: "set", patch: { url: sentUrl, page: "downloader" } });
      d({ type: "toast", text: "Loaded video from Tubing Browser" });
      analyzeUrl(sentUrl);
    });
    return () => {
      unClip.then((u) => u());
      unBrowserSend.then((u) => u());
    };
  }, [analyzeUrl]);

  const searchVideos = useCallback(async (query: string) => {
    return await invoke<SearchResultItem[]>("search_videos", { query });
  }, []);

  const startDownload = useCallback(
    async (startNow: boolean) => {
      const a = s.analysis;
      if (!a) return;
      const opt =
        a.videoOptions.find((o) => o.height === s.selectedHeight) ?? a.videoOptions[0];
      const audioMeta =
        AUDIO_OPTIONS.find((o) => o.label === s.audioFmt) ?? AUDIO_OPTIONS[0];
      const subMeta =
        SUB_OPTIONS.find((o) => o.label === s.subsFmt) ?? SUB_OPTIONS[2];

      const usePlaylist = a.isPlaylist && s.entirePlaylist;

      if (usePlaylist) {
        const chosenSet = new Set(s.selectedEntries);
        const chosen = a.entries.filter((e) => chosenSet.has(e.index));
        if (chosen.length === 0) {
          d({ type: "toast", text: "Select at least one video from the playlist" });
          return;
        }
        const reqs = chosen.map((entry) => {
          const estBytes = s.audioOnly
            ? Math.round((entry.audioBytes * audioMeta.kbps) / 320)
            : bestEntryBytesForHeight(entry.heightBytes, opt?.height ?? null);
          const effHeight =
            opt?.height && entry.maxHeight
              ? Math.min(opt.height, entry.maxHeight)
              : (opt?.height ?? null);
          const qBadge =
            effHeight && opt && effHeight < opt.height ? `${effHeight}p` : (opt?.shortQuality ?? "Best");

          return {
            url: entry.url,
            videoId: entry.id || null,
            playlistTitle: a.title,
            channel: entry.channel || a.channel,
            title: entry.title,
            thumbnail: entry.thumbnail ?? a.thumbnail ?? null,
            estBytes,
            uploadDate: entry.uploadDate ?? null,
            options: {
              height: opt?.height ?? null,
              qualityLabel: qBadge,
              audioOnly: s.audioOnly,
              audioFormat: "mp3",
              audioKbps: audioMeta.kbps,
              subsMode: subMeta.mode,
              subLangs:
                subMeta.mode === "embed_all"
                  ? (a.allSubLangs ?? null)
                  : (entry.enSubLangs ?? a.enSubLangs ?? null),
              includeThumbnails: s.thumbnails,
              keepUploadDate: s.keepDate,
              entirePlaylist: false,
            },
          };
        });

        const added = await invoke<number>("enqueue_downloads", {
          reqs,
          startNow,
          isPlaylistBatch: true,
        });
        const anyRunning = s.downloads.some(
          (x) => x.status === "downloading" || x.status === "converting" || x.status === "queued",
        );
        d({
          type: "toast",
          text: startNow
            ? `Started playlist (${added} videos, ${s.preferences.maxConcurrent} concurrent)`
            : anyRunning
              ? `Queued ${added} playlist videos at end of active queue`
              : `Added ${added} playlist videos to queue (click Resume All to start)`,
        });
      } else {
        const singleEst = s.audioOnly
          ? Math.round((a.singleAudioEstBytes * audioMeta.kbps) / 320)
          : (opt?.singleEstBytes ?? opt?.estBytes ?? 0);

        const req = {
          url: a.singleUrl,
          videoId: a.singleId || a.id || null,
          playlistTitle: null,
          channel: a.channel,
          title: a.singleTitle,
          thumbnail: a.singleThumbnail ?? a.thumbnail ?? null,
          estBytes: singleEst,
          uploadDate: a.uploadDate ?? null,
          options: {
            height: opt?.height ?? null,
            qualityLabel: opt?.shortQuality ?? "Best",
            audioOnly: s.audioOnly,
            audioFormat: "mp3",
            audioKbps: audioMeta.kbps,
            subsMode: subMeta.mode,
            subLangs:
              subMeta.mode === "embed_all"
                ? (a.allSubLangs ?? null)
                : (a.enSubLangs ?? null),
            includeThumbnails: s.thumbnails,
            keepUploadDate: s.keepDate,
            entirePlaylist: false,
          },
        };

        await invoke<number>("enqueue_downloads", {
          reqs: [req],
          startNow,
          isPlaylistBatch: false,
        });
        if (!startNow) {
          const anyRunning = s.downloads.some(
            (x) => x.status === "downloading" || x.status === "converting" || x.status === "queued",
          );
          d({
            type: "toast",
            text: anyRunning
              ? "Added video to end of active queue"
              : "Added video to queue (click Resume All or Play to start)",
          });
        }
      }
    },
    [
      s.analysis,
      s.selectedEntries,
      s.selectedHeight,
      s.audioFmt,
      s.subsFmt,
      s.entirePlaylist,
      s.audioOnly,
      s.thumbnails,
      s.keepDate,
      s.downloads,
      s.preferences.maxConcurrent,
    ],
  );

  const pickFolder = useCallback(async () => {
    if (modalRef.current) return;
    d({ type: "set", patch: { modalBlocked: true } });
    try {
      const chosen = await invoke<string | null>("pick_download_folder");
      if (chosen) {
        d({ type: "set", patch: { folder: chosen } });
      }
    } finally {
      d({ type: "set", patch: { modalBlocked: false } });
    }
  }, []);

  const pickMediaFiles = useCallback(async () => {
    if (modalRef.current) return [];
    d({ type: "set", patch: { modalBlocked: true } });
    try {
      return await invoke<string[]>("pick_media_files");
    } finally {
      d({ type: "set", patch: { modalBlocked: false } });
    }
  }, []);

  const pickBatchTextFile = useCallback(async () => {
    if (modalRef.current) return null;
    d({ type: "set", patch: { modalBlocked: true } });
    try {
      return await invoke<string | null>("pick_batch_text_file");
    } finally {
      d({ type: "set", patch: { modalBlocked: false } });
    }
  }, []);

  const act: StoreActions = {
    analyzeUrl,
    cancelAnalyze,
    searchVideos,
    startDownload,
    enqueueUrlList: async (urls, options, startNow) => {
      return await invoke<number>("enqueue_url_list", { urls, options, startNow });
    },
    pickFolder,
    pickMediaFiles,
    pickBatchTextFile,
    pauseTask: (id) => invoke("pause_download", { id }),
    resumeTask: (id) => invoke("resume_download", { id }),
    removeTask: (id) => invoke("remove_download", { id }),
    pauseAll: () => invoke("pause_all_downloads"),
    resumeAll: () => invoke("resume_all_downloads"),
    removeFinished: () => invoke("remove_finished_downloads"),
    setTaskLimit: (id, limit) => invoke("set_download_limit", { id, limit }),
    setGlobalLimit: async (limit) => {
      d({ type: "set", patch: { globalLimit: limit } });
      await invoke("set_global_speed_limit", { limit });
    },
    openFile: async (id, directPath) => {
      try {
        await invoke("open_downloaded_file", {
          id: id ?? null,
          directPath: directPath ?? null,
        });
      } catch (e) {
        d({ type: "toast", text: String(e) });
      }
    },
    showInFolder: async (id, directPath) => {
      try {
        await invoke("show_downloaded_in_folder", {
          id: id ?? null,
          directPath: directPath ?? null,
        });
      } catch (e) {
        d({ type: "toast", text: String(e) });
      }
    },
    setTheme: (theme) => {
      d({ type: "set", patch: { theme } });
      if (isTauri()) invoke("set_ui_prefs", { theme, autoClipboard: null });
    },
    setAutoClipboard: (autoClipboard) => {
      d({ type: "set", patch: { autoClipboard } });
      if (isTauri()) invoke("set_ui_prefs", { theme: null, autoClipboard });
    },
    updatePreferences: async (patch) => {
      const next = { ...s.preferences, ...patch };
      d({ type: "set", patch: { preferences: next } });
      if (isTauri()) await invoke("update_preferences", { prefs: next });
    },
    addSavedFeed: async (url) => {
      await invoke("add_saved_feed", { url });
    },
    refreshSavedFeed: async (id) => {
      await invoke("refresh_saved_feed", { id });
    },
    removeSavedFeed: async (id) => {
      await invoke("remove_saved_feed", { id });
    },
    removeHistoryItem: async (id) => {
      await invoke("remove_history_item", { id });
    },
    clearCompletedHistory: async (missingOnly) => {
      await invoke("clear_completed_history", { missingOnly });
    },
    startConversions: async (req) => {
      await invoke("start_conversions", { req });
    },
    cancelConversion: async (id) => {
      await invoke("cancel_conversion", { id });
    },
    clearFinishedConversions: async () => {
      await invoke("clear_finished_conversions");
    },
  };

  return <Ctx.Provider value={{ s, d, act }}>{children}</Ctx.Provider>;
}

export function useStore() {
  const c = useContext(Ctx);
  if (!c) throw new Error("StoreProvider missing");
  return c;
}

/* ---------- formatting ---------- */
export function fmtBytes(b: number): string {
  if (!b || b <= 0) return "—";
  if (b >= GB) return `${(b / GB).toFixed(1)} GB`;
  if (b >= MB) return `${Math.round(b / MB)} MB`;
  return `${Math.max(1, Math.round(b / 1e3))} KB`;
}
export const fmtSpeed = (bps: number) => `${(bps / MB).toFixed(1)} MB/s`;
export function fmtLink(bps: number): string {
  if (!bps || bps <= 0) return "Connected";
  return bps >= 1e9 ? `${(bps / 1e9).toFixed(1)} Gbps` : `${Math.round(bps / 1e6)} Mbps`;
}
export function fmtEta(sec: number): string {
  if (!sec || sec <= 0) return "—";
  if (sec < 60) return `${Math.round(sec)}s`;
  const m = Math.floor(sec / 60);
  return m < 60 ? `${m}m ${Math.round(sec % 60)}s` : `${Math.floor(m / 60)}h ${m % 60}m`;
}
export function fmtDurationSec(sec: number): string {
  if (!sec || sec <= 0) return "0m";
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = Math.floor(sec % 60);
  if (h > 0) return `${h}h ${String(m).padStart(2, "0")}m`;
  if (m > 0) return `${m}m ${String(s).padStart(2, "0")}s`;
  return `${s}s`;
}
