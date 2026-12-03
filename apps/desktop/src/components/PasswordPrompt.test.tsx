import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { PasswordPrompt } from "./PasswordPrompt";

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

it("renders a masked field and submits the typed password", () => {
  const onSubmit = vi.fn();
  render(<PasswordPrompt onSubmit={onSubmit} />);

  const input = screen.getByLabelText("Password");
  expect(input).toHaveAttribute("type", "password");
  const submit = screen.getByRole("button", { name: "Retry" });
  expect(submit).toBeDisabled();

  fireEvent.change(input, { target: { value: "hunter2" } });
  expect(submit).toBeEnabled();
  fireEvent.click(submit);

  expect(onSubmit).toHaveBeenCalledWith("hunter2");
  // 提交后立即清空输入，密码不留在组件状态里。
  expect(input).toHaveValue("");
});

it("offers a cancel button only when an onCancel handler is given", () => {
  const { rerender } = render(<PasswordPrompt onSubmit={vi.fn()} />);

  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();

  rerender(<PasswordPrompt onSubmit={vi.fn()} onCancel={vi.fn()} />);
  expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
});
