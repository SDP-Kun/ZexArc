//! 归档条目。

use crate::path::ArcPath;

/// 归档中的一个条目。
#[derive(Debug, Clone, serde::Serialize)]
pub struct Entry {
    /// 已解码、已校验的归档内部路径。
    pub path: ArcPath,
    /// 解压后的大小（字节）。
    pub size: u64,
    /// 压缩后的大小（字节），未知时为 `None`。
    pub compressed: Option<u64>,
    /// 修改时间（Unix 时间戳，秒）。
    pub mtime: Option<i64>,
    /// 是否为目录。
    pub is_dir: bool,
    /// 是否加密。
    pub encrypted: bool,
}
