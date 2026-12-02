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

it("returns a dash for an unknown size", () => {
  expect(formatBytes(null, "en")).toBe("—");
});

it("returns a dash for missing or invalid times", () => {
  expect(formatTime(null, "en", "unix")).toBe("—");
  expect(formatTime(Number.NaN, "en", "wall_clock")).toBe("—");
});

it("formats unix timestamps in local time", () => {
  const instant = 1_704_067_200; // 2024-01-01T00:00:00Z
  const expected = new Intl.DateTimeFormat("en", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(new Date(instant * 1000));

  expect(formatTime(instant, "en", "unix")).toBe(expected);
});

it("formats wall-clock timestamps without shifting them", () => {
  const instant = 1_704_067_200; // 存储的墙钟原值：2024-01-01 00:00

  // 固定断言 UTC 读法，确保任何本机时区下都不会多减一次偏移。
  expect(formatTime(instant, "en", "wall_clock")).toBe("01/01/2024, 00:00");
});
