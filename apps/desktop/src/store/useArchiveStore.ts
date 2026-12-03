import { create } from "zustand";

import {
  cancelExtract,
  extractArchive,
  listEntries,
  onExtractProgress,
  openFolder,
  toArchiveErrorDto,
} from "../lib/commands";
import { encodingSlug, type EncodingSetting } from "../lib/encoding";
import { passwordRetryKind } from "../lib/errors";
import type { ConflictSetting } from "../lib/settings";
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

/**
 * 单次解压对全局设置的一次性覆盖。
 *
 * 双击处理器用它在不经设置页的情况下指定冲突策略与「解压后打开文件夹」；
 * 缺省字段仍取 `useSettingsStore` 的当前值。
 */
export interface ExtractOverrides {
  conflict?: ConflictSetting;
  openFolderAfter?: boolean;
}

/** 当前解压任务，驱动 `ProgressDialog`。 */
export interface ExtractTask {
  /** 解压目标目录。 */
  dest: string;
  /** 本次任务的条目选择；`null` 表示全量，重试时原样重放。 */
  entries: string[] | null;
  /** 本次任务对全局设置的一次性覆盖；重试时原样重放。 */
  overrides: ExtractOverrides;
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
  /**
   * 上次打开失败、可带密码重试的归档路径；无待重试时为 null。
   *
   * 只在 `PasswordRequired` / `WrongPassword` 失败时记下路径，密码本身
   * 不进状态（见 `retryTask` 的模块级 `taskPassword`）。
   */
  failedOpenPath: string | null;
  /** 归档格式：`"zip"`、`"tar"`、`"7z"`、`"rar"` 或压缩容器标识。 */
  format: string | null;
  /**
   * `ArchiveListing.encoding` 的回读：实际使用的文件名编码 slug
   * （`"utf-8"` / `"gbk"` / …）；未打开归档时为 null。覆盖生效时即覆盖值，
   * Auto 时是自动探测结果。
   */
  encoding: string | null;
  /**
   * 当前归档的文件名编码覆盖；`"auto"` 表示自动探测。列表、解压与
   * 条目打开都用它，保证「列表看着对、解压也是对的」。
   */
  encodingHint: EncodingSetting;
  /** 最近一次进度事件；空闲时为 null。 */
  progress: ArchiveProgress | null;
  /** 当前解压任务；没有任务时为 null。 */
  task: ExtractTask | null;
  /** 目录层级视图模式；作为默认视图持久化到 `zx.settings`。 */
  viewMode: ViewMode;
  /** 当前目录；`''` 表示根，两种视图共享。 */
  currentDir: string;
  /**
   * 打开归档并填充条目；`password` 用于解密头加密归档。`encoding` 缺省时
   * 用设置里的 `defaultEncoding`（新开归档），重开同一归档时由调用方
   * 显式传入当前覆盖。
   */
  openArchive: (
    path: string,
    password?: string,
    encoding?: EncodingSetting,
  ) => Promise<void>;
  /**
   * 用新的文件名编码覆盖重新打开当前归档并刷新列表。编码在 `open` 时
   * 锁死，没有热切换；必须整包重开。无归档或任务在跑时不做任何事。
   */
  reopenWithEncoding: (encoding: EncodingSetting) => Promise<void>;
  /** 解压当前归档到 `dest`；`overrides` 只对本次任务生效。 */
  extractTo: (dest: string, overrides?: ExtractOverrides) => Promise<void>;
  /** 只解压 `paths` 指定的条目到 `dest`；`overrides` 语义同 `extractTo`。 */
  extractSelected: (
    paths: string[],
    dest: string,
    overrides?: ExtractOverrides,
  ) => Promise<void>;
  /** 用当前任务的原始目标与条目选择重试；`password` 为新输入的密码，
   * 缺省时沿用本任务已用过的密码。 */
  retryTask: (password?: string) => Promise<void>;
  /** 取消正在执行的解压任务。 */
  cancel: () => Promise<void>;
  /** 关闭已结束（成功）的解压对话框。 */
  dismissTask: () => void;
  /** 放弃打开失败后的密码提示；错误信息仍保留在主界面。 */
  dismissPasswordPrompt: () => void;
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

/**
 * 当前解压任务的解密密码。
 *
 * 只驻模块内存、不进 React/zustand 状态，且「任务」持续到对话框被关闭或
 * 取消为止：重试沿用它（`retryTask()` 无参重试不退回无密码请求），换新
 * 任务、取消、关闭对话框、打开新归档时立即清除。密码不持久化、不写日志、
 * 不进错误 `detail`。
 */
let taskPassword: string | undefined;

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
 * 的状态机完全一致。`password` 只在内存中随请求传递给后端。
 */
async function runExtract(
  set: SetState,
  get: () => ArchiveState,
  dest: string,
  entries: string[] | null,
  password: string | undefined,
  overrides: ExtractOverrides,
  run: number,
): Promise<void> {
  const archivePath = get().archivePath;
  if (archivePath === null || get().status !== "ready") {
    return;
  }

  const settings = useSettingsStore.getState();
  // 覆盖只对本次任务生效：缺省字段仍取设置页的当前值。
  const conflict = overrides.conflict ?? settings.conflict;
  const openFolderAfter =
    overrides.openFolderAfter ?? settings.openFolderAfterExtract;
  let unlisten: (() => void) | null = null;

  set({
    status: "extracting",
    error: null,
    progress: { done: 0, total: 0 },
    task: {
      dest,
      entries: entries === null ? null : [...entries],
      overrides,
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
      conflict,
      task_id: run,
      ...(entries === null ? {} : { entries }),
      ...(password ? { password } : {}),
      // 列表与解压必须用同一覆盖；Auto 不发键，保持旧行为。
      ...(encodingSlug(get().encodingHint) !== "auto"
        ? { encoding: encodingSlug(get().encodingHint) }
        : {}),
    });
    if (run !== extractRun) {
      return;
    }

    // 任务成功后不再有重试，密码立即从内存清除。
    taskPassword = undefined;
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

    if (openFolderAfter) {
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
      taskPassword = undefined;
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
  password: string | undefined,
  overrides: ExtractOverrides = {},
): Promise<void> {
  if (extractInFlight !== null) {
    return extractInFlight;
  }

  // 新任务接管密码：上一个任务的密码不再被任何重试沿用。
  taskPassword = password;
  const run = ++extractRun;
  const taskId = run;
  const promise = runExtract(
    set,
    get,
    dest,
    entries,
    password,
    overrides,
    run,
  ).finally(() => {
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
  failedOpenPath: null,
  format: null,
  encoding: null,
  encodingHint: "auto",
  progress: null,
  task: null,
  viewMode: readViewMode(),
  currentDir: "",

  openArchive: async (path, password, encoding) => {
    if (get().status === "extracting" || get().status === "cancelling") {
      return;
    }

    // 新开归档用设置默认值；重开同一归档由调用方显式传当前覆盖。
    const hint = encoding ?? useSettingsStore.getState().defaultEncoding;
    const slug = encodingSlug(hint);

    const run = ++openRun;
    // 换了别的归档，旧的密码重试提示立即失效；重试同一路径时保留，
    // 让提示框在带密码重开期间不闪断。
    const keepPrompt = get().failedOpenPath === path;
    taskPassword = undefined;
    set({
      entries: [],
      format: null,
      encoding: null,
      encodingHint: hint,
      archivePath: null,
      failedOpenPath: keepPrompt ? path : null,
      status: "loading",
      error: null,
      progress: null,
      task: null,
      currentDir: "",
    });

    try {
      // Auto 保持两参调用形状（命令层不发 encoding 键），行为与旧版一致。
      const listing =
        slug === "auto"
          ? await listEntries(path, password)
          : await listEntries(path, password, slug);
      if (run !== openRun) {
        return;
      }
      set({
        entries: listing.entries,
        format: listing.format,
        encoding: listing.encoding,
        encodingHint: hint,
        archivePath: listing.path || path,
        failedOpenPath: null,
        status: "ready",
        error: null,
      });
    } catch (error) {
      if (run !== openRun) {
        return;
      }
      const dto = toArchiveErrorDto(error);
      // 重试表（`passwordRetryKind` 是唯一事实源）：只有密码类失败才值得
      // 再要一次密码；Corrupt 不给密码框（口令已验证过的格式报 Corrupt 时，
      // 再问密码只会掩盖「重新下载」这个真正的修复）。
      const retryable = passwordRetryKind(dto) !== null;
      set({
        entries: [],
        format: null,
        encoding: null,
        encodingHint: hint,
        archivePath: null,
        failedOpenPath: retryable ? path : null,
        status: "error",
        error: dto,
        progress: null,
        task: null,
      });
    }
  },

  reopenWithEncoding: async (encoding) => {
    const path = get().archivePath;
    if (path === null || get().status !== "ready") {
      return;
    }
    await get().openArchive(path, undefined, encoding);
  },

  extractTo: (dest, overrides) =>
    startExtract(set, get, dest, null, undefined, overrides),

  extractSelected: (paths, dest, overrides) => {
    if (paths.length === 0) {
      return Promise.resolve();
    }
    return startExtract(set, get, dest, paths, undefined, overrides);
  },

  retryTask: (password) => {
    const task = get().task;
    if (task === null || task.status !== "error") {
      return Promise.resolve();
    }
    const effective =
      password !== undefined && password !== "" ? password : taskPassword;
    // 原样重放本次任务的覆盖：双击指定过「跳过」的任务，重试仍要跳过。
    return startExtract(
      set,
      get,
      task.dest,
      task.entries,
      effective,
      task.overrides,
    );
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

    // 任务被放弃，密码随之清除。
    taskPassword = undefined;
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

  dismissTask: () => {
    // 任务结束，密码随之清除。
    taskPassword = undefined;
    set({ task: null, progress: null });
  },
  dismissPasswordPrompt: () => set({ failedOpenPath: null }),
  setViewMode: (mode) => {
    useSettingsStore.getState().setViewMode(mode);
    set({ viewMode: mode });
  },
  setCurrentDir: (dir) => set({ currentDir: dir }),
  setEntries: (entries) => set({ entries }),
  setStatus: (status) => set({ status }),
  setError: (error) => set({ error }),
}));
