import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Film, Music } from "lucide-react";

/* ---------- Popover (fixed-positioned, never clipped by scroll areas) ---------- */
export function Popover({
  anchor, open, onClose, children, align = "left", width,
}: {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  align?: "left" | "right";
  width?: number;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ top: number; left: number; w: number } | null>(null);

  useLayoutEffect(() => {
    if (!open || !anchor.current) return;
    const r = anchor.current.getBoundingClientRect();
    const w = width ?? r.width;
    let left = align === "left" ? r.left : r.right - w;
    left = Math.max(8, Math.min(left, window.innerWidth - w - 8));
    let top = r.bottom + 6;
    const h = ref.current?.offsetHeight ?? 0;
    if (h && top + h > window.innerHeight - 8) top = Math.max(8, r.top - h - 6);
    setPos({ top, left, w });
  }, [open, anchor, align, width]);

  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      if (ref.current?.contains(e.target as Node) || anchor.current?.contains(e.target as Node)) return;
      onClose();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    const away = () => onClose();
    const onScroll = (e: Event) => {
      // Allow scrolling inside the popover itself (e.g. search results, playlist picker) without closing it!
      if (ref.current && e.target instanceof Node && ref.current.contains(e.target)) {
        return;
      }
      onClose();
    };
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    window.addEventListener("resize", away);
    document.addEventListener("scroll", onScroll, true);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
      window.removeEventListener("resize", away);
      document.removeEventListener("scroll", onScroll, true);
    };
  }, [open, onClose, anchor]);

  if (!open) return null;
  return createPortal(
    <div
      ref={ref}
      className="popover fixed z-50 py-1 text-[12px]"
      style={{ top: pos?.top ?? -9999, left: pos?.left ?? -9999, width: pos?.w, visibility: pos ? "visible" : "hidden" }}
    >
      {children}
    </div>,
    document.body,
  );
}

export function MenuOption({ selected, onClick, children }: { selected?: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      onClick={onClick}
      className="flex w-full items-center gap-2 px-3 py-[6px] text-left hover:bg-[var(--hover)]"
    >
      <span className="w-3.5 shrink-0 text-[var(--coral)]">{selected && <Check size={13} strokeWidth={2} />}</span>
      <span className="truncate">{children}</span>
    </button>
  );
}

/* ---------- Select ---------- */
export function Select({
  value, options, onChange, disabled, className = "",
}: {
  value: string;
  options: string[];
  onChange: (v: string) => void;
  disabled?: boolean;
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button
        ref={ref}
        disabled={disabled || options.length === 0}
        onClick={() => setOpen((o) => !o)}
        className={`field flex h-[27px] items-center justify-between gap-1 pl-[9px] pr-[6px] text-[11.5px] tracking-[-0.01em] text-[var(--text)] hover:bg-[var(--panel-2)] disabled:opacity-45 ${className}`}
      >
        <span className="truncate">{value}</span>
        <ChevronDown size={14} strokeWidth={1.6} className={`shrink-0 text-[var(--text-2)] transition-transform ${open ? "rotate-180" : ""}`} />
      </button>
      <Popover anchor={ref} open={open} onClose={() => setOpen(false)}>
        {options.map((o) => (
          <MenuOption key={o} selected={o === value} onClick={() => { onChange(o); setOpen(false); }}>
            {o}
          </MenuOption>
        ))}
      </Popover>
    </>
  );
}

/* ---------- Checkbox ---------- */
export function Checkbox({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <label
      className={`group flex min-w-0 cursor-default items-center gap-[8px] text-[11.5px] text-[var(--text)] ${
        disabled ? "opacity-45" : ""
      }`}
    >
      <input
        type="checkbox"
        disabled={disabled}
        className="peer sr-only"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span
        className={`flex h-[15px] w-[15px] shrink-0 items-center justify-center rounded-[4px] border transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-[#ff7a45]/60 ${
          checked
            ? "border-transparent bg-gradient-to-br from-[#ff3b4e] to-[#ff7a45]"
            : "border-[var(--border)] bg-[var(--field)] group-hover:border-white/25"
        }`}
      >
        {checked && <Check size={11} strokeWidth={3} className="text-white" />}
      </span>
      <span className="truncate whitespace-nowrap" title={label}>
        {label}
      </span>
    </label>
  );
}

/* ---------- Media Thumbnail (real URL with fallback neutral placeholder) ---------- */
export function MediaThumb({
  src,
  audio,
  className = "",
  iconSize = 16,
}: {
  src?: string | null;
  audio?: boolean;
  className?: string;
  iconSize?: number;
}) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [src]);
  const Icon = audio ? Music : Film;

  return (
    <div
      className={`relative flex items-center justify-center overflow-hidden rounded-[6px] border border-white/10 ${className}`}
      style={{
        background: audio
          ? "linear-gradient(135deg, #2b3a66, #4a3f6e)"
          : "linear-gradient(135deg, #3a5468, #86644f)",
      }}
    >
      {src && !failed ? (
        <img
          src={src}
          alt=""
          draggable={false}
          onError={() => setFailed(true)}
          className="h-full w-full object-cover"
        />
      ) : (
        <>
          <div className="absolute inset-0 bg-[radial-gradient(circle_at_30%_20%,rgba(255,255,255,0.18),transparent_60%)]" />
          <Icon size={iconSize} strokeWidth={1.4} className="relative text-white/70" />
        </>
      )}
    </div>
  );
}

/* ---------- Logo ---------- */
export function Logo({ size = 34 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" aria-hidden>
      <defs>
        <linearGradient id="tubing-lg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#ff3b4e" />
          <stop offset="1" stopColor="#ff7a45" />
        </linearGradient>
      </defs>
      <rect x="1.5" y="5" width="33" height="27" rx="8" fill="url(#tubing-lg)" />
      <path d="M14.5 12.2v13.6l11-6.8z" fill="#fff" />
      <circle cx="31" cy="31" r="7.2" fill="#e5283c" stroke="rgba(255,255,255,0.85)" strokeWidth="1.4" />
      <path d="M31 27.2v7.2m-3.1-3.1 3.1 3.1 3.1-3.1" stroke="#fff" strokeWidth="1.8" fill="none" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
