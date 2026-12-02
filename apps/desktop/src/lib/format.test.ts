import { expect, it } from "vitest";

import { formatBytes, formatTime } from "./format";

it("formats bytes with the matching unit and one decimal", () => {
  expect(formatBytes(512, "en")).toBe("512 B");
  expect(formatBytes(1536, "en")).toBe("1.5 KB");
  expect(formatBytes(2 * 1024 * 1024, "en")).toBe("2.0 MB");
  expect(formatBytes(3 * 1024 ** 3, "en")).toBe("3.0 GB");
});

it("uses the locale decimal separator", () => {
  expect(formatBytes(1536, "de-DE")).toBe("1,5 KB");
});

it("returns a dash for missing or invalid times", () => {
  expect(formatTime(null, "en")).toBe("—");
  expect(formatTime(Number.NaN, "en")).toBe("—");
});
