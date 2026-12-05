//! 原地编辑：删除或重命名已打开归档中的条目。
//!
//! 复用创建任务的「解压旧包到临时目录 → 重新规划 → 写新包 → 原子替换」
//! 管线；失败或取消时原包不动，临时目录与 `.zexpart` 文件全部清理。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use zex_core::path::{ArcPath, PathError};
use zex_core::progress::CancelToken;
use zex_core::MtimeKind;

use crate::archive::{list_archive, ArchiveListing};
use crate::create_job::{
    atomic_replace, create_temp_dir, extract_old, format_from_path, map_archive, plan_with_stats,
    temp_path, write_archive, CompressionLevel, CreateError, CreateProgress, EntryPlan,
    OutputFormat, SourceRoot, TempDirGuard,
};

/// 一次编辑操作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOperation {
    Delete { paths: Vec<String> },
    Rename { from: String, to: String },
}

/// 一次原地编辑请求。
#[derive(Debug, Clone)]
pub struct EditRequest {
    pub archive: PathBuf,
    pub format: OutputFormat,
    pub level: CompressionLevel,
    pub encoding: Option<String>,
    pub operation: EditOperation,
}

/// 编辑结果。
#[derive(Debug, Clone)]
pub struct EditReport {
    pub output: PathBuf,
    pub entries: usize,
    pub bytes: u64,
}

/// 校验重命名目标，返回规范化后的归档路径。
///
/// 拒绝空名、绝对路径、`..`、反斜杠、Windows 保留名，以及把条目移动到
/// 自身子路径下。错误文案同时包含中文与英文，便于 UI 直接展示。
pub fn validate_rename(from: &str, to: &str) -> Result<String, String> {
    let from = from.trim().trim_end_matches('/');
    if from.is_empty() {
        return Err("源名称为空 / Source name is empty".to_owned());
    }
    let from = ArcPath::parse(from).map_err(|error| match error {
        PathError::Traversal => "源名称包含 .. / Source name contains ..".to_owned(),
        PathError::Absolute => "源名称必须是相对路径 / Source name must be relative".to_owned(),
        PathError::Reserved => "源名称是保留名 / Source name is reserved".to_owned(),
        PathError::Invalid => "源名称无效 / Invalid source name".to_owned(),
    })?;

    let to = to.trim();
    if to.is_empty() {
        return Err("新名称为空 / New name cannot be empty".to_owned());
    }
    if to.contains('\\') {
        return Err("名称不能包含反斜杠 / Name cannot contain a backslash".to_owned());
    }
    let to = ArcPath::parse(to).map_err(|error| match error {
        PathError::Traversal => "名称不能包含 .. / Name cannot contain ..".to_owned(),
        PathError::Absolute => "名称必须是相对路径 / Name must be relative".to_owned(),
        PathError::Reserved => "名称是 Windows 保留名 / Name is a reserved Windows name".to_owned(),
        PathError::Invalid => "名称无效 / Invalid name".to_owned(),
    })?;
    let to = to.as_str().to_owned();

    if to == from.as_str() {
        return Ok(to);
    }
    let from_key = from.as_str().to_lowercase();
    if to.to_lowercase().starts_with(&format!("{from_key}/")) {
        return Err("不能把条目移动到自身内部 / Cannot move an entry inside itself".to_owned());
    }
    Ok(to)
}

/// 删除或重命名归档条目，成功后原子替换原包。
pub fn run_edit(
    request: &EditRequest,
    progress: &mut dyn FnMut(CreateProgress),
    cancel: &CancelToken,
) -> Result<EditReport, CreateError> {
    if cancel.is_cancelled() {
        return Err(CreateError::Cancelled);
    }

    let archive = &request.archive;
    if !archive.is_file() {
        return Err(CreateError::SourceMissing(archive.clone()));
    }
    match request.format {
        OutputFormat::Zip | OutputFormat::TarGz | OutputFormat::Tar | OutputFormat::SevenZ => {}
    }
    if format_from_path(archive) != Some(request.format) {
        return Err(CreateError::UnsupportedFormat(
            archive.display().to_string(),
        ));
    }

    let listing = list_archive(archive, None, request.encoding.as_deref())
        .map_err(|error| map_archive(error, cancel))?;
    // 扩展名与实际内容必须一致；避免把伪装成 .zip 的 RAR 重写成 ZIP。
    let expected = match request.format {
        OutputFormat::Zip => "zip",
        OutputFormat::TarGz => "gzip",
        OutputFormat::Tar => "tar",
        OutputFormat::SevenZ => "7z",
    };
    if listing.format != expected {
        return Err(CreateError::UnsupportedFormat(
            archive.display().to_string(),
        ));
    }
    if listing.entries.iter().any(|entry| entry.encrypted) {
        return Err(CreateError::EncryptedAppend);
    }

    // 先基于列表校验，避免无效操作进入解压/重写阶段。
    let operation = prepare_operation(&request.operation, &listing)?;

    let temp_dir = create_temp_dir()?;
    let _guard = TempDirGuard(temp_dir.clone());
    extract_old(
        archive,
        &listing,
        &temp_dir,
        request.encoding.as_deref(),
        cancel,
    )?;
    if cancel.is_cancelled() {
        return Err(CreateError::Cancelled);
    }

    let rename = match &operation {
        PreparedOperation::Delete { paths } => {
            delete_entries(&temp_dir, paths)?;
            None
        }
        PreparedOperation::Rename { from, to } => {
            rename_entry(&temp_dir, from, to)?;
            Some((from.as_str(), to.as_str()))
        }
    };

    let root = SourceRoot {
        path: temp_dir.clone(),
        include_root: false,
    };
    let (mut plans, _skipped) = plan_with_stats(std::slice::from_ref(&root), &[])?;
    if plans.is_empty() {
        return Err(CreateError::NoEntries);
    }
    restore_mtimes(&mut plans, &listing, rename);
    if cancel.is_cancelled() {
        return Err(CreateError::Cancelled);
    }

    let total = plans.iter().map(|plan| plan.size).sum::<u64>();
    let temp = temp_path(archive)?;
    let result = write_archive(
        &temp,
        request.format,
        request.level,
        &plans,
        total,
        progress,
        cancel,
    );
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if cancel.is_cancelled() {
        let _ = fs::remove_file(&temp);
        return Err(CreateError::Cancelled);
    }
    if let Err(error) = atomic_replace(&temp, archive) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }

    Ok(EditReport {
        output: archive.clone(),
        entries: plans.len(),
        bytes: total,
    })
}

enum PreparedOperation {
    Delete { paths: Vec<String> },
    Rename { from: String, to: String },
}

fn prepare_operation(
    operation: &EditOperation,
    listing: &ArchiveListing,
) -> Result<PreparedOperation, CreateError> {
    match operation {
        EditOperation::Delete { paths } => {
            if paths.is_empty() {
                return Err(CreateError::NoSources);
            }
            let mut prepared = Vec::with_capacity(paths.len());
            for raw in paths {
                let path = parse_edit_path(raw)?;
                ensure_listed(listing, path.as_str())?;
                prepared.push(path.as_str().to_owned());
            }
            Ok(PreparedOperation::Delete { paths: prepared })
        }
        EditOperation::Rename { from, to } => {
            let from = parse_edit_path(from)?;
            let to = validate_rename(from.as_str(), to)
                .map_err(|_| CreateError::InvalidName(PathBuf::from(to)))?;
            ensure_listed(listing, from.as_str())?;
            ensure_target_free(listing, from.as_str(), &to)?;
            Ok(PreparedOperation::Rename {
                from: from.as_str().to_owned(),
                to,
            })
        }
    }
}

fn parse_edit_path(raw: &str) -> Result<ArcPath, CreateError> {
    ArcPath::parse(raw.trim_end_matches('/'))
        .map_err(|_| CreateError::InvalidName(PathBuf::from(raw)))
}

fn entry_key(path: &str) -> String {
    path.trim_end_matches('/').to_lowercase()
}

fn ensure_listed(listing: &ArchiveListing, raw: &str) -> Result<(), CreateError> {
    let key = entry_key(raw);
    let prefix = format!("{key}/");
    let found = listing.entries.iter().any(|entry| {
        let candidate = entry_key(entry.path.as_str());
        candidate == key || candidate.starts_with(&prefix)
    });
    if found {
        Ok(())
    } else {
        Err(CreateError::SourceMissing(PathBuf::from(raw)))
    }
}

/// 目标路径及其子树不能与除源之外的任何条目重名（大小写不敏感）。
fn ensure_target_free(listing: &ArchiveListing, from: &str, to: &str) -> Result<(), CreateError> {
    let from_key = entry_key(from);
    let to_key = entry_key(to);
    if from_key == to_key {
        return Ok(());
    }
    let from_prefix = format!("{from_key}/");
    let to_prefix = format!("{to_key}/");
    for entry in &listing.entries {
        let key = entry_key(entry.path.as_str());
        if key == from_key || key.starts_with(&from_prefix) {
            continue;
        }
        if key == to_key || key.starts_with(&to_prefix) {
            return Err(CreateError::DuplicateEntry(to.to_owned()));
        }
    }
    Ok(())
}

fn delete_entries(root: &Path, paths: &[String]) -> Result<(), CreateError> {
    for raw in paths {
        let path = parse_edit_path(raw)?;
        let native = path.to_native(root);
        ensure_within(root, &native)?;
        match fs::symlink_metadata(&native) {
            Ok(metadata) => {
                if metadata.is_dir() {
                    fs::remove_dir_all(&native)
                } else {
                    fs::remove_file(&native)
                }
                .map_err(io_error)?;
            }
            // 父目录已先被删除时，子项不存在属于预期结果。
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(error)),
        }
    }
    Ok(())
}

fn rename_entry(root: &Path, from: &str, to: &str) -> Result<(), CreateError> {
    let from_path = parse_edit_path(from)?;
    let to_path = ArcPath::parse(to).map_err(|_| CreateError::InvalidName(PathBuf::from(to)))?;
    let native_from = from_path.to_native(root);
    let native_to = to_path.to_native(root);
    ensure_within(root, &native_from)?;
    ensure_within(root, &native_to)?;

    let metadata = fs::symlink_metadata(&native_from)
        .map_err(|_| CreateError::SourceMissing(native_from.clone()))?;
    if !metadata.is_file() && !metadata.is_dir() {
        return Err(CreateError::InvalidName(native_from));
    }
    if native_from == native_to {
        return Ok(());
    }
    // Windows 上大小写不同的同一路径仍应允许改名，只有真正不同的目标才算重名。
    if native_to.exists() && !same_path(&native_from, &native_to) {
        return Err(CreateError::DuplicateEntry(to.to_owned()));
    }
    if let Some(parent) = native_to.parent() {
        fs::create_dir_all(parent).map_err(io_error)?;
    }
    fs::rename(&native_from, &native_to).map_err(io_error)
}

fn ensure_within(root: &Path, path: &Path) -> Result<(), CreateError> {
    if path.starts_with(root) {
        Ok(())
    } else {
        Err(CreateError::InvalidName(path.to_path_buf()))
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    if cfg!(windows) {
        left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
    } else {
        left == right
    }
}

fn io_error(error: std::io::Error) -> CreateError {
    CreateError::Io(error.to_string())
}

/// 重写后的条目沿用原归档时间；重命名后的子树按新路径回查旧路径。
fn restore_mtimes(plans: &mut [EntryPlan], listing: &ArchiveListing, rename: Option<(&str, &str)>) {
    let metadata: HashMap<String, (Option<i64>, MtimeKind)> = listing
        .entries
        .iter()
        .map(|entry| {
            (
                entry_key(entry.path.as_str()),
                (entry.mtime, entry.mtime_kind),
            )
        })
        .collect();
    let rename = rename.map(|(from, to)| (entry_key(from), entry_key(to)));

    for plan in plans {
        let key = entry_key(&plan.archive_path);
        let lookup = match &rename {
            Some((from, to)) if key == *to || key.starts_with(&format!("{to}/")) => {
                format!("{from}{}", &key[to.len()..])
            }
            _ => key,
        };
        if let Some((mtime, kind)) = metadata.get(&lookup) {
            plan.mtime = *mtime;
            plan.mtime_kind = *kind;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::Path;

    use zex_formats::write::create_writer;

    use super::*;

    fn write_archive(path: &Path, format: OutputFormat, files: &[(&str, &[u8])]) {
        let mut writer = create_writer(path, format, CompressionLevel::Normal).unwrap();
        for (name, bytes) in files {
            writer
                .add_file(name, None, bytes.len() as u64, &mut &bytes[..])
                .unwrap();
        }
        writer.finish().unwrap();
    }

    fn request(archive: PathBuf, format: OutputFormat, operation: EditOperation) -> EditRequest {
        EditRequest {
            archive,
            format,
            level: CompressionLevel::Normal,
            encoding: None,
            operation,
        }
    }

    fn names(archive: &Path) -> Vec<String> {
        crate::list_archive(archive, None, None)
            .unwrap()
            .entries
            .iter()
            .map(|entry| entry.path.as_str().to_owned())
            .collect()
    }

    #[test]
    fn validate_rename_accepts_safe_names() {
        assert_eq!(
            validate_rename("dir/a.txt", "dir/b.txt"),
            Ok("dir/b.txt".to_owned())
        );
        assert_eq!(validate_rename("a.txt", "a.txt"), Ok("a.txt".to_owned()));
    }

    #[test]
    fn validate_rename_rejects_unsafe_names() {
        for to in ["", "../x", "/abs", "dir\\a", "dir/../a", "C:/x", "NUL"] {
            assert!(
                validate_rename("dir/a.txt", to).is_err(),
                "expected rejection for {to:?}"
            );
        }
        assert!(validate_rename("dir", "dir/sub").is_err());
        assert!(validate_rename("Dir", "dir/sub").is_err());
    }

    #[test]
    fn zip_delete_removes_only_selected_entry() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_archive(
            &archive,
            OutputFormat::Zip,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );
        let before = fs::read(&archive).unwrap();

        let report = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        assert_eq!(report.output, archive);
        assert_eq!(report.entries, 1);
        assert_eq!(names(&archive), vec!["b.txt"]);
        assert_ne!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn zip_rename_moves_entry() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_archive(
            &archive,
            OutputFormat::Zip,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );

        run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Rename {
                    from: "a.txt".to_owned(),
                    to: "c.txt".to_owned(),
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        let names = names(&archive);
        assert!(names.contains(&"b.txt".to_owned()));
        assert!(names.contains(&"c.txt".to_owned()));
        assert!(!names.contains(&"a.txt".to_owned()));
    }

    #[test]
    fn rename_to_existing_entry_is_rejected_without_touching_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_archive(
            &archive,
            OutputFormat::Zip,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );
        let before = fs::read(&archive).unwrap();

        let err = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Rename {
                    from: "a.txt".to_owned(),
                    // ZIP 里已有 b.txt；Windows 上大小写不敏感，B.TXT 同样算重名。
                    to: "B.TXT".to_owned(),
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap_err();

        assert!(matches!(err, CreateError::DuplicateEntry(_)));
        assert_eq!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn deleting_every_entry_is_rejected_without_touching_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_archive(&archive, OutputFormat::Zip, &[("a.txt", b"alpha")]);
        let before = fs::read(&archive).unwrap();

        let err = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap_err();

        assert_eq!(err, CreateError::NoEntries);
        assert_eq!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn encrypted_zip_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("secret.zip");
        let file = fs::File::create(&archive).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .with_aes_encryption(zip::AesMode::Aes256, "password");
        zip.start_file("a.txt", options).unwrap();
        zip.write_all(b"alpha").unwrap();
        zip.finish().unwrap();
        let before = fs::read(&archive).unwrap();

        let err = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap_err();

        assert_eq!(err, CreateError::EncryptedAppend);
        assert_eq!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn cancelled_edit_preserves_original() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_archive(
            &archive,
            OutputFormat::Zip,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );
        let before = fs::read(&archive).unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();

        let err = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &cancel,
        )
        .unwrap_err();

        assert_eq!(err, CreateError::Cancelled);
        assert_eq!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn cancellation_during_write_cleans_up_and_preserves_original() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_archive(
            &archive,
            OutputFormat::Zip,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );
        let before = fs::read(&archive).unwrap();
        let cancel = CancelToken::new();

        let result = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| cancel.cancel(),
            &cancel,
        );

        assert!(matches!(result, Err(CreateError::Cancelled)));
        assert_eq!(fs::read(&archive).unwrap(), before);
        assert!(!dir.path().join("sample.zip.zexpart").exists());
    }

    #[test]
    fn tar_gz_delete_rewrites_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.tar.gz");
        write_archive(
            &archive,
            OutputFormat::TarGz,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );

        run_edit(
            &request(
                archive.clone(),
                OutputFormat::TarGz,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        assert_eq!(names(&archive), vec!["b.txt"]);
    }

    #[test]
    fn seven_z_rename_rewrites_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.7z");
        write_archive(
            &archive,
            OutputFormat::SevenZ,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );

        run_edit(
            &request(
                archive.clone(),
                OutputFormat::SevenZ,
                EditOperation::Rename {
                    from: "b.txt".to_owned(),
                    to: "c.txt".to_owned(),
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        let names = names(&archive);
        assert!(names.contains(&"a.txt".to_owned()));
        assert!(names.contains(&"c.txt".to_owned()));
        assert!(!names.contains(&"b.txt".to_owned()));
    }

    #[test]
    fn tar_rename_rewrites_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.tar");
        write_archive(
            &archive,
            OutputFormat::Tar,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );

        run_edit(
            &request(
                archive.clone(),
                OutputFormat::Tar,
                EditOperation::Rename {
                    from: "a.txt".to_owned(),
                    to: "c.txt".to_owned(),
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        let names = names(&archive);
        assert!(names.contains(&"b.txt".to_owned()));
        assert!(names.contains(&"c.txt".to_owned()));
        assert!(!names.contains(&"a.txt".to_owned()));
    }

    #[test]
    fn renaming_a_directory_moves_its_children() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        let mut writer =
            create_writer(&archive, OutputFormat::Zip, CompressionLevel::Normal).unwrap();
        writer.add_dir("dir/", None).unwrap();
        writer
            .add_file("dir/a.txt", None, 5, &mut &b"alpha"[..])
            .unwrap();
        writer
            .add_file("keep.txt", None, 4, &mut &b"keep"[..])
            .unwrap();
        writer.finish().unwrap();

        run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Rename {
                    from: "dir".to_owned(),
                    to: "moved".to_owned(),
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        let names = names(&archive);
        assert!(names.contains(&"moved/a.txt".to_owned()));
        assert!(names.contains(&"keep.txt".to_owned()));
        assert!(!names.iter().any(|name| name.starts_with("dir/")));
    }

    #[test]
    fn deleting_a_directory_removes_its_children() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        let mut writer =
            create_writer(&archive, OutputFormat::Zip, CompressionLevel::Normal).unwrap();
        writer.add_dir("dir/", None).unwrap();
        writer
            .add_file("dir/a.txt", None, 5, &mut &b"alpha"[..])
            .unwrap();
        writer
            .add_file("keep.txt", None, 4, &mut &b"keep"[..])
            .unwrap();
        writer.finish().unwrap();

        run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["dir/".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap();

        assert_eq!(names(&archive), vec!["keep.txt"]);
    }

    #[test]
    fn rejects_archive_content_that_does_not_match_the_extension() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        // 写一个 TAR，却使用 .zip 扩展名。
        write_archive(
            &archive,
            OutputFormat::Tar,
            &[("a.txt", b"alpha"), ("b.txt", b"beta")],
        );
        let before = fs::read(&archive).unwrap();

        let err = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap_err();

        assert!(matches!(err, CreateError::UnsupportedFormat(_)));
        assert_eq!(fs::read(&archive).unwrap(), before);
    }

    #[test]
    fn rejects_unsupported_archive_formats() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.rar");
        fs::write(&archive, b"rar").unwrap();
        let before = fs::read(&archive).unwrap();

        let err = run_edit(
            &request(
                archive.clone(),
                OutputFormat::Zip,
                EditOperation::Delete {
                    paths: vec!["a.txt".to_owned()],
                },
            ),
            &mut |_| {},
            &CancelToken::new(),
        )
        .unwrap_err();

        assert!(matches!(err, CreateError::UnsupportedFormat(_)));
        assert_eq!(fs::read(&archive).unwrap(), before);
    }
}
