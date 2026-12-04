import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import type { ArchiveErrorDto, Entry } from "./types";

/** 解压进度事件名，与 Rust 侧 `commands::EVENT_PROGRESS` 保持一致。 */
export const EXTRACT_PROGRESS_EVENT = "extract://progress";

/** 拖放事件名，由 Tauri 在文件落进窗口时发出。 */
export const DRAG_DROP_EVENT = "tauri://drag-drop";

/**
 * 第二个实例转发过来的待打开归档，与 Rust 侧 `commands::EVENT_OPEN_REQUEST`
 * 保持一致。首个实例的命令行参数不走事件，由 {@link takeStartupPath} 取走。
 */
export const OPEN_REQUEST_EVENT = "zex://open-request";

/**
 * 可直接打开的归档扩展名（含前导点）。
 *
 * 同时用于拖放检查与文件选择器过滤器；匹配按完整文件名后缀进行，
 * 因此 `.tar.gz` 这类多段扩展名无需特殊处理。
 */
export const SUPPORTED_ARCHIVE_EXTENSIONS = [
  ".zip",
  ".tar",
  ".tgz",
  ".tar.gz",
  ".gz",
  ".bz2",
  ".tar.bz2",
  ".tbz2",
  ".xz",
  ".tar.xz",
  ".txz",
  ".zst",
  ".tar.zst",
  ".7z",
  ".rar",
] as const;

/** 文件选择器过滤器使用的扩展名（不带前导点）。 */
const DIALOG_ARCHIVE_EXTENSIONS = SUPPORTED_ARCHIVE_EXTENSIONS.map((extension) =>
  extension.slice(1),
);

/** `list_entries` 的返回值。 */
export interface ArchiveListing {
  /** 归档文件路径（后端原样回显）。 */
  path: string;
  /** `"zip"`、`"tar"`、`"7z"`、`"rar"`、`"gzip"`、`"bzip2"`、`"xz"` 或 `"zstd"`。 */
  format: string;
  /** 文件名编码标识，如 `"utf-8"`、`"gbk"`。 */
  encoding: string;
  entries: Entry[];
}

/** `extract_archive` 的请求体。 */
export interface ExtractRequest {
  /** 解压目标目录。 */
  dest: string;
  /** 目标已存在时的策略。 */
  conflict?: "overwrite" | "skip";
  /**
   * 只解压这些归档内路径；缺省/`null` 表示全量。
   * 文件按精确路径匹配，目录按 `<path>/` 前缀匹配。
   */
  entries?: string[] | null;
  /**
   * 解密密码；缺省表示未提供，空串与未提供等价。
   *
   * 密码只随本次 `invoke` 在内存中传递给后端：不持久化、不写日志、
   * 不进错误 `detail`。
   */
  password?: string;
  /**
   * 文件名编码覆盖 slug（`"utf-8"` / `"gbk"` / `"big5"` / `"shift-jis"` /
   * `"cp437"`）；缺省表示自动探测。必须与列表使用同一覆盖，
   * 否则「列表看着对、解压出来还是乱码」。
   */
  encoding?: string;
  /** 本次任务的前端生成 id；取消时后端据此匹配。 */
  task_id: number;
}

/** `extract_archive` 的返回值。 */
export interface ExtractReport {
  written: number;
  skipped: number;
  bytes: number;
  renamed: [string, string][];
}

/** `extract://progress` 的事件载荷。 */
export interface ExtractProgressEvent {
  done: number;
  total: number;
  current: string;
}

/** `tauri://drag-drop` 的事件载荷。 */
export interface DragDropEvent {
  paths: string[];
  position: { x: number; y: number };
}

/**
 * 命令层错误。
 *
 * Rust 只返回 `{ kind, entry }`；如果未来带上 `detail`，也只写 console，
 * 不进入界面状态。
 */
export class ArchiveError extends Error {
  readonly kind: string;
  readonly entry: string | null;

  constructor(dto: ArchiveErrorDto) {
    super(`archive error: ${dto.kind}`);
    this.name = "ArchiveError";
    this.kind = dto.kind;
    this.entry = dto.entry;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/**
 * 把任意命令失败归一化为 [`ArchiveError`]。
 *
 * `detail` 只进 console；未知形状按 `Io` 处理，界面始终能拿到
 * `errors.<kind>` 可查的稳定 kind。
 */
export function toArchiveError(value: unknown): ArchiveError {
  if (value instanceof ArchiveError) {
    return value;
  }

  if (isRecord(value) && typeof value.kind === "string") {
    const dto: ArchiveErrorDto = {
      kind: value.kind,
      entry: typeof value.entry === "string" ? value.entry : null,
    };
    const detail = typeof value.detail === "string" ? value.detail : undefined;
    console.error("zex-arch: command failed", dto.kind, dto.entry, detail);
    return new ArchiveError(dto);
  }

  console.error("zex-arch: unexpected command failure", value);
  return new ArchiveError({ kind: "Io", entry: null });
}

/** 取可放进 store 的错误 DTO；`detail` 不会出现在返回值里。 */
export function toArchiveErrorDto(value: unknown): ArchiveErrorDto {
  const error = toArchiveError(value);
  return { kind: error.kind, entry: error.entry };
}

async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toArchiveError(error);
  }
}

/**
 * 打开归档并列出条目。
 *
 * `password` 用于解密头加密（7z `-mhe` / RAR `-hp`）归档；内容加密的归档
 * 不带密码也能列出条目。密码只在内存中随本次调用传递，缺省时不发送该键。
 * `encoding` 是文件名编码覆盖 slug（`service::parse_encoding_slug` 的取值），
 * `"auto"` 与缺省等价且不发送该键；[`ArchiveListing.encoding`] 报告实际
 * 使用的编码。
 */
export function listEntries(
  path: string,
  password?: string,
  encoding?: string,
): Promise<ArchiveListing> {
  return invokeCommand<ArchiveListing>("list_entries", {
    path,
    ...(password ? { password } : {}),
    ...(encoding !== undefined && encoding !== "auto" ? { encoding } : {}),
  });
}

/** 解压当前归档到 `request.dest`。 */
export function extractArchive(
  path: string,
  request: ExtractRequest,
): Promise<ExtractReport> {
  return invokeCommand<ExtractReport>("extract_archive", { path, request });
}

/** 请求取消指定解压任务；task id 不匹配时后端无副作用。 */
export async function cancelExtract(taskId: number): Promise<void> {
  try {
    await invoke("cancel_extract", { taskId });
  } catch (error) {
    throw toArchiveError(error);
  }
}

/** 订阅解压进度；返回取消订阅函数。 */
export function onExtractProgress(
  handler: (event: ExtractProgressEvent) => void,
): Promise<UnlistenFn> {
  return listen<ExtractProgressEvent>(EXTRACT_PROGRESS_EVENT, (event) => {
    handler(event.payload);
  });
}

/** 在系统文件管理器中打开解压目标目录。 */
export async function openFolder(path: string): Promise<void> {
  try {
    await invoke("open_folder", { path });
  } catch (error) {
    throw toArchiveError(error);
  }
}

/**
 * 解压归档内单个条目到缓存临时目录，并用系统默认程序打开。
 *
 * `allowExecute` 只在用户于确认框中选择「运行」后为 true；非可执行条目
 * 传 false，后端仍会按权威扩展名列表复核。`password` 用于解密加密条目，
 * 只在内存中随本次调用传递。`encoding` 是文件名编码覆盖 slug，
 * `"auto"` 与缺省等价且不发送该键（条目查找按解码后的路径匹配，
 * 必须与列表使用同一覆盖）。
 */
export async function openEntry(
  archive: string,
  entry: string,
  allowExecute: boolean,
  password?: string,
  encoding?: string,
): Promise<void> {
  try {
    await invoke("open_entry", {
      archive,
      entry,
      allowExecute,
      ...(password ? { password } : {}),
      ...(encoding !== undefined && encoding !== "auto" ? { encoding } : {}),
    });
  } catch (error) {
    throw toArchiveError(error);
  }
}

/**
 * 解压单个条目到 `dest`，返回落盘路径；调用方随后可用 `openPath` 打开。
 *
 * `password` 用于解密加密条目，只在内存中随本次调用传递。
 * `encoding` 语义同 [`openEntry`]。
 */
export async function openEntryIn(
  archive: string,
  entry: string,
  dest: string,
  password?: string,
  encoding?: string,
): Promise<string> {
  try {
    return await invoke<string>("open_entry_in", {
      archive,
      entry,
      dest,
      ...(password ? { password } : {}),
      ...(encoding !== undefined && encoding !== "auto" ? { encoding } : {}),
    });
  } catch (error) {
    throw toArchiveError(error);
  }
}

/** 用系统默认程序打开一个已存在的绝对路径文件。 */
export async function openPath(path: string): Promise<void> {
  try {
    await invoke("open_path", { path });
  } catch (error) {
    throw toArchiveError(error);
  }
}

/** 用系统默认浏览器打开 https 链接。 */
export async function openUrl(url: string): Promise<void> {
  try {
    await invoke("open_url", { url });
  } catch (error) {
    throw toArchiveError(error);
  }
}

/** 路径是否属于可直接打开的归档（大小写不敏感，按完整文件名后缀匹配）。 */
export function isSupportedArchivePath(path: string): boolean {
  const lower = path.toLowerCase();
  return SUPPORTED_ARCHIVE_EXTENSIONS.some((extension) =>
    lower.endsWith(extension),
  );
}

/** 取拖放文件列表中第一个支持的归档路径。 */
export function firstSupportedArchivePath(
  paths: readonly string[],
): string | null {
  return paths.find(isSupportedArchivePath) ?? null;
}

/** 订阅文件拖放；返回取消订阅函数。 */
export function onDragDrop(
  handler: (event: DragDropEvent) => void,
): Promise<UnlistenFn> {
  return listen<DragDropEvent>(DRAG_DROP_EVENT, (event) => {
    handler(event.payload);
  });
}

/**
 * 取走首个实例从命令行收到的归档路径；没有待打开归档时返回 null。
 *
 * 后端取走即清空：同一路径不会在界面重新挂载后被执行第二次。
 */
export async function takeStartupPath(): Promise<string | null> {
  try {
    return await invoke<string | null>("take_startup_path");
  } catch (error) {
    throw toArchiveError(error);
  }
}

/**
 * 订阅第二个实例转发过来的归档路径；返回取消订阅函数。
 *
 * 事件只带路径，动作由 {@link resolveDoubleClick} 按当前设置决定。
 */
export function onOpenRequest(
  handler: (path: string) => void,
): Promise<UnlistenFn> {
  return listen<string>(OPEN_REQUEST_EVENT, (event) => {
    handler(event.payload);
  });
}

/** 弹出系统文件选择器；取消时返回 null。 */
export async function pickArchive(
  title: string,
  filterName: string,
): Promise<string | null> {
  const selected = await open({
    title,
    multiple: false,
    directory: false,
    filters: [{ name: filterName, extensions: DIALOG_ARCHIVE_EXTENSIONS }],
  });
  return typeof selected === "string" ? selected : null;
}

/** 弹出系统目录选择器；取消时返回 null。 */
export async function pickDirectory(title: string): Promise<string | null> {
  const selected = await open({
    title,
    multiple: false,
    directory: true,
  });
  return typeof selected === "string" ? selected : null;
}
