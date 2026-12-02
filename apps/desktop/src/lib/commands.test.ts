import { afterEach, expect, it, vi } from "vitest";

import {
  firstSupportedArchivePath,
  isSupportedArchivePath,
  toArchiveErrorDto,
} from "./commands";

afterEach(() => {
  vi.restoreAllMocks();
});

it("accepts zip and tar paths case-insensitively", () => {
  expect(isSupportedArchivePath("C:\\a\\sample.zip")).toBe(true);
  expect(isSupportedArchivePath("/tmp/sample.TAR")).toBe(true);
  expect(isSupportedArchivePath("C:\\a\\sample.7z")).toBe(false);
  expect(isSupportedArchivePath("C:\\a\\sample.tar.gz")).toBe(false);
});

it("takes the first supported path from a drop", () => {
  expect(
    firstSupportedArchivePath([
      "C:\\a\\notes.txt",
      "C:\\a\\first.zip",
      "C:\\a\\second.tar",
    ]),
  ).toBe("C:\\a\\first.zip");
  expect(firstSupportedArchivePath(["C:\\a\\notes.txt"])).toBeNull();
});

it("drops detail from command errors", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);

  expect(
    toArchiveErrorDto({
      kind: "Corrupt",
      entry: "nested/中文.txt",
      detail: "internal decoder stack",
    }),
  ).toEqual({ kind: "Corrupt", entry: "nested/中文.txt" });
});

it("maps unknown failures to Io", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);

  expect(toArchiveErrorDto("boom")).toEqual({ kind: "Io", entry: null });
});
