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
        archiveName="sample.zip"
        entryPath="tools/Windows/Installer.BAT"
        onRunInTemp={() => undefined}
        onRunInFolder={() => undefined}
        onCancel={() => undefined}
      />,
    );

    const dialog = screen.getByRole("dialog");
    expect(dialog).toBeInTheDocument();
    expect(dialog).toHaveAttribute(
      "aria-describedby",
      "zx-open-executable-warning",
    );
    expect(screen.getByText("sample.zip")).toBeInTheDocument();
    expect(
      screen.getByText("tools/Windows/Installer.BAT"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "Running this file may be unsafe. Only open archives you trust.",
      ),
    ).toHaveAttribute("id", "zx-open-executable-warning");
  });

  it("focuses Cancel by default instead of a run action", () => {
    render(
      <OpenExecutableDialog
        archiveName="sample.zip"
        entryPath="setup.exe"
        onRunInTemp={() => undefined}
        onRunInFolder={() => undefined}
        onCancel={() => undefined}
      />,
    );

    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
  });

  it("offers all three choices", () => {
    const onRunInTemp = vi.fn();
    const onRunInFolder = vi.fn();
    const onCancel = vi.fn();

    render(
      <OpenExecutableDialog
        archiveName="sample.zip"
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

  it("disables every choice and shows progress while a command is running", () => {
    const onRunInTemp = vi.fn();
    const onRunInFolder = vi.fn();
    const onCancel = vi.fn();

    render(
      <OpenExecutableDialog
        archiveName="sample.zip"
        entryPath="setup.exe"
        busy
        onRunInTemp={onRunInTemp}
        onRunInFolder={onRunInFolder}
        onCancel={onCancel}
      />,
    );

    expect(screen.getByRole("status")).toHaveTextContent("Working…");
    for (const button of screen.getAllByRole("button")) {
      expect(button).toBeDisabled();
    }

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).not.toHaveBeenCalled();
    expect(onRunInTemp).not.toHaveBeenCalled();
    expect(onRunInFolder).not.toHaveBeenCalled();
  });

  it("shows a localised error without closing the dialog", () => {
    render(
      <OpenExecutableDialog
        archiveName="sample.zip"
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

  it("keeps Tab focus inside the dialog", () => {
    render(
      <OpenExecutableDialog
        archiveName="sample.zip"
        entryPath="setup.exe"
        onRunInTemp={() => undefined}
        onRunInFolder={() => undefined}
        onCancel={() => undefined}
      />,
    );

    // Cancel 保持 autoFocus 焦点：焦点陷阱不抢容器内已有的焦点。
    const cancel = screen.getByRole("button", { name: "Cancel" });
    expect(cancel).toHaveFocus();

    // Tab 从最后一个元素循环回第一个。
    fireEvent.keyDown(cancel, { key: "Tab" });
    expect(
      screen.getByRole("button", {
        name: "Extract to a temporary folder and run",
      }),
    ).toHaveFocus();
  });
});
