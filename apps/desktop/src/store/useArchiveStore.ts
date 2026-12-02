import { create } from "zustand";

import {
  cancelExtract,
  extractArchive,
  listEntries,
  onExtractProgress,
  openFolder,
  toArchiveErrorDto,
} from "../lib/commands";
import type { ArchiveErrorDto, Entry } from "../lib/types";
import { readViewMode, type ViewMode } from "../lib/viewMode";
import { useSettingsStore } from "./useSettingsStore";
/**
 * 归档生命周期状态。
 *
 * `extracting` 期间文件表仍然可见；`error` 表示打开归档失败。
 */
export type ArchiveStatus =
  | "idle"
  | "loading"
  | "extracting"
  | "cancelling"
  | "ready"
  | "error";

/** 解压任务在对话框中的阶段。 */
export type ExtractTaskStatus = "running" | "done" | "error";

/** 解压进度：已写字节数与总字节数；二者之比即完成比例。 */
export interface ArchiveProgress {
  done: number;
  total: number;
}

/** 当前解压任务，驱动 `ProgressDialog`。 */
export interface ExtractTask {
  /** 解压目标目录。 */
  dest: string;
  /** 本次任务的条目选择；`null` 表示全量，重试时原样重放。 */
  entries: string[] | null;
  status: ExtractTaskStatus;
  /** 失败原因；`status === "error"` 时非空。 */
  error: ArchiveErrorDto | null;
}

export interface ArchiveState {
  /** 当前归档的条目；未打开归档时为空数组。 */
  entries: Entry[];
  /** 归档生命周期状态。 */
  status: ArchiveStatus;
  /** 最近一次失败的错误 DTO；无错误时为 null。 */
  error: ArchiveErrorDto | null;
  /** 当前归档路径；未打开时为 null。 */
  archivePath: string | null;
  /** 归档格式：`"zip"`、`"tar"`、`"7z"`、`"rar"` 或压缩容器标识。 */
  format: string | null;
  /** 最近一次进度事件；空闲时为 null。 */
  progress: ArchiveProgress | null;
  /** 当前解压任务；没有任务时为 null。 */
  task: ExtractTask | null;
  /** 目录层级视图模式；作为默认视图持久化到 `zx.settings`。 */
  viewMode: ViewMode;
  /** 当前目录；`''` 表示根，两种视图共享。 */
  currentDir: string;
  /** 打开归档并填充条目。 */
  openArchive: (path: string) => Promise<void>;
  /** 解压当前归档到 `dest`。 */
  extractTo: (dest: string) => Promise<void>;
  /** 只解压 `paths` 指定的条目到 `dest`。 */
  extractSelected: (paths: string[], dest: string) => Promise<void>;
  /** 用当前任务的原始目标与条目选择重试。 */
  retryTask: () => Promise<void>;
  /** 取消正在执行的解压任务。 */
  cancel: () => Promise<void>;
  /** 关闭已结束（成功）的解压对话框。 */
  dismissTask: () => void;
  /** 切换视图并持久化。 */
  setViewMode: (mode: ViewMode) => void;
  /** 切换当前目录；打开新归档时自动回到根。 */
  setCurrentDir: (dir: string) => void;
  setEntries: (entries: Entry[]) => void;
  setStatus: (status: ArchiveStatus) => void;
  setError: (error: ArchiveErrorDto | null) => void;
}

/**
 * 解压运行的代次；取消或再次解压时递增。
 *
 * 迟到的进度事件与命令结果据此丢弃，避免旧任务覆盖新状态。
 */
let extractRun = 0;

/** 当前在途的解压 promise；取消时等待它真正结束（含后端清理）。 */
let extractInFlight: Promise<void> | null = null;

/** 当前在途任务的前端 id；与 Rust 侧取消令牌一一对应。 */
let extractTaskId: number | null = null;

/** 取消时等待后端清理的最长时间；超时后仍保持 `cancelling`。 */
const CANCEL_SETTLE_TIMEOUT_MS = 5_000;

/** 打开归档的请求代次；后发的请求覆盖先发的请求。 */
let openRun = 0;

/** 等待 `promise` 结束，但最多等 `ms`；返回是否在超时前结束。 */
function settleWithin(promise: Promise<void>, ms: number): Promise<boolean> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(false), ms);
    void promise.then(
      () => {
        clearTimeout(timer);
        resolve(true);
      },
      () => {
        clearTimeout(timer);
        resolve(true);
      },
    );
  });
}

type SetState = (
  partial:
    | Partial<ArchiveState>
    | ((state: ArchiveState) => Partial<ArchiveState>),
) => void;

/**
 * 执行一次解压；`entries === null` 表示全量，否则只解压指定条目。
 *
 * `extractTo` 与 `extractSelected` 共用进度、取消与错误处理，保证两条路径
 * 的状态机完全一致。
 */
async function runExtract(
  set: SetState,
  get: () => ArchiveState,
  dest: string,
  entries: string[] | null,
  run: number,
): Promise<void> {
  const archivePath = get().archivePath;
  if (archivePath === null || get().status !== "ready") {
    return;
  }

  const settings = useSettingsStore.getState();
  let unlisten: (() => void) | null = null;

  set({
    status: "extracting",
    error: null,
    progress: { done: 0, total: 0 },
    task: {
      dest,
      entries: entries === null ? null : [...entries],
      status: "running",
      error: null,
    },
  });

  try {
    unlisten = await onExtractProgress((event) => {
      if (run !== extractRun) {
        return;
      }
      set({ progress: { done: event.done, total: event.total } });
    });

    if (run !== extractRun) {
      return;
    }

    const report = await extractArchive(archivePath, {
      dest,
      conflict: settings.conflict,
      task_id: run,
      ...(entries === null ? {} : { entries }),
    });
    if (run !== extractRun) {
      return;
    }

    set((state) => {
      const total = state.progress?.total ?? report.bytes;
      return {
        status: "ready",
        error: null,
        progress: { done: total, total },
        task: state.task
          ? { ...state.task, status: "done", error: null }
          : null,
      };
    });

    if (settings.openFolderAfterExtract) {
      // 解压已经成功；打开文件夹失败不应把成功状态改成错误。
      void openFolder(dest).catch(() => undefined);
    }
  } catch (error) {
    if (run !== extractRun) {
      return;
    }

    const dto = toArchiveErrorDto(error);
    // 取消是用户主动行为，不当作失败展示。
    if (dto.kind === "Cancelled") {
      set({ status: "ready", progress: null, task: null, error: null });
      return;
    }

    set((state) => ({
      status: "ready",
      error: dto,
      task: state.task
        ? { ...state.task, status: "error", error: dto }
        : null,
    }));
  } finally {
    unlisten?.();
  }
}

/**
 * 启动一次解压并记录在途 promise / 任务 id。
 *
 * 同一时间只允许一个解压；取消未完成时新调用返回旧的 promise，而不是
 * 启动第二个任务。
 */
function startExtract(
  set: SetState,
  get: () => ArchiveState,
  dest: string,
  entries: string[] | null,
): Promise<void> {
  if (extractInFlight !== null) {
    return extractInFlight;
  }

  const run = ++extractRun;
  const taskId = run;
  const promise = runExtract(set, get, dest, entries, run).finally(() => {
    if (extractInFlight === promise) {
      extractInFlight = null;
      extractTaskId = null;
      // 取消超时后由这里在真正的清理结束后回到 ready。
      if (get().status === "cancelling") {
        set({ status: "ready", progress: null, task: null, error: null });
      }
    }
  });

  extractInFlight = promise;
  extractTaskId = taskId;
  return promise;
}

export const useArchiveStore = create<ArchiveState>((set, get) => ({
  entries: [],
  status: "idle",
  error: null,
  archivePath: null,
  format: null,
  progress: null,
  task: null,
  viewMode: readViewMode(),
  currentDir: "",

  openArchive: async (path) => {
    if (get().status === "extracting" || get().status === "cancelling") {
      return;
    }

    const run = ++openRun;
    set({
      entries: [],
      format: null,
      archivePath: null,
      status: "loading",
      error: null,
      progress: null,
      task: null,
      currentDir: "",
    });

    try {
      const listing = await listEntries(path);
      if (run !== openRun) {
        return;
      }
      set({
        entries: listing.entries,
        format: listing.format,
        archivePath: listing.path || path,
        status: "ready",
        error: null,
      });
    } catch (error) {
      if (run !== openRun) {
        return;
      }
      set({
        entries: [],
        format: null,
        archivePath: null,
        status: "error",
        error: toArchiveErrorDto(error),
        progress: null,
        task: null,
      });
    }
  },

  extractTo: (dest) => startExtract(set, get, dest, null),

  extractSelected: (paths, dest) => {
    if (paths.length === 0) {
      return Promise.resolve();
    }
    return startExtract(set, get, dest, paths);
  },

  retryTask: () => {
    const task = get().task;
    if (task === null || task.status !== "error") {
      return Promise.resolve();
    }
    return startExtract(set, get, task.dest, task.entries);
  },

  cancel: async () => {
    if (get().status === "cancelling") {
      if (extractInFlight !== null) {
        await settleWithin(extractInFlight, CANCEL_SETTLE_TIMEOUT_MS);
      }
      return;
    }

    if (get().status !== "extracting") {
      return;
    }

    const taskId = extractTaskId;
    const promise = extractInFlight;

    // 先递增代次，让即将到来的进度事件与结果不再写状态。
    extractRun += 1;
    set({ status: "cancelling", error: null });

    if (taskId !== null) {
      try {
        await cancelExtract(taskId);
      } catch (error) {
        // 取消失败不该把用户留在错误对话框里；记录到 console 即可。
        toArchiveErrorDto(error);
      }
    }

    if (promise === null) {
      set({ status: "ready", progress: null, task: null, error: null });
      return;
    }

    // 最多等 5 秒；超时也返回 ready 以解除关闭等待，但 in-flight promise
    // 仍然存在，startExtract 会拒绝启动新任务，直到真正的清理结束。
    await settleWithin(promise, CANCEL_SETTLE_TIMEOUT_MS);
    set({ status: "ready", progress: null, task: null, error: null });
  },

  dismissTask: () => set({ task: null, progress: null }),
  setViewMode: (mode) => {
    useSettingsStore.getState().setViewMode(mode);
    set({ viewMode: mode });
  },
  setCurrentDir: (dir) => set({ currentDir: dir }),
  setEntries: (entries) => set({ entries }),
  setStatus: (status) => set({ status }),
  setError: (error) => set({ error }),
}));
