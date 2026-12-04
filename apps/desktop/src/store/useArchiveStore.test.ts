import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createDefaultSettings } from "../lib/settings";
import type { Entry } from "../lib/types";
import { useSettingsStore } from "./useSettingsStore";

const { invokeMock, listenMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  listenMock: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({ listen: listenMock }));

import { useArchiveStore } from "./useArchiveStore";

const ENTRY: Entry = {
  path: "nested/中文.txt",
  size: 5,
  compressed: 3,
  mtime: 1_764_500_000,
  mtime_kind: "unix",
  is_dir: false,
  encrypted: false,
};

const LISTING = {
  path: "C:\\archives\\sample.zip",
  format: "zip",
  encoding: "utf-8",
  entries: [ENTRY],
};

interface ProgressPayload {
  done: number;
  total: number;
  current: string;
}

type ProgressHandler = (event: {
  event: string;
  id: number;
  payload: ProgressPayload;
}) => void;

function resetStore(): void {
  useArchiveStore.setState({
    entries: [],
    status: "idle",
    error: null,
    archivePath: null,
    format: null,
    progress: null,
    task: null,
    failedOpenPath: null,
    viewMode: "tree",
    currentDir: "",
  });
}

beforeEach(() => {
  invokeMock.mockReset();
  listenMock.mockReset();
  listenMock.mockResolvedValue(vi.fn());
  localStorage.clear();
  useSettingsStore.setState({
    ...createDefaultSettings(),
    openFolderAfterExtract: false,
  });
  resetStore();
});

afterEach(() => {
  vi.restoreAllMocks();
  resetStore();
});

describe("openArchive", () => {
  it("fills entries and format after a successful open", async () => {
    invokeMock.mockResolvedValueOnce(LISTING);

    await useArchiveStore.getState().openArchive(LISTING.path);

    expect(invokeMock).toHaveBeenCalledWith("list_entries", {
      path: LISTING.path,
    });

    const state = useArchiveStore.getState();
    expect(state.entries).toEqual([ENTRY]);
    expect(state.format).toBe("zip");
    expect(state.status).toBe("ready");
    expect(state.error).toBeNull();
  });

  it("keeps entries empty and reports Corrupt when the archive is broken", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    invokeMock.mockRejectedValueOnce({ kind: "Corrupt", entry: "bad.txt" });

    await useArchiveStore.getState().openArchive("C:\\archives\\broken.zip");

    const state = useArchiveStore.getState();
    expect(state.error?.kind).toBe("Corrupt");
    expect(state.entries).toEqual([]);
    expect(state.status).toBe("error");
    expect(consoleError).toHaveBeenCalled();
  });

  it("resets the current directory when a new archive is opened", async () => {
    useArchiveStore.setState({ currentDir: "nested" });
    invokeMock.mockResolvedValueOnce(LISTING);

    await useArchiveStore.getState().openArchive(LISTING.path);

    expect(useArchiveStore.getState().currentDir).toBe("");
    expect(useArchiveStore.getState().viewMode).toBe("tree");
  });
});

describe("view mode", () => {
  it("persists changes to the settings object", () => {
    useArchiveStore.getState().setViewMode("browser");

    expect(useArchiveStore.getState().viewMode).toBe("browser");
    expect(useSettingsStore.getState().defaultViewMode).toBe("browser");
    expect(
      JSON.parse(localStorage.getItem("zx.settings") ?? "{}"),
    ).toMatchObject({ defaultViewMode: "browser" });
    expect(localStorage.getItem("zx.viewMode")).toBeNull();
  });
});

describe("extractTo", () => {
  it("stores the latest progress event", async () => {
    let handler: ProgressHandler | undefined;
    listenMock.mockImplementation(
      async (_event: string, callback: ProgressHandler) => {
        handler = callback;
        return vi.fn();
      },
    );

    let resolveExtract: (value: { written: number; skipped: number; bytes: number; renamed: [] }) => void =
      () => undefined;
    const pending = new Promise<{
      written: number;
      skipped: number;
      bytes: number;
      renamed: [];
    }>((resolve) => {
      resolveExtract = resolve;
    });

    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return pending;
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    const extraction = useArchiveStore.getState().extractTo("D:\\output");

    await vi.waitFor(() => expect(handler).toBeDefined());
    handler?.({
      event: "extract://progress",
      id: 1,
      payload: { done: 5, total: 10, current: "nested/中文.txt" },
    });

    expect(useArchiveStore.getState().progress).toEqual({ done: 5, total: 10 });

    resolveExtract({ written: 1, skipped: 0, bytes: 5, renamed: [] });
    await extraction;
  });

  it("does not send an entries filter for a full extraction", async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");

    expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
      path: LISTING.path,
      request: expect.objectContaining({
        dest: "D:\\output",
        conflict: "overwrite",
        task_id: expect.any(Number),
      }),
    });
  });

  it("sends the configured conflict policy", async () => {
    useSettingsStore.getState().setConflict("skip");
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 0, skipped: 1, bytes: 0, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");

    expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
      path: LISTING.path,
      request: expect.objectContaining({
        dest: "D:\\output",
        conflict: "skip",
        task_id: expect.any(Number),
      }),
    });
  });

  it("opens the destination folder after success when enabled", async () => {
    useSettingsStore.getState().setOpenFolderAfterExtract(true);
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      if (command === "open_folder") {
        return Promise.resolve();
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");

    expect(invokeMock).toHaveBeenCalledWith("open_folder", {
      path: "D:\\output",
    });
  });
});

describe("extractSelected", () => {
  it("sends only the selected paths to the backend", async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore
      .getState()
      .extractSelected(["nested/中文.txt"], "D:\\output");

    expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
      path: LISTING.path,
      request: expect.objectContaining({
        dest: "D:\\output",
        conflict: "overwrite",
        entries: ["nested/中文.txt"],
        task_id: expect.any(Number),
      }),
    });
    expect(useArchiveStore.getState().status).toBe("ready");
  });

  it("ignores an empty selection", async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    invokeMock.mockClear();

    await useArchiveStore.getState().extractSelected([], "D:\\output");

    expect(invokeMock).not.toHaveBeenCalled();
    expect(useArchiveStore.getState().status).toBe("ready");
  });

  it("retries a failed selection with the same entries", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    let attempts = 0;

    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        attempts += 1;
        if (attempts === 1) {
          return Promise.reject({ kind: "Io", entry: "a.txt" });
        }
        return Promise.resolve({
          written: 1,
          skipped: 0,
          bytes: 5,
          renamed: [],
        });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractSelected(["a.txt"], "D:\\output");

    expect(useArchiveStore.getState().task).toMatchObject({
      dest: "D:\\output",
      entries: ["a.txt"],
      status: "error",
    });

    await useArchiveStore.getState().retryTask();

    const extractCalls = invokeMock.mock.calls.filter(
      ([command]) => command === "extract_archive",
    );
    expect(extractCalls).toHaveLength(2);
    expect(extractCalls[1]?.[1]).toEqual({
      path: LISTING.path,
      request: expect.objectContaining({
        dest: "D:\\output",
        conflict: "overwrite",
        entries: ["a.txt"],
        task_id: expect.any(Number),
      }),
    });
    expect(useArchiveStore.getState().task?.status).toBe("done");
    expect(consoleError).toHaveBeenCalled();
  });
});

describe("cancel", () => {
  async function cancelableExtraction(): Promise<{
    extraction: Promise<void>;
    cancelPromise: () => Promise<void>;
    rejectExtract: (reason: unknown) => void;
  }> {
    let rejectExtract: (reason: unknown) => void = () => undefined;
    const pending = new Promise((_resolve, reject) => {
      rejectExtract = reject;
    });

    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return pending;
      }
      if (command === "cancel_extract") {
        return Promise.resolve();
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);

    return {
      extraction: useArchiveStore.getState().extractTo("D:\\output"),
      cancelPromise: () => useArchiveStore.getState().cancel(),
      rejectExtract,
    };
  }

  it("waits for cleanup and refuses a new extraction while cancelling", async () => {
    const { extraction, cancelPromise, rejectExtract } =
      await cancelableExtraction();
    await vi.waitFor(() =>
      expect(useArchiveStore.getState().status).toBe("extracting"),
    );

    const cancellation = cancelPromise();
    await vi.waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("cancel_extract", {
        taskId: expect.any(Number),
      }),
    );

    expect(useArchiveStore.getState().status).toBe("cancelling");

    // 立即再点解压：返回旧的在途 promise，不发起第二个任务。
    const secondExtraction = useArchiveStore.getState().extractTo("D:\\other");
    const extractCalls = invokeMock.mock.calls.filter(
      ([command]) => command === "extract_archive",
    );
    expect(extractCalls).toHaveLength(1);

    // 旧命令真正结束后（含后端清理）cancel 才返回 ready。
    rejectExtract({ kind: "Cancelled", entry: null });
    await Promise.all([extraction, secondExtraction, cancellation]);

    const state = useArchiveStore.getState();
    expect(state.status).toBe("ready");
    expect(state.progress).toBeNull();
    expect(state.task).toBeNull();
    expect(state.error).toBeNull();
  });

  it("keeps cancelling until cleanup settles so close-anyway cannot race", async () => {
    const { extraction, cancelPromise, rejectExtract } =
      await cancelableExtraction();
    await vi.waitFor(() =>
      expect(useArchiveStore.getState().status).toBe("extracting"),
    );

    let cancelResolved = false;
    const cancellation = cancelPromise().then(() => {
      cancelResolved = true;
    });

    await vi.waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("cancel_extract", {
        taskId: expect.any(Number),
      }),
    );
    expect(useArchiveStore.getState().status).toBe("cancelling");
    expect(cancelResolved).toBe(false);

    rejectExtract({ kind: "Cancelled", entry: null });
    await Promise.all([extraction, cancellation]);

    expect(cancelResolved).toBe(true);
    expect(useArchiveStore.getState().status).toBe("ready");
  });
});

describe("passwords", () => {
  /** `extract_archive` 只有在收到期望密码时才成功的模拟后端。 */
  function mockExtractWithPassword(expected: string): void {
    invokeMock.mockImplementation((command: string, args: unknown) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        const request = (args as { request: { password?: string } }).request;
        return request.password === expected
          ? Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] })
          : Promise.reject({ kind: "PasswordRequired", entry: null });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });
  }

  it("passes the password to list_entries when opening an encrypted archive", async () => {
    invokeMock.mockResolvedValueOnce(LISTING);

    await useArchiveStore.getState().openArchive(LISTING.path, "hunter2");

    expect(invokeMock).toHaveBeenCalledWith("list_entries", {
      path: LISTING.path,
      password: "hunter2",
    });
  });

  it("keeps the failed path for a password retry and clears it on success", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    invokeMock.mockRejectedValueOnce({ kind: "PasswordRequired", entry: null });

    await useArchiveStore.getState().openArchive("C:\\archives\\secret.rar");

    expect(useArchiveStore.getState().failedOpenPath).toBe(
      "C:\\archives\\secret.rar",
    );
    expect(useArchiveStore.getState().error?.kind).toBe("PasswordRequired");

    invokeMock.mockResolvedValueOnce(LISTING);
    await useArchiveStore
      .getState()
      .openArchive("C:\\archives\\secret.rar", "hunter2");

    expect(useArchiveStore.getState().failedOpenPath).toBeNull();
    expect(useArchiveStore.getState().status).toBe("ready");
    expect(consoleError).toHaveBeenCalled();
  });

  it("retries a failed extraction with the supplied password", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    mockExtractWithPassword("hunter2");

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");
    expect(useArchiveStore.getState().task).toMatchObject({
      status: "error",
      error: { kind: "PasswordRequired", entry: null },
    });

    await useArchiveStore.getState().retryTask("hunter2");

    const extractCalls = invokeMock.mock.calls.filter(
      ([command]) => command === "extract_archive",
    );
    expect(extractCalls).toHaveLength(2);
    expect(extractCalls[1]?.[1]).toMatchObject({
      request: { password: "hunter2" },
    });
    expect(useArchiveStore.getState().task?.status).toBe("done");
    expect(consoleError).toHaveBeenCalled();
  });

  it("reuses the task password when retrying without a new one", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    let attempts = 0;
    invokeMock.mockImplementation((command: string, args: unknown) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        attempts += 1;
        const request = (args as { request: { password?: string } }).request;
        if (request.password !== "hunter2") {
          return Promise.reject({ kind: "PasswordRequired", entry: null });
        }
        if (attempts === 2) {
          // 第一次带密码的尝试遇到瞬时 I/O 失败。
          return Promise.reject({ kind: "Io", entry: null });
        }
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");
    await useArchiveStore.getState().retryTask("hunter2");
    await useArchiveStore.getState().retryTask();

    const extractCalls = invokeMock.mock.calls.filter(
      ([command]) => command === "extract_archive",
    );
    expect(extractCalls).toHaveLength(3);
    // 无参重试沿用任务内的密码，而不是退回无密码请求。
    expect(extractCalls[2]?.[1]).toMatchObject({
      request: { password: "hunter2" },
    });
    expect(useArchiveStore.getState().task?.status).toBe("done");
    expect(consoleError).toHaveBeenCalled();
  });

  it("keeps the password out of store state and localStorage", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    mockExtractWithPassword("hunter2");

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");
    await useArchiveStore.getState().retryTask("hunter2");
    expect(useArchiveStore.getState().task?.status).toBe("done");

    expect(JSON.stringify(useArchiveStore.getState())).not.toContain("hunter2");
    for (let index = 0; index < localStorage.length; index += 1) {
      const key = localStorage.key(index) ?? "";
      expect(localStorage.getItem(key) ?? "").not.toContain("hunter2");
    }
    expect(consoleError).toHaveBeenCalled();
  });
});

describe("filename encoding", () => {
  beforeEach(() => {
    useArchiveStore.setState({ encoding: null, encodingHint: "auto" });
  });

  afterEach(() => {
    useArchiveStore.setState({ encoding: null, encodingHint: "auto" });
  });

  it("opens a new archive with the configured default encoding", async () => {
    useSettingsStore.getState().setDefaultEncoding("gbk");
    invokeMock.mockResolvedValueOnce({ ...LISTING, encoding: "gbk" });

    await useArchiveStore.getState().openArchive(LISTING.path);

    expect(invokeMock).toHaveBeenCalledWith("list_entries", {
      path: LISTING.path,
      encoding: "gbk",
    });
    const state = useArchiveStore.getState();
    expect(state.encoding).toBe("gbk");
    expect(state.encodingHint).toBe("gbk");
  });

  it("sends no encoding key when auto is in effect", async () => {
    invokeMock.mockResolvedValueOnce(LISTING);

    await useArchiveStore.getState().openArchive(LISTING.path);

    expect(invokeMock).toHaveBeenCalledWith("list_entries", {
      path: LISTING.path,
    });
    expect(invokeMock.mock.calls[0]?.[1]).not.toHaveProperty("encoding");
  });

  it("reopens the current archive when a new encoding is chosen", async () => {
    invokeMock.mockResolvedValueOnce(LISTING);
    await useArchiveStore.getState().openArchive(LISTING.path);
    invokeMock.mockClear();
    invokeMock.mockResolvedValueOnce({ ...LISTING, encoding: "big5" });

    await useArchiveStore.getState().reopenWithEncoding("big5");

    expect(invokeMock).toHaveBeenCalledWith("list_entries", {
      path: LISTING.path,
      encoding: "big5",
    });
    const state = useArchiveStore.getState();
    expect(state.encodingHint).toBe("big5");
    expect(state.encoding).toBe("big5");
    expect(state.entries).toEqual([ENTRY]);
    expect(state.status).toBe("ready");
  });

  it("keeps extraction on the same encoding override as the listing", async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve({ ...LISTING, encoding: "gbk" });
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path, undefined, "gbk");
    await useArchiveStore.getState().extractTo("D:\\output");

    expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
      path: LISTING.path,
      request: expect.objectContaining({
        dest: "D:\\output",
        encoding: "gbk",
      }),
    });
  });

  it("does not send an encoding key with auto extraction requests", async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output");

    const extractCall = invokeMock.mock.calls.find(
      ([command]) => command === "extract_archive",
    );
    const request = (extractCall?.[1] as { request: Record<string, unknown> })
      .request;
    expect(request).not.toHaveProperty("encoding");
  });

  it("reopens without an override when auto is chosen again", async () => {
    invokeMock.mockResolvedValueOnce({ ...LISTING, encoding: "gbk" });
    await useArchiveStore.getState().openArchive(LISTING.path, undefined, "gbk");
    invokeMock.mockClear();
    invokeMock.mockResolvedValueOnce(LISTING);

    await useArchiveStore.getState().reopenWithEncoding("auto");

    expect(invokeMock).toHaveBeenCalledWith("list_entries", {
      path: LISTING.path,
    });
    expect(useArchiveStore.getState().encodingHint).toBe("auto");
    // Auto 时列表报告的是探测结果，控件不把它当成用户的选择。
    expect(useArchiveStore.getState().encoding).toBe("utf-8");
  });
});

describe("extract overrides", () => {
  it("lets the override pick the conflict policy", async () => {
    useSettingsStore.getState().setConflict("overwrite");
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output", { conflict: "skip" });

    expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
      path: LISTING.path,
      request: expect.objectContaining({
        dest: "D:\\output",
        conflict: "skip",
      }),
    });
  });

  it("lets the override suppress opening the destination folder", async () => {
    useSettingsStore.getState().setOpenFolderAfterExtract(true);
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore
      .getState()
      .extractTo("D:\\output", { openFolderAfter: false });

    expect(
      invokeMock.mock.calls.some(([command]) => command === "open_folder"),
    ).toBe(false);
  });

  it("carries the overrides into a selected extraction", async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        return Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore
      .getState()
      .extractSelected(["nested/中文.txt"], "D:\\output", { conflict: "skip" });

    expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
      path: LISTING.path,
      request: expect.objectContaining({
        entries: ["nested/中文.txt"],
        conflict: "skip",
      }),
    });
  });

  it("replays the overrides when retrying a failed task", async () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    let attempts = 0;
    invokeMock.mockImplementation((command: string) => {
      if (command === "list_entries") {
        return Promise.resolve(LISTING);
      }
      if (command === "extract_archive") {
        attempts += 1;
        return attempts === 1
          ? Promise.reject({ kind: "Io", entry: null })
          : Promise.resolve({ written: 1, skipped: 0, bytes: 5, renamed: [] });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    await useArchiveStore.getState().openArchive(LISTING.path);
    await useArchiveStore.getState().extractTo("D:\\output", { conflict: "skip" });
    expect(useArchiveStore.getState().task?.status).toBe("error");

    await useArchiveStore.getState().retryTask();

    const retried = invokeMock.mock.calls.filter(
      ([command]) => command === "extract_archive",
    );
    expect(retried).toHaveLength(2);
    expect(retried[1]?.[1]).toMatchObject({
      request: expect.objectContaining({ conflict: "skip" }),
    });
    consoleError.mockRestore();
  });
});
