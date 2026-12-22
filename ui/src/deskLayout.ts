import { useCallback, useEffect, useMemo, useState } from "react";
import type { CSSProperties, RefObject } from "react";

export type DeskPanel = "watch" | "side" | "bottom" | "ticket";

interface DeskLayout {
  watch: number | null;
  side: number | null;
  bottom: number | null;
  ticket: number | null;
}

const STORAGE_KEY = "rt.deskLayout";
const GAP_REM = 0.48;
const QUOTE_MIN_REM = 22;
const TOP_MIN_REM = 16;
const DEPTH_MIN_REM = 8;

const LIMITS = {
  watch: { min: 11, max: 28 },
  side: { min: 13, max: 28 },
  bottom: { min: 8, max: 40 },
  ticket: { min: 7, max: 40 },
};

const EMPTY: DeskLayout = { watch: null, side: null, bottom: null, ticket: null };

function loadLayout(): DeskLayout {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return EMPTY;
    const data = JSON.parse(raw) as Partial<Record<DeskPanel, unknown>>;
    const pick = (key: DeskPanel): number | null =>
      typeof data[key] === "number" && Number.isFinite(data[key]) ? (data[key] as number) : null;
    return { watch: pick("watch"), side: pick("side"), bottom: pick("bottom"), ticket: pick("ticket") };
  } catch {
    return EMPTY;
  }
}

function rootRem(): number {
  return parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
}

export function useDeskLayout(mainRef: RefObject<HTMLDivElement>) {
  const [layout, setLayout] = useState<DeskLayout>(loadLayout);

  useEffect(() => {
    try {
      const data: Partial<Record<DeskPanel, number>> = {};
      (Object.keys(layout) as DeskPanel[]).forEach((key) => {
        const value = layout[key];
        if (value !== null) data[key] = value;
      });
      if (Object.keys(data).length > 0) localStorage.setItem(STORAGE_KEY, JSON.stringify(data));
      else localStorage.removeItem(STORAGE_KEY);
    } catch {
      /* 隐私模式下 localStorage 可能不可写 */
    }
  }, [layout]);

  const set = useCallback((key: DeskPanel, value: number | null) => {
    setLayout((prev) => (prev[key] === value ? prev : { ...prev, [key]: value }));
  }, []);

  const measureIn = useCallback(
    (selector: string, axis: "width" | "height"): number => {
      const el = mainRef.current?.querySelector<HTMLElement>(selector);
      if (!el) return 0;
      const rect = el.getBoundingClientRect();
      return (axis === "width" ? rect.width : rect.height) / rootRem();
    },
    [mainRef],
  );

  const containerWidth = useCallback((): number => {
    const el = mainRef.current;
    return el ? el.getBoundingClientRect().width / rootRem() : 0;
  }, [mainRef]);

  const containerHeight = useCallback((): number => {
    const el = mainRef.current;
    return el ? el.getBoundingClientRect().height / rootRem() : 0;
  }, [mainRef]);

  const measure = useMemo(
    () => ({
      watch: () => measureIn(".trade-watch", "width"),
      side: () => measureIn(".trade-side", "width"),
      bottom: () => measureIn(".trade-table", "height"),
      ticket: () => measureIn(".trade-side > .ticket-card", "height"),
    }),
    [measureIn],
  );

  const bounds = useMemo(
    () => ({
      watch: () => {
        const side = layout.side ?? measure.side();
        return {
          min: LIMITS.watch.min,
          max: Math.min(LIMITS.watch.max, containerWidth() - side - GAP_REM * 2 - QUOTE_MIN_REM),
        };
      },
      side: () => {
        const watch = layout.watch ?? measure.watch();
        return {
          min: LIMITS.side.min,
          max: Math.min(LIMITS.side.max, containerWidth() - watch - GAP_REM * 2 - QUOTE_MIN_REM),
        };
      },
      bottom: () => ({
        min: LIMITS.bottom.min,
        max: Math.min(LIMITS.bottom.max, containerHeight() - TOP_MIN_REM - GAP_REM),
      }),
      ticket: () => ({
        min: LIMITS.ticket.min,
        max: Math.min(LIMITS.ticket.max, containerHeight() - DEPTH_MIN_REM - GAP_REM),
      }),
    }),
    [layout.side, layout.watch, containerWidth, containerHeight, measure],
  );

  const style = useMemo(() => {
    const vars: Record<string, string> = {};
    if (layout.watch !== null) vars["--desk-watch-w"] = `${layout.watch}rem`;
    if (layout.side !== null) vars["--desk-side-w"] = `${layout.side}rem`;
    if (layout.bottom !== null) vars["--desk-bottom-h"] = `${layout.bottom}rem`;
    if (layout.ticket !== null) vars["--desk-ticket-h"] = `${layout.ticket}rem`;
    return vars as CSSProperties;
  }, [layout]);

  return { layout, style, measure, bounds, set };
}
