import test from "node:test";
import assert from "node:assert/strict";
import {
  currentModule,
  groupModules,
  resolveModuleDefs,
  type RegistryModule,
} from "../src/registry.ts";

const noop = () => null;

const defs: RegistryModule<never>[] = [
  { key: "desk", label: "交易", icon: "layers", group: "交易", preload: noop, render: noop },
  {
    key: "strategy",
    label: "策略",
    icon: "strategy",
    group: "研究",
    module: "strategy-trading",
    preload: noop,
    render: noop,
  },
  { key: "data", label: "数据", icon: "data", group: "数据", preload: noop, render: noop },
];

test("resolveModuleDefs 过滤未装配模块并按最终顺序生成 Alt 编号", () => {
  assert.deepEqual(
    resolveModuleDefs(defs, []).map((m) => `${m.key}:${m.hint}`),
    ["desk:Alt+1", "data:Alt+2"],
  );
  assert.deepEqual(
    resolveModuleDefs(defs, ["strategy-trading"]).map((m) => `${m.key}:${m.hint}`),
    ["desk:Alt+1", "strategy:Alt+2", "data:Alt+3"],
  );
});

test("groupModules 按首次出现顺序归并", () => {
  const groups = groupModules(resolveModuleDefs(defs, ["strategy-trading"]));
  assert.deepEqual(
    groups.map((g) => [g.label, g.items.map((m) => m.key)]),
    [
      ["交易", ["desk"]],
      ["研究", ["strategy"]],
      ["数据", ["data"]],
    ],
  );
});

test("currentModule 回退到第一页或指定页面", () => {
  const list = resolveModuleDefs(defs, []);
  assert.equal(currentModule(list, "data", defs[0]).key, "data");
  assert.equal(currentModule([], "missing", defs[0]).key, "desk");
  const fallbackHint = currentModule([], "missing", defs[0]).hint;
  assert.equal(fallbackHint, "Alt+1");
});
