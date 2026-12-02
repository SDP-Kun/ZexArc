import { act, renderHook } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";

import { useSettingsStore } from "../store/useSettingsStore";
import i18n, { resolveInitialLanguage, useT } from "./index";

beforeEach(async () => {
  localStorage.clear();
  await i18n.changeLanguage("en");
});

it("resolves namespaced keys through the instance", () => {
  expect(i18n.t("common:open")).toBe("Open");
  expect(i18n.t("archive:empty")).toBe("Drop an archive here, or click “Open”");
  expect(i18n.t("settings:theme")).toBe("Theme");
  expect(i18n.t("errors:Corrupt")).toBe("The archive is corrupted");
});

it("resolves dotted keys through useT", () => {
  const { result } = renderHook(() => useT());

  expect(result.current("common.open")).toBe("Open");
  expect(result.current("open")).toBe("Open");
  expect(result.current("archive.empty")).toBe(
    "Drop an archive here, or click “Open”",
  );
  expect(result.current("errors.Corrupt")).toBe("The archive is corrupted");
});

it("supports count interpolation", () => {
  const { result } = renderHook(() => useT());

  expect(result.current("archive.entries", { count: 3 })).toBe("3 items");
});

it("falls back to english and then the key itself", async () => {
  i18n.addResource("en", "common", "onlyInEnglish", "English only");
  await i18n.changeLanguage("zh-CN");

  const { result } = renderHook(() => useT());

  expect(result.current("common.onlyInEnglish")).toBe("English only");
  expect(result.current("common.missingKey")).toBe("common.missingKey");
});

it("persists language changes through the settings store", async () => {
  useSettingsStore.getState().setLanguage("zh-CN");

  await vi.waitFor(() => expect(i18n.language).toBe("zh-CN"));

  const stored = JSON.parse(
    localStorage.getItem("zx.settings") ?? "{}",
  ) as { language?: string };
  expect(stored.language).toBe("zh-CN");
  expect(localStorage.getItem("zx.lang")).toBeNull();
});

it("resolves stored and navigator languages", () => {
  localStorage.setItem(
    "zx.settings",
    JSON.stringify({ schemaVersion: 1, language: "zh-CN" }),
  );
  expect(resolveInitialLanguage()).toBe("zh-CN");

  localStorage.removeItem("zx.settings");
  expect(resolveInitialLanguage()).toBe("en");
});

it("maps a chinese navigator language to zh-CN", () => {
  localStorage.removeItem("zx.lang");

  Object.defineProperty(window.navigator, "language", {
    configurable: true,
    value: "zh-Hans-CN",
  });

  expect(resolveInitialLanguage()).toBe("zh-CN");

  Object.defineProperty(window.navigator, "language", {
    configurable: true,
    value: "en-US",
  });
});

it("updates useT output after a language change", async () => {
  const { result } = renderHook(() => useT());

  expect(result.current("common.open")).toBe("Open");

  await act(async () => {
    await i18n.changeLanguage("zh-CN");
  });

  expect(result.current("common.open")).toBe("打开");
});
