import { describe, expect, it } from "vitest";

import { isExecutableEntryPath } from "./openEntry";

describe("isExecutableEntryPath", () => {
  it("recognises every executable extension", () => {
    for (const extension of [
      "exe",
      "bat",
      "cmd",
      "com",
      "scr",
      "msi",
      "ps1",
      "vbs",
    ]) {
      expect(isExecutableEntryPath(`tools/setup.${extension}`)).toBe(true);
    }
  });

  it("is case-insensitive and uses the final extension", () => {
    expect(isExecutableEntryPath("SETUP.EXE")).toBe(true);
    expect(isExecutableEntryPath("scripts/Build.BaT")).toBe(true);
    expect(isExecutableEntryPath("archive/run.ps1")).toBe(true);
  });

  it("does not flag ordinary files or lookalike suffixes", () => {
    expect(isExecutableEntryPath("readme.txt")).toBe(false);
    expect(isExecutableEntryPath("photo.jpeg")).toBe(false);
    expect(isExecutableEntryPath("notes.exe.txt")).toBe(false);
    expect(isExecutableEntryPath("nested/folder/")).toBe(false);
    expect(isExecutableEntryPath("no-extension")).toBe(false);
  });

  it("handles both archive separators", () => {
    expect(isExecutableEntryPath("nested\\installer.msi")).toBe(true);
  });
});
