#!/usr/bin/env bash
# 黄金基线：固定数据集跑三产品 backtest --json --full，存 / 比指标快照。
#
# 用法:
#   scripts/golden_baseline.sh capture [快照目录]   # 生成/刷新基线快照
#   scripts/golden_baseline.sh compare [快照目录]   # 与基线对比（忽略空字段）
#
# 环境变量:
#   BASELINE_INSTRUMENT  覆盖三个产品各自的基线合约（默认 trader/arbitrage=CZCE.TA701，scope=SHFE.rb）
#   BASELINE_PERIOD      回测周期（默认 1d）
#   BASELINE_STRATEGY    策略（默认 sma；Arbitrage 的价差策略无法跨产品比较）
#   REPO_ROOT            产品仓上级目录（默认 /d/Project 或 D:/Project）
#   BUILD=0              跳过 cargo build（复用已有二进制）
#   GOLDEN_PRODUCTS      只跑指定产品（逗号分隔，如 trader 或 trader,scope；默认三产品全跑）
#   GOLDEN_SYNTH=1       在临时工作区用 synth 生成确定性数据跑回测，不读写仓库真实 data/；
#                        未显式指定快照目录时默认用 baselines-synth/
#   GOLDEN_SYNTH_BARS    合成数据 bar 数（默认 200）
#   GOLDEN_SYNTH_SEED    合成数据种子（默认 20260101）
set -euo pipefail

MODE="${1:-compare}"
if [ -n "${2:-}" ]; then
  SNAP_DIR="$2"
elif [ "${GOLDEN_SYNTH:-0}" = "1" ]; then
  SNAP_DIR="$(cd "$(dirname "$0")/.." && pwd)/baselines-synth"
else
  SNAP_DIR="$(cd "$(dirname "$0")/.." && pwd)/baselines"
fi

PERIOD="${BASELINE_PERIOD:-1d}"
STRATEGY="${BASELINE_STRATEGY:-sma}"
if [ -z "${REPO_ROOT:-}" ]; then
  if [ -d /d/Project/YiXinTrader ]; then REPO_ROOT=/d/Project; else REPO_ROOT=D:/Project; fi
fi

# 各仓本地数据集不同（Trader/Arbitrage 无 SHFE.rb，Scope 只有 SHFE.rb），
# 基线按产品各自固定合约，跨时间对比才有意义。
PRODUCTS=(
  "trader|$REPO_ROOT/YiXinTrader|yixin-trader-cli|yixin-trader|${BASELINE_INSTRUMENT:-CZCE.TA701}"
  "arbitrage|$REPO_ROOT/YiXinArbitrage|yixin-arbitrage-cli|yixin-arbitrage|${BASELINE_INSTRUMENT:-CZCE.TA701}"
  "scope|$REPO_ROOT/YiXinScope|yixin-scope-cli|yixin-scope|${BASELINE_INSTRUMENT:-SHFE.rb}"
)

if [ -n "${GOLDEN_PRODUCTS:-}" ]; then
  IFS=',' read -ra WANTED <<< "$GOLDEN_PRODUCTS"
  FILTERED=()
  for spec in "${PRODUCTS[@]}"; do
    IFS='|' read -r name _ <<< "$spec"
    for wanted in "${WANTED[@]}"; do
      if [ "$wanted" = "$name" ]; then FILTERED+=("$spec"); break; fi
    done
  done
  if [ "${#FILTERED[@]}" -eq 0 ]; then
    echo "GOLDEN_PRODUCTS 无匹配产品: $GOLDEN_PRODUCTS（可选 trader,arbitrage,scope）" >&2
    exit 2
  fi
  PRODUCTS=("${FILTERED[@]}")
fi

# 从完整结果提取快照：指标 + final_account + 成交/拒单笔数 + bars 数。
read -r -d '' EXTRACT_JS <<'EOF' || true
const fs = require("fs");
// CLI 会先往 stdout 打一行 tracing 日志，JSON 从第一个 `{` 开始。
const text = fs.readFileSync(0, "utf8");
const start = text.indexOf("{");
if (start < 0) { console.error("输出里没有 JSON"); process.exit(2); }
const raw = JSON.parse(text.slice(start));
if (raw.schema_version !== 1) { console.error("bad schema_version: " + raw.schema_version); process.exit(2); }
const d = raw.data;
const snap = {
  metrics: d.metrics,
  final_account: d.final_account,
  trade_count: Array.isArray(d.trades) ? d.trades.length : 0,
  risk_reject_count: Array.isArray(d.risk_rejects) ? d.risk_rejects.length : 0,
  bars_processed: d.bars_processed,
};
process.stdout.write(JSON.stringify(snap, null, 2));
EOF

# 对比两份快照，数字容差 1e-6（相对）。
read -r -d '' DIFF_JS <<'EOF' || true
const fs = require("fs");
const [aPath, bPath] = process.argv.slice(-2);
const clean = (v) => {
  if (v === null || v === "") return undefined;
  if (Array.isArray(v)) { if (!v.length) return undefined; return v.map(clean); }
  if (typeof v === "object") {
    const o = {};
    for (const k of Object.keys(v).sort()) { const c = clean(v[k]); if (c !== undefined) o[k] = c; }
    return Object.keys(o).length ? o : undefined;
  }
  return v;
};
const A = clean(JSON.parse(fs.readFileSync(aPath, "utf8"))) || {};
const B = clean(JSON.parse(fs.readFileSync(bPath, "utf8"))) || {};
const diffs = [];
const near = (x, y) => {
  if (typeof x === "number" && typeof y === "number") {
    if (Number.isNaN(x) && Number.isNaN(y)) return true;
    const scale = Math.max(1, Math.abs(x), Math.abs(y));
    return Math.abs(x - y) <= 1e-6 * scale;
  }
  return x === y;
};
(function walk(a, b, path) {
  if (a === undefined && b === undefined) return;
  if (a === undefined) { diffs.push(path + " 仅新快照有: " + JSON.stringify(b)); return; }
  if (b === undefined) { diffs.push(path + " 仅基线有: " + JSON.stringify(a)); return; }
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) {
    if (!near(a, b)) diffs.push(path + ": 基线=" + JSON.stringify(a) + " 新=" + JSON.stringify(b));
    return;
  }
  if (Array.isArray(a) !== Array.isArray(b)) { diffs.push(path + " 类型不同"); return; }
  if (Array.isArray(a)) {
    if (a.length !== b.length) { diffs.push(path + " 长度不同: " + a.length + " vs " + b.length); return; }
    for (let i = 0; i < a.length; i++) walk(a[i], b[i], path + "[" + i + "]");
    return;
  }
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
  for (const k of keys) walk(a[k], b[k], path ? path + "." + k : k);
})(A, B, "");
if (diffs.length) { console.log(diffs.join("\n")); process.exit(1); }
console.log("一致");
EOF

capture_one() {
  local name="$1" repo="$2" pkg="$3" bin="$4" instrument="$5" out="$6"
  echo "== [$name] $repo ($instrument)" >&2
  if [ "${BUILD:-1}" != "0" ]; then
    (cd "$repo" && cargo build -p "$pkg" --quiet)
  fi
  local binpath="$repo/target/debug/${bin}.exe"
  [ -x "$binpath" ] || binpath="$repo/target/debug/${bin}"
  local root_args=()
  if [ "${GOLDEN_SYNTH:-0}" = "1" ]; then
    # 合成数据写进临时工作区，不污染仓库真实 data/；固定种子保证跨机可复现。
    local synth_root
    synth_root="$(mktemp -d)"
    trap 'rm -rf "$synth_root"' RETURN
    "$binpath" --root "$synth_root" synth --instrument "$instrument" --period "$PERIOD" \
      --bars "${GOLDEN_SYNTH_BARS:-200}" --seed "${GOLDEN_SYNTH_SEED:-20260101}" >/dev/null
    root_args=(--root "$synth_root")
  fi
  (cd "$repo" && "$binpath" ${root_args[@]+"${root_args[@]}"} backtest --json --full \
      --instrument "$instrument" --period "$PERIOD" --strategy "$STRATEGY") \
    | node -e "$EXTRACT_JS" > "$out"
}

mkdir -p "$SNAP_DIR"
case "$MODE" in
  capture)
    for spec in "${PRODUCTS[@]}"; do
      IFS='|' read -r name repo pkg bin instrument <<< "$spec"
      capture_one "$name" "$repo" "$pkg" "$bin" "$instrument" "$SNAP_DIR/$name.json"
      echo "   -> $SNAP_DIR/$name.json"
    done
    ;;
  compare)
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    rc=0
    for spec in "${PRODUCTS[@]}"; do
      IFS='|' read -r name repo pkg bin instrument <<< "$spec"
      if [ ! -f "$SNAP_DIR/$name.json" ]; then
        echo "[$name] 缺少基线快照 $SNAP_DIR/$name.json，请先 capture"
        rc=1
        continue
      fi
      capture_one "$name" "$repo" "$pkg" "$bin" "$instrument" "$tmp/$name.json" || { rc=1; continue; }
      echo -n "[$name] "
      node -e "$DIFF_JS" "$SNAP_DIR/$name.json" "$tmp/$name.json" || rc=1
    done
    exit $rc
    ;;
  *)
    echo "用法: $0 [capture|compare] [快照目录]" >&2
    exit 2
    ;;
esac
