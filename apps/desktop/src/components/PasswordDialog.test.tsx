import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { PasswordDialog } from "./PasswordDialog";

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

it("asks for the archive password in a dialog and submits it", () => {
  const onSubmit = vi.fn();
  render(
    <PasswordDialog
      archiveName="secret.7z"
      error="PasswordRequired"
      onSubmit={onSubmit}
      onCancel={vi.fn()}
    />,
  );

  const dialog = screen.getByRole("dialog");
  expect(
    within(dialog).getByRole("heading", { name: "Enter password" }),
  ).toBeInTheDocument();
  expect(within(dialog).getByText("secret.7z")).toBeInTheDocument();
  expect(
    within(dialog).getByText(
      "This archive is encrypted. Enter its password to continue.",
    ),
  ).toBeInTheDocument();

  fireEvent.change(within(dialog).getByLabelText("Password"), {
    target: { value: "hunter2" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

  expect(onSubmit).toHaveBeenCalledWith("hunter2");
});

it("shows the wrong-password hint for a failed attempt", () => {
  render(
    <PasswordDialog error="WrongPassword" onSubmit={vi.fn()} onCancel={vi.fn()} />,
  );

  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByRole("alert")).toHaveTextContent("Wrong password");
  expect(within(dialog).getByLabelText("Password")).toBeInTheDocument();
});

it("traps Tab focus inside the dialog", () => {
  render(<PasswordDialog onSubmit={vi.fn()} onCancel={vi.fn()} />);

  const dialog = screen.getByRole("dialog");
  const input = within(dialog).getByLabelText("Password");
  const cancel = within(dialog).getByRole("button", { name: "Cancel" });
  expect(input).toHaveFocus();

  // Shift+Tab 从第一个元素循环到最后一个。
  fireEvent.keyDown(input, { key: "Tab", shiftKey: true });
  expect(cancel).toHaveFocus();

  // Tab 从最后一个元素循环回第一个。
  fireEvent.keyDown(cancel, { key: "Tab" });
  expect(input).toHaveFocus();
});
