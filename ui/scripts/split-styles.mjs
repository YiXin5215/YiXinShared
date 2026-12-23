/**
 * 共享样式抽取工具：从三份产品基线样式表生成 `ui/src/styles/base.css` 与各产品的 `styles.css`。
 *
 * 用法：
 *   node scripts/split-styles.mjs            # 重新生成 base.css、generated/<product>.styles.css、split-report.json
 *   node scripts/split-styles.mjs --check    # 只校验现有产物是否与工具输出一致（CI 用），不一致退出码 1
 *
 * 迁移铁律（任何一条不满足就不迁移，宁可重复也不改变层叠结果）：
 * 1. 只迁移「整条规则」，选择器列表绝不拆分；
 * 2. 归一化后选择器列表与声明体必须在三产品基线中完全一致，且各自只出现一次；
 * 3. 迁移后规则会前移到 base.css（位于产品本地规则之前），因此凡与「原本排在它前面的本地规则」
 *    可能构成层叠冲突（同特异性 + 选择器可能重叠 + 属性有交集）的规则一律不迁移；
 * 4. 迁移规则之间的相对顺序以参考产品（Trader）为准；若某产品中两条待迁移规则顺序与参考相反
 *    且可能冲突，则两条都不迁移。
 */
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { mayConflict, parseCss, renderNodes, ruleKey } from "./css-parse.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(here, "..");
const baselineDir = path.join(uiDir, "baselines", "styles");
const baseCssPath = path.join(uiDir, "src", "styles", "base.css");
const generatedDir = path.join(uiDir, "generated");
const reportPath = path.join(generatedDir, "split-report.json");

/** 参与抽取的产品；第一个为顺序参考产品。 */
const PRODUCTS = ["trader", "arbitrage", "scope"];
const REFERENCE = PRODUCTS[0];

const BASE_HEADER = `/* =========================================================
   YiXin 共享基础样式（@yixin/ui）：三产品完全一致且层叠安全的公共规则。
   由 ui/scripts/split-styles.mjs 从 ui/baselines/styles/*.css 生成，禁止手工编辑；
   产品 ui/src/styles.css 通过 \`@import "./shared/styles/base.css";\` 引入，
   本地规则位于 import 之后，可正常覆盖本文件。
   ========================================================= */

`;

/** 产品 styles.css 头部：说明共享样式来源与本地规则职责。 */
function productHeader(product) {
  return `/* ${product} 产品样式：共享公共规则见 @yixin/ui（同步后位于 ./shared/styles/base.css）。
   本文件由 YiXinShared ui/scripts/split-styles.mjs 生成，只包含本产品专属规则与覆盖；
   如需调整公共规则，请改 Shared 基线并重新生成，不要在此手工搬运。 */

@import "./shared/styles/base.css";

`;
}

/** 读取并解析三产品基线。 */
function loadBaselines() {
  const parsed = {};
  for (const product of PRODUCTS) {
    const file = path.join(baselineDir, `${product}.css`);
    if (!existsSync(file)) {
      console.error(`缺少基线文件：${file}`);
      process.exit(1);
    }
    const nodes = parseCss(readFileSync(file, "utf8"));
    parsed[product] = nodes;
  }
  return parsed;
}

/**
 * 计算初始候选集：三产品都存在、且各自只出现一次的规则。
 * @param {Record<string, Array<object>>} parsed 各产品节点
 * @returns {{candidates: Map<string, Record<string, object>>, rejected: Array<object>}}
 */
function initialCandidates(parsed) {
  const byKey = {};
  for (const product of PRODUCTS) {
    for (const node of parsed[product]) {
      const key = ruleKey(node);
      (byKey[key] ??= {})[product] ??= [];
      byKey[key][product].push(node);
    }
  }
  const candidates = new Map();
  const rejected = [];
  for (const [key, perProduct] of Object.entries(byKey)) {
    const counts = PRODUCTS.map((p) => perProduct[p]?.length ?? 0);
    if (counts.some((c) => c === 0)) continue; // 非三产品共有
    if (counts.some((c) => c > 1)) {
      rejected.push({ key, reason: "duplicate-in-product", counts });
      continue;
    }
    const map = {};
    for (const product of PRODUCTS) map[product] = perProduct[product][0];
    candidates.set(key, map);
  }
  return { candidates, rejected };
}

/**
 * 迭代排除存在层叠顺序依赖的候选规则，直到集合稳定。
 * @param {Map<string, Record<string, object>>} candidates 候选集
 * @param {Record<string, Array<object>>} parsed 各产品节点
 * @param {Array<object>} rejected 累积的排除记录
 * @returns {Map<string, Record<string, object>>} 稳定后的候选集
 */
function excludeUnsafe(candidates, parsed, rejected) {
  let changed = true;
  let rounds = 0;
  while (changed) {
    changed = false;
    rounds += 1;
    const drop = new Map(); // key -> reason

    for (const product of PRODUCTS) {
      const nodes = parsed[product];
      const keyOfNode = new Map();
      for (const [key, map] of candidates) keyOfNode.set(map[product], key);
      const localNodes = nodes.filter((n) => !keyOfNode.has(n));

      // 规则 3：待迁移规则不得与「原本在它之前的本地规则」冲突
      for (const [key, map] of candidates) {
        if (drop.has(key)) continue;
        const node = map[product];
        for (const local of localNodes) {
          if (local.index >= node.index) break;
          if (mayConflict(local, node)) {
            drop.set(key, { reason: "order-dependency-with-local", product, local: local.prelude });
            break;
          }
        }
      }

      // 规则 4：待迁移规则之间的相对顺序必须与参考产品一致
      const refOrder = new Map();
      parsed[REFERENCE].forEach((n, i) => refOrder.set(n, i));
      const migrated = nodes.filter((n) => keyOfNode.has(n));
      for (let a = 0; a < migrated.length; a += 1) {
        for (let b = a + 1; b < migrated.length; b += 1) {
          const na = migrated[a];
          const nb = migrated[b];
          const ka = keyOfNode.get(na);
          const kb = keyOfNode.get(nb);
          if (drop.has(ka) || drop.has(kb)) continue;
          const inverted = refOrder.get(candidates.get(ka)[REFERENCE]) > refOrder.get(candidates.get(kb)[REFERENCE]);
          if (inverted && mayConflict(na, nb)) {
            drop.set(ka, { reason: "order-inversion-vs-reference", product });
            drop.set(kb, { reason: "order-inversion-vs-reference", product });
          }
        }
      }
    }

    for (const [key, info] of drop) {
      candidates.delete(key);
      rejected.push({ key, ...info });
      changed = true;
    }
  }
  return { candidates, rounds };
}

/** 生成 base.css 与各产品 styles.css 文本。 */
function generate() {
  const parsed = loadBaselines();
  const { candidates, rejected } = initialCandidates(parsed);
  const unsafe = excludeUnsafe(candidates, parsed, rejected);

  // base.css：按参考产品顺序输出（三产品的选择器与声明体一致，注释取参考产品）
  const refNodes = parsed[REFERENCE];
  const migratedKeys = new Set(unsafe.candidates.keys());
  const baseNodes = refNodes.filter((n) => migratedKeys.has(ruleKey(n)));

  const outputs = {
    base: BASE_HEADER + renderNodes(baseNodes),
    products: {},
  };
  const stats = {};
  for (const product of PRODUCTS) {
    const nodes = parsed[product];
    const localNodes = nodes.filter((n) => !migratedKeys.has(ruleKey(n)));
    outputs.products[product] = productHeader(product) + renderNodes(localNodes);
    stats[product] = {
      totalRules: nodes.length,
      migratedRules: nodes.length - localNodes.length,
      localRules: localNodes.length,
      baselineLines: readFileSync(path.join(baselineDir, `${product}.css`), "utf8").split("\n").length,
      generatedLines: outputs.products[product].split("\n").length,
    };
  }
  const report = {
    reference: REFERENCE,
    products: PRODUCTS,
    baseRules: baseNodes.length,
    stats,
    exclusionRounds: unsafe.rounds,
    rejectedCount: rejected.length,
    rejectedSample: rejected.slice(0, 40),
  };
  return { outputs, report };
}

/** 写出生成产物。 */
function write() {
  const { outputs, report } = generate();
  mkdirSync(path.dirname(baseCssPath), { recursive: true });
  mkdirSync(generatedDir, { recursive: true });
  writeFileSync(baseCssPath, outputs.base, "utf8");
  for (const product of PRODUCTS) {
    writeFileSync(path.join(generatedDir, `${product}.styles.css`), outputs.products[product], "utf8");
  }
  writeFileSync(reportPath, JSON.stringify(report, null, 2) + "\n", "utf8");
  console.log(`[split-styles] base.css 规则数 ${report.baseRules}（排除 ${report.rejectedCount} 条，迭代 ${report.exclusionRounds} 轮）`);
  for (const product of PRODUCTS) {
    const s = report.stats[product];
    console.log(
      `[split-styles] ${product}: 基线 ${s.baselineLines} 行 / ${s.totalRules} 规则 → 本地 ${s.generatedLines} 行 / ${s.localRules} 规则（迁移 ${s.migratedRules}）`,
    );
  }
  console.log(`[split-styles] 产物：${path.relative(uiDir, baseCssPath)}、${path.relative(uiDir, generatedDir)}/<product>.styles.css`);
}

/** 校验模式：比对现有产物与工具输出。 */
function check() {
  const { outputs, report } = generate();
  const diffs = [];
  const compare = (file, expected) => {
    const actual = existsSync(file) ? readFileSync(file, "utf8") : null;
    if (actual !== expected) diffs.push(path.relative(uiDir, file));
  };
  compare(baseCssPath, outputs.base);
  for (const product of PRODUCTS) {
    compare(path.join(generatedDir, `${product}.styles.css`), outputs.products[product]);
  }
  if (diffs.length > 0) {
    console.error(`[split-styles] 产物与工具输出不一致，请运行 node scripts/split-styles.mjs 重新生成：\n${diffs.join("\n")}`);
    process.exit(1);
  }
  console.log(`[split-styles] 校验通过：base.css ${report.baseRules} 条共享规则，三产品 styles.css 均为最新生成结果`);
}

if (process.argv.includes("--check")) check();
else write();
