#!/usr/bin/env bash
# 黄金基线：固定数据集跑三产品 backtest --json --full，存 / 比指标快照。
#
# 用法:
#   scripts/golden_baseline.sh capture [快照目录]   # 生成/刷新基线快照
#   scripts/golden_baseline.sh compare [快照目录]   # 与基线对比（忽略空字段）
#
# 环境变量:
#   BASELINE_INSTRUMENT  回测合约（默认 SHFE.rb）
#   BASELINE_PERIOD      回测周期（默认 1d）
#   BASELINE_STRATEGY    策略（默认 sma；Arbitrage 的价差策略无法跨产品比较）
#   REPO_ROOT            产品仓上级目录（默认 /d/Project 或 D:/Project）
#   BUILD=0              跳过 cargo build（复用已有二进制）
set -euo pipefail

MODE="${1:-compare}"
SNAP_DIR="${2:-$(cd "$(dirname "$0")/.." && pwd)/baselines}"

INSTRUMENT="${BASELINE_INSTRUMENT:-SHFE.rb}"
PERIOD="${BASELINE_PERIOD:-1d}"
STRATEGY="${BASELINE_STRATEGY:-sma}"
if [ -z "${REPO_ROOT:-}" ]; then
  if [ -d /d/Project/YiXinTrader ]; then REPO_ROOT=/d/Project; else REPO_ROOT=D:/Project; fi
fi

PRODUCTS=(
  "trader|$REPO_ROOT/YiXinTrader|yixin-trader-cli"
  "arbitrage|$REPO_ROOT/YiXinArbitrage|yixin-arbitrage-cli"
  "scope|$REPO_ROOT/YiXinScope|yixin-scope-cli"
)

# 从完整结果提取快照：指标 + final_account + 成交/拒单笔数 + bars 数。
read -r -d '' EXTRACT_JS <<'EOF' || true
const fs = require("fs");
const raw = JSON.parse(fs.readFileSync(0, "utf8"));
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
const [aPath, bPath] = process.argv.slice(2);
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
  local name="$1" repo="$2" pkg="$3" out="$4"
  echo "== [$name] $repo" >&2
  if [ "${BUILD:-1}" != "0" ]; then
    (cd "$repo" && cargo build -p "$pkg" --quiet)
  fi
  local bin="$repo/target/debug/${pkg}.exe"
  [ -x "$bin" ] || bin="$repo/target/debug/${pkg}"
  (cd "$repo" && "$bin" backtest --json --full \
      --instrument "$INSTRUMENT" --period "$PERIOD" --strategy "$STRATEGY") \
    | node -e "$EXTRACT_JS" > "$out"
}

mkdir -p "$SNAP_DIR"
case "$MODE" in
  capture)
    for spec in "${PRODUCTS[@]}"; do
      IFS='|' read -r name repo pkg <<< "$spec"
      capture_one "$name" "$repo" "$pkg" "$SNAP_DIR/$name.json"
      echo "   -> $SNAP_DIR/$name.json"
    done
    ;;
  compare)
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    rc=0
    for spec in "${PRODUCTS[@]}"; do
      IFS='|' read -r name repo pkg <<< "$spec"
      if [ ! -f "$SNAP_DIR/$name.json" ]; then
        echo "[$name] 缺少基线快照 $SNAP_DIR/$name.json，请先 capture"
        rc=1
        continue
      fi
      capture_one "$name" "$repo" "$pkg" "$tmp/$name.json" || { rc=1; continue; }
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
