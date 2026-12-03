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

  it("persists double-click action and params", () => {
    useSettingsStore.getState().setDoubleClickAction("extract_here");
    expect(useSettingsStore.getState().doubleClick.defaultAction).toBe(
      "extract_here",
    );

    useSettingsStore.getState().setDoubleClickParams({
      destination: "{user_downloads}",
      conflict: "skip",
      openFolderAfter: false,
    });

    const doubleClick = stored().doubleClick as {
      defaultAction: string;
      params: Record<string, unknown>;
    };
    expect(doubleClick.defaultAction).toBe("extract_here");
    expect(doubleClick.params).toMatchObject({
      destination: "{user_downloads}",
      conflict: "skip",
      openFolderAfter: false,
      encoding: "auto",
    });
  });

  it("persists and clears a per-extension override", () => {
    useSettingsStore.getState().setDoubleClickOverride("TAR.GZ", "none");

    // 键统一小写：设置里写一次，大小写混用的归档名也能命中。
    expect(useSettingsStore.getState().doubleClick.overrides).toEqual({
      "tar.gz": { action: "none" },
    });
    expect(
      (stored().doubleClick as { overrides: unknown }).overrides,
    ).toEqual({ "tar.gz": { action: "none" } });

    useSettingsStore.getState().clearDoubleClickOverride("tar.gz");
    expect(useSettingsStore.getState().doubleClick.overrides).toEqual({});
  });

  it("writes the defaults' double-click block into storage", () => {
    useSettingsStore.getState().setTheme("dark");

    expect(stored().doubleClick).toEqual(createDefaultSettings().doubleClick);
  });

  it("survives a storage write failure", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota exceeded");
    });

    expect(() => useSettingsStore.getState().setTheme("dark")).not.toThrow();
    expect(useSettingsStore.getState().theme).toBe("dark");
  });
});
