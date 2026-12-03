/**
 * 双击压缩包的动作解析。
 *
 * 纯函数：不读设置、不做 IO、不 import Tauri。设置由调用方传入，路径拼接
 * 沿用输入里的分隔符风格，便于在浏览器里单测。
 *
 * 扩展名表必须与 `commands.ts` 的 `SUPPORTED_ARCHIVE_EXTENSIONS` 保持同集合；
 * 本模块不 import 它，是为了让纯函数不必连带 Tauri 依赖。
 */
import type { EncodingSetting } from "./encoding";
import type { ConflictSetting } from "./settings";

/** 双击时执行的动作。 */
export type DoubleClickAction =
  | "open"
  | "extract_here"
  | "extract_to_folder"
  | "ask"
  | "none";

/** 动作参数；`destination` 是模板，其余对全部解压类动作生效。 */
export interface DoubleClickParams {
  /** 目标路径模板，支持 `{archive_dir}` 等占位符。 */
  destination: string;
  /** 目标已存在时的策略。 */
  conflict: ConflictSetting;
  /** 文件名编码覆盖；`"auto"` 表示自动探测。 */
  encoding: EncodingSetting;
  /** 解压完成后是否打开目标文件夹。 */
  openFolderAfter: boolean;
}

/** 按扩展名覆盖的动作。 */
export interface DoubleClickOverride {
  action: DoubleClickAction;
}

/** 双击设置；作为 `Settings.doubleClick` 持久化。 */
export interface DoubleClickSettings {
  defaultAction: DoubleClickAction;
  params: DoubleClickParams;
  /** 键是无点的小写扩展名（`"7z"` / `"tar.gz"`）。 */
  overrides: Record<string, DoubleClickOverride>;
}

/** 解压类决策的共同字段。 */
interface ExtractDecision {
  dest: string;
  conflict: ConflictSetting;
  encoding: EncodingSetting;
  openFolderAfter: boolean;
}

/** 解析结果；`ask` 与 `extract` 同形，只差是否需要先确认。 */
export type DoubleClickDecision =
  | { kind: "open" }
  | ({ kind: "extract" } & ExtractDecision)
  | ({ kind: "ask" } & ExtractDecision)
  | { kind: "none" };

/** 受支持的归档扩展名（不带前导点、小写）。 */
const ARCHIVE_EXTENSIONS: readonly string[] = [
  "zip",
  "tar",
  "tgz",
  "tar.gz",
  "gz",
  "bz2",
  "tar.bz2",
  "tbz2",
  "xz",
  "tar.xz",
  "txz",
  "zst",
  "tar.zst",
  "7z",
  "rar",
];

/** 按长度降序，保证 `tar.gz` 先于 `gz` 命中。 */
const EXTENSIONS_BY_LENGTH: readonly string[] = [...ARCHIVE_EXTENSIONS].sort(
  (a, b) => b.length - a.length,
);

/** 默认动作：只打开列表，不写磁盘。 */
export function createDefaultDoubleClick(): DoubleClickSettings {
  return {
    defaultAction: "open",
    params: {
      destination: "{archive_dir}",
      conflict: "overwrite",
      encoding: "auto",
      openFolderAfter: true,
    },
    overrides: {},
  };
}

/** 拆成目录与文件名；目录保留结尾分隔符，盘符根拼成 `C:\\`。 */
function splitName(path: string): { dir: string; name: string } {
  const trimmed = path.replace(/[\\/]+$/, "");
  const index = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  if (index < 0) {
    return { dir: "", name: trimmed };
  }

  const separator = trimmed[index];
  const parent = trimmed.slice(0, index);
  return {
    // `C:` 只是盘符，补回分隔符才是根；POSIX 的 `/a` 同理。
    dir: parent === "" || /^[A-Za-z]:$/.test(parent) ? parent + separator : parent,
    name: trimmed.slice(index + 1),
  };
}

/** 命中受支持后缀时返回它，否则返回最后一段扩展名；无点返回空串。 */
export function extensionKey(archivePath: string): string {
  const { name } = splitName(archivePath);
  const lower = name.toLowerCase();
  const supported = EXTENSIONS_BY_LENGTH.find((extension) =>
    lower.endsWith(`.${extension}`),
  );
  if (supported !== undefined) {
    return supported;
  }

  const dot = lower.lastIndexOf(".");
  return dot > 0 ? lower.slice(dot + 1) : "";
}

/** 去掉受支持的最大后缀；没有受支持后缀时只去掉最后一段扩展名。 */
function archiveStem(name: string): string {
  const lower = name.toLowerCase();
  const supported = EXTENSIONS_BY_LENGTH.find((extension) =>
    lower.endsWith(`.${extension}`),
  );
  if (supported !== undefined) {
    return name.slice(0, name.length - supported.length - 1);
  }

  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/** 按 `base` 自己的分隔符拼一段。 */
function joinPath(base: string, leaf: string): string {
  if (base.endsWith("\\") || base.endsWith("/")) {
    return base + leaf;
  }
  return base + (base.includes("\\") ? "\\" : "/") + leaf;
}

/**
 * 展开目标模板。
 *
 * 已知占位符：`{archive_dir}`、`{archive_name}`、`{archive_stem}`、
 * `{user_downloads}`；未知占位符原样保留，避免把用户写错的模板悄悄吞掉。
 */
export function expandDestination(
  template: string,
  archivePath: string,
  downloads: string,
): string {
  const { dir, name } = splitName(archivePath);
  const values: Record<string, string> = {
    archive_dir: dir,
    archive_name: name,
    archive_stem: archiveStem(name),
    user_downloads: downloads,
  };

  return template.replace(/\{([A-Za-z_]+)\}/g, (match, key: string) =>
    Object.prototype.hasOwnProperty.call(values, key) ? values[key] : match,
  );
}

/**
 * 把设置与归档路径解析成一次决策。
 *
 * `downloads` 解析不到时（空串）回退到归档所在目录，绝不生成相对路径。
 * 模板被清空时同样回退，保证 `dest` 始终是绝对路径。
 */
export function resolveDoubleClick(
  settings: DoubleClickSettings,
  archivePath: string,
  downloads: string,
): DoubleClickDecision {
  const action =
    settings.overrides[extensionKey(archivePath)]?.action ?? settings.defaultAction;
  if (action === "open") {
    return { kind: "open" };
  }
  if (action === "none") {
    return { kind: "none" };
  }

  const { dir, name } = splitName(archivePath);
  const effectiveDownloads = downloads.trim() === "" ? dir : downloads;
  const expanded = expandDestination(
    settings.params.destination,
    archivePath,
    effectiveDownloads,
  ).trim();
  let dest = expanded === "" ? dir : expanded;
  if (action === "extract_to_folder") {
    dest = joinPath(dest, archiveStem(name));
  }

  const decision: ExtractDecision = {
    dest,
    conflict: settings.params.conflict,
    encoding: settings.params.encoding,
    openFolderAfter: settings.params.openFolderAfter,
  };
  return action === "ask"
    ? { kind: "ask", ...decision }
    : { kind: "extract", ...decision };
}
