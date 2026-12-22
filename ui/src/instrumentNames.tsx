import { createContext, useContext, useMemo, type ReactNode } from "react";

import { instrumentLabel } from "./format";
import type { InstrumentSpec } from "@yixin/ui-types";
import { isOptionCode, productOf } from "./watchlist";

/**
 * 合约展示名称的唯一来源：行情数据模块下发的合约规格（`list_instruments`）。
 *
 * 页面里凡是展示合约的地方统一走 `labelOf`，格式为「名称（合约代码）」，
 * 避免同一合约在不同表格里显示成裸代码、交易所前缀或不同写法。
 */
interface InstrumentNames {
  /** 精确命中失败时按品种回退（期权不回退），与后端规格查找保持一致。 */
  specOf: (id: string) => InstrumentSpec | undefined;
  nameOf: (id: string) => string;
  labelOf: (id: string) => string;
}

const fallback: InstrumentNames = {
  specOf: () => undefined,
  nameOf: () => "",
  labelOf: (id) => id,
};

const InstrumentNamesContext = createContext<InstrumentNames>(fallback);

export function InstrumentNamesProvider({
  instruments,
  children,
}: {
  instruments: InstrumentSpec[];
  children: ReactNode;
}) {
  const value = useMemo<InstrumentNames>(() => {
    const byId = new Map(instruments.map((s) => [s.id, s]));
    const specOf = (id: string) => {
      const exact = byId.get(id);
      if (exact) return exact;
      if (isOptionCode(id)) return undefined;
      return byId.get(productOf(id));
    };
    const nameOf = (id: string) => specOf(id)?.name ?? "";
    return {
      specOf,
      nameOf,
      labelOf: (id: string) => instrumentLabel(nameOf(id), id),
    };
  }, [instruments]);
  return (
    <InstrumentNamesContext.Provider value={value}>{children}</InstrumentNamesContext.Provider>
  );
}

export const useInstrumentNames = (): InstrumentNames => useContext(InstrumentNamesContext);
