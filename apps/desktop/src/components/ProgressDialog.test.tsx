import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { extractArchive } from "../lib/commands";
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
  // 清空调用记录，避免上个测试的陈旧调用让 toHaveBeenCalledWith 假阳性。
  vi.clearAllMocks();
  await i18n.changeLanguage("en");
  useArchiveStore.setState({
    entries: [],
    status: "idle",
    error: null,
    archivePath: null,
    failedOpenPath: null,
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
    task: {
      dest: "D:\\out",
      entries: null,
      overrides: {},
      status: "running",
      error: null,
    },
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
    task: {
      dest: "D:\\out",
      entries: null,
      overrides: {},
      status: "running",
      error: null,
    },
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
    task: {
      dest: "D:\\out",
      entries: null,
      overrides: {},
      status: "running",
      error: null,
    },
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
      task: {
        dest: "D:\\out",
        entries: null,
        overrides: {},
        status: "done",
        error: null,
      },
    });
  });
  expect(screen.getByRole("dialog")).toBeInTheDocument();

  act(() => {
    vi.advanceTimersByTime(3000);
  });

  expect(screen.queryByRole("dialog")).toBeNull();
});

const SECRET_ARCHIVE = "C:\\archives\\secret.zip";

function failedTask(kind: string): void {
  useArchiveStore.setState({
    status: "ready",
    archivePath: SECRET_ARCHIVE,
    progress: null,
    task: {
      dest: "D:\\out",
      entries: null,
      overrides: {},
      status: "error",
      error: { kind, entry: null },
    },
  });
}

it("asks for the password inline in the progress dialog and retries with it", async () => {
  failedTask("PasswordRequired");
  vi.mocked(extractArchive).mockResolvedValue({
    written: 1,
    skipped: 0,
    bytes: 5,
    renamed: [],
  });

  render(<ProgressDialog />);

  // spec §5.5：密码输入内联在同一任务窗口里，不另开对话框。
  expect(screen.getAllByRole("dialog")).toHaveLength(1);
  const dialog = screen.getByRole("dialog");
  const input = within(dialog).getByLabelText("Password");
  fireEvent.change(input, { target: { value: "hunter2" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));

  await waitFor(
    () => {
      expect(extractArchive).toHaveBeenCalledWith(
        SECRET_ARCHIVE,
        expect.objectContaining({ password: "hunter2" }),
      );
    },
    { timeout: 5000 },
  );
  // 提交后任务重新运行，密码框随错误状态一起消失。
  expect(within(dialog).queryByLabelText("Password")).toBeNull();
});

it("shows the wrong-password hint and accepts a new password on retry", async () => {
  failedTask("WrongPassword");
  vi.mocked(extractArchive).mockResolvedValue({
    written: 1,
    skipped: 0,
    bytes: 5,
    renamed: [],
  });

  render(<ProgressDialog />);

  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByRole("alert")).toHaveTextContent("Wrong password");

  const input = within(dialog).getByLabelText("Password");
  fireEvent.change(input, { target: { value: "hunter2" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));

  await waitFor(
    () => {
      expect(extractArchive).toHaveBeenCalledWith(
        SECRET_ARCHIVE,
        expect.objectContaining({ password: "hunter2" }),
      );
    },
    { timeout: 5000 },
  );
});

it("shows the corruption message with no password field for Corrupt", async () => {
  failedTask("Corrupt");
  vi.mocked(extractArchive).mockResolvedValue({
    written: 0,
    skipped: 0,
    bytes: 0,
    renamed: [],
  });

  render(<ProgressDialog />);

  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByRole("alert")).toHaveTextContent(
    "The archive is corrupted",
  );
  // 损坏的真正修复是重新下载，提示必须指出来，而不是再要一次密码。
  expect(
    within(dialog).getByText("The file may be damaged. Try downloading it again."),
  ).toBeInTheDocument();
  expect(within(dialog).queryByLabelText("Password")).toBeNull();

  // Corrupt 不做密码重试：普通重试保留（spec §5.5）；本任务从未输入过
  // 密码，因此重试请求不携带密码键。
  fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(extractArchive).toHaveBeenCalled(), {
    timeout: 5000,
  });
  expect(extractArchive).toHaveBeenCalledWith(
    SECRET_ARCHIVE,
    expect.not.objectContaining({ password: expect.anything() }),
  );
});

it("does not re-prompt for a password after the task switched to Corrupt", async () => {
  failedTask("PasswordRequired");
  vi.mocked(extractArchive)
    .mockRejectedValueOnce({ kind: "Corrupt", entry: "bad.bin" })
    .mockResolvedValueOnce({ written: 1, skipped: 0, bytes: 5, renamed: [] });

  render(<ProgressDialog />);
  const dialog = screen.getByRole("dialog");

  fireEvent.change(within(dialog).getByLabelText("Password"), {
    target: { value: "hunter2" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));

  // 带密码重试后转为 Corrupt。
  await waitFor(() => expect(extractArchive).toHaveBeenCalledTimes(1), {
    timeout: 5000,
  });
  expect(extractArchive).toHaveBeenNthCalledWith(
    1,
    SECRET_ARCHIVE,
    expect.objectContaining({ password: "hunter2" }),
  );
  await waitFor(
    () => {
      expect(within(dialog).getByRole("alert")).toHaveTextContent(
        "The archive is corrupted",
      );
    },
    { timeout: 5000 },
  );
  // Corrupt 阶段：无密码框、不再询问密码。
  expect(within(dialog).queryByLabelText("Password")).toBeNull();

  // 普通重试不退化为 PasswordRequired：沿用任务密码重放并直接成功。
  fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));
  await waitFor(
    () => expect(useArchiveStore.getState().task?.status).toBe("done"),
    { timeout: 5000 },
  );
  expect(extractArchive).toHaveBeenCalledTimes(2);
  expect(extractArchive).toHaveBeenNthCalledWith(
    2,
    SECRET_ARCHIVE,
    expect.objectContaining({ password: "hunter2" }),
  );
  expect(within(dialog).queryByLabelText("Password")).toBeNull();
});

it("traps Tab focus inside the dialog", () => {
  failedTask("WrongPassword");
  render(<ProgressDialog />);

  // spec §5.5 的内联密码字段在这个对话框里，Tab 不能逃到背景 UI。
  const dialog = screen.getByRole("dialog");
  const input = within(dialog).getByLabelText("Password");
  const close = within(dialog).getByRole("button", { name: "Close" });
  expect(input).toHaveFocus();

  // Shift+Tab 从第一个元素循环到最后一个。
  fireEvent.keyDown(input, { key: "Tab", shiftKey: true });
  expect(close).toHaveFocus();

  // Tab 从最后一个元素循环回第一个。
  fireEvent.keyDown(close, { key: "Tab" });
  expect(input).toHaveFocus();
});

it("hints that the file may be damaged on a wrong-password failure", () => {
  failedTask("WrongPassword");
  render(<ProgressDialog />);

  const dialog = screen.getByRole("dialog");
  // 无口令验证信号的格式把「密码正确 + 密文损坏」也报成密码错误，
  // 提示必须给出出口，避免用户困在密码重试循环里。
  expect(
    within(dialog).getByText(
      "If you are sure the password is right, the file may be damaged.",
    ),
  ).toBeInTheDocument();
});
