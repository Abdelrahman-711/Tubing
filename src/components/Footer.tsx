import { useStore, counts, fmtSpeed, fmtBytes } from "../store";

export function Footer() {
  const { s } = useStore();
  const { running } = counts(s);
  return (
    <footer className="flex h-[28px] shrink-0 items-center justify-end border-t border-[var(--divider)] px-[18px] text-[11.5px] tabular-nums text-[var(--text-2)]">
      {s.net.connected ? "All systems operational" : "Offline"} • {running} task{running === 1 ? "" : "s"} downloading • Global speed:{" "}
      {fmtSpeed(s.globalSpeed)} • {fmtBytes(s.disk.free).replace(".0", "")} free space
    </footer>
  );
}
