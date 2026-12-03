/**
 * 双击动作的执行器。
 *
 * 把 {@link resolveDoubleClick} 的决策落到 store 动作上；依赖以参数注入，
 * 因此可以在没有 Tauri、没有 store 的环境里单测。
 */
import {
  resolveDoubleClick,
  type DoubleClickDecision,
  type DoubleClickSettings,
} from "./doubleClick";
import type { EncodingSetting } from "./encoding";
import type { ConflictSetting } from "./settings";

/** 单次解压对全局设置的一次性覆盖；与 store 的 `ExtractOverrides` 结构相同。 */
export interface DoubleClickExtractOptions {
  conflict: ConflictSetting;
  openFolderAfter: boolean;
}

/** 与 store 的 `ArchiveStatus` 同集合；只关心是否 `"ready"`。 */
export type DoubleClickStatus =
  | "idle"
  | "loading"
  | "extracting"
  | "cancelling"
  | "ready"
  | "error";

/** `ask` 动作交给界面确认的请求；用户可在对话框里改冲突策略与编码。 */
export interface AskRequest {
  archivePath: string;
  dest: string;
  conflict: ConflictSetting;
  encoding: EncodingSetting;
  openFolderAfter: boolean;
}

/**
 * 执行器依赖。
 *
 * `downloads` 缺省时返回空串，`{user_downloads}` 会退化成归档所在目录；
 * 应用层应传入真实的下载目录。
 */
export interface DoubleClickDeps {
  openArchive: (
    path: string,
    password?: string,
    encoding?: EncodingSetting,
  ) => Promise<void>;
  extractTo: (
    dest: string,
    overrides?: DoubleClickExtractOptions,
  ) => Promise<void>;
  status: () => DoubleClickStatus;
  onAsk: (request: AskRequest) => void;
  downloads?: () => Promise<string>;
}

/** 解压类决策的共同字段。 */
interface ExtractDecision {
  dest: string;
  conflict: ConflictSetting;
  encoding: EncodingSetting;
  openFolderAfter: boolean;
}

/**
 * 按决策的编码打开归档。
 *
 * 必须显式传第三参：store 的 `openArchive` 把「省略编码」解释成设置页的
 * `defaultEncoding`，而双击参数里的 `"auto"` 是自动探测。store 收到
 * `"auto"` 后会退回两参调用，命令层仍然不发 `encoding` 键。
 */
function openWith(
  deps: DoubleClickDeps,
  archivePath: string,
  encoding: EncodingSetting,
): Promise<void> {
  return deps.openArchive(archivePath, undefined, encoding);
}

/**
 * 先按决策的编码重开归档，成功后再解压。
 *
 * 打开失败（含需要密码）时不解压：密码框由现有界面接管，用户补完密码后
 * 不会因为这里抢先解压而拿到半套状态。
 */
async function extractAfterOpen(
  deps: DoubleClickDeps,
  archivePath: string,
  decision: ExtractDecision,
): Promise<void> {
  await openWith(deps, archivePath, decision.encoding);
  if (deps.status() !== "ready") {
    return;
  }
  await deps.extractTo(decision.dest, {
    conflict: decision.conflict,
    openFolderAfter: decision.openFolderAfter,
  });
}

/**
 * 按设置执行一次双击动作。
 *
 * `ask` 只回调 `onAsk`，不打开也不解压；真正的解压由用户确认后走
 * {@link confirmAsk}。
 */
export async function runDoubleClick(
  deps: DoubleClickDeps,
  settings: DoubleClickSettings,
  archivePath: string,
): Promise<void> {
  const downloads = deps.downloads === undefined ? "" : await deps.downloads();
  const decision: DoubleClickDecision = resolveDoubleClick(
    settings,
    archivePath,
    downloads,
  );

  switch (decision.kind) {
    case "none":
      return;
    case "open":
      await deps.openArchive(archivePath);
      return;
    case "ask":
      deps.onAsk({
        archivePath,
        dest: decision.dest,
        conflict: decision.conflict,
        encoding: decision.encoding,
        openFolderAfter: decision.openFolderAfter,
      });
      return;
    case "extract":
      await extractAfterOpen(deps, archivePath, decision);
      return;
  }
}

/**
 * 用户在询问框里确认后用选定参数解压。
 *
 * 选定的编码可能与打开时的不同，因此先按选定编码重开归档；打开失败时
 * 不解压，交给现有密码框处理。
 */
export async function confirmAsk(
  deps: DoubleClickDeps,
  request: AskRequest,
  conflict: ConflictSetting,
  encoding: EncodingSetting,
  openFolderAfter: boolean,
): Promise<void> {
  await openWith(deps, request.archivePath, encoding);
  if (deps.status() !== "ready") {
    return;
  }
  await deps.extractTo(request.dest, { conflict, openFolderAfter });
}
