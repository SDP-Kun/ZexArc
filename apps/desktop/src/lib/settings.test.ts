import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  SETTINGS_STORAGE_KEY,
  readSettings,
  writeSettings,
} from "./settings";

function storedSettings(): unknown {
  const raw = localStorage.getItem(SETTINGS_STORAGE_KEY);
  return raw === null ? null : JSON.parse(raw);
}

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
    });

    expect(storedSettings()).toEqual({
      schemaVersion: 1,
      theme: "dark",
      language: "zh-CN",
      defaultViewMode: "browser",
      conflict: "skip",
      openFolderAfterExtract: false,
      defaultEncoding: "big5",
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
    });

    expect(readSettings().defaultEncoding).toBe("gbk");
    expect(storedSettings()).toMatchObject({ defaultEncoding: "gbk" });
  });
});
