import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
// @ts-expect-error 纯 JS 工具模块，无类型声明
import { mayConflict, norm, parseCss, ruleKey } from "../scripts/css-parse.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const uiDir = join(here, "..");
const PRODUCTS = ["trader", "arbitrage", "scope"] as const;

/** 运行期由 JS 写入的自定义属性（不在 CSS 中声明，属合法未定义变量）。 */
const RUNTIME_VARS = ["--desk-ticket-h", "--desk-bottom-h", "--dpi-scale", "--ui-zoom"];

function read(rel: string): string {
  const file = join(uiDir, rel);
  assert.ok(existsSync(file), `缺少文件 ${rel}`);
  return readFileSync(file, "utf8");
}

const baseNodes = parseCss(read("src/styles/base.css"));
const baselines = Object.fromEntries(
  PRODUCTS.map((p) => [p, parseCss(read(`baselines/styles/${p}.css`))]),
) as Record<(typeof PRODUCTS)[number], ReturnType<typeof parseCss>>;
const locals = Object.fromEntries(
  PRODUCTS.map((p) => [p, parseCss(read(`generated/${p}.styles.css`))]),
) as Record<(typeof PRODUCTS)[number], ReturnType<typeof parseCss>>;

/** 计数规则指纹，用于比较两个规则集合是否完全一致（含重复次数）。 */
function keyCounts(nodes: { atomic: boolean }[]): Map<string, number> {
  const m = new Map<string, number>();
  for (const n of nodes) {
    const node = n as { atomic: boolean; prelude: string };
    // 生成文件顶部的 @import 是新增的引入语句，不属于样式规则
    if (node.atomic && node.prelude.startsWith("@import")) continue;
    const k = ruleKey(node as never);
    m.set(k, (m.get(k) ?? 0) + 1);
  }
  return m;
}

test("抽取只搬运规则，不新增也不丢失", () => {
  for (const product of PRODUCTS) {
    const baseline = keyCounts(baselines[product]);
    const combined = keyCounts([...baseNodes, ...locals[product]]);
    assert.deepEqual(
      [...combined.entries()].sort(),
      [...baseline.entries()].sort(),
      `${product}: base.css + 本地样式的规则集合与基线不一致`,
    );
  }
});

test("迁移未改变任何一对规则的层叠先后关系", () => {
  const baseIndexByKey = new Map<string, number>();
  baseNodes.forEach((n, i) => {
    const k = ruleKey(n as never);
    if (!baseIndexByKey.has(k)) baseIndexByKey.set(k, i);
  });

  for (const product of PRODUCTS) {
    const baseline = baselines[product];
    const local = locals[product];

    // 基线中未迁移的规则按顺序对应本地文件中的规则（本地文件保持基线顺序）
    const pendingLocal = new Map<string, number[]>();
    baseline.forEach((n, i) => {
      const k = ruleKey(n);
      if (baseIndexByKey.has(k)) return;
      if (!pendingLocal.has(k)) pendingLocal.set(k, []);
      pendingLocal.get(k)!.push(i);
    });
    const newPos = new Map<number, number>();
    baseline.forEach((n, i) => {
      const k = ruleKey(n);
      const baseIdx = baseIndexByKey.get(k);
      if (baseIdx !== undefined) newPos.set(i, baseIdx);
    });
    local.forEach((n, li) => {
      const k = ruleKey(n);
      const queue = pendingLocal.get(k);
      const bi = queue?.shift();
      if (bi !== undefined) newPos.set(bi, baseNodes.length + li);
    });

    const violations: string[] = [];
    for (let i = 0; i < baseline.length; i += 1) {
      for (let j = i + 1; j < baseline.length; j += 1) {
        const pa = newPos.get(i);
        const pb = newPos.get(j);
        if (pa === undefined || pb === undefined || pa < pb) continue; // 顺序未变
        const a = baseline[i];
        const b = baseline[j];
        if (mayConflict(a, b)) {
          violations.push(`${product}: ${norm(a.prelude)} 与 ${norm(b.prelude)} 顺序翻转且可能冲突`);
        }
      }
    }
    assert.deepEqual(
      violations.slice(0, 10),
      [],
      `${product} 存在层叠顺序翻转（共 ${violations.length} 处）：\n${violations.slice(0, 10).join("\n")}`,
    );
  }
});

test("生成的 CSS 不含残缺选择器列表", () => {
  const files = ["src/styles/base.css", ...PRODUCTS.map((p) => `generated/${p}.styles.css`)];
  for (const rel of files) {
    const nodes = parseCss(read(rel));
    for (const n of nodes) {
      if (n.atomic) continue;
      assert.ok(n.selectors.length > 0, `${rel}: 规则 ${n.prelude} 的选择器列表为空`);
      assert.ok(!n.prelude.trim().endsWith(","), `${rel}: 规则前导以逗号结尾（选择器列表被截断）：${n.prelude}`);
      for (const s of n.selectors) {
        assert.ok(s.length > 0, `${rel}: 规则 ${n.prelude} 含空选择器片段`);
      }
    }
    // 逐字符兜底：CSS 解析器会静默丢弃非法规则，这里再查一次「逗号 + 空白 + {」结构
    assert.ok(
      !/,\s*\{/.test(read(rel).replace(/\/\*[\s\S]*?\*\//g, "")),
      `${rel}: 存在 ", {" 形式的非法选择器列表`,
    );
  }
});

test("base.css 使用的自定义属性在各产品均有定义", () => {
  const baseCss = read("src/styles/base.css");
  // 只统计没有 fallback 的 var(--x)：带 fallback 的缺失时不会破坏渲染
  const used = new Set<string>();
  for (const m of baseCss.matchAll(/var\(\s*(--[a-z0-9-]+)\s*\)/g)) used.add(m[1]);
  // base.css 自身也可以在局部作用域定义变量（如 .desk { --desk-gap: ... }）
  const baseDefined = new Set<string>();
  for (const m of baseCss.matchAll(/(--[a-z0-9-]+)\s*:/g)) baseDefined.add(m[1]);
  for (const product of PRODUCTS) {
    const localCss = read(`generated/${product}.styles.css`);
    const defined = new Set<string>(baseDefined);
    for (const m of localCss.matchAll(/(--[a-z0-9-]+)\s*:/g)) defined.add(m[1]);
    const missing = [...used].filter((v) => !defined.has(v) && !RUNTIME_VARS.includes(v));
    assert.deepEqual(missing, [], `${product}: base.css 引用了未定义的自定义属性 ${missing.join(", ")}`);
  }
});

test("base.css 不定义设计令牌，令牌归各产品所有", () => {
  const rootDefs = baseNodes.filter((n) => !n.atomic && n.selectors.includes(":root"));
  assert.deepEqual(
    rootDefs.map((n) => norm(n.prelude)),
    [],
    "base.css 不应包含 :root 令牌定义（三产品色板与尺寸基准不同）",
  );
});
