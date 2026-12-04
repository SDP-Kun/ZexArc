import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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

    // 双击分区也有自己的冲突选择；这里限定在解压分区的那一组，
    // 避免两个「Skip」单选按钮同时匹配。
    const group = screen.getByRole("radiogroup", {
      name: "When files already exist",
    });
    fireEvent.click(within(group).getByRole("radio", { name: "Skip" }));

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

describe("SettingsView double-click section", () => {
  it("shows the stored default action", () => {
    useSettingsStore.setState({
      doubleClick: {
        ...createDefaultSettings().doubleClick,
        defaultAction: "extract_here",
      },
    });

    renderSettings();

    expect(screen.getByText("Double-click on an archive")).toBeVisible();
    expect(
      screen.getByRole("radio", { name: "Extract here" }),
    ).toHaveAttribute("aria-checked", "true");
    expect(
      screen.getByRole("radio", { name: "Open the archive" }),
    ).toHaveAttribute("aria-checked", "false");
  });

  it("persists a new action and destination template", () => {
    renderSettings();

    fireEvent.click(screen.getByRole("radio", { name: "Extract to a new folder" }));
    const template = screen.getByLabelText("Destination template");
    fireEvent.change(template, { target: { value: "{user_downloads}" } });

    const stored = storedSettings().doubleClick as {
      defaultAction: string;
      params: { destination: string };
    };
    expect(stored.defaultAction).toBe("extract_to_folder");
    expect(stored.params.destination).toBe("{user_downloads}");
  });

  it("persists the double-click conflict and encoding", () => {
    renderSettings();

    const group = screen.getByRole("radiogroup", {
      name: "When files already exist on double-click",
    });
    fireEvent.click(within(group).getByRole("radio", { name: "Skip" }));

    const encodingGroup = screen.getByRole("radiogroup", {
      name: "Filename encoding on double-click",
    });
    fireEvent.click(within(encodingGroup).getByRole("radio", { name: "GBK" }));

    const stored = storedSettings().doubleClick as {
      params: { conflict: string; encoding: string };
    };
    expect(stored.params.conflict).toBe("skip");
    expect(stored.params.encoding).toBe("gbk");
  });

  it("toggles open-folder-after-double-click", () => {
    renderSettings();

    const toggle = screen.getByRole("switch", {
      name: "Open the destination folder after a double-click extraction",
    });
    expect(toggle).toHaveAttribute("aria-checked", "true");

    fireEvent.click(toggle);
    const stored = storedSettings().doubleClick as {
      params: { openFolderAfter: boolean };
    };
    expect(stored.params.openFolderAfter).toBe(false);
  });
});
