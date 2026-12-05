//! 各归档格式的读取实现。
//!
//! 每个格式在独立模块中实现 [`zex_core::ArchiveReader`]，并自行负责该格式的
//! 原始字节（文件名编码等）到平台无关模型的转换。

pub mod compressed_fmt;
pub mod rar_fmt;
pub mod sevenz_fmt;
pub mod tar_fmt;
pub mod write;
pub mod zip_fmt;
