import { describe, expect, it } from "vitest";

import { isExecutableEntryPath } from "./openEntry";

const EXECUTABLE_EXTENSIONS = [
  "exe",
  "bat",
  "cmd",
  "com",
  "scr",
  "msi",
  "ps1",
  "vbs",
  "hta",
  "lnk",
  "js",
  "jse",
  "wsf",
  "wsh",
  "cpl",
  "msc",
  "pif",
  "application",
  "appref-ms",
  "reg",
  "vbe",
  "jar",
  "chm",
  "settingcontent-ms",
  "msix",
  "appx",
  "appxbundle",
  "msixbundle",
  "appinstaller",
] as const;

describe("isExecutableEntryPath", () => {
  it.each(EXECUTABLE_EXTENSIONS)(
    "recognises .%s as executable",
    (extension) => {
      expect(isExecutableEntryPath(`tools/setup.${extension}`)).toBe(true);
    },
  );

  it("is case-insensitive and uses the final extension", () => {
    expect(isExecutableEntryPath("SETUP.EXE")).toBe(true);
    expect(isExecutableEntryPath("scripts/Build.BaT")).toBe(true);
    expect(isExecutableEntryPath("archive/run.ps1")).toBe(true);
    expect(isExecutableEntryPath("archive/SETUP.APPREF-MS")).toBe(true);
  });

  it("ignores trailing dots and spaces like Windows", () => {
    expect(isExecutableEntryPath("setup.exe.")).toBe(true);
    expect(isExecutableEntryPath("setup.exe   ")).toBe(true);
    expect(isExecutableEntryPath("payload.jar.")).toBe(true);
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
