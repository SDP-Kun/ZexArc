//! 归档读取器的统一接口。
//!
//! 各格式的读取器实现本 trait，把格式特有的原始字节转换为平台无关的
//! [`Entry`]、[`ArcPath`] 与结构化 [`ArchiveError`]。
//!
//! 除逐条随机读取外，[`ArchiveReader::stream_entries`] 提供单遍顺序解压入口：
//! 顺序流格式（tar 链、固体 7z、固体 RAR）只需扫描 / 解码一次，不再为每个
//! 条目从头重扫，避免全量解压的 O(N²) 退化。

use std::io::{self, Write};

use crate::entry::Entry;
use crate::error::ArchiveError;
use crate::path::ArcPath;
use crate::progress::CancelToken;

/// 默认实现的固定缓冲区大小；单条条目的数据按此大小分块写入 sink。
const SINK_BUFFER: usize = 64 * 1024;

/// 解压条目内容的接收器。
///
/// `begin_entry` / `end_entry` 成对包裹一个条目的数据，`write` 在两者之间被
/// 调用。实现方负责冲突处理、限额、取消与目标文件写入等策略。
pub trait EntrySink {
    /// 开始处理一个条目。
    fn begin_entry(&mut self, entry: &Entry) -> Result<(), ArchiveError>;

    /// 写入条目的一段解压数据。
    fn write(&mut self, data: &[u8]) -> Result<(), ArchiveError>;

    /// 结束当前条目。
    fn end_entry(&mut self) -> Result<(), ArchiveError>;

    /// 是否需要该条目的内容。默认全部需要。
    ///
    /// 调用方（例如解压管线）只选取归档中的部分条目时返回 `false`，读取器
    /// 可以据此跳过数据读取；顺序流格式仍须解码经过该条目以推进共享流。
    fn wants_entry(&self, _entry: &Entry) -> bool {
        true
    }
}

/// 把 [`EntrySink`] 适配为 [`std::io::Write`]。
///
/// 数据先进入固定 64 KiB 缓冲，再交给 sink，避免默认实现把整条条目缓存在
/// 内存中。sink 返回的 [`ArchiveError`] 会被保存下来，调用方在读取器返回后
/// 通过 [`SinkWriter::finish`] 取回原始错误（读取器通常只能传播
/// [`std::io::Error`]，无法保留错误类别）。
pub struct SinkWriter<'a> {
    sink: &'a mut dyn EntrySink,
    buffer: Vec<u8>,
    error: Option<ArchiveError>,
}

impl<'a> SinkWriter<'a> {
    /// 创建一个写入器。
    pub fn new(sink: &'a mut dyn EntrySink) -> Self {
        Self {
            sink,
            buffer: Vec::with_capacity(SINK_BUFFER),
            error: None,
        }
    }

    /// 冲刷剩余缓冲并返回 sink 的原始错误。
    ///
    /// 已经发生过 sink 错误时直接返回该错误，不再尝试写入。
    pub fn finish(&mut self) -> Result<(), ArchiveError> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        self.flush_buffer()
    }

    fn flush_buffer(&mut self) -> Result<(), ArchiveError> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        self.sink.write(&self.buffer)?;
        self.buffer.clear();
        Ok(())
    }

    /// 保存 sink 错误并转换为不可重试的 I/O 错误。
    fn fail(&mut self, error: ArchiveError) -> io::Error {
        let detail = error.detail.clone();
        self.error = Some(error);
        io::Error::other(detail)
    }
}

impl Write for SinkWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.error.is_some() {
            return Err(io::Error::other("sink write failed"));
        }
        // 大块数据绕过缓冲区，避免为临时切片额外复制；小块累积到固定上限。
        if buf.len() >= SINK_BUFFER {
            if let Err(error) = self.flush_buffer() {
                return Err(self.fail(error));
            }
            if let Err(error) = self.sink.write(buf) {
                return Err(self.fail(error));
            }
            return Ok(buf.len());
        }
        if self.buffer.len() + buf.len() > SINK_BUFFER {
            if let Err(error) = self.flush_buffer() {
                return Err(self.fail(error));
            }
        }
        self.buffer.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Err(error) = self.flush_buffer() {
            return Err(self.fail(error));
        }
        Ok(())
    }
}

/// 规范化解密密码：`None` 与空字符串都表示未提供。
///
/// 各格式读取器共用：`Some("")` 必须与 `None` 同义，否则「是否提供了密码」
/// 这一错误语义分流依据会被空字符串破坏（见 [`crate::error::ErrorKind`] 的
/// 密码类错误决策表）。
pub fn normalize_password(password: Option<&str>) -> Option<String> {
    password
        .filter(|password| !password.is_empty())
        .map(str::to_owned)
}

/// 归档读取器。
pub trait ArchiveReader {
    /// 设置解密密码，供后续 [`Self::read_entry`] / [`Self::stream_entries`] 使用。
    ///
    /// 密码只保存在读取器内存中、只用于解密：绝不持久化、不写日志、不放进
    /// [`ArchiveError::detail`]（`detail` 会进 stderr 日志）。`None` 与空字符串
    /// 都表示未提供密码，遇到加密内容时读取器报 [`ErrorKind::PasswordRequired`]。
    ///
    /// 默认实现为空：没有加密概念的格式（tar、单文件压缩流）保持原样，
    /// 提供的密码被忽略。支持加密的读取器必须覆写本方法。
    ///
    /// [`ErrorKind::PasswordRequired`]: crate::error::ErrorKind::PasswordRequired
    fn set_password(&mut self, password: Option<&str>) {
        let _ = password;
    }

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

    /// 本读取器是否覆写了 [`Self::stream_entries`]。
    ///
    /// 默认实现依赖 [`Self::entries`]，对只能顺序解压的格式会退化为每个条目
    /// 重扫一遍。解压管线只在返回 `true` 时使用流式入口；其余读取器保持原有
    /// 的逐条随机读取路径。
    fn supports_stream_entries(&self) -> bool {
        false
    }

    /// 按归档顺序把所有条目写入 `sink`。
    ///
    /// 默认实现先列出条目，再对每个条目执行 `begin_entry` → [`Self::read_entry`]
    /// → `end_entry`；数据经固定 64 KiB 的 [`SinkWriter`] 转发，不会把整条
    /// 条目读入内存。条目之间检查取消信号。
    fn stream_entries(
        &mut self,
        sink: &mut dyn EntrySink,
        cancel: &CancelToken,
    ) -> Result<(), ArchiveError> {
        let entries = self.entries()?;
        for entry in entries {
            cancel.check()?;
            if !sink.wants_entry(&entry) {
                continue;
            }
            sink.begin_entry(&entry)?;
            // 目录没有内容流；旧管线从不为此调用 read_entry。
            if !entry.is_dir {
                let mut writer = SinkWriter::new(sink);
                let read_result = self.read_entry(&entry.path, &mut writer);
                let write_result = writer.finish();
                drop(writer);
                // sink 错误（取消 / 限额 / 磁盘失败）优先于读取器包装出的错误。
                write_result?;
                read_result?;
            }
            sink.end_entry()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::MtimeKind;
    use crate::error::ErrorKind;

    #[derive(Default)]
    struct RecordingSink {
        entries: Vec<String>,
        data: Vec<u8>,
    }

    impl EntrySink for RecordingSink {
        fn begin_entry(&mut self, entry: &Entry) -> Result<(), ArchiveError> {
            self.entries.push(entry.path.as_str().to_owned());
            Ok(())
        }

        fn write(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
            self.data.extend_from_slice(data);
            Ok(())
        }

        fn end_entry(&mut self) -> Result<(), ArchiveError> {
            Ok(())
        }
    }

    fn entry(path: &str) -> Entry {
        Entry {
            path: ArcPath::parse(path).unwrap(),
            size: Some(0),
            compressed: None,
            mtime: None,
            mtime_kind: MtimeKind::Unix,
            is_dir: false,
            encrypted: false,
        }
    }

    #[test]
    fn sink_writer_round_trips_small_and_large_chunks() {
        let mut sink = RecordingSink::default();
        {
            let mut writer = SinkWriter::new(&mut sink);
            writer.write_all(b"small").unwrap();
            writer.write_all(&vec![b'x'; 200 * 1024]).unwrap();
            writer.finish().unwrap();
        }
        assert_eq!(sink.data.len(), 200 * 1024 + 5);
        assert_eq!(&sink.data[..5], b"small");
        assert!(sink.data[5..].iter().all(|&byte| byte == b'x'));
    }

    #[test]
    fn sink_writer_reports_original_error() {
        struct Failing;
        impl EntrySink for Failing {
            fn begin_entry(&mut self, _entry: &Entry) -> Result<(), ArchiveError> {
                Ok(())
            }
            fn write(&mut self, _data: &[u8]) -> Result<(), ArchiveError> {
                Err(ArchiveError::new(ErrorKind::LimitExceeded, "budget"))
            }
            fn end_entry(&mut self) -> Result<(), ArchiveError> {
                Ok(())
            }
        }

        let mut sink = Failing;
        let mut writer = SinkWriter::new(&mut sink);
        assert!(writer.write_all(b"data").is_ok());
        let error = writer.finish().unwrap_err();
        assert_eq!(error.kind, ErrorKind::LimitExceeded);
        assert_eq!(error.detail, "budget");
    }

    #[test]
    fn wants_entry_defaults_to_true() {
        struct All;
        impl EntrySink for All {
            fn begin_entry(&mut self, _entry: &Entry) -> Result<(), ArchiveError> {
                Ok(())
            }
            fn write(&mut self, _data: &[u8]) -> Result<(), ArchiveError> {
                Ok(())
            }
            fn end_entry(&mut self) -> Result<(), ArchiveError> {
                Ok(())
            }
        }
        assert!(All.wants_entry(&entry("a.txt")));
    }
}
