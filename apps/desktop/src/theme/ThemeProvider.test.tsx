import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createDefaultSettings, readSettings } from "../lib/settings";
import { useSettingsStore } from "../store/useSettingsStore";
import { ThemeProvider, useTheme } from "./ThemeProvider";

type ChangeListener = (event: MediaQueryListEvent) => void;

function mockSystemTheme(initial: "light" | "dark") {
  let dark = initial === "dark";
  const listeners = new Set<ChangeListener>();

  const mediaQueryList = {
    get matches() {
      return dark;
    },
    media: "(prefers-color-scheme: dark)",
    onchange: null,
    addEventListener: (_type: string, listener: ChangeListener) => {
      listeners.add(listener);
    },
    removeEventListener: (_type: string, listener: ChangeListener) => {
      listeners.delete(listener);
    },
    addListener: () => undefined,
    removeListener: () => undefined,
    dispatchEvent: () => true,
  };

  window.matchMedia = vi.fn(() => mediaQueryList as unknown as MediaQueryList);

  return {
    emit(next: "light" | "dark") {
      dark = next === "dark";
      const event = {
        matches: dark,
        media: mediaQueryList.media,
      } as MediaQueryListEvent;
      for (const listener of listeners) {
        listener(event);
      }
    },
    listenerCount: () => listeners.size,
  };
}

function Probe() {
  const { mode, resolved, setMode } = useTheme();

  return (
    <>
      <button onClick={() => setMode("dark")}>{resolved}</button>
      <output data-testid="mode">{mode}</output>
    </>
  );
}

beforeEach(() => {
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  useSettingsStore.setState({ ...createDefaultSettings(), theme: "system" });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("ThemeProvider", () => {
  it("defaults to system preference", () => {
    mockSystemTheme("dark");

    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(screen.getByRole("button")).toHaveTextContent("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("falls back to the system preference when storage is unavailable", () => {
    mockSystemTheme("dark");
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("storage unavailable");
    });

    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(screen.getByRole("button")).toHaveTextContent("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("manual mode overrides system", () => {
    const media = mockSystemTheme("light");

    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "light" }));

    expect(screen.getByRole("button")).toHaveTextContent("dark");
    expect(screen.getByTestId("mode")).toHaveTextContent("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(
      JSON.parse(localStorage.getItem("zx.settings") ?? "{}"),
    ).toMatchObject({ theme: "dark" });
    expect(localStorage.getItem("zx.theme")).toBeNull();
    expect(media.listenerCount()).toBe(0);
  });

  it("restores a persisted mode instead of following the system", () => {
    localStorage.setItem(
      "zx.settings",
      JSON.stringify({ ...createDefaultSettings(), theme: "light" }),
    );
    useSettingsStore.setState(readSettings());
    mockSystemTheme("dark");

    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(screen.getByRole("button")).toHaveTextContent("light");
    expect(screen.getByTestId("mode")).toHaveTextContent("light");
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("follows system preference changes while in system mode", () => {
    const media = mockSystemTheme("light");

    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(document.documentElement.dataset.theme).toBe("light");
    expect(media.listenerCount()).toBe(1);

    act(() => media.emit("dark"));

    expect(screen.getByRole("button")).toHaveTextContent("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("unsubscribes from system changes on unmount", () => {
    const media = mockSystemTheme("light");

    const { unmount } = render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(media.listenerCount()).toBe(1);

    unmount();

    expect(media.listenerCount()).toBe(0);
  });
});
