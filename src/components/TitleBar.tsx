import { useEffect, useState, type MouseEvent } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

/** Custom Windows title bar: centered title, reliable Rust-driven drag & Windows caption buttons. */
export function TitleBar() {
  const [maximized, setMaximized] = useState(false);
  const tauri = isTauri();

  useEffect(() => {
    if (!tauri) return;
    const syncMax = () => {
      invoke<boolean>("window_control", { action: "is_maximized" })
        .then(setMaximized)
        .catch(() => {});
    };
    syncMax();
    window.addEventListener("resize", syncMax);
    return () => window.removeEventListener("resize", syncMax);
  }, [tauri]);

  const onBarMouseDown = (e: MouseEvent<HTMLDivElement>) => {
    if (!tauri || e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    if (e.detail === 2) {
      invoke<boolean>("window_control", { action: "toggle_maximize" })
        .then(setMaximized)
        .catch(() => {});
    } else {
      invoke("window_control", { action: "start_dragging" }).catch(() => {});
    }
  };

  const doMinimize = () => {
    if (tauri) invoke("window_control", { action: "minimize" }).catch(() => {});
  };
  const doToggleMax = () => {
    if (tauri) {
      invoke<boolean>("window_control", { action: "toggle_maximize" })
        .then(setMaximized)
        .catch(() => {});
    }
  };
  const doClose = () => {
    if (tauri) invoke("window_control", { action: "close" }).catch(() => {});
  };

  return (
    <div
      onMouseDown={onBarMouseDown}
      className="relative z-20 flex h-[32px] shrink-0 select-none items-center border-b border-[var(--divider)] bg-[var(--chrome)]"
    >
      <div className="pointer-events-none absolute inset-0 flex items-center justify-center text-[12.5px] font-semibold tracking-[0.01em] text-[var(--text)]">
        Tubing
      </div>
      <div className="relative z-10 ml-auto flex h-full" onMouseDown={(e) => e.stopPropagation()}>
        <CaptionButton label="Minimize" glyph={"\uE921"} onClick={doMinimize} />
        <CaptionButton
          label={maximized ? "Restore Down" : "Maximize"}
          glyph={maximized ? "\uE923" : "\uE922"}
          onClick={doToggleMax}
        />
        <CaptionButton label="Close" glyph={"\uE8BB"} close onClick={doClose} />
      </div>
    </div>
  );
}

function CaptionButton({
  label,
  glyph,
  onClick,
  close,
}: {
  label: string;
  glyph: string;
  onClick: () => void;
  close?: boolean;
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      className={`caption-glyph flex h-full w-[46px] items-center justify-center text-[var(--text)] transition-colors ${
        close
          ? "hover:bg-[#c42b1c] hover:text-white active:bg-[#c42b1c]/80"
          : "hover:bg-[var(--hover)] active:bg-white/5"
      }`}
    >
      {glyph}
    </button>
  );
}
