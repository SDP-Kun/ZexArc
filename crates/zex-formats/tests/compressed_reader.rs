use std::fs;
use std::io::Write;
use std::path::PathBuf;

use zex_core::encoding::Encoding;
use zex_core::progress::CancelToken;
use zex_core::{ArcPath, ArchiveReader, Entry, EntrySink, ErrorKind, MtimeKind};
use zex_formats::compressed_fmt::CompressedReader;

/// 记录每个条目及其完整内容；可选择在第一个条目结束后请求取消。
#[derive(Default)]
struct RecordingSink {
    entries: Vec<(String, Vec<u8>)>,
    current: String,
    data: Vec<u8>,
    cancel_after_first: Option<CancelToken>,
}

impl RecordingSink {
    fn cancelling_after_first(token: CancelToken) -> Self {
        Self {
            cancel_after_first: Some(token),
            ..Self::default()
        }
    }
}

impl EntrySink for RecordingSink {
    fn begin_entry(&mut self, entry: &Entry) -> Result<(), zex_core::ArchiveError> {
        self.current = entry.path.as_str().to_owned();
        self.data.clear();
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<(), zex_core::ArchiveError> {
        self.data.extend_from_slice(data);
        Ok(())
    }

    fn end_entry(&mut self) -> Result<(), zex_core::ArchiveError> {
        self.entries.push((
            std::mem::take(&mut self.current),
            std::mem::take(&mut self.data),
        ));
        if self.entries.len() == 1 {
            if let Some(token) = &self.cancel_after_first {
                token.cancel();
            }
        }
        Ok(())
    }
}

/// 把 `bytes` 写入临时目录下名为 `name` 的文件，返回目录句柄与路径。
///
/// 目录句柄必须存活到测试结束；文件名保持确定，便于断言单文件条目名。
fn write_temp(bytes: &[u8], name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    (dir, path)
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn bzip2(data: &[u8]) -> Vec<u8> {
    let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn xz(data: &[u8]) -> Vec<u8> {
    let mut encoder = xz2::write::XzEncoder::new(Vec::new(), 6);
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn zstd(data: &[u8]) -> Vec<u8> {
    let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 3).unwrap();
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// 用 `tar` builder 构造一个 ustar 归档。
fn make_tar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for &(name, data) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, name, data).unwrap();
    }
    builder.into_inner().unwrap()
}

/// 构造只含一个原始字节名条目的 TAR，用于制造非 UTF-8 文件名。
fn make_tar_with_raw_name(name: &[u8], data: &[u8]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(data.len() as u64);
    header.set_mode(0o644);
    header.as_old_mut().name[..name.len()].copy_from_slice(name);
    header.set_cksum();
    builder.append(&header, data).unwrap();
    builder.into_inner().unwrap()
}

#[test]
fn gzip_single_file_lists_one_entry_and_reads_bytes() {
    let (_dir, path) = write_temp(&gzip(b"hello gzip"), "sample.txt.gz");

    let mut reader = CompressedReader::open(&path).unwrap();
    assert_eq!(reader.detected_encoding(), Encoding::Utf8);

    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.path.as_str(), "sample.txt");
    // gzip 尾部 ISIZE 是可廉价读到的解压后大小提示。
    assert_eq!(entry.size, Some(b"hello gzip".len() as u64));
    // 单文件压缩流唯一的压缩大小参照是源文件长度。
    let source_len = fs::metadata(&path).unwrap().len();
    assert_eq!(entry.compressed, Some(source_len));
    assert_eq!(entry.mtime, None);
    assert_eq!(entry.mtime_kind, MtimeKind::Unix);
    assert!(!entry.is_dir);
    assert!(!entry.encrypted);

    let target = ArcPath::parse("sample.txt").unwrap();
    assert_eq!(reader.read_entry_bytes(&target).unwrap(), b"hello gzip");
}

#[test]
fn tar_gz_lists_inner_entries() {
    let tar = make_tar(&[("a.txt", b"aaa"), ("dir/b.txt", b"bbb")]);
    let (_dir, path) = write_temp(&gzip(&tar), "bundle.tar.gz");

    let mut reader = CompressedReader::open(&path).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path.as_str(), "a.txt");
    assert_eq!(entries[0].size, Some(3));
    assert_eq!(entries[1].path.as_str(), "dir/b.txt");
    assert_eq!(entries[1].size, Some(3));

    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("a.txt").unwrap())
            .unwrap(),
        b"aaa"
    );
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("dir/b.txt").unwrap())
            .unwrap(),
        b"bbb"
    );
}

#[test]
fn tar_gz_stream_entries_visits_each_entry_once_in_order() {
    let tar = make_tar(&[
        ("first.txt", b"first"),
        ("nested/second.bin", b"second"),
        ("third.txt", b"third"),
    ]);
    let (_dir, path) = write_temp(&gzip(&tar), "three.tar.gz");

    let mut reader = CompressedReader::open(&path).unwrap();
    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries
            .iter()
            .map(|(path, data)| (path.as_str(), data.as_slice()))
            .collect::<Vec<_>>(),
        [
            ("first.txt", b"first".as_slice()),
            ("nested/second.bin", b"second".as_slice()),
            ("third.txt", b"third".as_slice()),
        ]
    );
}

#[test]
fn single_file_stream_entries_decodes_the_only_entry() {
    let (_dir, path) = write_temp(&gzip(b"hello stream"), "sample.txt.gz");
    let mut reader = CompressedReader::open(&path).unwrap();

    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries,
        vec![("sample.txt".to_string(), b"hello stream".to_vec())]
    );
}

#[test]
fn stream_entries_stops_after_cancellation() {
    let tar = make_tar(&[("a.txt", b"aaa"), ("b.txt", b"bbb"), ("c.txt", b"ccc")]);
    let (_dir, path) = write_temp(&gzip(&tar), "cancel.tar.gz");
    let mut reader = CompressedReader::open(&path).unwrap();

    let token = CancelToken::new();
    let mut sink = RecordingSink::cancelling_after_first(token.clone());
    let error = reader.stream_entries(&mut sink, &token).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert_eq!(
        sink.entries,
        vec![("a.txt".to_string(), b"aaa".to_vec())],
        "entries after cancellation must not be written"
    );
}

#[test]
fn bzip2_and_xz_single_files_round_trip() {
    let payload = b"hello bzip2 and xz";

    let (_bz_dir, bz_path) = write_temp(&bzip2(payload), "notes.txt.bz2");
    let mut bz_reader = CompressedReader::open(&bz_path).unwrap();
    assert_eq!(bz_reader.entries().unwrap()[0].path.as_str(), "notes.txt");
    assert_eq!(
        bz_reader
            .read_entry_bytes(&ArcPath::parse("notes.txt").unwrap())
            .unwrap(),
        payload
    );

    let (_xz_dir, xz_path) = write_temp(&xz(payload), "notes.txt.xz");
    let mut xz_reader = CompressedReader::open(&xz_path).unwrap();
    assert_eq!(xz_reader.entries().unwrap()[0].path.as_str(), "notes.txt");
    assert_eq!(
        xz_reader
            .read_entry_bytes(&ArcPath::parse("notes.txt").unwrap())
            .unwrap(),
        payload
    );
}

#[test]
fn zstd_single_file_round_trip() {
    let payload = b"hello zstd";
    let (_dir, path) = write_temp(&zstd(payload), "sample.txt.zst");

    let mut reader = CompressedReader::open(&path).unwrap();
    assert_eq!(reader.entries().unwrap()[0].path.as_str(), "sample.txt");
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("sample.txt").unwrap())
            .unwrap(),
        payload
    );
}

#[test]
fn tar_chains_for_bzip2_xz_and_zstd_list_and_read() {
    let tar = make_tar(&[("a.txt", b"alpha"), ("nested/b.txt", b"beta")]);
    for (file_name, bytes) in [
        ("bundle.tar.bz2", bzip2(&tar)),
        ("bundle.tar.xz", xz(&tar)),
        ("bundle.tar.zst", zstd(&tar)),
    ] {
        let (_dir, path) = write_temp(&bytes, file_name);
        let mut reader = CompressedReader::open(&path).unwrap();
        let entries = reader.entries().unwrap();
        assert_eq!(entries.len(), 2, "{file_name}");
        assert_eq!(entries[0].path.as_str(), "a.txt", "{file_name}");
        assert_eq!(entries[1].path.as_str(), "nested/b.txt", "{file_name}");
        assert_eq!(
            reader
                .read_entry_bytes(&ArcPath::parse("nested/b.txt").unwrap())
                .unwrap(),
            b"beta",
            "{file_name}"
        );
    }
}

#[test]
fn gbk_tar_names_are_detected_at_open() {
    let name = encoding_rs::GBK.encode("会议记录.txt").0.into_owned();
    let tar = make_tar_with_raw_name(&name, b"x");
    let (_dir, path) = write_temp(&gzip(&tar), "gbk.tar.gz");

    let mut reader = CompressedReader::open(&path).unwrap();
    assert_eq!(reader.detected_encoding(), Encoding::Gbk);
    assert_eq!(reader.entries().unwrap()[0].path.as_str(), "会议记录.txt");
}

#[test]
fn traversal_entry_in_compressed_tar_is_rejected() {
    let tar = make_tar_with_raw_name(b"../evil.txt", b"x");
    let (_dir, path) = write_temp(&gzip(&tar), "evil.tar.gz");

    match CompressedReader::open(&path) {
        Ok(_) => panic!("compressed tar with traversal path unexpectedly opened"),
        Err(error) => assert_eq!(error.kind, ErrorKind::UnsafePath),
    }
}

#[test]
fn truncated_stream_reports_corrupt() {
    let mut bytes = gzip(&b"hello gzip, truncated before the end".repeat(16));
    bytes.truncate(bytes.len() * 2 / 3);
    let (_dir, path) = write_temp(&bytes, "cut.txt.gz");

    match CompressedReader::open(&path) {
        Ok(_) => panic!("truncated gzip unexpectedly opened"),
        Err(error) => assert_eq!(error.kind, ErrorKind::Corrupt),
    }
}

#[test]
fn truncated_tar_gz_reports_corrupt() {
    let payload = vec![b'A'; 64 * 1024];
    let tar = make_tar(&[("big.bin", payload.as_slice())]);
    let mut bytes = gzip(&tar);
    bytes.truncate(bytes.len() * 2 / 3);
    let (_dir, path) = write_temp(&bytes, "cut.tar.gz");

    match CompressedReader::open(&path) {
        Ok(_) => panic!("truncated tar.gz unexpectedly opened"),
        Err(error) => assert_eq!(error.kind, ErrorKind::Corrupt),
    }
}

#[test]
fn plain_file_is_unsupported() {
    let (_dir, path) = write_temp(b"not a compressed stream", "plain.txt");

    match CompressedReader::open(&path) {
        Ok(_) => panic!("plain file unexpectedly opened"),
        Err(error) => assert_eq!(error.kind, ErrorKind::Unsupported),
    }
}

#[test]
fn streams_from_external_implementations_decode() {
    // 以下字节分别由 Python 3.14 的 gzip / bz2 / lzma / compression.zstd
    // 生成，用于验证解码后端与成熟实现的互操作性。
    let cases: &[(&str, &[u8], &[u8])] = &[
        (
            "gzip.txt.gz",
            &[
                0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xff, 0xcb, 0x48, 0xcd, 0xc9,
                0xc9, 0x57, 0x48, 0xaf, 0xca, 0x2c, 0x50, 0xc8, 0xcc, 0x2b, 0x49, 0x2d, 0xca, 0x2f,
                0x00, 0x00, 0x70, 0x4d, 0x5a, 0x4d, 0x12, 0x00, 0x00, 0x00,
            ],
            b"hello gzip interop",
        ),
        (
            "bzip2.txt.bz2",
            &[
                0x42, 0x5a, 0x68, 0x39, 0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0xb1, 0x9b, 0x16, 0xa4,
                0x00, 0x00, 0x03, 0x19, 0x80, 0x40, 0x00, 0x10, 0x00, 0x12, 0x65, 0xd4, 0x10, 0x20,
                0x00, 0x22, 0x13, 0x68, 0x13, 0xd4, 0xf5, 0x08, 0x06, 0x80, 0x36, 0x3a, 0x2f, 0xc0,
                0x2d, 0x27, 0x8a, 0x0c, 0xa5, 0xf1, 0x77, 0x24, 0x53, 0x85, 0x09, 0x0b, 0x19, 0xb1,
                0x6a, 0x40,
            ],
            b"hello bzip2 interop",
        ),
        (
            "xz.txt.xz",
            &[
                0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00, 0x00, 0x04, 0xe6, 0xd6, 0xb4, 0x46, 0x02, 0x00,
                0x21, 0x01, 0x16, 0x00, 0x00, 0x00, 0x74, 0x2f, 0xe5, 0xa3, 0x01, 0x00, 0x1c, 0x68,
                0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x78, 0x7a, 0x20, 0x69, 0x6e, 0x74, 0x65, 0x72, 0x6f,
                0x70, 0x20, 0x66, 0x72, 0x6f, 0x6d, 0x20, 0x6c, 0x69, 0x62, 0x6c, 0x7a, 0x6d, 0x61,
                0x00, 0x00, 0x00, 0x00, 0x4e, 0xa5, 0x61, 0x62, 0x9f, 0x0c, 0x9e, 0x4d, 0x00, 0x01,
                0x35, 0x1d, 0x44, 0x1b, 0xb1, 0xe1, 0x1f, 0xb6, 0xf3, 0x7d, 0x01, 0x00, 0x00, 0x00,
                0x00, 0x04, 0x59, 0x5a,
            ],
            b"hello xz interop from liblzma",
        ),
        (
            "zstd.txt.zst",
            &[
                0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x1e, 0xf1, 0x00, 0x00, 0x68, 0x65, 0x6c, 0x6c, 0x6f,
                0x20, 0x7a, 0x73, 0x74, 0x64, 0x20, 0x69, 0x6e, 0x74, 0x65, 0x72, 0x6f, 0x70, 0x20,
                0x66, 0x72, 0x6f, 0x6d, 0x20, 0x70, 0x79, 0x74, 0x68, 0x6f, 0x6e,
            ],
            b"hello zstd interop from python",
        ),
    ];

    for &(file_name, bytes, expected) in cases {
        let (_dir, path) = write_temp(bytes, file_name);
        let mut reader = CompressedReader::open(&path).unwrap();
        let stem = path.file_stem().unwrap().to_string_lossy();
        assert_eq!(reader.entries().unwrap()[0].path.as_str(), stem);
        assert_eq!(
            reader
                .read_entry_bytes(&ArcPath::parse(&stem).unwrap())
                .unwrap(),
            expected,
            "{file_name}"
        );
    }
}
