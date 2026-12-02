import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { createDefaultSettings, SETTINGS_STORAGE_KEY } from "../lib/settings";
import { useSettingsStore } from "../store/useSettingsStore";
import { ThemeProvider } from "../theme/ThemeProvider";
import { SettingsView } from "./SettingsView";

function storedSettings(): Record<string, unknown> {
  return JSON.parse(localStorage.getItem(SETTINGS_STORAGE_KEY) ?? "{}");
}

beforeEach(async () => {
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  useSettingsStore.setState({ ...createDefaultSettings() });
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

function renderSettings(onBack = vi.fn()) {
  render(
    <ThemeProvider>
      <SettingsView onBack={onBack} />
    </ThemeProvider>,
  );
  return onBack;
}

describe("SettingsView", () => {
  it("renders every section with version, licence and project link", () => {
    renderSettings();

    expect(screen.getByRole("heading", { name: "Settings" })).toBeVisible();
    expect(screen.getByText("Appearance")).toBeVisible();
    expect(screen.getByText("Browsing")).toBeVisible();
    expect(screen.getByText("Extraction")).toBeVisible();
    expect(screen.getByText("About")).toBeVisible();
    expect(screen.getByText("0.1.0")).toBeVisible();
    expect(screen.getByText("MIT OR Apache-2.0")).toBeVisible();
    expect(
      screen.getByRole("link", { name: "View on GitHub" }),
    ).toHaveAttribute("href", "https://github.com/sutonzex/zex-arc");
  });

  it("goes back through the back button", () => {
    const onBack = renderSettings();

    fireEvent.click(screen.getByRole("button", { name: "Back" }));

    expect(onBack).toHaveBeenCalledTimes(1);
  });

  it("persists the conflict policy immediately", () => {
    renderSettings();

    fireEvent.click(screen.getByRole("radio", { name: "Skip" }));

    expect(useSettingsStore.getState().conflict).toBe("skip");
    expect(storedSettings().conflict).toBe("skip");
  });

  it("applies and persists the theme immediately", () => {
    renderSettings();

    fireEvent.click(screen.getByRole("radio", { name: "Dark" }));

    expect(useSettingsStore.getState().theme).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(storedSettings().theme).toBe("dark");
  });

  it("applies and persists the language immediately", async () => {
    renderSettings();

    fireEvent.click(screen.getByRole("radio", { name: "中文" }));

    expect(useSettingsStore.getState().language).toBe("zh-CN");
    await vi.waitFor(() => expect(i18n.language).toBe("zh-CN"));
    expect(storedSettings().language).toBe("zh-CN");
  });

  it("persists the default view mode", () => {
    renderSettings();

    fireEvent.click(screen.getByRole("radio", { name: "Browser" }));

    expect(useSettingsStore.getState().defaultViewMode).toBe("browser");
    expect(storedSettings().defaultViewMode).toBe("browser");
  });

  it("toggles open-folder-after-extract", () => {
    renderSettings();
    const toggle = screen.getByRole("switch", {
      name: "Open the destination folder after extracting",
    });
    expect(toggle).toHaveAttribute("aria-checked", "true");

    fireEvent.click(toggle);
    expect(useSettingsStore.getState().openFolderAfterExtract).toBe(false);
    expect(storedSettings().openFolderAfterExtract).toBe(false);
  });
});
