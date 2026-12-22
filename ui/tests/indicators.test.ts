import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_INDICATOR_PARAMS,
  loadIndicatorSettingsForKey,
  sanitizeIndicatorSettings,
  saveIndicatorSettingsForKey,
  sma,
} from "../src/indicators.ts";

function memoryStorage() {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value),
    removeItem: (key: string) => void data.delete(key),
  } as unknown as Storage & { data: Map<string, string> };
}

test("sma 预热期为 null、样本足够后输出均值", () => {
  assert.deepEqual(sma([1, 2, 3, 4], 2), [null, 1.5, 2.5, 3.5]);
});

test("指标设置按注入 key 持久化且损坏内容回退默认值", () => {
  const storage = memoryStorage();
  const state = sanitizeIndicatorSettings(null);
  state.indicator = "rsi";
  state.overlays.ma = false;
  saveIndicatorSettingsForKey("yixintrader.indicatorSettings.v1", state, storage);
  saveIndicatorSettingsForKey("yixinarbitrage.indicatorSettings.v1", sanitizeIndicatorSettings(null), storage);

  assert.equal(storage.data.has("yixintrader.indicatorSettings.v1"), true);
  const loaded = loadIndicatorSettingsForKey("yixintrader.indicatorSettings.v1", storage);
  assert.equal(loaded.indicator, "rsi");
  assert.equal(loaded.overlays.ma, false);

  storage.setItem("bad", "{not json");
  const fallback = loadIndicatorSettingsForKey("bad", storage);
  assert.equal(fallback.indicator, "none");
  assert.deepEqual(fallback.params, DEFAULT_INDICATOR_PARAMS);
  assert.equal(loadIndicatorSettingsForKey("missing", null).params.ma.join(","), DEFAULT_INDICATOR_PARAMS.ma.join(","));
});
