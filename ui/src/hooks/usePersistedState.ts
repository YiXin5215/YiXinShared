import { useEffect, useState } from "react";

/**
 * 持久化状态：初始化时读取 localStorage，并与默认值浅合并
 * （新增/删除字段、旧版本缺字段时都安全），变更后写回。
 * 读取/写入失败（隐私模式等）只在当前会话生效，不影响功能。
 */
export function usePersistedState<T extends object>(
  key: string,
  createDefault: () => T,
): [T, (next: T) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const raw = window.localStorage.getItem(key);
      if (raw) return { ...createDefault(), ...(JSON.parse(raw) as Partial<T>) };
    } catch {
      // 历史数据损坏时回退默认值。
    }
    return createDefault();
  });

  useEffect(() => {
    try {
      window.localStorage.setItem(key, JSON.stringify(value));
    } catch {
      // 写失败仅失去记忆。
    }
  }, [key, value]);

  return [value, setValue];
}
