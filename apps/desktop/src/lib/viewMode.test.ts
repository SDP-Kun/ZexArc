import { afterEach, describe, expect, it } from "vitest";

import { SETTINGS_STORAGE_KEY } from "./settings";
import { DEFAULT_VIEW_MODE, readViewMode } from "./viewMode";

afterEach(() => {
  localStorage.clear();
});

describe("readViewMode", () => {
  it("defaults to tree when nothing is stored", () => {
    expect(DEFAULT_VIEW_MODE).toBe("tree");
    expect(readViewMode()).toBe("tree");
  });

  it("reads the view mode from the settings object", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        theme: "system",
        language: "en",
        defaultViewMode: "browser",
        conflict: "overwrite",
        openFolderAfterExtract: true,
      }),
    );

    expect(readViewMode()).toBe("browser");
  });

  it("migrates the legacy view-mode key", () => {
    localStorage.setItem("zx.viewMode", "browser");

    expect(readViewMode()).toBe("browser");
    expect(localStorage.getItem("zx.viewMode")).toBeNull();
  });

  it("falls back to tree for an unknown value", () => {
    localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({
        schemaVersion: 1,
        defaultViewMode: "grid",
      }),
    );

    expect(readViewMode()).toBe("tree");
  });
});
