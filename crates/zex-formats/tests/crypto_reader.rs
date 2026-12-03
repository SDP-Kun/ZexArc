//! 加密归档读取与密码错误语义测试（P1.2）。
//!
//! 每个格式覆盖三种行为，语义绝不混淆：
//! - 未提供密码读取加密内容 → [`ErrorKind::PasswordRequired`]；
//! - 提供错误密码 → [`ErrorKind::WrongPassword`]；
//! - 提供正确密码 → 解出内容且 CRC32 哈希匹配 [`PAYLOAD_CRC`]。
//!
//! 另外断言：未加密内容的损坏仍然报 [`ErrorKind::Corrupt`]，错误 `detail`
//! （会进 stderr 日志）绝不包含密码明文。
//!
//! 夹具在 `testdata/crypto/`，统一条目 `secret.txt`、内容 [`PAYLOAD`]、
//! 密码 [`PASSWORD`]；重建方式见 `testdata/crypto/README.md`。

use std::path::{Path, PathBuf};

use zex_core::error::ArchiveError;
use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, NoopProgress};
use zex_core::{ArcPath, ArchiveReader, ErrorKind};
use zex_formats::rar_fmt::RarReader;
use zex_formats::sevenz_fmt::SevenZReader;
use zex_formats::zip_fmt::ZipReader;

/// 夹具统一的条目内容。
const PAYLOAD: &[u8] = b"zex-arch crypto fixture";
/// [`PAYLOAD`] 的 CRC32（known-good 哈希）。
const PAYLOAD_CRC: u32 = 0xD370_9D37;
/// 正确密码。
const PASSWORD: &str = "hunter2";
/// 必定验证失败的错误密码。
const WRONG_PASSWORD: &str = "wrong-pass";
/// 夹具统一的条目名。
const ENTRY: &str = "secret.txt";

#[path = "support/mod.rs"]
mod support;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/crypto")
        .join(name)
}

fn entry_path() -> ArcPath {
    ArcPath::parse(ENTRY).unwrap()
}

fn options(dest: &Path, password: Option<&str>) -> ExtractOptions {
    ExtractOptions {
        dest: dest.to_path_buf(),
        conflict: ConflictPolicy::Overwrite,
        password: password.map(str::to_owned),
        limits: Limits::default(),
        preserve_mtime: false,
    }
}

/// 断言错误类别，并验证 `detail` 不泄漏任何尝试过的密码。
fn assert_kind(error: &ArchiveError, expected: ErrorKind, label: &str) {
    assert_eq!(error.kind, expected, "{label}: {error}");
    assert!(
        !error.detail.contains(PASSWORD) && !error.detail.contains(WRONG_PASSWORD),
        "{label}: error detail leaks a password: {}",
        error.detail
    );
}

/// 断言解出的内容与 known-good 哈希一致。
fn assert_payload(bytes: &[u8], label: &str) {
    assert_eq!(bytes, PAYLOAD, "{label}: payload bytes differ");
    assert_eq!(crc32fast::hash(bytes), PAYLOAD_CRC, "{label}: hash differs");
}

/// 走单条读取路径（`read_entry` / `read_entry_bytes`）。
fn read_entry(reader: &mut dyn ArchiveReader) -> Result<Vec<u8>, ArchiveError> {
    reader.read_entry_bytes(&entry_path())
}

/// 走完整解压管线（`ExtractOptions.password` → `extract` → `stream_entries`
/// 或逐条 `read_entry`），验证密码经选项注入而不是显式 `set_password`。
/// 返回解压目录（`keep` 后不做自动清理）。
fn extract_all(
    reader: &mut dyn ArchiveReader,
    password: Option<&str>,
) -> Result<PathBuf, ArchiveError> {
    let dir = tempfile::tempdir().unwrap();
    let entries = reader.entries()?;
    extract(
        reader,
        &entries,
        &options(dir.path(), password),
        &NoopProgress,
        &CancelToken::new(),
    )?;
    Ok(dir.keep())
}

fn zip_reader(name: &str, password: Option<&str>) -> Box<dyn ArchiveReader> {
    Box::new(ZipReader::open_with_password(&fixture(name), password).unwrap())
}

fn sevenz_reader(name: &str, password: Option<&str>) -> Box<dyn ArchiveReader> {
    Box::new(SevenZReader::open_with_password(&fixture(name), password).unwrap())
}

fn rar_reader(name: &str, password: Option<&str>) -> Box<dyn ArchiveReader> {
    Box::new(RarReader::open_with_password(&fixture(name), password).unwrap())
}

/// 对一种格式跑齐「无密码 / 错密码 / 正确密码」三条语义断言，覆盖单条读取
/// 与完整解压两条路径，以及显式 `set_password`、`ExtractOptions.password`、
/// 构造时 `open_with_password` 三种密码传递方式。
fn exercise_format(open: impl Fn(Option<&str>) -> Box<dyn ArchiveReader>, label: &str) {
    // 无密码 → PasswordRequired（单条读取路径）。
    let mut reader = open(None);
    let error = read_entry(reader.as_mut()).unwrap_err();
    assert_kind(
        &error,
        ErrorKind::PasswordRequired,
        &format!("{label} / no password"),
    );

    // 无密码 → PasswordRequired（解压管线路径）。
    let mut reader = open(None);
    let error = extract_all(reader.as_mut(), None).unwrap_err();
    assert_kind(
        &error,
        ErrorKind::PasswordRequired,
        &format!("{label} / no password (extract)"),
    );

    // 错密码 → WrongPassword（单条读取路径，显式 set_password）。
    let mut reader = open(None);
    reader.set_password(Some(WRONG_PASSWORD));
    let error = read_entry(reader.as_mut()).unwrap_err();
    assert_kind(
        &error,
        ErrorKind::WrongPassword,
        &format!("{label} / wrong password"),
    );

    // 错密码 → WrongPassword（解压管线路径，密码经 ExtractOptions 传递）。
    let mut reader = open(None);
    let error = extract_all(reader.as_mut(), Some(WRONG_PASSWORD)).unwrap_err();
    assert_kind(
        &error,
        ErrorKind::WrongPassword,
        &format!("{label} / wrong password (extract)"),
    );

    // 正确密码 → 成功且哈希正确（单条读取路径）。
    let mut reader = open(None);
    reader.set_password(Some(PASSWORD));
    let bytes = read_entry(reader.as_mut()).unwrap();
    assert_payload(&bytes, &format!("{label} / correct password"));

    // 正确密码 → 成功且哈希正确（解压管线路径；7z / RAR 走 stream_entries）。
    let mut reader = open(None);
    let dest = extract_all(reader.as_mut(), Some(PASSWORD)).unwrap();
    let bytes = std::fs::read(dest.join(ENTRY)).unwrap();
    assert_payload(&bytes, &format!("{label} / correct password (extract)"));

    // 构造时带正确密码（open_with_password）同样成功。
    let mut reader = open(Some(PASSWORD));
    let bytes = read_entry(reader.as_mut()).unwrap();
    assert_payload(
        &bytes,
        &format!("{label} / correct password (open_with_password)"),
    );
}

#[test]
fn zip_aes256_password_semantics() {
    exercise_format(
        |password| zip_reader("zip-aes256.zip", password),
        "zip AES-256",
    );
}

#[test]
fn zip_zipcrypto_password_semantics() {
    exercise_format(
        |password| zip_reader("zip-zipcrypto.zip", password),
        "zip ZipCrypto",
    );
}

#[test]
fn sevenz_content_encrypted_password_semantics() {
    exercise_format(
        |password| sevenz_reader("encrypted.7z", password),
        "7z content-encrypted",
    );
}

#[test]
fn rar_password_semantics() {
    exercise_format(|password| rar_reader("encrypted.rar", password), "RAR");
}

/// 头加密（`-mhe`）归档：连条目表都加密，打开阶段就需要密码，单独覆盖。
mod header_encrypted {
    use super::*;

    #[test]
    fn missing_password_cannot_open() {
        let error = SevenZReader::open_with_password(&fixture("header-encrypted.7z"), None)
            .map(|_| ())
            .unwrap_err();
        assert_kind(&error, ErrorKind::PasswordRequired, "7z -mhe / no password");
    }

    #[test]
    fn wrong_password_reports_wrong_password() {
        let error =
            SevenZReader::open_with_password(&fixture("header-encrypted.7z"), Some(WRONG_PASSWORD))
                .map(|_| ())
                .unwrap_err();
        assert_kind(&error, ErrorKind::WrongPassword, "7z -mhe / wrong password");
    }

    #[test]
    fn correct_password_lists_and_extracts() {
        let mut reader = sevenz_reader("header-encrypted.7z", Some(PASSWORD));
        let entries = reader.entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path.as_str(), ENTRY);
        assert!(entries[0].encrypted);

        let dest = extract_all(reader.as_mut(), Some(PASSWORD)).unwrap();
        let bytes = std::fs::read(dest.join(ENTRY)).unwrap();
        assert_payload(&bytes, "7z -mhe / correct password");
    }
}

/// RAR 头加密（`-hp`）归档：文件头本身加密，打开阶段就需要密码。
mod rar_header_encrypted {
    use super::*;

    #[test]
    fn missing_password_cannot_open() {
        let error = RarReader::open_with_password(&fixture("rar-header-encrypted.rar"), None)
            .map(|_| ())
            .unwrap_err();
        assert_kind(&error, ErrorKind::PasswordRequired, "RAR -hp / no password");
    }

    #[test]
    fn wrong_password_reports_wrong_password() {
        let error = RarReader::open_with_password(
            &fixture("rar-header-encrypted.rar"),
            Some(WRONG_PASSWORD),
        )
        .map(|_| ())
        .unwrap_err();
        assert_kind(&error, ErrorKind::WrongPassword, "RAR -hp / wrong password");
    }

    #[test]
    fn correct_password_lists_and_extracts() {
        let mut reader = rar_reader("rar-header-encrypted.rar", Some(PASSWORD));
        let entries = reader.entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path.as_str(), ENTRY);

        let dest = extract_all(reader.as_mut(), Some(PASSWORD)).unwrap();
        let bytes = std::fs::read(dest.join(ENTRY)).unwrap();
        assert_payload(&bytes, "RAR -hp / correct password");
    }
}

/// 空字符串密码与不提供密码等价：加密内容仍然报 `PasswordRequired`。
#[test]
fn empty_password_is_treated_as_missing() {
    let mut reader = zip_reader("zip-aes256.zip", Some(""));
    let error = read_entry(reader.as_mut()).unwrap_err();
    assert_kind(
        &error,
        ErrorKind::PasswordRequired,
        "zip AES-256 / empty password",
    );

    let mut reader = sevenz_reader("encrypted.7z", Some(""));
    let error = read_entry(reader.as_mut()).unwrap_err();
    assert_kind(&error, ErrorKind::PasswordRequired, "7z / empty password");
}

/// 防混淆回归：未加密内容的损坏仍然报 `Corrupt`，绝不借用密码类语义。
#[test]
fn corrupt_plain_zip_still_reports_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("cut.zip");
    std::fs::write(&archive, support::make_truncated_zip()).unwrap();

    let error = ZipReader::open(&archive)
        .err()
        .expect("truncated zip must fail");
    assert_kind(&error, ErrorKind::Corrupt, "plain truncated zip");
}

/// 安全：`Debug` 输出脱敏。`ExtractOptions` 会随错误路径进入日志格式化，
/// 密码绝不能出现在其中（`detail` 只进日志，`Debug` 同理）。
#[test]
fn debug_output_never_contains_password() {
    let options = options(Path::new("dest"), Some(PASSWORD));
    let debug = format!("{options:?}");
    assert!(
        !debug.contains(PASSWORD),
        "Debug output leaks password: {debug}"
    );
    assert!(
        debug.contains("<redacted>"),
        "Debug output must mark the redaction: {debug}"
    );
}

/// 重建 `testdata/crypto/` 下由 Rust writer 生成的夹具（zip / 7z）。
///
/// RAR 夹具由 WinRAR 生成（重建命令见 `testdata/crypto/README.md`），
/// 本测试不触碰它。显式运行：
/// `cargo test -p zex-formats --test crypto_reader -- --ignored regen_fixtures`
#[test]
#[ignore = "regenerates committed fixtures; run explicitly"]
fn regen_fixtures() {
    use std::io::Write;

    use sevenz_rust2::encoder_options::AesEncoderOptions;
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, EncoderMethod, SourceReader};
    use zip::unstable::write::FileOptionsExt;
    use zip::write::SimpleFileOptions;

    let dir = fixture("");
    std::fs::create_dir_all(&dir).unwrap();

    // zip AES-256 与 ZipCrypto。两者都用 deflate 压缩，与实际归档一致。
    for (name, aes) in [("zip-aes256.zip", true), ("zip-zipcrypto.zip", false)] {
        let file = std::fs::File::create(dir.join(name)).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let options = if aes {
            options.with_aes_encryption(zip::AesMode::Aes256, PASSWORD)
        } else {
            options.with_deprecated_encryption(PASSWORD.as_bytes())
        };
        zip.start_file(ENTRY, options).unwrap();
        zip.write_all(PAYLOAD).unwrap();
        zip.finish().unwrap();
    }

    // 7z 内容加密与头加密（`-mhe`），AES-256 + LZMA2。
    for (name, encrypt_header) in [("encrypted.7z", false), ("header-encrypted.7z", true)] {
        let mut writer = ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
        writer.set_content_methods(vec![
            AesEncoderOptions::new(PASSWORD.into()).into(),
            EncoderMethod::LZMA2.into(),
        ]);
        writer.set_encrypt_header(encrypt_header);
        writer
            .push_archive_entry(
                ArchiveEntry::new_file(ENTRY),
                Some(SourceReader::new(std::io::Cursor::new(PAYLOAD.to_vec()))),
            )
            .unwrap();
        std::fs::write(dir.join(name), writer.finish().unwrap().into_inner()).unwrap();
    }

    println!("regenerated fixtures in {}", dir.display());
}
