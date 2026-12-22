// 共享 UI 独立 typecheck 用的占位类型：真实类型由各产品 ts-rs 生成并通过 @yixin/ui-types 注入。
// 仅用于 Shared 仓内 tsc --noEmit 门禁；不参与产品构建。
declare module "@yixin/ui-types" {
  export type AccountInfo = any;
  export type AlertCode = any;
  export type AlertLevel = any;
  export type AppConfig = any;
  export type AppInfo = any;
  export type BacktestRequest = any;
  export type BacktestResult = any;
  export type ClearReport = any;
  export type ComplianceEntry = any;
  export type ContractRow = any;
  export type DataChanged = any;
  export type DataResponse = any;
  export type DatasetDetail = any;
  export type DatasetReadiness = any;
  export type DeleteReport = any;
  export type ExportReport = any;
  export type GatewaySessionState = any;
  export type InstrumentSpec = any;
  export type JournalArchive = any;
  export type LiveSnapshot = any;
  export type MarketQuote = any;
  export type MarketView = any;
  export type MdBar = any;
  export type MdStatus = any;
  export type MdTick = any;
  export type OptimizeRequest = any;
  export type OptimizeResponse = any;
  export type OptionGreeks = any;
  export type OrderEvent = any;
  export type ProductView = any;
  export type QualityReport = any;
  export type RiskAlert = any;
  export type RuntimeMetrics = any;
  export type SessionRequest = any;
  export type SinaUpdate = any;
  export type StoreQualityReport = any;
  export type StoredPositionSnapshot = any;
  export type StrategyInfo = any;
  export type StrategyInstanceSpec = any;
  export type SystemHealth = any;
  export type TickDayInfo = any;
  export type Trade = any;
}
