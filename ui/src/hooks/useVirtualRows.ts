import { useEffect, useState, type RefObject } from "react";

export interface VirtualWindow {
  /** 首个渲染行索引。 */
  start: number;
  /** 结束行索引（不含）。 */
  end: number;
  /** 顶部占位高度（像素），用于维持滚动条长度。 */
  topPad: number;
  /** 底部占位高度（像素）。 */
  bottomPad: number;
  /** 是否启用了窗口化（行数未超阈值时返回全量）。 */
  enabled: boolean;
}

/**
 * 轻量行窗口化：随滚动位置只渲染可视区域附近的行。
 *
 * 用于委托/成交这类会随时间累积到上千行的表格，避免一次性铺满 DOM。
 * 不引入额外依赖：占位高度由「固定行高 × 行数」算出，行高在首帧渲染后
 * 从真实 `<tr>` 量取并回填，因此缩放/DPI 变化也能保持滚动准确。
 *
 * 行数未超过 `threshold` 时不做任何裁剪，普通会话渲染行为与原来一致。
 */
export function useVirtualRows({
  containerRef,
  rowRef,
  rowCount,
  threshold = 200,
  overscan = 8,
  estimatedRowHeight = 34,
}: {
  containerRef: RefObject<HTMLElement | null>;
  /** 首个已渲染数据行的引用，用于量取真实行高。 */
  rowRef: RefObject<HTMLElement | null>;
  rowCount: number;
  threshold?: number;
  overscan?: number;
  estimatedRowHeight?: number;
}): VirtualWindow {
  const enabled = rowCount > threshold;
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportH, setViewportH] = useState(0);
  const [headerH, setHeaderH] = useState(0);
  const [rowH, setRowH] = useState(estimatedRowHeight);

  useEffect(() => {
    const el = containerRef.current;
    if (!el || !enabled) return;

    const measure = () => {
      setViewportH(el.clientHeight);
      const thead = el.querySelector("thead");
      if (thead instanceof HTMLElement) setHeaderH(thead.offsetHeight);
      const row = rowRef.current;
      if (row instanceof HTMLElement) {
        const h = row.getBoundingClientRect().height;
        if (h > 0) setRowH(h);
      }
    };
    measure();
    const onScroll = () => setScrollTop(el.scrollTop);
    el.addEventListener("scroll", onScroll, { passive: true });
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => {
      el.removeEventListener("scroll", onScroll);
      ro.disconnect();
    };
  }, [containerRef, rowRef, enabled, rowCount]);

  if (!enabled) {
    return { start: 0, end: rowCount, topPad: 0, bottomPad: 0, enabled: false };
  }

  // 减去表头高度：滚动位置包含粘性表头，行索引从表头下沿算起。
  const bodyTop = Math.max(scrollTop - headerH, 0);
  const start = Math.max(0, Math.floor(bodyTop / rowH) - overscan);
  const visible = Math.ceil((viewportH || rowH) / rowH) + overscan * 2;
  const end = Math.min(rowCount, start + Math.max(visible, 1));
  return {
    start,
    end,
    topPad: start * rowH,
    bottomPad: Math.max(0, (rowCount - end) * rowH),
    enabled: true,
  };
}
