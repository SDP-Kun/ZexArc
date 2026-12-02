import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { useArchiveStore } from "../store/useArchiveStore";
import { ProgressDialog } from "./ProgressDialog";

vi.mock("../lib/commands", () => ({
  cancelExtract: vi.fn().mockResolvedValue(undefined),
  extractArchive: vi.fn(),
  listEntries: vi.fn(),
  onExtractProgress: vi.fn(),
  openFolder: vi.fn().mockResolvedValue(undefined),
  toArchiveErrorDto: vi.fn((error: unknown) => error),
}));

beforeEach(async () => {
  await i18n.changeLanguage("en");
  useArchiveStore.setState({
    entries: [],
    status: "idle",
    error: null,
    archivePath: null,
    format: null,
    progress: null,
    task: null,
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("renders an indeterminate bar when the total size is unknown", () => {
  useArchiveStore.setState({
    status: "extracting",
    archivePath: "C:\\archives\\sample.txt.gz",
    // 没有任何条目声明已知大小：total 为 0。
    progress: { done: 512, total: 0 },
    task: { dest: "D:\\out", entries: null, status: "running", error: null },
  });

  render(<ProgressDialog />);

  const bar = screen.getByRole("progressbar");
  expect(bar).toHaveClass("zx-progress--indeterminate");
  expect(bar).not.toHaveAttribute("aria-valuenow");
  // 不确定态不显示百分比数字。
  expect(screen.queryByText(/%/)).toBeNull();
});

it("keeps the percentage bar when the total size is known", () => {
  useArchiveStore.setState({
    status: "extracting",
    archivePath: "C:\\archives\\sample.zip",
    progress: { done: 5, total: 10 },
    task: { dest: "D:\\out", entries: null, status: "running", error: null },
  });

  render(<ProgressDialog />);

  const bar = screen.getByRole("progressbar");
  expect(bar).not.toHaveClass("zx-progress--indeterminate");
  expect(bar).toHaveAttribute("aria-valuenow", "50");
  expect(screen.getByText("50%")).toBeInTheDocument();
});

it("auto-closes a later success after cancelling while hovered", () => {
  vi.useFakeTimers();

  useArchiveStore.setState({
    status: "extracting",
    archivePath: "C:\\archives\\sample.zip",
    progress: { done: 1, total: 10 },
    task: { dest: "D:\\out", entries: null, status: "running", error: null },
  });

  render(<ProgressDialog />);

  // 鼠标停在运行中的对话框上，然后点击取消；body 被移除时不会触发 mouseleave。
  fireEvent.mouseOver(screen.getByRole("dialog"));
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).toBeNull();

  // 下一次任务成功时鼠标已不在对话框内；自动关闭必须仍然生效。
  act(() => {
    useArchiveStore.setState({
      status: "ready",
      progress: { done: 10, total: 10 },
      task: { dest: "D:\\out", entries: null, status: "done", error: null },
    });
  });
  expect(screen.getByRole("dialog")).toBeInTheDocument();

  act(() => {
    vi.advanceTimersByTime(3000);
  });

  expect(screen.queryByRole("dialog")).toBeNull();
});
