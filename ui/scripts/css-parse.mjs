/**
 * 轻量 CSS 解析器（无第三方依赖）：把样式表拆成「规则节点」，供共享样式抽取与等价性校验使用。
 *
 * 设计约束：
 * - 只做抽取/校验需要的最小解析，不做完整 CSS 语法树；
 * - 保留原始文本片段（选择器、声明体、前置注释），保证重新生成的文件可读且不丢注释；
 * - 嵌套 at-rule（@media/@supports/@layer）按上下文展开，@keyframes 等整体作为原子节点。
 */

/** 归一化空白：连续空白压成单个空格，去首尾空白。 */
export function norm(text) {
  return text.replace(/\s+/g, " ").trim();
}

/**
 * 扫描 CSS 文本，返回顶层与嵌套规则节点。
 * @param {string} css 原始样式表文本
 * @returns {Array<{
 *   index: number, ctx: string[], ctxRaw: string[], prelude: string, body: string,
 *   selectors: string[], declProps: string[], comments: string[], atomic: boolean, raw: string
 * }>}
 */
export function parseCss(css) {
  const nodes = [];
  let order = 0;

  /**
   * 逐字符扫描一段 CSS 文本。
   * @param {string} text 待扫描文本
   * @param {string[]} ctx 归一化的 at-rule 上下文栈
   * @param {string[]} ctxRaw 原始 at-rule 前导栈
   */
  function walk(text, ctx, ctxRaw) {
    let i = 0;
    const n = text.length;
    /** 累积「紧邻规则之前」的注释，遇到其它规则/声明即清空。 */
    let pendingComments = [];

    while (i < n) {
      // 注释
      if (text.startsWith("/*", i)) {
        const end = text.indexOf("*/", i + 2);
        const stop = end === -1 ? n : end + 2;
        pendingComments.push(text.slice(i, stop));
        i = stop;
        continue;
      }
      // 空白
      if (/\s/.test(text[i])) {
        i += 1;
        continue;
      }
      // 读取前导（选择器或 at-rule 前导），直到 { 或 ;
      const start = i;
      let depthParen = 0;
      while (i < n) {
        const ch = text[i];
        if (ch === '"' || ch === "'") {
          // 跳过字符串，避免 url("...{...") 之类干扰
          const quote = ch;
          i += 1;
          while (i < n && text[i] !== quote) {
            if (text[i] === "\\") i += 1;
            i += 1;
          }
          i += 1;
          continue;
        }
        if (ch === "(") depthParen += 1;
        if (ch === ")") depthParen -= 1;
        if (depthParen === 0 && (ch === "{" || ch === ";")) break;
        i += 1;
      }
      if (i >= n) break;

      // 声明式 at-rule（@import/@charset/@namespace）：整体保留为原子节点
      if (text[i] === ";") {
        const prelude = text.slice(start, i).trim();
        if (prelude) {
          nodes.push(makeNode(prelude, "", ctx, ctxRaw, pendingComments, true, prelude + ";"));
        }
        pendingComments = [];
        i += 1;
        continue;
      }

      const prelude = text.slice(start, i).trim();
      // 匹配到闭合花括号（考虑字符串与嵌套）
      let j = i + 1;
      let depth = 1;
      while (j < n && depth > 0) {
        const ch = text[j];
        if (ch === '"' || ch === "'") {
          const quote = ch;
          j += 1;
          while (j < n && text[j] !== quote) {
            if (text[j] === "\\") j += 1;
            j += 1;
          }
          j += 1;
          continue;
        }
        if (text.startsWith("/*", j)) {
          const end = text.indexOf("*/", j + 2);
          j = end === -1 ? n : end + 2;
          continue;
        }
        if (ch === "{") depth += 1;
        else if (ch === "}") depth -= 1;
        j += 1;
      }
      const body = text.slice(i + 1, j - 1);
      const raw = text.slice(start, j);

      const atName = prelude.startsWith("@") ? prelude.slice(1).split(/[\s(]/)[0].toLowerCase() : "";
      // 容器型 at-rule：内部继续展开（规则可按条迁移）
      const container = ["media", "supports", "layer", "container", "scope"].includes(atName);
      if (container) {
        walk(body, [...ctx, norm(prelude)], [...ctxRaw, prelude]);
      } else if (atName) {
        // @keyframes/@font-face/@property 等：整体原子迁移
        nodes.push(makeNode(prelude, body, ctx, ctxRaw, pendingComments, true, raw));
      } else {
        nodes.push(makeNode(prelude, body, ctx, ctxRaw, pendingComments, false, raw));
      }
      pendingComments = [];
      i = j;
    }
  }

  /**
   * 构造规则节点。
   * @param {string} prelude 原始前导（选择器或 at-rule 前导）
   * @param {string} body 花括号内原始文本
   * @param {string[]} ctx 归一化上下文
   * @param {string[]} ctxRaw 原始上下文
   * @param {string[]} comments 前置注释
   * @param {boolean} atomic 是否整体迁移
   * @param {string} raw 原始整块文本
   */
  function makeNode(prelude, body, ctx, ctxRaw, comments, atomic, raw) {
    const selectors = atomic
      ? []
      : prelude
          .split(",")
          .map((s) => norm(s))
          .filter((s) => s.length > 0);
    const declProps = atomic
      ? []
      : body
          .replace(/\/\*[\s\S]*?\*\//g, "")
          .split(";")
          .map((d) => norm(d))
          .filter((d) => d.length > 0)
          .map((d) => d.slice(0, d.indexOf(":")).trim().toLowerCase());
    return {
      index: order++,
      ctx,
      ctxRaw,
      prelude,
      body,
      selectors,
      declProps,
      comments: [...comments],
      atomic,
      raw,
    };
  }

  walk(css, [], []);
  return nodes;
}

/** 规则指纹：上下文 + 归一化选择器列表 + 归一化声明体，用于跨产品一致性比较。 */
export function ruleKey(node) {
  if (node.atomic) {
    return `${node.ctx.join(" > ")} |@| ${norm(node.prelude)} |@| ${norm(node.body)}`;
  }
  return `${node.ctx.join(" > ")} |@| ${node.selectors.join(" , ")} |@| ${norm(node.body)}`;
}

/**
 * 计算选择器特异性 [a, b, c]（id / class·属性·伪类 / 元素·伪元素）。
 * 只做抽取判定需要的近似计算，不处理 :is()/:not() 的复杂参数。
 * @param {string} selector 单个归一化选择器
 */
export function specificity(selector) {
  let a = 0;
  let b = 0;
  let c = 0;
  // 去掉属性选择器内容，单独计数
  const attrs = selector.match(/\[[^\]]*\]/g) ?? [];
  a += 0;
  b += attrs.length;
  let s = selector.replace(/\[[^\]]*\]/g, "");
  // 去掉伪元素（双冒号）
  const pseudoElements = s.match(/::[a-z-]+/gi) ?? [];
  c += pseudoElements.length;
  s = s.replace(/::[a-z-]+/gi, "");
  // 伪类与 :has()/:not() 等函数式伪类：按伪类计 b，其内部选择器粗略忽略
  const pseudoClasses = s.match(/:[a-z-]+(\([^)]*\))?/gi) ?? [];
  b += pseudoClasses.length;
  s = s.replace(/:[a-z-]+(\([^)]*\))?/gi, "");
  a += (s.match(/#[a-z0-9_-]+/gi) ?? []).length;
  s = s.replace(/#[a-z0-9_-]+/gi, "");
  // 其余为元素与类名；类名已随伪类/属性剥离，这里统计标签与 .class
  const classes = s.match(/\.[a-z0-9_-]+/gi) ?? [];
  b += classes.length;
  s = s.replace(/\.[a-z0-9_-]+/gi, "");
  const elements = s
    .split(/[\s>+~]+/)
    .map((t) => t.trim())
    .filter((t) => t.length > 0 && t !== "*");
  c += elements.length;
  return [a, b, c];
}

/** 特异性比较：返回负数表示 specA 更低。 */
export function compareSpecificity(specA, specB) {
  for (let i = 0; i < 3; i += 1) {
    if (specA[i] !== specB[i]) return specA[i] - specB[i];
  }
  return 0;
}

/** 把选择器拆成 token 集合（类名/id/标签/伪类），用于判断两条规则是否可能命中同一元素。 */
export function selectorTokens(selector) {
  const tokens = new Set();
  for (const m of selector.matchAll(/([.#]?[a-z0-9_-]+|::?[a-z-]+|\[[^\]]*\])/gi)) {
    tokens.add(m[1].toLowerCase());
  }
  return tokens;
}

/**
 * 判断两组选择器是否可能命中同一元素（保守：token 集合有交集即视为可能重叠）。
 * @param {string[]} listA 规则 A 的选择器列表
 * @param {string[]} listB 规则 B 的选择器列表
 */
export function selectorsMayOverlap(listA, listB) {
  for (const sa of listA) {
    const ta = selectorTokens(sa);
    for (const sb of listB) {
      const tb = selectorTokens(sb);
      for (const t of ta) {
        if (tb.has(t)) return true;
      }
    }
  }
  return false;
}

/** 选择器 token 缓存：同一选择器在冲突判定中会被反复比较。 */
const tokenCache = new Map();
/** 特异性缓存。 */
const specCache = new Map();

/** 带缓存的 token 集合。 */
function tokensOf(selector) {
  let t = tokenCache.get(selector);
  if (!t) {
    t = selectorTokens(selector);
    tokenCache.set(selector, t);
  }
  return t;
}

/** 带缓存的特异性。 */
function specOf(selector) {
  let s = specCache.get(selector);
  if (!s) {
    s = specificity(selector);
    specCache.set(selector, s);
  }
  return s;
}

/** 声明属性集合缓存（按节点缓存，避免重复构造 Set）。 */
const propsCache = new WeakMap();

/** 取节点的属性集合。 */
function propsOf(node) {
  let s = propsCache.get(node);
  if (!s) {
    s = new Set(node.declProps);
    propsCache.set(node, s);
  }
  return s;
}

/**
 * 判断两条规则是否可能构成层叠冲突：特异性相同、选择器可能重叠、声明属性有交集。
 *
 * 刻意忽略 at-rule 上下文差异：@media 块内的规则与原位置的非 media 规则可能同时命中同一元素，
 * 一旦迁移改变了先后顺序，胜出者就会翻转。保守判定只会降低去重率，不会改变渲染结果。
 * 判定顺序按代价递增：先比属性（最便宜、最容易排除），再比选择器重叠，最后比特异性。
 * @param {{selectors: string[], declProps: string[], atomic: boolean}} a
 * @param {{selectors: string[], declProps: string[], atomic: boolean}} b
 */
export function mayConflict(a, b) {
  // @keyframes/@font-face/@import 等原子规则不参与样式层叠
  if (a.atomic || b.atomic) return false;
  const propsA = propsOf(a);
  if (!b.declProps.some((p) => propsA.has(p))) return false;
  let overlap = false;
  for (const sa of a.selectors) {
    const ta = tokensOf(sa);
    for (const sb of b.selectors) {
      const tb = tokensOf(sb);
      for (const t of ta) {
        if (tb.has(t)) {
          overlap = true;
          break;
        }
      }
      if (overlap) break;
    }
    if (overlap) break;
  }
  if (!overlap) return false;
  return a.selectors.some((sa) => b.selectors.some((sb) => compareSpecificity(specOf(sa), specOf(sb)) === 0));
}

/**
 * 重新缩进一段文本：以其中最小的原始缩进为基准，整体平移到目标缩进，保留内部相对缩进
 * （注释续行、多行值、块内注释的层次因此不会丢）。
 * @param {string} text 原始文本片段
 * @param {string} pad 目标基础缩进
 * @param {string} extra 额外缩进（声明体用一级缩进）
 */
function reindent(text, pad, extra) {
  const lines = text.split("\n");
  while (lines.length > 0 && !lines[0].trim()) lines.shift();
  while (lines.length > 0 && !lines[lines.length - 1].trim()) lines.pop();
  const indents = lines.filter((l) => l.trim()).map((l) => l.match(/^\s*/)[0].length);
  const min = indents.length > 0 ? Math.min(...indents) : 0;
  return lines.map((l) => (l.trim() ? pad + extra + l.slice(min) : "")).join("\n");
}

/**
 * 按给定顺序渲染节点序列：相邻且上下文相同的节点合并进同一个 at-rule 块，
 * 绝不重排节点顺序（重排会改变层叠结果）。
 * @param {Array<object>} nodes 规则节点（顺序即输出顺序）
 * @param {{indent?: string}} [options] 输出选项
 */
export function renderNodes(nodes, options = {}) {
  const indent = options.indent ?? "  ";
  const out = [];
  let openCtx = null;

  /** 关闭当前打开的 at-rule 上下文。 */
  function closeCtx() {
    if (openCtx && openCtx.length > 0) {
      for (let i = openCtx.length - 1; i >= 0; i -= 1) {
        out.push(`${indent.repeat(i)}}`);
      }
      out.push("");
    }
    openCtx = null;
  }

  for (const node of nodes) {
    const ctxKey = node.ctx.join(" > ");
    if (openCtx === null || openCtx.join(" > ") !== ctxKey) {
      closeCtx();
      openCtx = node.ctxRaw;
      openCtx.forEach((c, i) => out.push(`${indent.repeat(i)}${c} {`));
    }
    const pad = indent.repeat(node.ctxRaw.length);
    if (node.comments.length > 0) {
      out.push(reindent(node.comments.join("\n\n"), pad, ""));
    }
    if (node.atomic && !node.body.trim()) {
      out.push(`${pad}${norm(node.prelude)};`);
    } else {
      out.push(reindent(node.prelude, pad, "") + " {");
      out.push(reindent(node.body, pad, indent));
      out.push(`${pad}}`);
    }
    out.push("");
  }
  closeCtx();
  return out.join("\n").replace(/\n{3,}/g, "\n\n").trim() + "\n";
}
