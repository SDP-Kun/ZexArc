import { create } from "zustand";

import {
  cancelExtract,
  extractArchive,
  listEntries,
  onExtractProgress,
  toArchiveErrorDto,
} from "../lib/commands";
import type { ArchiveErrorDto, Entry } from "../lib/types";
import {
  persistViewMode,
  readViewMode,
  type ViewMode,
} from "../lib/viewMode";

/**
 * 归档生命周期状态。
 *
 * `extracting` 期间文件表仍然可见；`error` 表示打开归档失败。
 */
export type ArchiveStatus =
  | "idle"
  | "loading"
  | "extracting"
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
  /** 归档格式：`"zip"` 或 `"tar"`。 */
  format: string | null;
  /** 最近一次进度事件；空闲时为 null。 */
  progress: ArchiveProgress | null;
  /** 当前解压任务；没有任务时为 null。 */
  task: ExtractTask | null;
  /** 目录层级视图模式；持久化到 `localStorage['zx.viewMode']`。 */
  viewMode: ViewMode;
  /** 当前目录；`''` 表示根，两种视图共享。 */
  currentDir: string;
  /** 打开归档并填充条目。 */
  openArchive: (path: string) => Promise<void>;
  /** 解压当前归档到 `dest`。 */
  extractTo: (dest: string) => Promise<void>;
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

/** 打开归档的请求代次；后发的请求覆盖先发的请求。 */
let openRun = 0;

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
    if (get().status === "extracting") {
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

  extractTo: async (dest) => {
    const archivePath = get().archivePath;
    if (archivePath === null || get().status !== "ready") {
      return;
    }

    const run = ++extractRun;
    let unlisten: (() => void) | null = null;

    set({
      status: "extracting",
      error: null,
      progress: { done: 0, total: 0 },
      task: { dest, status: "running", error: null },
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
        conflict: "overwrite",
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
  },

  cancel: async () => {
    if (get().status !== "extracting") {
      return;
    }

    // 先递增代次，让即将到来的拒绝结果与进度事件被忽略。
    extractRun += 1;
    set({
      status: "ready",
      error: null,
      progress: null,
      task: null,
    });

    try {
      await cancelExtract();
    } catch (error) {
      // 取消失败不该把用户留在错误对话框里；记录到 console 即可。
      toArchiveErrorDto(error);
    }
  },

  dismissTask: () => set({ task: null, progress: null }),
  setViewMode: (mode) => {
    persistViewMode(mode);
    set({ viewMode: mode });
  },
  setCurrentDir: (dir) => set({ currentDir: dir }),
  setEntries: (entries) => set({ entries }),
  setStatus: (status) => set({ status }),
  setError: (error) => set({ error }),
}));
