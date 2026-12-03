import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { createDefaultSettings, SETTINGS_STORAGE_KEY } from "../lib/settings";
import { useSettingsStore } from "./useSettingsStore";

function stored(): Record<string, unknown> {
  return JSON.parse(localStorage.getItem(SETTINGS_STORAGE_KEY) ?? "{}");
}

beforeEach(async () => {
  localStorage.clear();
  useSettingsStore.setState({ ...createDefaultSettings() });
  await i18n.changeLanguage("en");
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("useSettingsStore", () => {
  it("persists theme changes", () => {
    useSettingsStore.getState().setTheme("light");

    expect(useSettingsStore.getState().theme).toBe("light");
    expect(stored().theme).toBe("light");
    expect(localStorage.getItem("zx.theme")).toBeNull();
  });

  it("persists view-mode changes", () => {
    useSettingsStore.getState().setViewMode("browser");

    expect(useSettingsStore.getState().defaultViewMode).toBe("browser");
    expect(stored().defaultViewMode).toBe("browser");
  });

  it("persists conflict and folder settings", () => {
    useSettingsStore.getState().setConflict("skip");
    useSettingsStore.getState().setOpenFolderAfterExtract(false);

    expect(stored().conflict).toBe("skip");
    expect(stored().openFolderAfterExtract).toBe(false);
  });

  it("persists default-encoding changes", () => {
    useSettingsStore.getState().setDefaultEncoding("shift_jis");

    expect(useSettingsStore.getState().defaultEncoding).toBe("shift_jis");
    expect(stored().defaultEncoding).toBe("shift_jis");
  });

  it("changes the i18n language, document lang and persists it", async () => {
    useSettingsStore.getState().setLanguage("zh-CN");

    await vi.waitFor(() => expect(i18n.language).toBe("zh-CN"));
    expect(stored().language).toBe("zh-CN");
    expect(document.documentElement.lang).toBe("zh-CN");

    useSettingsStore.getState().setLanguage("en");
    expect(document.documentElement.lang).toBe("en");
  });

  it("survives a storage write failure", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota exceeded");
    });

    expect(() => useSettingsStore.getState().setTheme("dark")).not.toThrow();
    expect(useSettingsStore.getState().theme).toBe("dark");
  });
});
