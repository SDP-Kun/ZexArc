import { describe, expect, it } from "vitest";

import {
  ENCODING_OPTIONS,
  ENCODING_SETTINGS,
  currentEncodingSetting,
  encodingLabelKey,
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

  it("falls back to the given value instead of auto", () => {
    expect(encodingSettingFromSlug("koi8-r", "gbk")).toBe("gbk");
  });
});

describe("encodingLabelKey", () => {
  it("maps known slugs to their label keys", () => {
    expect(encodingLabelKey("auto")).toBe("encoding.auto");
    expect(encodingLabelKey("utf-8")).toBe("encoding.utf8");
    expect(encodingLabelKey("gbk")).toBe("encoding.gbk");
    expect(encodingLabelKey("big5")).toBe("encoding.big5");
    expect(encodingLabelKey("shift-jis")).toBe("encoding.shiftJis");
    expect(encodingLabelKey("cp437")).toBe("encoding.cp437");
  });

  it("reports unknown slugs instead of disguising them", () => {
    expect(encodingLabelKey("koi8-r")).toBeNull();
    expect(encodingLabelKey("")).toBeNull();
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

  it("falls back to the override instead of auto for unknown listing slugs", () => {
    // 后端回显了未知 slug 时不能谎称用户选了 Auto。
    expect(currentEncodingSetting("big5", "koi8-r")).toBe("big5");
    expect(currentEncodingSetting("auto", "koi8-r")).toBe("auto");
  });
});
