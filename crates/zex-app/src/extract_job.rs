//! 解压任务：把 UI 的请求转成 zex-core 的解压管线。
//!
//! 列表与解压必须使用同一个编码覆盖，否则条目名对不上、落盘会乱码。

use std::path::{Path, PathBuf};

use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::extract::{extract, ConflictPolicy, ExtractOptions, ExtractReport};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, ProgressSink};
use zex_core::Entry;

use crate::archive::{list_with_encoding, open_reader_with_encoding, parse_encoding_slug};

/// 一次解压请求。
#[derive(Debug, Clone)]
pub struct ExtractRequest {
    /// 归档文件路径。
    pub archive: PathBuf,
    /// 解压目标目录。
    pub dest: PathBuf,
    /// 目标已存在时的处理策略。
    pub conflict: ConflictPolicy,
    /// 只解压这些条目；`None` 表示全量。结尾 `/` 表示目录选择。
    pub entries: Option<Vec<String>>,
    /// 解密密码；只在内存中传递。
    pub password: Option<String>,
    /// 文件名编码标识；`None` / `"auto"` 表示自动探测。
    pub encoding: Option<String>,
}

/// 解压进度事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtractProgress {
    /// 开始处理某个条目。
    Entry(String),
    /// 新增若干解压输出字节。
    Bytes(u64),
    /// 全部条目处理完毕。
    Done,
}

/// 执行解压；进度通过闭包回调，取消由 [`CancelToken`] 控制。
pub fn run_extract(
    request: ExtractRequest,
    progress: &(dyn Fn(ExtractProgress) + Send + Sync),
    cancel: CancelToken,
) -> Result<ExtractReport, ArchiveError> {
    let hint = parse_encoding_slug(request.encoding.as_deref())?;
    let listing = list_with_encoding(&request.archive, request.password.as_deref(), hint)?;
    let entries = filter_entries(listing.entries, request.entries.as_deref())?;
    let mut reader =
        open_reader_with_encoding(&request.archive, request.password.as_deref(), hint)?;

    let options = ExtractOptions {
        dest: request.dest,
        conflict: request.conflict,
        password: request.password,
        limits: Limits::default(),
        preserve_mtime: false,
        encoding: hint,
    };

    extract(
        reader.as_mut(),
        &entries,
        &options,
        &ProgressAdapter(progress),
        &cancel,
    )
}

/// 解压单个条目到目录，并返回实际落盘路径。
///
/// 用于「用默认程序打开归档内文件」：调用方传入临时目录或用户选择的目录。
/// `ConflictPolicy::Rename` 时通过 [`ExtractReport::renamed`] 找到改名后的文件。
pub fn extract_entry_to(
    archive: &Path,
    entry: &str,
    dest: &Path,
    conflict: ConflictPolicy,
    password: Option<&str>,
    encoding: Option<&str>,
) -> Result<PathBuf, ArchiveError> {
    let request = ExtractRequest {
        archive: archive.to_path_buf(),
        dest: dest.to_path_buf(),
        conflict,
        entries: Some(vec![entry.to_owned()]),
        password: password.map(str::to_owned),
        encoding: encoding.map(str::to_owned),
    };
    let report = run_extract(request, &|_| {}, CancelToken::new())?;

    let mut target = dest.to_path_buf();
    for segment in entry.split('/').filter(|segment| !segment.is_empty()) {
        target.push(segment);
    }

    if let Some((_, renamed)) = report
        .renamed
        .iter()
        .find(|(original, _)| original == entry)
    {
        target = target
            .parent()
            .map(|parent| parent.join(renamed))
            .unwrap_or_else(|| dest.join(renamed));
    }

    if !target.is_file() {
        return Err(ArchiveError::new(
            ErrorKind::Io,
            format!("entry was not extracted: {entry}"),
        ));
    }
    Ok(target)
}

/// 按选择过滤条目；`None` 保持全量。
///
/// 选择以结尾 `/` 区分类型：
/// - 不带 `/`：只匹配同路径的文件条目（`!is_dir`），不会展开同名目录；
/// - 带 `/`：匹配同路径的目录条目自身，以及 `<path>/` 下的全部子项；
///   同名文件条目不会被包含。
///
/// 过滤后为空时报 [`ErrorKind::Unsupported`]，detail 只用于日志。
pub fn filter_entries(
    entries: Vec<Entry>,
    selection: Option<&[String]>,
) -> Result<Vec<Entry>, ArchiveError> {
    let Some(selection) = selection else {
        return Ok(entries);
    };

    let selectors: Vec<(&str, bool)> = selection
        .iter()
        .filter_map(|selected| {
            let is_dir = selected.ends_with('/');
            let path = selected.trim_end_matches('/');
            if path.is_empty() {
                None
            } else {
                Some((path, is_dir))
            }
        })
        .collect();

    let filtered: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| {
            let path = entry.path.as_str();
            selectors.iter().any(|&(selected, is_dir)| {
                if is_dir {
                    (entry.is_dir && path == selected) || is_descendant(path, selected)
                } else {
                    !entry.is_dir && path == selected
                }
            })
        })
        .collect();

    if filtered.is_empty() {
        return Err(ArchiveError::new(
            ErrorKind::Unsupported,
            "no matching entries",
        ));
    }

    Ok(filtered)
}

/// `path` 是否位于目录 `dir` 下（前缀必须止于 `/`，避免 `nest` 命中 `nesting`）。
fn is_descendant(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// 把 [`ProgressSink`] 的事件转给 UI 闭包。
struct ProgressAdapter<'a>(&'a (dyn Fn(ExtractProgress) + Send + Sync));

impl ProgressSink for ProgressAdapter<'_> {
    fn on_entry(&self, path: &str) {
        (self.0)(ExtractProgress::Entry(path.to_owned()));
    }

    fn on_bytes(&self, n: u64) {
        (self.0)(ExtractProgress::Bytes(n));
    }

    fn on_done(&self) {
        (self.0)(ExtractProgress::Done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::path::Path;
    use std::sync::Mutex;

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    fn request(archive: PathBuf, dest: PathBuf, entries: Option<Vec<String>>) -> ExtractRequest {
        ExtractRequest {
            archive,
            dest,
            conflict: ConflictPolicy::Overwrite,
            entries,
            password: None,
            encoding: None,
        }
    }

    #[test]
    fn extracts_selected_entries_and_reports_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        make_zip(&archive, &[("a.txt", b"hello"), ("dir/b.txt", b"world")]);
        let dest = dir.path().join("out");
        let seen = Mutex::new(Vec::new());

        let report = run_extract(
            request(archive, dest.clone(), Some(vec!["dir/".into()])),
            &|event| seen.lock().unwrap().push(event),
            CancelToken::new(),
        )
        .unwrap();

        assert!(dest.join("dir/b.txt").exists());
        assert!(!dest.join("a.txt").exists());
        assert_eq!(report.bytes, 5);
        assert!(seen
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, ExtractProgress::Done)));
    }

    #[test]
    fn cancelled_extract_leaves_no_new_files() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        make_zip(&archive, &[("a.txt", b"hello")]);
        let dest = dir.path().join("out");
        let cancel = CancelToken::new();
        cancel.cancel();

        let result = run_extract(request(archive, dest.clone(), None), &|_| {}, cancel);

        assert!(result.is_err());
        assert!(!dest.join("a.txt").exists());
    }

    #[test]
    fn rejects_empty_selection() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        make_zip(&archive, &[("a.txt", b"hello")]);

        let result = run_extract(
            request(
                archive,
                dir.path().join("out"),
                Some(vec!["missing".into()]),
            ),
            &|_| {},
            CancelToken::new(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn extracts_a_single_entry_and_returns_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        make_zip(&archive, &[("docs/inner.txt", b"hello")]);
        let dest = dir.path().join("open");
        std::fs::create_dir_all(&dest).unwrap();

        let path = extract_entry_to(
            &archive,
            "docs/inner.txt",
            &dest,
            ConflictPolicy::Overwrite,
            None,
            None,
        )
        .unwrap();

        assert_eq!(path, dest.join("docs").join("inner.txt"));
        assert_eq!(std::fs::read(&path).unwrap(), b"hello");
    }

    #[test]
    fn reports_the_renamed_path_when_the_target_exists() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        make_zip(&archive, &[("run.exe", b"binary")]);
        let dest = dir.path().join("open");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("run.exe"), b"old").unwrap();

        let path = extract_entry_to(
            &archive,
            "run.exe",
            &dest,
            ConflictPolicy::Rename,
            None,
            None,
        )
        .unwrap();

        assert_eq!(path.file_name().unwrap(), "run (1).exe");
        assert_eq!(std::fs::read(&path).unwrap(), b"binary");
    }
}
