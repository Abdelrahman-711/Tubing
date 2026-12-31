import { useEffect } from "react";
import { StoreProvider, useStore } from "./store";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import { UrlCard } from "./components/UrlCard";
import { PlaylistCard } from "./components/PlaylistCard";
import { DownloadsCard } from "./components/DownloadsCard";
import { Footer } from "./components/Footer";
import { PlaylistsPage } from "./components/PlaylistsPage";
import { AudioExtractorPage } from "./components/AudioExtractorPage";
import { BatchDownloadPage } from "./components/BatchDownloadPage";
import { CompletedPage } from "./components/CompletedPage";
import { ConverterPage } from "./components/ConverterPage";
import { BrowserPage } from "./components/BrowserPage";
import { PreferencesPage } from "./components/PreferencesPage";

function Shell() {
  const { s } = useStore();

  useEffect(() => {
    const ctx = (e: MouseEvent) => {
      if (s.modalBlocked || !(e.target as HTMLElement).closest("input, textarea")) {
        e.preventDefault();
      }
    };
    const keys = (e: KeyboardEvent) => {
      if (s.modalBlocked) {
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (
        e.key === "F5" ||
        (e.ctrlKey && ["r", "p", "f", "g", "u"].includes(e.key.toLowerCase()))
      ) {
        e.preventDefault();
      }
    };
    const wheel = (e: WheelEvent) => {
      if (s.modalBlocked) {
        e.preventDefault();
        e.stopPropagation();
      }
    };

    document.addEventListener("contextmenu", ctx, true);
    window.addEventListener("keydown", keys, true);
    window.addEventListener("wheel", wheel, { capture: true, passive: false });
    return () => {
      document.removeEventListener("contextmenu", ctx, true);
      window.removeEventListener("keydown", keys, true);
      window.removeEventListener("wheel", wheel, true);
    };
  }, [s.modalBlocked]);

  return (
    <div
      data-theme={s.theme}
      aria-busy={s.modalBlocked}
      className="relative flex h-full flex-col overflow-hidden text-[var(--text)]"
    >
      <div className="backdrop" />
      <TitleBar />
      <div className="relative z-10 flex min-h-0 flex-1">
        <Sidebar />
        <main className="flex min-w-0 flex-1 flex-col">
          <TopBar />
          <div className="flex min-h-0 flex-1 flex-col gap-[12px] px-[18px] pt-[14px]">
            {s.page === "downloader" && (
              <>
                <UrlCard />
                <PlaylistCard />
                <DownloadsCard />
              </>
            )}
            {s.page === "playlists" && <PlaylistsPage />}
            {s.page === "audio" && <AudioExtractorPage />}
            {s.page === "batch" && <BatchDownloadPage />}
            {s.page === "completed" && <CompletedPage />}
            {s.page === "converter" && <ConverterPage />}
            {s.page === "browser" && <BrowserPage />}
            {s.page === "preferences" && <PreferencesPage />}
          </div>
          <Footer />
        </main>
      </div>

      {/* Modal dimmer & input blocker while native Windows picker dialog is open */}
      {s.modalBlocked && (
        <div
          className="fixed inset-0 z-[9999] bg-black/35 transition-opacity"
          onMouseDown={(e) => {
            e.preventDefault();
            e.stopPropagation();
          }}
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
          }}
          onDoubleClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
          }}
        />
      )}

      {s.toast && (
        <div
          key={s.toast.id}
          className="toast popover fixed bottom-[42px] left-1/2 z-50 -translate-x-1/2 px-4 py-2 text-[12px]"
        >
          {s.toast.text}
        </div>
      )}
    </div>
  );
}

export default function App() {
  return (
    <StoreProvider>
      <Shell />
    </StoreProvider>
  );
}
