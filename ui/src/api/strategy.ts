import { invoke } from "@tauri-apps/api/core";
import type {
  BacktestRequest,
  BacktestResult,
  OptimizeRequest,
  OptimizeResponse,
  StrategyInfo,
} from "@yixin/ui-types";

/** 策略交易模块公共命令：策略管理与回测/优化；产品专属命令在各自薄包装中追加。 */
export const strategyApi = {
  listStrategies: () => invoke<StrategyInfo[]>("list_strategies"),
  readStrategy: (name: string) => invoke<string>("read_strategy", { name }),
  saveStrategy: (name: string, source: string) => invoke<void>("save_strategy", { name, source }),

  runBacktest: (req: BacktestRequest) => invoke<BacktestResult>("run_backtest", { req }),
  runOptimize: (req: OptimizeRequest) => invoke<OptimizeResponse>("run_optimize", { req }),
  exportReport: (req: BacktestRequest, path?: string | null) =>
    invoke<string>("export_report", { req, path: path && path.length > 0 ? path : null }),
};
