import { describe, expect, it } from "vitest";

import {
  ENCODING_OPTIONS,
  ENCODING_SETTINGS,
  currentEncodingSetting,
  encodingSettingFromSlug,
  encodingSlug,
} from "./encoding";

describe("ENCODING_OPTIONS", () => {
  it("offers auto plus the five fixed encodings", () => {
    expect(ENCODING_OPTIONS.map((option) => option.value)).toEqual([
      "auto",
      "utf8",
      "gbk",
      "big5",
      "shift_jis",
      "cp437",
    ]);
  });

  it("gives every option an i18n label key", () => {
    for (const option of ENCODING_OPTIONS) {
      expect(option.labelKey).toMatch(/^encoding\./);
    }
  });
});

describe("encodingSlug", () => {
  it("maps settings values to backend command slugs", () => {
    expect(encodingSlug("auto")).toBe("auto");
    expect(encodingSlug("utf8")).toBe("utf-8");
    expect(encodingSlug("gbk")).toBe("gbk");
    expect(encodingSlug("big5")).toBe("big5");
    expect(encodingSlug("shift_jis")).toBe("shift-jis");
    expect(encodingSlug("cp437")).toBe("cp437");
  });
});

describe("encodingSettingFromSlug", () => {
  it("round-trips every setting through its slug", () => {
    for (const setting of ENCODING_SETTINGS) {
      expect(encodingSettingFromSlug(encodingSlug(setting))).toBe(setting);
    }
  });

  it("falls back to auto for unknown slugs", () => {
    expect(encodingSettingFromSlug("koi8-r")).toBe("auto");
    expect(encodingSettingFromSlug("")).toBe("auto");
  });
});

describe("currentEncodingSetting", () => {
  it("reads the current value from the listing when an override is active", () => {
    expect(currentEncodingSetting("gbk", "gbk")).toBe("gbk");
    expect(currentEncodingSetting("utf8", "utf-8")).toBe("utf8");
    expect(currentEncodingSetting("shift_jis", "shift-jis")).toBe("shift_jis");
    expect(currentEncodingSetting("cp437", "cp437")).toBe("cp437");
    expect(currentEncodingSetting("big5", "big5")).toBe("big5");
  });

  it("stays on auto when auto resolved to a detected encoding", () => {
    // `ArchiveListing.encoding` 报告的是实际使用的编码；Auto 探测出 GBK
    // 不代表用户选了 GBK，控件必须继续显示 Auto。
    expect(currentEncodingSetting("auto", "gbk")).toBe("auto");
    expect(currentEncodingSetting("auto", "utf-8")).toBe("auto");
  });

  it("keeps the override while the listing has not reported yet", () => {
    expect(currentEncodingSetting("gbk", null)).toBe("gbk");
    expect(currentEncodingSetting("auto", null)).toBe("auto");
  });
});
