// 渲染冒烟门禁（零第三方依赖）：用本机 Chromium 内核浏览器（Edge/Chrome）无头加载已构建的 UI，
// 采集一组代表元素的 computed style 关键属性，与提交在仓库里的快照比对。
//
// 用法：
//   node scripts/render-smoke.mjs --dist <dist目录> --snapshot <快照json> [--entry index.html]
//                                [--theme dark|light|both] [--tabs 6] [--update]
//
// 设计要点：
// 1. 只采集「与内容无关」的布局/配色属性（font-size、color、padding、display、grid 轨道、圆角等），
//    不采 width/height 等依赖文案与字体度量的值，避免换机器/换浏览器就误报。
// 2. 通过 CDP 直连，不引入 Playwright/Puppeteer：桌面应用无网络成本，装浏览器的收益低于维护成本。
// 3. 静态服务器由本脚本起停，端口随机，不依赖 vite preview。
// 4. 深/浅两套主题各跑一轮，并逐个点击导航页，覆盖各页面专属样式；
//    页面骨架（.app/.sidebar/…）缺失时直接判失败，而不是留下一堆"元素不见了"的静默差异。
// 5. 切页后等待导航激活、懒加载占位消失、网络空闲且页面 DOM 签名连续稳定再采集，
//    避免慢机器/CI 上采到上一页，造成偶发的样式误报。
import { createServer } from "node:http";
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { spawn } from "node:child_process";
import { extname, join, normalize, resolve, dirname } from "node:path";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".png": "image/png",
  ".ico": "image/x-icon",
};

/** 候选浏览器路径（Windows 为主，兼顾 CI 的 windows-latest 自带 Edge）。 */
const BROWSER_CANDIDATES = [
  process.env.YIXIN_BROWSER,
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
  process.env.YIXIN_BROWSER_LINUX ?? "/usr/bin/microsoft-edge",
  "/usr/bin/google-chrome",
].filter(Boolean);

/** 采集属性白名单：跨浏览器/字体环境下稳定的布局与配色项。 */
const PROPS = [
  "display",
  "position",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "lineHeight",
  "letterSpacing",
  "color",
  "backgroundColor",
  "borderTopWidth",
  "borderTopColor",
  "borderTopLeftRadius",
  "paddingTop",
  "paddingLeft",
  "marginTop",
  "marginLeft",
  "gap",
  "gridTemplateColumns",
  "gridTemplateRows",
  "flexDirection",
  "alignItems",
  "justifyContent",
  "overflowY",
  "boxShadow",
  "opacity",
  "textTransform",
];

/** 要检查的代表元素（选择器 -> 至少存在几个实例）。 */
const SELECTORS = {
  html: 1,
  body: 1,
  "#root": 1,
  ".app": 1,
  ".sidebar": 1,
  ".brand-mark": 1,
  ".nav button": 1,
  ".topbar": 1,
  ".card": 1,
  ".card-head": 1,
  ".card-body": 1,
  button: 1,
  input: 1,
  select: 1,
  ".page-head": 1,
};

/** 骨架选择器：缺失即说明前端没挂载起来，属于硬失败而不是样式差异。可用 --shell 覆盖。 */
const DEFAULT_SHELL = ["#root", ".app", ".sidebar", ".topbar", ".brand-mark", ".nav button"];
const SHELL_SELECTORS = (arg("shell", "") || DEFAULT_SHELL.join(",")).split(",").map((s) => s.trim()).filter(Boolean);

function arg(name, fallback = null) {
  const i = process.argv.indexOf(`--${name}`);
  return i > -1 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}

const distArg = arg("dist");
const entry = arg("entry", "index.html");
const snapshotArg = arg("snapshot");
const update = process.argv.includes("--update");
if (!distArg || !snapshotArg) {
  console.error(
    "用法：node scripts/render-smoke.mjs --dist <dist目录> --snapshot <json> [--entry index.html] [--theme dark|light|both] [--tabs 6] [--shell a,b] [--update] [--force]",
  );
  process.exit(2);
}
const dist = resolve(distArg);
const snapshotPath = resolve(snapshotArg);
if (!existsSync(join(dist, entry))) {
  console.error(`未找到 ${join(dist, entry)}，请先 npm run build`);
  process.exit(2);
}

/** 起静态服务器，返回端口。 */
function serve() {
  return new Promise((done) => {
    const server = createServer(async (req, res) => {
      const url = (req.url ?? "/").split("?")[0].split("#")[0];
      let file = join(dist, normalize(url).replace(/^(\.\.[/\\])+/, ""));
      if (url === "/" || !existsSync(file)) file = join(dist, entry);
      try {
        const body = readFileSync(file);
        res.writeHead(200, { "content-type": MIME[extname(file)] ?? "application/octet-stream" });
        res.end(body);
      } catch (error) {
        res.writeHead(404);
        res.end(String(error));
      }
    });
    server.listen(0, "127.0.0.1", () => done({ server, port: server.address().port }));
  });
}

/** 找到可用的 Chromium 内核浏览器。 */
function findBrowser() {
  for (const candidate of BROWSER_CANDIDATES) {
    if (candidate && existsSync(candidate)) return candidate;
  }
  return null;
}

/** 等待 CDP 端点就绪，返回某个 page target 的 websocket 地址（Page 域只在 target 会话可用）。 */
async function waitForDevtools(port, timeoutMs = 25000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/list`);
      if (res.ok) {
        const targets = await res.json();
        const page = targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
        if (page) return page;
      }
    } catch {
      // 浏览器还在启动
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`CDP 端口 ${port} 未就绪或没有 page target`);
}

/** 极简 CDP 客户端：仅需要 Runtime.evaluate 与 Page 域少量命令。 */
class Cdp {
  constructor(ws) {
    this.ws = ws;
    this.next = 1;
    this.pending = new Map();
    this.listeners = new Map();
    ws.addEventListener("message", (event) => {
      const msg = JSON.parse(event.data);
      if (msg.id && this.pending.has(msg.id)) {
        const { ok, fail } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) fail(new Error(`${msg.error.message}: ${msg.error.data ?? ""}`));
        else ok(msg.result);
        return;
      }
      if (msg.method && this.listeners.has(msg.method)) {
        for (const fn of this.listeners.get(msg.method)) fn(msg.params ?? {});
      }
    });
  }

  on(method, fn) {
    if (!this.listeners.has(method)) this.listeners.set(method, []);
    this.listeners.get(method).push(fn);
  }

  static async connect(url) {
    const ws = new WebSocket(url);
    await new Promise((ok, fail) => {
      ws.addEventListener("open", ok, { once: true });
      ws.addEventListener("error", fail, { once: true });
    });
    return new Cdp(ws);
  }

  send(method, params = {}) {
    const id = this.next++;
    return new Promise((ok, fail) => {
      this.pending.set(id, { ok, fail });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  /** 执行 JS 并取回可序列化结果。 */
  async eval(expression) {
    const result = await this.send("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description ?? "页面脚本执行失败");
    }
    return result.result.value;
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** 页面状态表达式：挂载、懒加载占位、导航激活与当前页 DOM 签名，用于判断页面已稳定。 */
function pageStateExpression(index = -1) {
  return `(() => {
    const btns = [...document.querySelectorAll('.nav button')];
    const btn = ${index >= 0 ? `btns[${index}]` : "null"};
    const activeOf = (b) => {
      if (!b) return false;
      const cls = String(b.className ?? '');
      return b.getAttribute('aria-current') === 'page' || /(^|\\s)(active|selected|is-active)(\\s|$)/.test(cls);
    };
    const root = document.querySelector('#root');
    const page = document.querySelector('.page');
    const loading = !!document.querySelector('.page-loading');
    const html = page ? page.innerHTML : '';
    let hash = 0;
    for (let i = 0; i < html.length; i += 1) hash = (hash * 31 + html.charCodeAt(i)) | 0;
    return {
      mounted: !!root && root.children.length > 0,
      hasMarker: btns.some(activeOf),
      active: activeOf(btn),
      loading,
      sig: page && html.length > 0 ? html.length + '|' + hash : '',
    };
  })()`;
}

/** 生成采集脚本：遍历选择器，取首个匹配元素的关键 computed 属性与实例数。 */
function collectExpression(props, selectors) {
  return `(async () => {
    const PROPS = ${JSON.stringify(props)};
    const SELECTORS = ${JSON.stringify(selectors)};
    const out = { url: location.href, elements: {}, counts: {} };
    for (const [sel, min] of Object.entries(SELECTORS)) {
      const nodes = document.querySelectorAll(sel);
      out.counts[sel] = nodes.length;
      if (nodes.length === 0) continue;
      const cs = getComputedStyle(nodes[0]);
      const rec = {};
      for (const p of PROPS) rec[p] = cs[p];
      out.elements[sel] = rec;
    }
    out.bodyText = (document.body.innerText ?? "").slice(0, 200);
    out.classSample = [...new Set([...document.querySelectorAll("*")].flatMap((e) => [...e.classList]))].slice(0, 60);
    return out;
  })()`;
}

/** 稳定化：统一颜色写法、抹平空白与大小写差异、剔除依赖文案与运行环境的易变字段。 */
const VOLATILE = new Set(["bodyText", "classSample", "url", "counts"]);

/** color(srgb r g b / a) 与 rgba(r,g,b,a) 是同一颜色的不同写法，跨浏览器版本措辞不稳定，统一成后者。 */
function canonicalColor(value) {
  return value.replace(
    /color\(\s*srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.]+))?\s*\)/g,
    (_, r, g, b, a = "1") =>
      `rgba(${Math.round(Number(r) * 255)}, ${Math.round(Number(g) * 255)}, ${Math.round(
        Number(b) * 255,
      )}, ${Number(a)})`,
  );
}

/** px 值保留三位小数，避免不同机器的亚像素舍入抖动。 */
function canonicalLength(value) {
  return value.replace(/(-?\d*\.\d+)px/g, (m) => `${Number(m.slice(0, -2)).toFixed(3)}px`);
}

function normalizeSnapshot(data) {
  const walk = (value) => {
    if (typeof value === "string") {
      return canonicalLength(canonicalColor(value)).replace(/\s*,\s*/g, ", ").replace(/\s+/g, " ").trim().toLowerCase();
    }
    if (Array.isArray(value)) return value.map(walk);
    if (value && typeof value === "object") {
      const out = {};
      for (const key of Object.keys(value).sort()) {
        if (VOLATILE.has(key)) continue;
        out[key] = walk(value[key]);
      }
      return out;
    }
    return value;
  };
  return walk(data);
}

const browser = findBrowser();
if (!browser) {
  console.error("未找到 Edge/Chrome：设置 YIXIN_BROWSER 指向 msedge.exe 或 chrome.exe");
  process.exit(2);
}

const { server, port: httpPort } = await serve();
const profile = mkdtempSync(join(tmpdir(), "yixin-smoke-"));
const cdpPort = Number(process.env.YIXIN_SMOKE_CDP_PORT ?? 9333);
const child = spawn(
  browser,
  [
    "--headless=new",
    "--disable-gpu",
    "--no-first-run",
    "--no-default-browser-check",
    "--hide-scrollbars",
    `--remote-debugging-port=${cdpPort}`,
    `--user-data-dir=${profile}`,
    "--force-device-scale-factor=1",
    "about:blank",
  ],
  { stdio: "ignore" },
);

let failures = [];
const problems = [];
const pageErrors = [];
try {
  const target = await waitForDevtools(cdpPort);
  const cdp = await Cdp.connect(target.webSocketDebuggerUrl);
  await cdp.send("Page.enable");
  await cdp.send("Runtime.enable");
  await cdp.send("Log.enable");
  cdp.on("Runtime.exceptionThrown", (params) =>
    pageErrors.push(
      params.exceptionDetails?.exception?.description ?? params.exceptionDetails?.text ?? "未知页面异常",
    ),
  );
  cdp.on("Log.entryAdded", (params) => {
    const entry = params.entry;
    if (entry?.level === "error" && !/favicon/i.test(entry.text ?? "")) {
      pageErrors.push(`${entry.source ?? "log"}: ${entry.text}`);
    }
  });
  // 跟踪未完成的网络请求，懒加载分块下载中不采集，避免把渲染到一半的页面当稳定态。
  const inflight = new Set();
  const endRequest = (params) => {
    if (params.requestId) inflight.delete(params.requestId);
  };
  cdp.on("Network.requestWillBeSent", (params) => {
    if (params.requestId) inflight.add(params.requestId);
  });
  cdp.on("Network.loadingFinished", endRequest);
  cdp.on("Network.loadingFailed", endRequest);
  await cdp.send("Network.enable");
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });

  const wanted = arg("theme", "both");
  const themes = wanted === "both" ? ["dark", "light"] : [wanted];
  const snapshot = {};
  const covered = new Set();
  for (const theme of themes) {
    // 主题在导航前写入 localStorage，与 Tauri 首屏 applyStoredTheme 的行为一致。
    await cdp.send("Page.navigate", { url: "about:blank" });
    await cdp.send("Page.addScriptToEvaluateOnNewDocument", {
      source: `try { localStorage.setItem("rt.theme", ${JSON.stringify(theme)}); } catch {}`,
    });
    await cdp.send("Page.navigate", { url: `http://127.0.0.1:${httpPort}/${entry}` });
    await waitForMount(cdp, inflight);
    const rootData = await collect(cdp);
    const pages = { root: rootData };
    const mark = (data) => {
      for (const sel of Object.keys(SELECTORS)) if ((data.counts?.[sel] ?? 0) > 0) covered.add(sel);
    };
    mark(rootData);
    // 骨架缺失说明前端根本没挂载，此时比对快照毫无意义，直接判失败并给出原因。
    for (const sel of SHELL_SELECTORS) {
      if ((rootData.counts?.[sel] ?? 0) < 1) problems.push(`${theme}.root: 页面未渲染出 ${sel}`);
    }
    // 逐页切换导航，覆盖各页面专属样式（无后端时页面为空态，仍受同一套布局规则约束）。
    const tabCount = Number(rootData.counts?.[".nav button"] ?? 0);
    const limit = Math.min(Number(arg("tabs", "6")), tabCount);
    for (let i = 1; i < limit; i += 1) {
      const before = await cdp.eval(pageStateExpression(i));
      await cdp.eval(`document.querySelectorAll('.nav button')[${i}]?.click(); true`);
      const requireChange = !(before.hasMarker && before.active);
      await waitForSwitch(cdp, inflight, i, before.sig, requireChange);
      pages[`tab${i}`] = await collect(cdp);
      mark(pages[`tab${i}`]);
    }
    snapshot[theme] = pages;
  }
  // 未命中的选择器不算失败：不同产品的页面结构本就不同，只是提醒快照覆盖范围。
  const uncovered = Object.keys(SELECTORS).filter((sel) => !covered.has(sel));

  const normalized = normalizeSnapshot(snapshot);
  const first = normalized[themes[0]];
  const coverage = `主题 ${themes.join("/")}，${Object.keys(first).length} 个页面 × ${
    Object.keys(first.root.elements).length
  } 个选择器${uncovered.length > 0 ? `，未命中 ${uncovered.join(" ")}` : ""}`;
  if (problems.length > 0 && !process.argv.includes("--force")) {
    failures = problems;
    console.error(`[render-smoke] 失败：页面骨架不完整，拒绝生成或比对快照（确认无误可加 --force）`);
    for (const line of failures) console.error("  " + line);
    if (pageErrors.length > 0) {
      console.error("  页面报错：");
      for (const line of [...new Set(pageErrors)].slice(0, 5)) console.error("    " + line.split("\n")[0]);
    }
  } else if (update || !existsSync(snapshotPath)) {
    mkdirSync(dirname(snapshotPath), { recursive: true });
    writeFileSync(snapshotPath, JSON.stringify(normalized, null, 2) + "\n", "utf8");
    console.log(`[render-smoke] 快照已写入 ${snapshotPath}（${coverage}）`);
  } else {
    const expected = JSON.parse(readFileSync(snapshotPath, "utf8"));
    failures = [...problems, ...diffSnapshot(expected, normalized)];
    if (failures.length === 0) {
      console.log(`[render-smoke] 通过：${coverage} 渲染结果与快照一致`);
    } else {
      console.error(`[render-smoke] 失败：${failures.length} 处渲染结果与快照不一致`);
      for (const line of failures.slice(0, 25)) console.error("  " + line);
      if (pageErrors.length > 0) {
        console.error("  页面报错：");
        for (const line of [...new Set(pageErrors)].slice(0, 5)) console.error("    " + line.split("\n")[0]);
      }
    }
  }
} catch (error) {
  failures = [...problems, `${error instanceof Error ? error.message : String(error)}`];
  console.error(`[render-smoke] 失败：${failures[0]}`);
  if (pageErrors.length > 0) {
    console.error("  页面报错：");
    for (const line of [...new Set(pageErrors)].slice(0, 5)) console.error("    " + line.split("\n")[0]);
  }
} finally {
  child.kill();
  server.close();
}

/** 等待 React 挂载并稳定：页面内容出现、懒加载占位消失、网络空闲且签名连续稳定 180ms，最多 15 秒。 */
async function waitForMount(cdp, inflight) {
  const deadline = Date.now() + 15000;
  let stableSig = null;
  let stableSince = 0;
  let noPageSince = 0;
  while (Date.now() < deadline) {
    const st = await cdp.eval(pageStateExpression(-1));
    if (st.mounted && !st.loading && st.sig && inflight.size === 0) {
      if (st.sig === stableSig) {
        if (Date.now() - stableSince >= 180) return;
      } else {
        stableSig = st.sig;
        stableSince = Date.now();
      }
    } else {
      stableSig = null;
      stableSince = 0;
      // 已挂载但页面骨架一直没出现时尽快返回，让后续骨架检查给出明确报错。
      if (st.mounted && !st.loading && !st.sig) {
        if (!noPageSince) noPageSince = Date.now();
        if (Date.now() - noPageSince >= 1200) return;
      } else {
        noPageSince = 0;
      }
    }
    await sleep(90);
  }
}

/** 等待点击后的目标页完成切换：导航激活、懒加载结束、网络空闲且页面签名稳定 180ms，超时 15 秒报错。 */
async function waitForSwitch(cdp, inflight, index, previousSig, requireChange, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  let stableSig = null;
  let stableSince = 0;
  while (Date.now() < deadline) {
    const st = await cdp.eval(pageStateExpression(index));
    const ready =
      st.mounted &&
      !st.loading &&
      !!st.sig &&
      (!requireChange || st.sig !== previousSig) &&
      (!st.hasMarker || st.active) &&
      inflight.size === 0;
    if (ready) {
      if (st.sig === stableSig) {
        if (Date.now() - stableSince >= 180) return;
      } else {
        stableSig = st.sig;
        stableSince = Date.now();
      }
    } else {
      stableSig = null;
      stableSince = 0;
    }
    await sleep(90);
  }
  throw new Error(`点击第 ${index + 1} 个导航按钮后 ${timeoutMs / 1000} 秒内页面未稳定切换到新内容`);
}

/** 在当前页面上执行采集脚本。 */
async function collect(cdp) {
  return cdp.eval(collectExpression(PROPS, SELECTORS));
}

/** 逐字段比较快照，返回可读差异列表。 */
function diffSnapshot(expected, actual, prefix = "") {
  const out = [];
  const keys = new Set([...Object.keys(expected ?? {}), ...Object.keys(actual ?? {})]);
  for (const key of [...keys].sort()) {
    const a = expected?.[key];
    const b = actual?.[key];
    const path = prefix ? `${prefix}.${key}` : key;
    if (a && b && typeof a === "object" && typeof b === "object") {
      out.push(...diffSnapshot(a, b, path));
    } else if (JSON.stringify(a) !== JSON.stringify(b)) {
      out.push(`${path}: 快照 ${JSON.stringify(a)} → 当前 ${JSON.stringify(b)}`);
    }
  }
  return out;
}

if (failures.length > 0) process.exit(1);
