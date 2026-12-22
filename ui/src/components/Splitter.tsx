import { useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";

export interface SplitterProps {
  /** vertical：竖向分隔条，左右拖动改列宽；horizontal：横向分隔条，上下拖动改行高 */
  orientation: "vertical" | "horizontal";
  label: string;
  /** 当前尺寸（rem）；null 表示使用跟随窗口的默认布局 */
  value: number | null;
  bounds: () => { min: number; max: number };
  measure: () => number;
  /** 反向：向右/下拖动时尺寸减小（左侧列、底部行、下方卡片） */
  invert?: boolean;
  className?: string;
  onChange: (value: number) => void;
  onReset: () => void;
}

const KEY_STEP = 0.5;
const SHIFT_STEP = 2;

function rootRem(): number {
  return parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
}

export function Splitter({
  orientation,
  label,
  value,
  bounds,
  measure,
  invert = false,
  className,
  onChange,
  onReset,
}: SplitterProps) {
  const drag = useRef<{ id: number; start: number; base: number } | null>(null);
  const [dragging, setDragging] = useState(false);

  const clamp = (next: number): number => {
    const { min, max } = bounds();
    const upper = Math.max(min, max);
    return Math.round(Math.min(Math.max(next, min), upper) * 100) / 100;
  };
  const current = (): number => value ?? measure();

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = {
      id: e.pointerId,
      start: orientation === "vertical" ? e.clientX : e.clientY,
      base: current(),
    };
    setDragging(true);
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const state = drag.current;
    if (!state || state.id !== e.pointerId) return;
    const pos = orientation === "vertical" ? e.clientX : e.clientY;
    const delta = ((pos - state.start) / rootRem()) * (invert ? -1 : 1);
    onChange(clamp(state.base + delta));
  };

  const endDrag = (e: PointerEvent<HTMLDivElement>) => {
    if (!drag.current) return;
    drag.current = null;
    setDragging(false);
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    let dir = 0;
    if (orientation === "vertical") {
      if (e.key === "ArrowLeft") dir = -1;
      else if (e.key === "ArrowRight") dir = 1;
    } else {
      if (e.key === "ArrowUp") dir = -1;
      else if (e.key === "ArrowDown") dir = 1;
    }
    if (dir === 0) return;
    e.preventDefault();
    const step = (e.shiftKey ? SHIFT_STEP : KEY_STEP) * dir * (invert ? -1 : 1);
    onChange(clamp(current() + step));
  };

  return (
    <div
      role="separator"
      tabIndex={0}
      aria-label={label}
      aria-orientation={orientation}
      aria-valuenow={value !== null ? Math.round(value * 10) / 10 : undefined}
      title={`${label}：拖动调整，双击复位`}
      className={`desk-split ${orientation}${dragging ? " dragging" : ""}${className ? ` ${className}` : ""}`}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    />
  );
}
