import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createDefaultDoubleClick } from "./doubleClick";
import {
  SETTINGS_STORAGE_KEY,
  readSettings,
  writeSettings,
} from "./settings";

function storedSettings(): unknown {
  const raw = localStorage.getItem(SETTINGS_STORAGE_KEY);
  return raw === null ? null : JSON.parse(raw);
}

/** 设置里的双击默认值；与 `createDefaultDoubleClick()` 同形。 */
const DEFAULT_DOUBLE_CLICK = createDefaultDoubleClick();

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

describe("readSettings", () => {
  it("returns documented defaults when nothing is stored", () => {
    expect(readSettings()).toEqual({
      schemaVersion: 1,
      theme: "system",
      language: "en",
      defaultViewMode: "tree",
      conflict: "overwrite",
      openFolderAfterExtract: true,
      defaultEncoding: "auto",
      doubleClick: DEFAULT_DOUBLE_CLICK,
    });
  });

  it("reads a complete stored object", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "dark",
        language: "zh-CN",
        defaultViewMode: "browser",
        conflict: "skip",
        openFolderAfterExtract: false,
        defaultEncoding: "gbk",
        doubleClick: {
          defaultAction: "extract_here",
          params: {
            destination: "{user_downloads}",
            conflict: "skip",
            encoding: "big5",
            openFolderAfter: false,
          },
          overrides: { "7z": { action: "open" } },
        },
      }),
    );

    expect(readSettings()).toEqual({
      schemaVersion: 1,
      theme: "dark",
      language: "zh-CN",
      defaultViewMode: "browser",
      conflict: "skip",
      openFolderAfterExtract: false,
      defaultEncoding: "gbk",
      doubleClick: {
        defaultAction: "extract_here",
        params: {
          destination: "{user_downloads}",
          conflict: "skip",
          encoding: "big5",
          openFolderAfter: false,
        },
        overrides: { "7z": { action: "open" } },
      },
    });
  });

  it("fills missing or invalid fields from defaults", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "neon",
        language: "fr",
        defaultViewMode: "grid",
        conflict: "rename",
        openFolderAfterExtract: "yes",
      }),
    );

    expect(readSettings()).toEqual({
      schemaVersion: 1,
      theme: "system",
      language: "en",
      defaultViewMode: "tree",
      conflict: "overwrite",
      openFolderAfterExtract: true,
      defaultEncoding: "auto",
      doubleClick: DEFAULT_DOUBLE_CLICK,
    });
  });

  it("migrates all legacy keys and removes them", () => {
    localStorage.setItem("zx.theme", "light");
    localStorage.setItem("zx.lang", "zh-CN");
    localStorage.setItem("zx.viewMode", "browser");

    const settings = readSettings();

    expect(settings.theme).toBe("light");
    expect(settings.language).toBe("zh-CN");
    expect(settings.defaultViewMode).toBe("browser");
    expect(storedSettings()).toMatchObject({
      theme: "light",
      language: "zh-CN",
      defaultViewMode: "browser",
    });
    expect(localStorage.getItem("zx.theme")).toBeNull();
    expect(localStorage.getItem("zx.lang")).toBeNull();
    expect(localStorage.getItem("zx.viewMode")).toBeNull();
  });

  it("ignores invalid legacy values but still removes the keys", () => {
    localStorage.setItem("zx.theme", "solarized");
    localStorage.setItem("zx.lang", "fr");
    localStorage.setItem("zx.viewMode", "grid");

    expect(readSettings().theme).toBe("system");
    expect(localStorage.getItem("zx.theme")).toBeNull();
    expect(localStorage.getItem("zx.lang")).toBeNull();
    expect(localStorage.getItem("zx.viewMode")).toBeNull();
  });

  it("returns defaults for corrupt json without throwing", () => {
    localStorage.setItem(SETTINGS_STORAGE_KEY, "{not json");

    expect(readSettings().theme).toBe("system");
  });

  it("returns defaults when storage throws", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("storage unavailable");
    });

    expect(readSettings()).toEqual({
      schemaVersion: 1,
      theme: "system",
      language: "en",
      defaultViewMode: "tree",
      conflict: "overwrite",
      openFolderAfterExtract: true,
      defaultEncoding: "auto",
      doubleClick: DEFAULT_DOUBLE_CLICK,
    });
  });
});

describe("writeSettings", () => {
  it("persists the whole object under the documented key", () => {
    writeSettings({
      schemaVersion: 1,
      theme: "dark",
      language: "zh-CN",
      defaultViewMode: "browser",
      conflict: "skip",
      openFolderAfterExtract: false,
      defaultEncoding: "big5",
      doubleClick: DEFAULT_DOUBLE_CLICK,
    });

    expect(storedSettings()).toEqual({
      schemaVersion: 1,
      theme: "dark",
      language: "zh-CN",
      defaultViewMode: "browser",
      conflict: "skip",
      openFolderAfterExtract: false,
      defaultEncoding: "big5",
      doubleClick: DEFAULT_DOUBLE_CLICK,
    });
  });

  it("does not throw when storage is unavailable", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota exceeded");
    });

    expect(() =>
      writeSettings({
        schemaVersion: 1,
        theme: "dark",
        language: "en",
        defaultViewMode: "tree",
        conflict: "overwrite",
        openFolderAfterExtract: true,
        defaultEncoding: "auto",
        doubleClick: DEFAULT_DOUBLE_CLICK,
      }),
    ).not.toThrow();
  });
});

describe("defaultEncoding", () => {
  it("defaults to auto when nothing is stored", () => {
    expect(readSettings().defaultEncoding).toBe("auto");
  });

  it("reads a missing key in an older settings file as auto", () => {
    // schema_version 仍是 1：旧客户端写的完整对象没有 defaultEncoding。
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "dark",
        language: "zh-CN",
        defaultViewMode: "browser",
        conflict: "skip",
        openFolderAfterExtract: false,
      }),
    );

    expect(readSettings().defaultEncoding).toBe("auto");
  });

  it("falls back to auto for an unknown encoding value", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "system",
        language: "en",
        defaultViewMode: "tree",
        conflict: "overwrite",
        openFolderAfterExtract: true,
        defaultEncoding: "koi8-r",
      }),
    );

    expect(readSettings().defaultEncoding).toBe("auto");
  });

  it("persists a chosen encoding and reads it back", () => {
    writeSettings({
      schemaVersion: 1,
      theme: "system",
      language: "en",
      defaultViewMode: "tree",
      conflict: "overwrite",
      openFolderAfterExtract: true,
      defaultEncoding: "gbk",
      doubleClick: DEFAULT_DOUBLE_CLICK,
    });

    expect(readSettings().defaultEncoding).toBe("gbk");
    expect(storedSettings()).toMatchObject({ defaultEncoding: "gbk" });
  });
});

describe("doubleClick", () => {
  it("defaults to opening the archive with auto encoding", () => {
    const { doubleClick } = readSettings();

    expect(doubleClick.defaultAction).toBe("open");
    expect(doubleClick.params).toEqual({
      destination: "{archive_dir}",
      conflict: "overwrite",
      encoding: "auto",
      openFolderAfter: true,
    });
    expect(doubleClick.overrides).toEqual({});
  });

  it("reads a missing doubleClick key as the defaults", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "dark",
        language: "en",
        defaultViewMode: "tree",
        conflict: "overwrite",
        openFolderAfterExtract: true,
        defaultEncoding: "auto",
      }),
    );

    expect(readSettings().doubleClick).toEqual(DEFAULT_DOUBLE_CLICK);
    // 同一份旧文件里的其它字段照常读回，不被新键拖累。
    expect(readSettings().theme).toBe("dark");
  });

  it("drops unknown double-click actions and overrides", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "system",
        language: "en",
        defaultViewMode: "tree",
        conflict: "overwrite",
        openFolderAfterExtract: true,
        defaultEncoding: "auto",
        doubleClick: {
          defaultAction: "launch_missiles",
          params: {
            destination: 42,
            conflict: "rename",
            encoding: "koi8-r",
            openFolderAfter: "yes",
          },
          overrides: {
            zip: { action: "open" },
            "7z": { action: "launch_missiles" },
            rar: "none",
          },
        },
      }),
    );

    const { doubleClick } = readSettings();

    expect(doubleClick.defaultAction).toBe("open");
    expect(doubleClick.params).toEqual(DEFAULT_DOUBLE_CLICK.params);
    expect(doubleClick.overrides).toEqual({ zip: { action: "open" } });
  });

  it("keeps a blank destination out of the stored settings", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "system",
        language: "en",
        defaultViewMode: "tree",
        conflict: "overwrite",
        openFolderAfterExtract: true,
        defaultEncoding: "auto",
        doubleClick: {
          defaultAction: "extract_here",
          params: {
            destination: "   ",
            conflict: "skip",
            encoding: "gbk",
            openFolderAfter: false,
          },
          overrides: {},
        },
      }),
    );

    // 模板空白会让目标退化成归档目录；读入时直接落回默认模板，界面不显示空框。
    expect(readSettings().doubleClick).toEqual({
      defaultAction: "extract_here",
      params: {
        destination: "{archive_dir}",
        conflict: "skip",
        encoding: "gbk",
        openFolderAfter: false,
      },
      overrides: {},
    });
  });
});
