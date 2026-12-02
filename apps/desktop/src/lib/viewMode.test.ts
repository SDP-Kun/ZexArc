import { afterEach, describe, expect, it } from "vitest";

import {
  DEFAULT_VIEW_MODE,
  VIEW_MODE_STORAGE_KEY,
  persistViewMode,
  readViewMode,
} from "./viewMode";

afterEach(() => {
  localStorage.clear();
});

describe("readViewMode", () => {
  it("defaults to tree when nothing is stored", () => {
    expect(DEFAULT_VIEW_MODE).toBe("tree");
    expect(readViewMode()).toBe("tree");
  });

  it("reads a stored view mode", () => {
    localStorage.setItem(VIEW_MODE_STORAGE_KEY, "browser");
    expect(readViewMode()).toBe("browser");
  });

  it("falls back to tree for an unknown value", () => {
    localStorage.setItem(VIEW_MODE_STORAGE_KEY, "grid");
    expect(readViewMode()).toBe("tree");
  });
});

describe("persistViewMode", () => {
  it("writes the mode under the documented key", () => {
    persistViewMode("browser");

    expect(localStorage.getItem("zx.viewMode")).toBe("browser");
    expect(readViewMode()).toBe("browser");
  });

  it("survives a second round trip", () => {
    persistViewMode("tree");
    expect(readViewMode()).toBe("tree");
  });
});
