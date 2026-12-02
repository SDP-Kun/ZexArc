/**
 * 归档条目，与 Rust 侧 `zex_core::Entry` 的序列化结果一一对应。
 * 路径已在后端解码并校验，前端只负责展示。
 */
export interface Entry {
  path: string;
  size: number;
  compressed: number | null;
  mtime: number | null;
  is_dir: boolean;
  encrypted: boolean;
}
