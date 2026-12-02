/**
 * 修改时间的时区语义，与 Rust 侧 `MtimeKind` 的 snake_case 序列化结果一致。
 * - `unix`：UTC 绝对时刻，按本机时区展示。
 * - `wall_clock`：无时区的本地墙钟时间，按 UTC 展示以保持原值不变。
 */
export type MtimeKind = "unix" | "wall_clock";

/**
 * 归档条目，与 Rust 侧 `zex_core::Entry` 的序列化结果一一对应。
 * 路径已在后端解码并校验，前端只负责展示。
 */
export interface Entry {
  path: string;
  /** 解压后大小；单文件压缩流无法廉价得知时为 null。 */
  size: number | null;
  compressed: number | null;
  mtime: number | null;
  mtime_kind: MtimeKind;
  is_dir: boolean;
  encrypted: boolean;
}

/**
 * Tauri 命令层返回的错误 DTO。
 * `kind` 是 `ErrorKind` 的变体名，界面用 `errors.<kind>` 查文案。
 */
export interface ArchiveErrorDto {
  kind: string;
  entry: string | null;
}
