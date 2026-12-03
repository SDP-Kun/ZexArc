import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import i18n from "../i18n";
import type { AskRequest } from "../lib/doubleClickRunner";
import { DoubleClickDialog } from "./DoubleClickDialog";

const REQUEST: AskRequest = {
  archivePath: "C:\\archives\\bundle.tar.gz",
  dest: "C:\\archives",
  conflict: "overwrite",
  encoding: "auto",
  openFolderAfter: true,
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

it("shows the archive and destination then confirms the current options", () => {
  const onConfirm = vi.fn();
  render(
    <DoubleClickDialog
      request={REQUEST}
      onConfirm={onConfirm}
      onCancel={vi.fn()}
    />,
  );

  const dialog = screen.getByRole("dialog");
  expect(
    within(dialog).getByRole("heading", { name: "Extract this archive?" }),
  ).toBeInTheDocument();
  expect(within(dialog).getByText("bundle.tar.gz")).toBeInTheDocument();
  expect(within(dialog).getByText("C:\\archives")).toBeInTheDocument();

  fireEvent.click(within(dialog).getByRole("button", { name: "Extract" }));

  expect(onConfirm).toHaveBeenCalledWith("overwrite", "auto", true);
});

it("sends the conflict policy and encoding the user picked", () => {
  const onConfirm = vi.fn();
  render(
    <DoubleClickDialog
      request={REQUEST}
      onConfirm={onConfirm}
      onCancel={vi.fn()}
    />,
  );

  const dialog = screen.getByRole("dialog");
  fireEvent.click(within(dialog).getByRole("radio", { name: "Skip" }));
  fireEvent.click(within(dialog).getByRole("radio", { name: "GBK" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Extract" }));

  expect(onConfirm).toHaveBeenCalledWith("skip", "gbk", true);
});

it("lets the user turn off opening the folder afterwards", () => {
  const onConfirm = vi.fn();
  render(
    <DoubleClickDialog
      request={REQUEST}
      onConfirm={onConfirm}
      onCancel={vi.fn()}
    />,
  );

  const dialog = screen.getByRole("dialog");
  fireEvent.click(
    within(dialog).getByRole("switch", { name: "Open the folder after extracting" }),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Extract" }));

  expect(onConfirm).toHaveBeenCalledWith("overwrite", "auto", false);
});

it("cancels without extracting", () => {
  const onConfirm = vi.fn();
  const onCancel = vi.fn();
  render(
    <DoubleClickDialog
      request={REQUEST}
      onConfirm={onConfirm}
      onCancel={onCancel}
    />,
  );

  fireEvent.click(
    within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }),
  );

  expect(onCancel).toHaveBeenCalledTimes(1);
  expect(onConfirm).not.toHaveBeenCalled();
});

it("disables every control while the extraction is starting", () => {
  render(
    <DoubleClickDialog request={REQUEST} busy onConfirm={vi.fn()} onCancel={vi.fn()} />,
  );

  const dialog = screen.getByRole("dialog");
  for (const button of within(dialog).getAllByRole("button")) {
    expect(button).toBeDisabled();
  }
});
