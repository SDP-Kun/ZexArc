import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Entry } from "./lib/types";

const mocks = vi.hoisted(() => ({
  openEntry: vi.fn(),
  openEntryIn: vi.fn(),
  openPath: vi.fn(),
  pickDirectory: vi.fn(),
  pickArchive: vi.fn(),
  listEntries: vi.fn(),
  extractArchive: vi.fn(),
  cancelExtract: vi.fn(),
  onExtractProgress: vi.fn(),
  onDragDrop: vi.fn(),
  openFolder: vi.fn(),
  takeStartupPath: vi.fn(),
  onOpenRequest: vi.fn(),
}));

vi.mock("./lib/commands", () => ({
  ...mocks,
  firstSupportedArchivePath: () => null,
  toArchiveErrorDto: (error: unknown) => {
    if (
      typeof error === "object" &&
      error !== null &&
      "kind" in error &&
      typeof error.kind === "string"
    ) {
      return {
        kind: error.kind,
        entry: "entry" in error && typeof error.entry === "string" ? error.entry : null,
      };
    }
    return { kind: "Io", entry: null };
  },
}));

import App from "./App";
import i18n from "./i18n";
import { createDefaultDoubleClick } from "./lib/doubleClick";
import { useArchiveStore } from "./store/useArchiveStore";
import { useSettingsStore } from "./store/useSettingsStore";
import { ThemeProvider } from "./theme/ThemeProvider";

const ARCHIVE = "C:\\archives\\sample.zip";

const originalClientHeight = Object.getOwnPropertyDescriptor(
  Element.prototype,
  "clientHeight",
);

const TEXT_FILE: Entry = {
  path: "readme.txt",
  size: 10,
  compressed: 5,
  mtime: null,
  mtime_kind: "unix",
  is_dir: false,
  encrypted: false,
};

const EXECUTABLE: Entry = {
  path: "setup.BAT",
  size: 20,
  compressed: 10,
  mtime: null,
  mtime_kind: "unix",
  is_dir: false,
  encrypted: false,
};

beforeEach(async () => {
  vi.clearAllMocks();
  Object.defineProperty(Element.prototype, "clientHeight", {
    configurable: true,
    get: () => 640,
  });
  mocks.onDragDrop.mockResolvedValue(() => undefined);
  mocks.takeStartupPath.mockResolvedValue(null);
  mocks.onOpenRequest.mockResolvedValue(() => undefined);
  mocks.listEntries.mockResolvedValue({
    path: ARCHIVE,
    format: "zip",
    encoding: "utf-8",
    entries: [TEXT_FILE, EXECUTABLE],
  });
  mocks.extractArchive.mockResolvedValue({
    written: 1,
    skipped: 0,
    bytes: 10,
    renamed: [],
  });
  mocks.pickDirectory.mockResolvedValue("D:\\output");
  mocks.openEntry.mockResolvedValue(undefined);
  mocks.openPath.mockResolvedValue(undefined);
  mocks.openEntryIn.mockResolvedValue("D:\\output\\tools\\setup.BAT");
  mocks.openFolder.mockResolvedValue(undefined);
  useSettingsStore.setState({ doubleClick: createDefaultDoubleClick() });
  await i18n.changeLanguage("en");
  useArchiveStore.setState({
    entries: [TEXT_FILE, EXECUTABLE],
    status: "ready",
    error: null,
    archivePath: ARCHIVE,
    failedOpenPath: null,
    format: "zip",
    progress: null,
    task: null,
    viewMode: "tree",
    currentDir: "",
  });
});

afterEach(() => {
  cleanup();
  if (originalClientHeight !== undefined) {
    Object.defineProperty(
      Element.prototype,
      "clientHeight",
      originalClientHeight,
    );
  }
});

describe("settings navigation", () => {
  it("opens the settings page from the gear and returns to the archive", async () => {
    render(<ThemeProvider><App /></ThemeProvider>);

    expect(
      screen.getByTitle("C:\\archives\\sample.zip"),
    ).toHaveTextContent("sample.zip");

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));

    expect(
      screen.getByRole("heading", { name: "Settings" }),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Back" }));

    expect(screen.getByRole("button", { name: "Open" })).toBeInTheDocument();
    expect(
      screen.getByTitle("C:\\archives\\sample.zip"),
    ).toHaveTextContent("sample.zip");
  });
});

describe("open entry", () => {
  it("opens a plain file on double click without confirmation", async () => {
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("readme.txt"));

    await waitFor(() => {
      expect(mocks.openEntry).toHaveBeenCalledWith(
        ARCHIVE,
        "readme.txt",
        false,
      );
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows a toast when a plain file cannot be opened", async () => {
    mocks.openEntry.mockRejectedValueOnce({ kind: "Corrupt", entry: null });
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("readme.txt"));

    const toast = await screen.findByRole("alert");
    expect(toast).toHaveTextContent("The archive is corrupted");

    fireEvent.click(within(toast).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("drops the confirmation when another archive replaces the current one", async () => {
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    expect(screen.getByRole("dialog")).toBeInTheDocument();

    act(() => {
      useArchiveStore.setState({ archivePath: "C:\\archives\\other.zip" });
    });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(mocks.openEntry).not.toHaveBeenCalled();
  });

  it("asks before running an executable and cancels without commands", async () => {
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.contextMenu(await screen.findByText("setup.BAT"), {
      clientX: 20,
      clientY: 20,
    });
    fireEvent.click(screen.getByRole("menuitem", { name: "Open" }));

    const dialog = screen.getByRole("dialog");
    expect(dialog).toBeInTheDocument();
    expect(within(dialog).getByText("sample.zip")).toBeInTheDocument();
    expect(within(dialog).getByText("setup.BAT")).toBeInTheDocument();
    expect(mocks.openEntry).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(mocks.openEntry).not.toHaveBeenCalled();
    expect(mocks.openEntryIn).not.toHaveBeenCalled();
    expect(mocks.openPath).not.toHaveBeenCalled();
  });

  it("extracts to the temporary folder and runs after confirmation", async () => {
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    fireEvent.click(
      screen.getByRole("button", {
        name: "Extract to a temporary folder and run",
      }),
    );

    await waitFor(() => {
      expect(mocks.openEntry).toHaveBeenCalledWith(
        ARCHIVE,
        "setup.BAT",
        true,
      );
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  it("ignores repeat submissions while the command is in flight", async () => {
    let resolveOpen: () => void = () => undefined;
    const pending = new Promise<void>((resolve) => {
      resolveOpen = resolve;
    });
    mocks.openEntry.mockReturnValueOnce(pending);
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    const runButton = screen.getByRole("button", {
      name: "Extract to a temporary folder and run",
    });

    fireEvent.click(runButton);
    fireEvent.click(runButton);

    expect(mocks.openEntry).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();

    resolveOpen();
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  it("cannot cancel a command that has already been sent", async () => {
    let resolveOpen: () => void = () => undefined;
    const pending = new Promise<void>((resolve) => {
      resolveOpen = resolve;
    });
    mocks.openEntry.mockReturnValueOnce(pending);
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    fireEvent.click(
      screen.getByRole("button", {
        name: "Extract to a temporary folder and run",
      }),
    );

    const cancel = await screen.findByRole("button", { name: "Cancel" });
    await waitFor(() => expect(cancel).toBeDisabled());
    fireEvent.click(cancel);

    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(mocks.openEntry).toHaveBeenCalledTimes(1);

    resolveOpen();
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  it("extracts to the chosen folder, then opens the extracted path", async () => {
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    fireEvent.click(
      screen.getByRole("button", { name: "Extract to a folder and run" }),
    );

    await waitFor(() => {
      expect(mocks.pickDirectory).toHaveBeenCalled();
      expect(mocks.openEntryIn).toHaveBeenCalledWith(
        ARCHIVE,
        "setup.BAT",
        "D:\\output",
      );
      expect(mocks.openPath).toHaveBeenCalledWith(
        "D:\\output\\tools\\setup.BAT",
      );
    });
  });

  it("keeps the dialog open and reports the error when opening fails", async () => {
    mocks.openEntry.mockRejectedValueOnce({ kind: "Io", entry: null });
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    fireEvent.click(
      screen.getByRole("button", {
        name: "Extract to a temporary folder and run",
      }),
    );

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(
        "File read or write failed",
      );
    });
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("ignores repeat double clicks on a plain file while the command is in flight", async () => {
    let resolveOpen: () => void = () => undefined;
    const pending = new Promise<void>((resolve) => {
      resolveOpen = resolve;
    });
    mocks.openEntry.mockReturnValueOnce(pending);
    render(<ThemeProvider><App /></ThemeProvider>);

    const file = await screen.findByText("readme.txt");
    fireEvent.doubleClick(file);
    fireEvent.doubleClick(file);

    // 在途守卫：重复点击不再发出第二个命令。
    expect(mocks.openEntry).toHaveBeenCalledTimes(1);

    resolveOpen();
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(mocks.openEntry).toHaveBeenCalledTimes(1);
  });
});

describe("password prompt when opening", () => {
  it("prompts for a password and lists entries after the correct one", async () => {
    mocks.pickArchive.mockResolvedValue(ARCHIVE);
    mocks.listEntries
      .mockRejectedValueOnce({ kind: "PasswordRequired", entry: null })
      .mockResolvedValueOnce({
        path: ARCHIVE,
        format: "7z",
        encoding: "utf-8",
        entries: [TEXT_FILE],
      });

    render(<ThemeProvider><App /></ThemeProvider>);
    fireEvent.click(screen.getByRole("button", { name: "Open" }));

    const dialog = await screen.findByRole("dialog", {}, { timeout: 5000 });
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "hunter2" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    await waitFor(
      () => {
        expect(mocks.listEntries).toHaveBeenCalledWith(ARCHIVE, "hunter2");
      },
      { timeout: 5000 },
    );
    expect(
      await screen.findByText("readme.txt", {}, { timeout: 5000 }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the prompt open with a wrong-password hint and allows another try", async () => {
    mocks.pickArchive.mockResolvedValue(ARCHIVE);
    mocks.listEntries.mockRejectedValue({ kind: "WrongPassword", entry: null });

    render(<ThemeProvider><App /></ThemeProvider>);
    fireEvent.click(screen.getByRole("button", { name: "Open" }));

    const dialog = await screen.findByRole("dialog", {}, { timeout: 5000 });
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "wrong" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    expect(
      await within(dialog).findByRole("alert", {}, { timeout: 5000 }),
    ).toHaveTextContent("Wrong password");
    await waitFor(
      () => {
        expect(mocks.listEntries).toHaveBeenCalledWith(ARCHIVE, "wrong");
      },
      { timeout: 5000 },
    );
    // 可以继续重试，输入框已清空等待新密码。
    expect(within(dialog).getByLabelText("Password")).toHaveValue("");

    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "right" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));
    await waitFor(
      () => {
        expect(mocks.listEntries).toHaveBeenCalledWith(ARCHIVE, "right");
      },
      { timeout: 5000 },
    );
  });

  it("closes the prompt on cancel without retrying", async () => {
    mocks.pickArchive.mockResolvedValue(ARCHIVE);
    mocks.listEntries.mockRejectedValueOnce({
      kind: "PasswordRequired",
      entry: null,
    });

    render(<ThemeProvider><App /></ThemeProvider>);
    fireEvent.click(screen.getByRole("button", { name: "Open" }));

    const dialog = await screen.findByRole("dialog", {}, { timeout: 5000 });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(mocks.listEntries).toHaveBeenCalledTimes(1);
  });

  it("does not offer a password prompt when the archive is corrupt", async () => {
    mocks.pickArchive.mockResolvedValue(ARCHIVE);
    mocks.listEntries.mockRejectedValueOnce({ kind: "Corrupt", entry: null });

    render(<ThemeProvider><App /></ThemeProvider>);
    fireEvent.click(screen.getByRole("button", { name: "Open" }));

    expect(
      await screen.findByText("The archive is corrupted", {}, { timeout: 5000 }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.queryByLabelText("Password")).toBeNull();
  });
});

describe("password prompt for encrypted entries", () => {
  it("prompts for a password on double click and opens with the right one", async () => {
    mocks.openEntry
      .mockRejectedValueOnce({ kind: "PasswordRequired", entry: null })
      .mockResolvedValueOnce(undefined);
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("readme.txt"));

    const dialog = await screen.findByRole("dialog", {}, { timeout: 5000 });
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "hunter2" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    await waitFor(
      () => {
        expect(mocks.openEntry).toHaveBeenCalledWith(
          ARCHIVE,
          "readme.txt",
          false,
          "hunter2",
        );
      },
      { timeout: 5000 },
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("keeps the entry prompt open with a wrong-password hint and allows retry", async () => {
    mocks.openEntry.mockRejectedValue({ kind: "WrongPassword", entry: null });
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("readme.txt"));

    const dialog = await screen.findByRole("dialog", {}, { timeout: 5000 });
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "wrong" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    expect(
      await within(dialog).findByRole("alert", {}, { timeout: 5000 }),
    ).toHaveTextContent("Wrong password");
    await waitFor(
      () => {
        expect(mocks.openEntry).toHaveBeenCalledWith(
          ARCHIVE,
          "readme.txt",
          false,
          "wrong",
        );
      },
      { timeout: 5000 },
    );

    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "right" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));
    await waitFor(
      () => {
        expect(mocks.openEntry).toHaveBeenCalledWith(
          ARCHIVE,
          "readme.txt",
          false,
          "right",
        );
      },
      { timeout: 5000 },
    );
  });

  it("prompts for a password when running an encrypted executable entry", async () => {
    mocks.openEntry
      .mockRejectedValueOnce({ kind: "PasswordRequired", entry: null })
      .mockResolvedValueOnce(undefined);
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("setup.BAT"));
    fireEvent.click(
      screen.getByRole("button", {
        name: "Extract to a temporary folder and run",
      }),
    );

    // 密码对话框替换可执行确认框，不叠成两层模态。
    await waitFor(
      () => {
        expect(
          screen.getByRole("heading", { name: "Enter password" }),
        ).toBeInTheDocument();
      },
      { timeout: 5000 },
    );
    const dialog = screen.getByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "hunter2" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    await waitFor(
      () => {
        expect(mocks.openEntry).toHaveBeenCalledWith(
          ARCHIVE,
          "setup.BAT",
          true,
          "hunter2",
        );
      },
      { timeout: 5000 },
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("disables the entry password form while the retry command is in flight", async () => {
    let resolveOpen: () => void = () => undefined;
    const pending = new Promise<void>((resolve) => {
      resolveOpen = resolve;
    });
    mocks.openEntry
      .mockRejectedValueOnce({ kind: "PasswordRequired", entry: null })
      .mockReturnValueOnce(pending);
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("readme.txt"));
    const dialog = await screen.findByRole("dialog", {}, { timeout: 5000 });
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "hunter2" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    // 命令在途：输入与提交被禁用，重复提交不再发命令。
    await waitFor(
      () => {
        expect(within(dialog).getByLabelText("Password")).toBeDisabled();
      },
      { timeout: 5000 },
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));
    expect(mocks.openEntry).toHaveBeenCalledTimes(2);

    resolveOpen();
    await waitFor(
      () => {
        expect(screen.queryByRole("dialog")).toBeNull();
      },
      { timeout: 5000 },
    );
  });
});

describe("double-click handler", () => {
  it("still opens the startup archive when StrictMode remounts the effect", async () => {
    // `takeStartupPath` 取走即清空：若两轮 effect 各取一次，第二次只会拿到
    // null。用调用计数模拟真实后端，并顺带锁住「只取一次」。
    let calls = 0;
    mocks.takeStartupPath.mockImplementation(() => {
      calls += 1;
      return Promise.resolve(calls === 1 ? ARCHIVE : null);
    });

    render(
      <StrictMode>
        <ThemeProvider>
          <App />
        </ThemeProvider>
      </StrictMode>,
    );

    await waitFor(() => {
      expect(mocks.listEntries).toHaveBeenCalledWith(ARCHIVE, undefined);
    });
    expect(mocks.takeStartupPath).toHaveBeenCalledTimes(1);
  });

  it("runs the configured action for the archive passed at startup", async () => {
    mocks.takeStartupPath.mockResolvedValue(ARCHIVE);

    render(<ThemeProvider><App /></ThemeProvider>);

    await waitFor(() => {
      expect(mocks.listEntries).toHaveBeenCalledWith(ARCHIVE, undefined);
    });
  });

  it("runs the configured action when a second launch forwards an archive", async () => {
    let forward: ((path: string) => void) | undefined;
    mocks.onOpenRequest.mockImplementation((handler: (path: string) => void) => {
      forward = handler;
      return Promise.resolve(() => undefined);
    });
    const second = "C:\\archives\\second.7z";

    render(<ThemeProvider><App /></ThemeProvider>);

    await waitFor(() => expect(forward).toBeDefined());
    act(() => forward?.(second));

    await waitFor(() => {
      expect(mocks.listEntries).toHaveBeenCalledWith(second, undefined);
    });
  });

  it("asks first and extracts only after confirmation", async () => {
    mocks.takeStartupPath.mockResolvedValue(ARCHIVE);
    const base = createDefaultDoubleClick();
    useSettingsStore.setState({
      doubleClick: {
        ...base,
        defaultAction: "ask",
        params: { ...base.params, conflict: "skip", openFolderAfter: true },
      },
    });

    render(<ThemeProvider><App /></ThemeProvider>);

    const dialog = await screen.findByRole("dialog");
    expect(
      within(dialog).getByRole("heading", { name: "Extract this archive?" }),
    ).toBeInTheDocument();
    expect(mocks.extractArchive).not.toHaveBeenCalled();

    fireEvent.click(within(dialog).getByRole("button", { name: "Extract" }));

    await waitFor(() => {
      expect(mocks.extractArchive).toHaveBeenCalledWith(
        ARCHIVE,
        expect.objectContaining({ dest: "C:\\archives", conflict: "skip" }),
      );
    });
    await waitFor(() => {
      expect(mocks.openFolder).toHaveBeenCalledWith("C:\\archives");
    });
  });

  it("drops the ask dialog when another archive replaces the current one", async () => {
    mocks.takeStartupPath.mockResolvedValue(ARCHIVE);
    useSettingsStore.setState({
      doubleClick: { ...createDefaultDoubleClick(), defaultAction: "ask" },
    });

    render(<ThemeProvider><App /></ThemeProvider>);

    expect(await screen.findByRole("dialog")).toBeInTheDocument();

    act(() => {
      useArchiveStore.setState({ archivePath: "C:\\archives\\other.zip" });
    });

    // 与可执行确认框、错误 toast 一致：换包后旧归档的待确认动作立即失效。
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(mocks.extractArchive).not.toHaveBeenCalled();
  });

  it("does nothing when the configured action is none", async () => {
    mocks.takeStartupPath.mockResolvedValue(ARCHIVE);
    useSettingsStore.setState({
      doubleClick: { ...createDefaultDoubleClick(), defaultAction: "none" },
    });

    render(<ThemeProvider><App /></ThemeProvider>);

    await waitFor(() => expect(mocks.takeStartupPath).toHaveBeenCalled());
    await act(async () => undefined);

    expect(mocks.listEntries).not.toHaveBeenCalled();
    expect(mocks.extractArchive).not.toHaveBeenCalled();
  });
});

describe("filename encoding override", () => {
  afterEach(() => {
    useArchiveStore.setState({ encoding: null, encodingHint: "auto" });
  });

  it("opens entries with the active encoding override", async () => {
    act(() => {
      useArchiveStore.setState({ encoding: "gbk", encodingHint: "gbk" });
    });
    render(<ThemeProvider><App /></ThemeProvider>);

    fireEvent.doubleClick(await screen.findByText("readme.txt"));

    await waitFor(() => {
      expect(mocks.openEntry).toHaveBeenCalledWith(
        ARCHIVE,
        "readme.txt",
        false,
        undefined,
        "gbk",
      );
    });
  });

  it("keeps the override on the archive password retry", async () => {
    mocks.listEntries.mockResolvedValueOnce({
      path: ARCHIVE,
      format: "zip",
      encoding: "gbk",
      entries: [TEXT_FILE],
    });
    act(() => {
      useArchiveStore.setState({
        encoding: null,
        encodingHint: "gbk",
        status: "error",
        error: { kind: "PasswordRequired", entry: null },
        failedOpenPath: ARCHIVE,
      });
    });
    render(<ThemeProvider><App /></ThemeProvider>);

    const dialog = screen.getByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("Password"), {
      target: { value: "hunter2" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open" }));

    await waitFor(() => {
      expect(mocks.listEntries).toHaveBeenCalledWith(
        ARCHIVE,
        "hunter2",
        "gbk",
      );
    });
  });
});
