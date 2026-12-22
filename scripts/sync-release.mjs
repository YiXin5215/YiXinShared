#!/usr/bin/env node
// 发布同步：把 YiXinShared 的 tag/版本号同步到各产品仓的全部版本锚点。
//
// 覆盖的锚点（每个产品仓）：
//   1. Cargo.toml           共享依赖 tag
//   2. src-tauri/Cargo.toml 共享依赖 tag
//   3. Cargo.lock           共享包 version 与 git+ 源 tag/#commit
//   4. src-tauri/Cargo.lock 同上
//   5. .github/workflows/ci.yml  共享仓 checkout 的 ref
//   6. .cargo/config.toml   本地源替换的两处 tag（文件存在时）
//
// 用法:
//   node scripts/sync-release.mjs --tag v0.23.0            # 写入全部产品仓
//   node scripts/sync-release.mjs --tag v0.23.0 --check    # 只校验是否一致
//
// 选项:
//   --tag <vX.Y.Z>       目标 tag（必填）
//   --version <X.Y.Z>    共享 crate 版本，默认取 tag 去掉前导 v
//   --commit <sha>       覆盖 tag 对应提交（默认从本地 Shared 仓 git rev-parse 解析）
//   --shared <dir>       Shared 仓目录，默认本脚本所在仓
//   --repos-root <dir>   产品仓上级目录，默认 Shared 同级目录
//   --repos a,b,c        产品仓目录名，默认自动探测 Trader/Arbitrage/Scope/Factor
//   --check              只检查不改写，有不一致时退出码 1
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SHARED_URL_HTTPS = "https://github.com/YiXin5215/YiXinShared.git";
const DEFAULT_REPOS = ["YiXinTrader", "YiXinArbitrage", "YiXinScope", "YiXinFactor"];

function parseArgs(argv) {
  const args = { check: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--check") args.check = true;
    else if (a.startsWith("--")) {
      const key = a.slice(2);
      const value = argv[++i];
      if (value === undefined) throw new Error(`缺少参数值: ${a}`);
      args[key] = value;
    } else throw new Error(`未知参数: ${a}`);
  }
  return args;
}

function sharedCrateNames(sharedDir) {
  const cratesDir = path.join(sharedDir, "crates");
  const names = [];
  for (const entry of fs.readdirSync(cratesDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const manifest = path.join(cratesDir, entry.name, "Cargo.toml");
    if (!fs.existsSync(manifest)) continue;
    const m = fs.readFileSync(manifest, "utf8").match(/^\[package\][\s\S]*?^name\s*=\s*"([^"]+)"/m);
    if (m) names.push(m[1]);
  }
  return names;
}

function resolveCommit(sharedDir, tag, override) {
  if (override) return override.trim();
  try {
    return execFileSync("git", ["-C", sharedDir, "rev-parse", `${tag}^{commit}`], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim();
  } catch {
    throw new Error(`无法在 ${sharedDir} 解析 tag ${tag} 的提交；请先打 tag/推送，或用 --commit 指定`);
  }
}

const tagPattern = /(git\s*=\s*"[^"]*YiXinShared[^"]*"\s*,\s*tag\s*=\s*")([^"]+)(")/g;
const lockShortTagPattern = /(git\+https:\/\/github\.com\/YiXin5215\/YiXinShared\.git\?tag=)([^#"]+)(#)([0-9a-f]*)/g;
const ciRefPattern = /^(\s*ref:\s*)(v\d+\.\d+\.\d+)(\s*)$/gm;
const cargoConfigTagPattern = /(tag\s*=\s*")(v\d+\.\d+\.\d+)(")/g;
const reusableUsesPattern = /(uses:\s*YiXin5215\/YiXinShared\/\.github\/workflows\/[\w.-]+@)(v\d+\.\d+\.\d+)/g;

/** 通用锚点改写：只改匹配到的 tag/ref/commit，返回新文本。 */
function rewriteText(text, { tag, version, commit, sharedNames }) {
  let out = text.replace(tagPattern, (_, head, _old, tail) => `${head}${tag}${tail}`);
  out = out.replace(cargoConfigTagPattern, (_, head, _old, tail) => `${head}${tag}${tail}`);
  out = out.replace(ciRefPattern, (_, head, _old, tail) => `${head}${tag}${tail}`);
  out = out.replace(reusableUsesPattern, (_, head, _old) => `${head}${tag}`);
  return out;
}

/** Cargo.lock：同步共享包 version 与 git+ 源 tag/#commit。 */
function rewriteLock(text, { tag, version, commit, sharedNames }) {
  const blocks = text.split(/\n(?=\[\[package\]\])/);
  let changed = false;
  const rewritten = blocks.map((block) => {
    if (!block.startsWith("[[package]]")) return block;
    const nameMatch = block.match(/^name\s*=\s*"([^"]+)"/m);
    if (!nameMatch || !sharedNames.has(nameMatch[1])) return block;
    let out = block;
    const sourceRe = new RegExp(lockShortTagPattern.source);
    const srcMatch = out.match(sourceRe);
    if (!srcMatch) return block;
    out = out.replace(sourceRe, (_, head, _oldTag, hashMark, _oldHash) => `${head}${tag}${hashMark}${commit}`);
    if (version) {
      out = out.replace(/^version\s*=\s*"[^"]+"/m, `version = "${version}"`);
    }
    if (out !== block) changed = true;
    return out;
  });
  return { text: rewritten.join("\n"), changed };
}

function syncRepo(repoDir, ctx) {
  const results = [];
  const plan = [
    { file: "Cargo.toml", kind: "text" },
    { file: "src-tauri/Cargo.toml", kind: "text" },
    { file: "Cargo.lock", kind: "lock" },
    { file: "src-tauri/Cargo.lock", kind: "lock" },
    { file: ".github/workflows/ci.yml", kind: "text" },
    { file: ".cargo/config.toml", kind: "text", optional: true },
  ];
  for (const item of plan) {
    const abs = path.join(repoDir, item.file);
    if (!fs.existsSync(abs)) {
      if (!item.optional) results.push({ file: item.file, status: "missing" });
      continue;
    }
    const original = fs.readFileSync(abs, "utf8");
    let next;
    if (item.kind === "lock") {
      next = rewriteLock(original, ctx).text;
    } else {
      next = rewriteText(original, ctx);
    }
    if (next === original) {
      results.push({ file: item.file, status: "ok" });
    } else if (ctx.check) {
      results.push({ file: item.file, status: "stale" });
    } else {
      fs.writeFileSync(abs, next);
      results.push({ file: item.file, status: "updated" });
    }
  }
  return results;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!args.tag) throw new Error("缺少 --tag vX.Y.Z");
  if (!/^v\d+\.\d+\.\d+$/.test(args.tag)) throw new Error(`tag 格式应为 vX.Y.Z: ${args.tag}`);
  const version = args.version ?? args.tag.slice(1);
  const scriptDir = path.dirname(fileURLToPath(import.meta.url));
  const sharedDir = path.resolve(args.shared ?? path.join(scriptDir, ".."));
  const reposRoot = path.resolve(args.reposRoot ?? path.dirname(sharedDir));
  const repoList = args.repos ? args.repos.split(",").map((s) => s.trim()).filter(Boolean) : DEFAULT_REPOS;
  const sharedNames = new Set(sharedCrateNames(sharedDir));
  const commit = resolveCommit(sharedDir, args.tag, args.commit);
  const ctx = { tag: args.tag, version, commit, sharedNames, check: args.check };

  let bad = 0;
  for (const repo of repoList) {
    const repoDir = path.join(reposRoot, repo);
    if (!fs.existsSync(path.join(repoDir, "Cargo.toml"))) {
      console.log(`[跳过] ${repo}: 未找到 ${repoDir}`);
      continue;
    }
    const results = syncRepo(repoDir, ctx);
    const label = args.check ? "校验" : "同步";
    console.log(`[${label}] ${repo}`);
    for (const r of results) {
      if (r.status === "stale" || r.status === "missing") {
        bad++;
        console.log(`  ${r.status === "stale" ? "未同步" : "缺失  "} ${r.file}`);
      } else if (r.status === "updated") {
        console.log(`  已更新 ${r.file}`);
      }
    }
  }
  if (args.check) {
    if (bad) {
      console.error(`发现 ${bad} 处未同步锚点（目标 ${args.tag}，版本 ${version}）`);
      process.exit(1);
    }
    console.log(`全部版本锚点已同步至 ${args.tag}`);
  }
}

main();
