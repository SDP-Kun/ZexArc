import { describe, expect, it } from "vitest";

import {
  createDefaultDoubleClick,
  expandDestination,
  extensionKey,
  resolveDoubleClick,
  type DoubleClickSettings,
} from "./doubleClick";

/** 多段扩展名，用来同时验证 `tar.gz` 覆盖与 stem 推导。 */
const WINDOWS_ARCHIVE = "C:\\archives\\bundle.tar.gz";

function settingsWith(patch: Partial<DoubleClickSettings> = {}): DoubleClickSettings {
  return { ...createDefaultDoubleClick(), ...patch };
}

describe("createDefaultDoubleClick", () => {
  it("opens the archive with auto encoding", () => {
    expect(createDefaultDoubleClick()).toEqual({
      defaultAction: "open",
      params: {
        destination: "{archive_dir}",
        conflict: "overwrite",
        encoding: "auto",
        openFolderAfter: true,
      },
      overrides: {},
    });
  });
});

describe("resolveDoubleClick", () => {
  it("opens the archive for the default action", () => {
    expect(resolveDoubleClick(settingsWith(), WINDOWS_ARCHIVE, "D:\\dl")).toEqual({
      kind: "open",
    });
  });

  it("extracts to the archive directory for extract_here", () => {
    const settings = settingsWith({ defaultAction: "extract_here" });

    expect(resolveDoubleClick(settings, WINDOWS_ARCHIVE, "D:\\dl")).toEqual({
      kind: "extract",
      dest: "C:\\archives",
      conflict: "overwrite",
      encoding: "auto",
      openFolderAfter: true,
    });
  });

  it("extracts to a subfolder named after the archive for extract_to_folder", () => {
    const settings = settingsWith({ defaultAction: "extract_to_folder" });

    expect(resolveDoubleClick(settings, WINDOWS_ARCHIVE, "D:\\dl")).toMatchObject({
      kind: "extract",
      dest: "C:\\archives\\bundle",
    });
  });

  it("asks without extracting for the ask action", () => {
    const settings = settingsWith({ defaultAction: "ask" });

    expect(resolveDoubleClick(settings, WINDOWS_ARCHIVE, "D:\\dl")).toMatchObject({
      kind: "ask",
      dest: "C:\\archives",
    });
  });

  it("does nothing for the none action", () => {
    const settings = settingsWith({ defaultAction: "none" });

    expect(resolveDoubleClick(settings, WINDOWS_ARCHIVE, "D:\\dl")).toEqual({
      kind: "none",
    });
  });

  it("matches overrides by the longest suffix", () => {
    const settings = settingsWith({ overrides: { "tar.gz": { action: "none" } } });

    expect(resolveDoubleClick(settings, WINDOWS_ARCHIVE, "D:\\dl")).toEqual({
      kind: "none",
    });
    expect(
      resolveDoubleClick(settings, "C:\\archives\\plain.zip", "D:\\dl"),
    ).toEqual({ kind: "open" });
  });

  it("falls back to the archive directory when the template is blank", () => {
    const settings = settingsWith({
      defaultAction: "extract_here",
      params: { ...createDefaultDoubleClick().params, destination: "   " },
    });

    expect(resolveDoubleClick(settings, WINDOWS_ARCHIVE, "D:\\dl")).toMatchObject({
      dest: "C:\\archives",
    });
  });
});

describe("expandDestination", () => {
  it("expands the archive name, stem and downloads folder", () => {
    expect(
      expandDestination(
        "{user_downloads}\\{archive_name}",
        WINDOWS_ARCHIVE,
        "D:\\dl",
      ),
    ).toBe("D:\\dl\\bundle.tar.gz");
    expect(expandDestination("{archive_stem}", WINDOWS_ARCHIVE, "D:\\dl")).toBe(
      "bundle",
    );
  });

  it("keeps unknown placeholders untouched", () => {
    expect(
      expandDestination("{unknown}\\{archive_stem}", WINDOWS_ARCHIVE, "D:\\dl"),
    ).toBe("{unknown}\\bundle");
  });

  it("keeps a drive root absolute", () => {
    expect(expandDestination("{archive_dir}", "C:\\bundle.zip", "D:\\dl")).toBe(
      "C:\\",
    );
  });
});

describe("extensionKey", () => {
  it("returns the longest supported suffix in lower case without the dot", () => {
    expect(extensionKey("C:\\x\\A.TAR.GZ")).toBe("tar.gz");
    expect(extensionKey("C:\\x\\a.7z")).toBe("7z");
  });

  it("returns the last segment for unknown suffixes", () => {
    expect(extensionKey("C:\\x\\a.unknownext")).toBe("unknownext");
  });

  it("returns an empty string for a name without a dot", () => {
    expect(extensionKey("C:\\x\\noext")).toBe("");
  });
});
