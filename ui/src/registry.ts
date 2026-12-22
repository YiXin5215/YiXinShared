import type { ReactNode } from "react";

/** 页面渲染上下文：由 App 统一持有并注入各模块。 */
export interface ModuleRenderCtx {
  /** 当前行情源账户；未选择（仅本地数据）时为 undefined。 */
  source?: string;
  instruments: unknown[];
  strategies: unknown[];
  /** 请求重新选择行情源（打开账户选择弹层）。 */
  onPickSource: () => void;
}

/** 一个功能页模块：声明导航信息、懒加载入口与页面渲染方式。 */
export interface ModuleDef {
  key: string;
  label: string;
  icon: string;
  group: string;
  /**
   * 所属后端模块名（对应 `Module::name`）。
   * 未声明表示基础页，始终显示；声明后只有后端装配了该模块才显示。
   */
  module?: string;
  /** 悬停/预取时提前加载页面 chunk。 */
  preload: () => void;
  render: (ctx: ModuleRenderCtx) => ReactNode;
}

/** 装配后的模块：`hint` 由注册表按最终顺序生成，避免手工编号与 Alt 快捷键错位。 */
export interface AppModule extends ModuleDef {
  hint: string;
}

/** 共享注册表只要求模块结构兼容，图标/分组/上下文由各产品按自身类型收窄。 */
export interface RegistryModule<TCtx = ModuleRenderCtx> {
  key: string;
  label: string;
  icon: string;
  group: string;
  module?: string;
  preload: () => void;
  render: (ctx: TCtx) => ReactNode;
}

export type RegistryAppModule<T extends RegistryModule<never>> = T & { hint: string };

function withHint<T extends RegistryModule<never>>(
  list: T[],
): (T & { hint: string })[] {
  return list.map((module, index) => ({ ...module, hint: `Alt+${index + 1}` }));
}

/** 按后端已装配模块过滤；未声明 `module` 的基础页始终显示。 */
export function resolveModuleDefs<T extends RegistryModule<never>>(
  defs: T[],
  enabled: string[],
): (T & { hint: string })[] {
  return withHint(defs.filter((m) => !m.module || enabled.includes(m.module)));
}

/** 按分组归并（分组顺序由模块首次出现顺序决定）。 */
export function groupModules<T extends RegistryModule<never>>(
  list: (T & { hint: string })[],
): { label: T["group"]; items: (T & { hint: string })[] }[] {
  const groups: { label: T["group"]; items: (T & { hint: string })[] }[] = [];
  for (const module of list) {
    let group = groups.find((g) => g.label === module.group);
    if (!group) {
      group = { label: module.group, items: [] };
      groups.push(group);
    }
    group.items.push(module);
  }
  return groups;
}

/** 当前页：key 已不可用（模块被卸载）时回退到第一页，否则回退到指定页面。 */
export function currentModule<T extends RegistryModule<never>>(
  list: (T & { hint: string })[],
  key: string,
  fallback: T,
): T & { hint: string } {
  return list.find((m) => m.key === key) ?? list[0] ?? { ...fallback, hint: "Alt+1" };
}
