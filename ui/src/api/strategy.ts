import { invoke } from "@tauri-apps/api/core";
import type {
  BacktestRequest,
  BacktestResult,
  OptimizeRequest,
  OptimizeResponse,
  StrategyInfo,
} from "@yixin/ui-types";

/**
 * 脚本参数的声明（脚本顶层 `params` 的名称、类型与默认值），供参数表单生成控件。
 * 与 `yixin-app` DTO `ScriptParamSpec` 同形；这里内联声明，避免未暴露该类型的产品仓类型检查失败。
 */
export interface ScriptParamSpec {
  name: string;
  /** 参数类型：`number`（参与扫参）或 `text`（原样透传）。 */
  kind: string;
  /** 数字参数的默认值。 */
  default_number: number | null;
  /** 文本参数的默认值。 */
  default_text: string | null;
}

/** 策略交易模块公共命令：策略管理与回测/优化；产品专属命令在各自薄包装中追加。 */
export const strategyApi = {
  listStrategies: () => invoke<StrategyInfo[]>("list_strategies"),
  readStrategy: (name: string) => invoke<string>("read_strategy", { name }),
  saveStrategy: (name: string, source: string) => invoke<void>("save_strategy", { name, source }),

  runBacktest: (req: BacktestRequest) => invoke<BacktestResult>("run_backtest", { req }),
  runOptimize: (req: OptimizeRequest) => invoke<OptimizeResponse>("run_optimize", { req }),
  exportReport: (req: BacktestRequest, path?: string | null) =>
    invoke<string>("export_report", { req, path: path && path.length > 0 ? path : null }),
  /** 脚本顶层 `params` 的声明（名称/类型/默认值）：参数表单据此决定控件类型。 */
  strategyParamSchema: (name: string) =>
    invoke<ScriptParamSpec[]>("strategy_param_schema", { name }),
  /** 请求中止正在运行的回测，引擎在下一个进度点返回取消错误。 */
  cancelBacktest: () => invoke<void>("cancel_backtest"),
};
