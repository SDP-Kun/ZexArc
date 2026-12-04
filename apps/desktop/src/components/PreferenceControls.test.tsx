import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { ThemeProvider } from "../theme/ThemeProvider";
import { PreferenceControls } from "./PreferenceControls";

beforeEach(async () => {
  localStorage.clear();
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

describe("PreferenceControls view switch", () => {
  it("marks the active view and reports changes", () => {
    const onViewModeChange = vi.fn();

    render(
      <ThemeProvider>
        <PreferenceControls
          viewMode="tree"
          onViewModeChange={onViewModeChange}
        />
      </ThemeProvider>,
    );

    expect(screen.getByRole("button", { name: "Tree" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "Browser" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );

    fireEvent.click(screen.getByRole("button", { name: "Browser" }));
    expect(onViewModeChange).toHaveBeenCalledWith("browser");
  });
});

describe("PreferenceControls settings", () => {
  it("opens the settings view from the gear button", () => {
    const onOpenSettings = vi.fn();

    render(
      <ThemeProvider>
        <PreferenceControls onOpenSettings={onOpenSettings} />
      </ThemeProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));

    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });
});
