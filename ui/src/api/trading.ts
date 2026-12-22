import { invoke } from "@tauri-apps/api/core";
import type {
  ComplianceEntry,
  JournalArchive,
  LiveSnapshot,
  OrderEvent,
  SessionRequest,
  StoredPositionSnapshot,
  StrategyInstanceSpec,
  Trade,
  TradingSnapshot,
} from "@yixin/ui-types";

/** 实盘交易公共命令：开模拟会话、实例配置查询、持仓快照、交易/合规日志与归档。 */
export const tradingApi = {
  startPaper: (req: SessionRequest, intervalMs?: number) =>
    invoke<LiveSnapshot>("start_paper", { req, intervalMs: intervalMs ?? 60 }),
  /** 已保存的实例配置（不依赖运行中的会话）：会话参数展示自动订阅清单用。 */
  savedInstanceSpecs: () => invoke<StrategyInstanceSpec[]>("saved_instance_specs"),
  latestPositionSnapshot: (account: string) =>
    invoke<StoredPositionSnapshot | null>("latest_position_snapshot", { account }),
  listPositionSnapshots: (account: string, limit = 30) =>
    invoke<StoredPositionSnapshot[]>("list_position_snapshots", { account, limit }),
  /** 交易归档索引：有委托事件或成交的账户与交易日（会话未运行也可查）。 */
  journalIndex: () => invoke<JournalArchive[]>("journal_index"),
  /** 某账户某交易日的委托事件（观测时间正序，最多 limit 条）。 */
  orderJournal: (account: string, day: string, limit = 500) =>
    invoke<OrderEvent[]>("order_journal", { account, day, limit }),
  /** 某账户某交易日的成交明细（成交时间正序，最多 limit 条）。 */
  tradeJournal: (account: string, day: string, limit = 500) =>
    invoke<Trade[]>("trade_journal", { account, day, limit }),
  /** 合规日志索引：有记录的账户与交易日（会话未运行也可查）。 */
  complianceIndex: () => invoke<JournalArchive[]>("compliance_index"),
  /** 某账户某交易日的合规记录（风控拦截/告警/柜台错误/连接事件）。 */
  complianceDay: (account: string, day: string, limit = 500) =>
    invoke<ComplianceEntry[]>("compliance_day", { account, day, limit }),
  /** 导出合规日志 CSV 到 output/，返回文件路径（报送附件用）。 */
  complianceExport: (account: string, day: string) =>
    invoke<string>("compliance_export", { account, day }),
  /** 当前交易快照（账户/持仓/委托等）；多账户产品可覆盖为按账户查询。 */
  tradingSnapshot: () => invoke<TradingSnapshot>("trading_snapshot"),
  /** 导出某账户某交易日的成交明细 CSV 到 output/，返回文件路径。 */
  tradeJournalExport: (account: string, day: string) =>
    invoke<string>("trade_journal_export", { account, day }),
  /** 导出某账户某交易日的委托事件 CSV 到 output/，返回文件路径。 */
  orderJournalExport: (account: string, day: string) =>
    invoke<string>("order_journal_export", { account, day }),
};
