use std::io::{Cursor, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

use sevenz_rust2::encoder_options::AesEncoderOptions;
use sevenz_rust2::{
    Archive, ArchiveEntry, ArchiveWriter, EncoderMethod, NtTime, Password, SourceReader,
};
use zex_core::encoding::Encoding;
use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, NoopProgress};
use zex_core::{ArcPath, ArchiveReader, Entry, EntrySink, ErrorKind, MtimeKind};
use zex_formats::sevenz_fmt::SevenZReader;

/// 记录流式解压收到的条目与内容。
#[derive(Default)]
struct RecordingSink {
    entries: Vec<(String, Vec<u8>)>,
    current: String,
    data: Vec<u8>,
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
        Ok(())
    }
}

fn write_temp(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(bytes).unwrap();
    f.as_file().sync_all().unwrap();
    f
}

/// 用 `sevenz-rust2` 的 writer 构造一个普通（非固体）7z 归档。
fn make_7z(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    for (name, data) in entries {
        writer
            .push_archive_entry(
                ArchiveEntry::new_file(name),
                Some(Cursor::new(data.to_vec())),
            )
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// 构造一个只加密内容、不加密头的 7z 归档，使条目元数据仍可读取。
fn make_encrypted_7z(name: &str, data: &[u8]) -> Vec<u8> {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer.set_content_methods(vec![
        AesEncoderOptions::new("secret".into()).into(),
        EncoderMethod::LZMA2.into(),
    ]);
    writer.set_encrypt_header(false);
    writer
        .push_archive_entry(
            ArchiveEntry::new_file(name),
            Some(Cursor::new(data.to_vec())),
        )
        .unwrap();
    writer.finish().unwrap().into_inner()
}

/// 构造头加密（`-mhe`）的 7z 归档：连条目表都需要密码。
fn make_header_encrypted_7z(name: &str, data: &[u8]) -> Vec<u8> {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer.set_content_methods(vec![
        AesEncoderOptions::new("secret".into()).into(),
        EncoderMethod::LZMA2.into(),
    ]);
    writer.set_encrypt_header(true);
    writer
        .push_archive_entry(
            ArchiveEntry::new_file(name),
            Some(Cursor::new(data.to_vec())),
        )
        .unwrap();
    writer.finish().unwrap().into_inner()
}

/// 构造混合归档：第一个块未加密，第二个块使用 AES 加密。
fn make_mixed_7z(plain: &[u8], secret: &[u8]) -> Vec<u8> {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer.set_encrypt_header(false);
    writer
        .push_archive_entry(
            ArchiveEntry::new_file("plain.txt"),
            Some(Cursor::new(plain.to_vec())),
        )
        .unwrap();
    writer.set_content_methods(vec![
        AesEncoderOptions::new("secret".into()).into(),
        EncoderMethod::LZMA2.into(),
    ]);
    writer
        .push_archive_entry(
            ArchiveEntry::new_file("secret.txt"),
            Some(Cursor::new(secret.to_vec())),
        )
        .unwrap();
    writer.finish().unwrap().into_inner()
}

/// 生成确定性的伪随机字节，避免压缩后数据过小导致损坏位置难以定位。
fn pseudo_random(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

/// 破坏归档唯一 packed stream 约 75% 处的字节。
///
/// 固体块的前半部分对应首个条目、后半部分对应后续条目；损坏点落在后段，
/// 因此只解压首条目时应成功，继续解码后续条目时必须报错。
fn corrupt_packed_tail(bytes: &mut [u8]) {
    let packed = {
        let mut cursor = Cursor::new(&bytes[..]);
        let archive = Archive::read(&mut cursor, &Password::empty()).unwrap();
        assert_eq!(archive.pack_sizes().len(), 1, "fixture must have one block");
        let start = 32 + archive.pack_pos() as usize; // 32 字节签名头
        let len = archive.pack_sizes()[0] as usize;
        start..start + len
    };
    let offset = packed.start + packed.len() * 3 / 4;
    bytes[offset] ^= 0xFF;
}

fn extract_options(dest: &Path) -> ExtractOptions {
    ExtractOptions {
        dest: dest.to_path_buf(),
        conflict: ConflictPolicy::Overwrite,
        password: None,
        limits: Limits::default(),
        preserve_mtime: false,
        encoding: zex_core::encoding::EncodingHint::Auto,
    }
}

/// 把多个条目压进同一个固体块。
fn make_solid_7z(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    let archive_entries: Vec<ArchiveEntry> = entries
        .iter()
        .map(|(name, _)| ArchiveEntry::new_file(name))
        .collect();
    let readers: Vec<SourceReader<Cursor<Vec<u8>>>> = entries
        .iter()
        .map(|(_, data)| SourceReader::new(Cursor::new(data.to_vec())))
        .collect();
    writer
        .push_archive_entries(archive_entries, readers)
        .unwrap();
    writer.finish().unwrap().into_inner()
}

#[test]
fn lists_7z_entries_in_order() {
    let f = write_temp(&make_7z(&[("a.txt", b"aaa"), ("dir/b.bin", &[0u8; 10])]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    assert_eq!(reader.detected_encoding(), Encoding::Utf8);

    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path.as_str(), "a.txt");
    assert_eq!(entries[0].size, Some(3));
    assert!(!entries[0].is_dir);
    assert!(!entries[0].encrypted);
    assert_eq!(entries[1].path.as_str(), "dir/b.bin");
    assert_eq!(entries[1].size, Some(10));
}

#[test]
fn reads_7z_entry_bytes() {
    let f = write_temp(&make_7z(&[("a.txt", b"hello"), ("dir/b.bin", &[7u8; 32])]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    assert_eq!(reader.entries().unwrap().len(), 2);

    // 每次读取都重新打开归档；连续读取两个条目验证扫描后状态正确。
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("a.txt").unwrap())
            .unwrap(),
        b"hello"
    );
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("dir/b.bin").unwrap())
            .unwrap(),
        vec![7u8; 32]
    );
}

#[test]
fn truncated_7z_reports_corrupt() {
    let full = make_7z(&[("a.txt", b"hello world")]);
    let cut = full.len() / 2;
    assert!(cut > 40, "archive too small to truncate meaningfully");
    let f = write_temp(&full[..cut]);

    assert!(matches!(
        SevenZReader::open(f.path()),
        Err(error) if error.kind == ErrorKind::Corrupt
    ));
}

#[test]
fn encrypted_7z_entry_read_requires_password() {
    let f = write_temp(&make_encrypted_7z("secret.txt", b"top secret"));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "secret.txt");
    assert!(entries[0].encrypted);

    let error = reader
        .read_entry_bytes(&ArcPath::parse("secret.txt").unwrap())
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::PasswordRequired);
    assert_eq!(error.entry.as_deref(), Some("secret.txt"));
}

#[test]
fn reads_plain_entry_before_encrypted_block() {
    let f = write_temp(&make_mixed_7z(b"readable plain data", b"top secret"));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path.as_str(), "plain.txt");
    assert!(!entries[0].encrypted);
    assert_eq!(entries[1].path.as_str(), "secret.txt");
    assert!(entries[1].encrypted);

    // 只解码目标块：后面的加密块不能被构建，否则空密码会返回需要密码。
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("plain.txt").unwrap())
            .unwrap(),
        b"readable plain data"
    );
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("secret.txt").unwrap())
            .unwrap_err()
            .kind,
        ErrorKind::PasswordRequired
    );
}

#[test]
fn header_encrypted_7z_cannot_be_listed() {
    let f = write_temp(&make_header_encrypted_7z("secret.txt", b"top secret"));

    let Err(error) = SevenZReader::open(f.path()) else {
        panic!("header-encrypted 7z must not list entries without a password");
    };
    assert_eq!(error.kind, ErrorKind::PasswordRequired);
}

#[test]
fn listing_beyond_entry_cap_reports_limit_exceeded() {
    let f = write_temp(&make_7z(&[("a.txt", b"a"), ("b.txt", b"b")]));
    let limits = Limits {
        max_entries: 1,
        ..Limits::default()
    };

    match SevenZReader::open_with_limits(f.path(), &limits) {
        Ok(_) => panic!("7z listing exceeded the entry cap but still opened"),
        Err(error) => assert_eq!(error.kind, ErrorKind::LimitExceeded),
    }
}

#[test]
fn solid_block_reports_sizes_without_per_entry_compressed_size() {
    let first = b"first entry in the solid block";
    let second = b"second entry in the same solid block";
    let f = write_temp(&make_solid_7z(&[
        ("one.txt", first.as_slice()),
        ("two.bin", second.as_slice()),
    ]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].size, Some(first.len() as u64));
    assert_eq!(entries[1].size, Some(second.len() as u64));
    // 固体块的首个条目只带整块的 packed size，不能当作条目级压缩大小。
    assert_eq!(entries[0].compressed, None);
    assert_eq!(entries[1].compressed, None);

    // 块内顺序读取：读取第二个条目时先排空第一个条目。
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("one.txt").unwrap())
            .unwrap(),
        first
    );
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("two.bin").unwrap())
            .unwrap(),
        second
    );
}

#[test]
fn streams_solid_entries_in_order() {
    let first = b"first entry in the solid block";
    let second = b"second entry in the same solid block";
    let f = write_temp(&make_solid_7z(&[
        ("one.txt", first.as_slice()),
        ("two.bin", second.as_slice()),
    ]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    reader.entries().unwrap();
    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries,
        vec![
            ("one.txt".to_string(), first.to_vec()),
            ("two.bin".to_string(), second.to_vec()),
        ]
    );
}

#[test]
fn streams_directory_entries_with_zero_bytes() {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer
        .push_archive_entry(ArchiveEntry::new_directory("dir"), None::<Cursor<Vec<u8>>>)
        .unwrap();
    writer
        .push_archive_entry(
            ArchiveEntry::new_file("dir/a.txt"),
            Some(Cursor::new(b"inside".to_vec())),
        )
        .unwrap();
    let f = write_temp(&writer.finish().unwrap().into_inner());

    let mut reader = SevenZReader::open(f.path()).unwrap();
    reader.entries().unwrap();
    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries,
        vec![
            ("dir".to_string(), Vec::new()),
            ("dir/a.txt".to_string(), b"inside".to_vec()),
        ]
    );
}

#[test]
fn selective_extract_skips_corrupt_tail() {
    let first = pseudo_random(16 * 1024, 1);
    let second = pseudo_random(16 * 1024, 2);
    let mut bytes = make_solid_7z(&[("one.bin", &first), ("two.bin", &second)]);
    corrupt_packed_tail(&mut bytes);
    let f = write_temp(&bytes);

    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out");
    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    let only_first = vec![entries[0].clone()];
    let report = extract(
        &mut reader,
        &only_first,
        &extract_options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 1);
    assert_eq!(std::fs::read(dest.join("one.bin")).unwrap(), first);

    // 对照：完整解压必须命中损坏的尾部，证明 fixture 的损坏是真实有效的。
    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    let dest_all = dir.path().join("all");
    let error = extract(
        &mut reader,
        &entries,
        &extract_options(&dest_all),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Corrupt,
        "corruption must be real: {}",
        error.detail
    );
    assert!(!dest_all.exists());
}

#[test]
fn selective_extract_skips_unwanted_corrupt_stream_before_wanted_empty() {
    let first = pseudo_random(16 * 1024, 7);
    let corrupt = pseudo_random(16 * 1024, 8);
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    let archive_entries = vec![
        ArchiveEntry::new_file("one.bin"),
        ArchiveEntry::new_file("two.bin"),
        ArchiveEntry::new_directory("empty-dir"),
    ];
    let readers = vec![
        SourceReader::new(Cursor::new(first.clone())),
        SourceReader::new(Cursor::new(corrupt)),
        SourceReader::new(Cursor::new(Vec::<u8>::new())),
    ];
    writer
        .push_archive_entries(archive_entries, readers)
        .unwrap();
    let mut bytes = writer.finish().unwrap().into_inner();
    corrupt_packed_tail(&mut bytes);
    let f = write_temp(&bytes);

    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out");
    let mut reader = SevenZReader::open(f.path()).unwrap();
    let selected: Vec<_> = reader
        .entries()
        .unwrap()
        .into_iter()
        .filter(|entry| matches!(entry.path.as_str(), "one.bin" | "empty-dir"))
        .collect();
    assert_eq!(selected.len(), 2);

    // 停止点是最后一个请求的流条目（one.bin），而不是其后的目录；
    // 因此中间未请求且损坏的 two.bin 不会被排空 / 校验。
    let report = extract(
        &mut reader,
        &selected,
        &extract_options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 2);
    assert_eq!(std::fs::read(dest.join("one.bin")).unwrap(), first);
    assert!(dest.join("empty-dir").is_dir());
    assert!(!dest.join("two.bin").exists());
}

#[test]
fn duplicate_paths_keep_first_and_skip_corrupt_tail() {
    let good = pseudo_random(16 * 1024, 3);
    let evil = pseudo_random(16 * 1024, 4);
    let mut bytes = make_solid_7z(&[("same.txt", &good), ("same.txt", &evil)]);
    corrupt_packed_tail(&mut bytes);
    let f = write_temp(&bytes);

    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out");
    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);

    let report = extract(
        &mut reader,
        &entries,
        &extract_options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 1);
    assert_eq!(std::fs::read(dest.join("same.txt")).unwrap(), good);
}

#[test]
fn no_stream_only_selection_ignores_corrupt_block() {
    let first = pseudo_random(16 * 1024, 5);
    let second = pseudo_random(16 * 1024, 6);
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    let archive_entries = vec![
        ArchiveEntry::new_file("one.bin"),
        ArchiveEntry::new_directory("empty-dir"),
        ArchiveEntry::new_file("two.bin"),
    ];
    let readers = vec![
        SourceReader::new(Cursor::new(first)),
        SourceReader::new(Cursor::new(Vec::<u8>::new())),
        SourceReader::new(Cursor::new(second)),
    ];
    writer
        .push_archive_entries(archive_entries, readers)
        .unwrap();
    let mut bytes = writer.finish().unwrap().into_inner();
    corrupt_packed_tail(&mut bytes);
    let f = write_temp(&bytes);

    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out");
    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    let only_dir = vec![entries[1].clone()];
    assert!(only_dir[0].is_dir);

    // 目录位于固体块内部，但不需要解码块；损坏的压缩数据不应被触碰。
    let report = extract(
        &mut reader,
        &only_dir,
        &extract_options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(report.written, 1);
    assert!(dest.join("empty-dir").is_dir());
}

#[test]
fn chinese_names_round_trip() {
    let content = "中文内容".as_bytes();
    let f = write_temp(&make_7z(&[("报告/中文.txt", content)]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    assert_eq!(reader.detected_encoding(), Encoding::Utf8);

    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "报告/中文.txt");
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("报告/中文.txt").unwrap())
            .unwrap(),
        content
    );
}

#[test]
fn mtime_is_unix_seconds() {
    let mut entry = ArchiveEntry::new_file("stamped.txt");
    entry.has_last_modified_date = true;
    entry.last_modified_date =
        NtTime::try_from(SystemTime::UNIX_EPOCH + Duration::from_secs(1_704_067_200)).unwrap();

    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer
        .push_archive_entry(entry, Some(Cursor::new(b"x".to_vec())))
        .unwrap();
    let f = write_temp(&writer.finish().unwrap().into_inner());

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries[0].mtime, Some(1_704_067_200));
    assert_eq!(entries[0].mtime_kind, MtimeKind::Unix);
}

#[test]
fn lists_directory_entry() {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer
        .push_archive_entry(ArchiveEntry::new_directory("dir"), None::<Cursor<Vec<u8>>>)
        .unwrap();
    writer
        .push_archive_entry(
            ArchiveEntry::new_file("dir/a.txt"),
            Some(Cursor::new(b"inside".to_vec())),
        )
        .unwrap();
    let f = write_temp(&writer.finish().unwrap().into_inner());

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].is_dir);
    assert_eq!(entries[0].path.as_str(), "dir");
    assert_eq!(entries[0].size, Some(0));
    assert!(!entries[1].is_dir);
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("dir/a.txt").unwrap())
            .unwrap(),
        b"inside"
    );
}

#[test]
fn traversal_entry_is_rejected() {
    let f = write_temp(&make_7z(&[("../evil.txt", b"x")]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let error = reader.entries().unwrap_err();
    assert_eq!(error.kind, ErrorKind::UnsafePath);
}

#[test]
fn oversized_next_header_reports_corrupt() {
    // 32 字节起始头：签名 + 版本 + 有效 CRC + 偏移 0 + 超大 next-header 大小。
    let mut header = [0u8; 32];
    header[..6].copy_from_slice(b"7z\xBC\xAF\x27\x1C");
    header[6] = 0;
    header[7] = 4;
    header[12..20].copy_from_slice(&0u64.to_le_bytes());
    let huge = 64 * 1024 * 1024u64 + 1;
    header[20..28].copy_from_slice(&huge.to_le_bytes());
    let crc = crc32fast::hash(&header[12..32]);
    header[8..12].copy_from_slice(&crc.to_le_bytes());

    let f = write_temp(&header);
    let Err(error) = SevenZReader::open(f.path()) else {
        panic!("oversized next header must be rejected");
    };
    assert_eq!(error.kind, ErrorKind::Corrupt);
    assert!(
        error.detail.contains("too large"),
        "unexpected detail: {}",
        error.detail
    );
}

#[test]
fn zero_start_header_crc_with_nonzero_fields_reports_corrupt() {
    // 起始头 CRC 为 0，但后 20 字节非零且声明了超大的 next-header 大小。
    // 依赖可能把这种头部当作常规头部用 CRC 0 校验，必须在预校验阶段拒绝。
    let mut header = [0u8; 32];
    header[..6].copy_from_slice(b"7z\xBC\xAF\x27\x1C");
    header[6] = 0;
    header[7] = 4;
    let huge = 64 * 1024 * 1024u64 + 1;
    header[20..28].copy_from_slice(&huge.to_le_bytes());

    let f = write_temp(&header);
    let Err(error) = SevenZReader::open(f.path()) else {
        panic!("zero start header CRC with non-zero fields must be rejected");
    };
    assert_eq!(error.kind, ErrorKind::Corrupt);
    assert!(
        error.detail.contains("zero start header CRC"),
        "unexpected detail: {}",
        error.detail
    );
}

#[test]
fn replaced_archive_with_fewer_blocks_reports_corrupt() {
    let file = write_temp(&make_7z(&[
        ("first.txt", b"first"),
        ("second.txt", b"second"),
    ]));
    let temp_path = file.into_temp_path();
    let path = temp_path.to_path_buf();
    let mut reader = SevenZReader::open(&path).unwrap();
    assert_eq!(reader.entries().unwrap().len(), 2);

    // 打开后把文件替换成只有 1 个块的合法 7z；缓存中的块 1 已越界。
    std::fs::write(&path, make_7z(&[("only.txt", b"only")])).unwrap();

    let Err(error) = reader.read_entry_bytes(&ArcPath::parse("second.txt").unwrap()) else {
        panic!("stale block index must be rejected instead of panicking");
    };
    assert_eq!(error.kind, ErrorKind::Corrupt);
    assert!(
        error.detail.contains("changed since it was opened"),
        "unexpected detail: {}",
        error.detail
    );
}
