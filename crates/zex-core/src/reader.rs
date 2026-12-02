//! 归档读取器的统一接口。
//!
//! 各格式的读取器实现本 trait，把格式特有的原始字节转换为平台无关的
//! [`Entry`]、[`ArcPath`] 与结构化 [`ArchiveError`]。

use crate::entry::Entry;
use crate::error::ArchiveError;
use crate::path::ArcPath;

/// 归档读取器。
pub trait ArchiveReader {
    /// 按归档中的顺序列出全部条目。
    ///
    /// 条目路径在返回前已解码并通过 [`ArcPath`] 校验；任何一个条目路径不安全
    /// 时整个调用失败，UI 据此拒绝打开该归档。
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError>;

    /// 把指定条目的内容写入 `out`。
    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError>;

    /// 读取指定条目的全部内容。
    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError>;
}
