//! 归档条目。

use crate::path::ArcPath;

/// 修改时间所采用的时区语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MtimeKind {
    /// Unix 时间戳，即 UTC 绝对时刻。
    Unix,
    /// 无时区的本地墙钟时间。
    ///
    /// 数值本身仍按 Unix 秒存储，但只表示「把该墙钟当作 UTC 读出」的结果；
    /// 展示时必须按 UTC 格式化，不能再叠加本机时区偏移。
    WallClock,
}

/// 归档中的一个条目。
#[derive(Debug, Clone, serde::Serialize)]
pub struct Entry {
    /// 已解码、已校验的归档内部路径。
    pub path: ArcPath,
    /// 解压后的大小（字节）。
    ///
    /// 单文件压缩流等无法在打开时廉价得知真实大小的场景为 `None`；此时
    /// 解包层仍会按实际写出的字节数执行限额。
    pub size: Option<u64>,
    /// 压缩后的大小（字节），未知时为 `None`。
    pub compressed: Option<u64>,
    /// 修改时间（Unix 时间戳，秒）。
    pub mtime: Option<i64>,
    /// [`Self::mtime`] 的时区语义。
    pub mtime_kind: MtimeKind,
    /// 是否为目录。
    pub is_dir: bool,
    /// 是否加密。
    pub encrypted: bool,
}
