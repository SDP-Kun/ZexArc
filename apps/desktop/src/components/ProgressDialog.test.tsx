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
