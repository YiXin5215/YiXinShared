import { baseApi } from "./api/base";
import { strategyApi } from "./api/strategy";
import { tradingApi } from "./api/trading";

/**
 * 共享 API 聚合：仅聚合共享层命令（base / strategy / trading）与事件订阅。
 * 产品根 `src/api.ts` 可在各自 `api/*` 包装中追加产品专属命令，共享组件只依赖本模块。
 */
export const api = {
  ...baseApi,
  ...strategyApi,
  ...tradingApi,
};

export * from "./api/events";
