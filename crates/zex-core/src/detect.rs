//! 通过魔数（magic bytes）探测归档格式。
//!
//! [`detect`] 只读取调用方给出的文件头部缓冲区，不做任何 I/O。缓冲区至少要有
//! 8 字节才进行魔数判断；tar 与 ISO 9660 的签名位于更深的偏移，需要更长的缓冲区。

/// 探测支持的归档格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// ZIP 及其衍生容器（docx、jar 等）。
    Zip,
    /// POSIX tar（含 ustar 扩展）。
    Tar,
    /// RAR 4.x。
    Rar4,
    /// RAR 5.x 及以后。
    Rar5,
    /// 7-Zip。
    SevenZ,
    /// gzip。
    Gzip,
    /// bzip2。
    Bzip2,
    /// xz。
    Xz,
    /// Zstandard。
    Zstd,
    /// ISO 9660 光盘镜像。
    Iso,
}

/// 判断偏移 0 处魔数所需的最短缓冲区长度。
const MIN_MAGIC_LEN: usize = 8;

/// 位于偏移 0 的魔数表，按顺序匹配。
const MAGICS: &[(&[u8], Format)] = &[
    (b"PK\x03\x04", Format::Zip),
    (b"PK\x05\x06", Format::Zip),
    (b"PK\x07\x08", Format::Zip),
    (b"Rar!\x1a\x07\x01\x00", Format::Rar5),
    (b"Rar!\x1a\x07\x00", Format::Rar4),
    (b"7z\xbc\xaf\x27\x1c", Format::SevenZ),
    (b"\x1f\x8b", Format::Gzip),
    (b"BZh", Format::Bzip2),
    (b"\xfd7zXZ\x00", Format::Xz),
    (b"\x28\xb5\x2f\xfd", Format::Zstd),
];

/// `ustar` 签名的偏移。
const TAR_OFFSET: usize = 257;
/// ISO 9660 主卷描述符中 `CD001` 签名的偏移。
const ISO_OFFSET: usize = 0x8001;

const TAR_MAGIC: &[u8] = b"ustar";
const ISO_MAGIC: &[u8] = b"CD001";

/// 根据文件头部字节探测归档格式。
///
/// `head` 是文件起始处的一段字节：少于 8 字节时返回 `None`；tar 需要至少
/// 262 字节，ISO 9660 需要至少 `0x8006` 字节。无法识别时返回 `None`。
pub fn detect(head: &[u8]) -> Option<Format> {
    if head.len() < MIN_MAGIC_LEN {
        return None;
    }

    for &(magic, format) in MAGICS {
        if head.starts_with(magic) {
            return Some(format);
        }
    }

    if head.get(ISO_OFFSET..ISO_OFFSET + ISO_MAGIC.len()) == Some(ISO_MAGIC) {
        return Some(Format::Iso);
    }

    if head.get(TAR_OFFSET..TAR_OFFSET + TAR_MAGIC.len()) == Some(TAR_MAGIC) {
        return Some(Format::Tar);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_zip() {
        assert_eq!(detect(b"PK\x03\x04rest"), Some(Format::Zip));
    }

    #[test]
    fn detects_rarr5() {
        assert_eq!(detect(b"Rar!\x1a\x07\x01\x00"), Some(Format::Rar5));
    }

    #[test]
    fn detects_tar_by_ustar_at_257() {
        let mut buf = vec![0u8; 512];
        buf[257..262].copy_from_slice(b"ustar");
        assert_eq!(detect(&buf), Some(Format::Tar));
    }

    #[test]
    fn short_buffer_is_not_tar() {
        let mut buf = vec![0u8; 200];
        buf[100..105].copy_from_slice(b"ustar");
        assert_eq!(detect(&buf), None);
    }

    #[test]
    fn unknown_returns_none() {
        assert_eq!(detect(b"hello world"), None);
    }
}
