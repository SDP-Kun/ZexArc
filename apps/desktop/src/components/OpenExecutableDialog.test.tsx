import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { OpenExecutableDialog } from "./OpenExecutableDialog";

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

describe("OpenExecutableDialog", () => {
  it("shows the full entry path and the safety warning", () => {
    render(
      <OpenExecutableDialog
        entryPath="tools/Windows/Installer.BAT"
        onRunInTemp={() => undefined}
        onRunInFolder={() => undefined}
        onCancel={() => undefined}
      />,
    );

    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(
      screen.getByText("tools/Windows/Installer.BAT"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "Running this file may be unsafe. Only open archives you trust.",
      ),
    ).toBeInTheDocument();
  });

  it("offers all three choices", () => {
    const onRunInTemp = vi.fn();
    const onRunInFolder = vi.fn();
    const onCancel = vi.fn();

    render(
      <OpenExecutableDialog
        entryPath="setup.exe"
        onRunInTemp={onRunInTemp}
        onRunInFolder={onRunInFolder}
        onCancel={onCancel}
      />,
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: "Extract to a temporary folder and run",
      }),
    );
    expect(onRunInTemp).toHaveBeenCalledTimes(1);

    fireEvent.click(
      screen.getByRole("button", { name: "Extract to a folder and run" }),
    );
    expect(onRunInFolder).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("shows a localised error without closing the dialog", () => {
    render(
      <OpenExecutableDialog
        entryPath="setup.exe"
        error={{ kind: "Io", entry: null }}
        onRunInTemp={() => undefined}
        onRunInFolder={() => undefined}
        onCancel={() => undefined}
      />,
    );

    expect(screen.getByRole("alert")).toHaveTextContent(
      "File read or write failed",
    );
  });
});
