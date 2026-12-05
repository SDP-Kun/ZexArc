//! 压缩创建：源路径规划、写入、进度与取消。
//!
//! 本模块不依赖 UI；路径遍历、冲突判定与临时文件替换都在这里完成。

use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::limits::Limits;
use zex_core::path::ArcPath;
use zex_core::progress::{CancelToken, NoopProgress};
use zex_core::MtimeKind;
use zex_formats::write::create_writer;
pub use zex_formats::write::{CompressionLevel, OutputFormat};

use crate::archive::{
    list_archive, open_reader_with_encoding, parse_encoding_slug, ArchiveListing,
};

/// 一个源根。
#[derive(Debug, Clone)]
pub struct SourceRoot {
    pub path: PathBuf,
    /// 单文件夹作为源时，归档内保留该文件夹本身作为根。
    pub include_root: bool,
}

/// 规划后的一个归档条目。
#[derive(Debug, Clone)]
pub struct EntryPlan {
    pub archive_path: String,
    /// `None` 表示目录条目。
    pub source: Option<PathBuf>,
    pub size: u64,
    pub mtime: Option<i64>,
    pub mtime_kind: MtimeKind,
    pub is_dir: bool,
}

/// 一次新建/追加请求。
#[derive(Debug, Clone)]
pub struct CreateRequest {
    pub sources: Vec<PathBuf>,
    pub output: PathBuf,
    pub format: OutputFormat,
    pub level: CompressionLevel,
    /// `Some(归档路径)` 表示追加到该归档。
    pub append_to: Option<PathBuf>,
    /// 读取旧归档时沿用的编码提示。
    pub encoding: Option<String>,
    /// 新建时是否已确认覆盖。
    pub overwrite: bool,
}

/// 写入进度。
#[derive(Debug, Clone)]
pub struct CreateProgress {
    pub processed: u64,
    pub total: u64,
    pub current: String,
}

/// 写入结果。
#[derive(Debug, Clone)]
pub struct CreateReport {
    pub output: PathBuf,
    pub entries: usize,
    pub bytes: u64,
    pub skipped_symlinks: usize,
}

/// 创建/追加过程的错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateError {
    NoSources,
    SourceMissing(PathBuf),
    DuplicateEntry(String),
    InvalidName(PathBuf),
    UnsupportedFormat(String),
    EncryptedAppend,
    OutputExists,
    OutputIsSource,
    NoEntries,
    LimitExceeded(String),
    Io(String),
    Cancelled,
}

/// 根据用户选择的路径决定每个源的根语义。
pub fn source_roots(paths: &[PathBuf]) -> Vec<SourceRoot> {
    let single_dir = paths.len() == 1
        && fs::metadata(&paths[0])
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false);
    paths
        .iter()
        .map(|path| SourceRoot {
            path: path.clone(),
            include_root: single_dir,
        })
        .collect()
}

/// 规划归档条目；`exclude` 中的文件（以及任何 `.zexpart`）不会进入计划。
pub fn plan_entries(
    roots: &[SourceRoot],
    exclude: &[PathBuf],
) -> Result<Vec<EntryPlan>, CreateError> {
    plan_with_stats(roots, exclude).map(|(entries, _)| entries)
}

/// 规划并返回跳过的符号链接/特殊文件数量。
pub(crate) fn plan_with_stats(
    roots: &[SourceRoot],
    exclude: &[PathBuf],
) -> Result<(Vec<EntryPlan>, usize), CreateError> {
    if roots.is_empty() {
        return Err(CreateError::NoSources);
    }

    let mut entries = Vec::new();
    let mut skipped = 0;
    let mut seen = HashMap::new();

    for root in roots {
        plan_root(root, exclude, &mut entries, &mut skipped)?;
    }

    for entry in &entries {
        let key = entry.archive_path.trim_end_matches('/').to_lowercase();
        if seen.insert(key, entry.archive_path.clone()).is_some() {
            return Err(CreateError::DuplicateEntry(entry.archive_path.clone()));
        }
    }

    Ok((entries, skipped))
}

fn plan_root(
    root: &SourceRoot,
    exclude: &[PathBuf],
    entries: &mut Vec<EntryPlan>,
    skipped: &mut usize,
) -> Result<(), CreateError> {
    let metadata = fs::symlink_metadata(&root.path)
        .map_err(|_| CreateError::SourceMissing(root.path.clone()))?;

    if metadata.file_type().is_symlink() || (!metadata.is_dir() && !metadata.is_file()) {
        *skipped += 1;
        return Ok(());
    }
    // 即使不把根名写进归档（追加时的临时目录），也必须校验源路径可表示。
    let _ = file_name(&root.path)?;

    let initial_rel = if metadata.is_dir() {
        if root.include_root {
            file_name(&root.path)?
        } else {
            String::new()
        }
    } else {
        file_name(&root.path)?
    };

    let mut stack = vec![(root.path.clone(), initial_rel)];
    while let Some((path, rel)) = stack.pop() {
        let metadata =
            fs::symlink_metadata(&path).map_err(|_| CreateError::SourceMissing(path.clone()))?;
        if metadata.file_type().is_symlink() {
            *skipped += 1;
            continue;
        }

        if metadata.is_dir() {
            if !rel.is_empty() {
                entries.push(EntryPlan {
                    archive_path: archive_path(&rel, &path, true)?,
                    source: None,
                    size: 0,
                    mtime: mtime(&metadata),
                    mtime_kind: MtimeKind::Unix,
                    is_dir: true,
                });
            }

            let mut children = fs::read_dir(&path)
                .map_err(|error| CreateError::Io(error.to_string()))?
                .map(|child| child.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| CreateError::Io(error.to_string()))?;
            children.sort_by_key(|child| {
                child
                    .file_name()
                    .map(|name| name.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            });

            for child in children.into_iter().rev() {
                let name = file_name(&child)?;
                let child_rel = if rel.is_empty() {
                    name
                } else {
                    format!("{rel}/{name}")
                };
                stack.push((child, child_rel));
            }
        } else if metadata.is_file() {
            if is_excluded(&path, exclude) {
                continue;
            }
            entries.push(EntryPlan {
                archive_path: archive_path(&rel, &path, false)?,
                source: Some(path),
                size: metadata.len(),
                mtime: mtime(&metadata),
                mtime_kind: MtimeKind::Unix,
                is_dir: false,
            });
        } else {
            *skipped += 1;
        }
    }

    Ok(())
}

fn file_name(path: &Path) -> Result<String, CreateError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| CreateError::InvalidName(path.to_path_buf()))
}

fn archive_path(rel: &str, path: &Path, is_dir: bool) -> Result<String, CreateError> {
    let parsed = ArcPath::parse(rel).map_err(|_| CreateError::InvalidName(path.to_path_buf()))?;
    if is_dir {
        Ok(format!("{}/", parsed.as_str()))
    } else {
        Ok(parsed.as_str().to_owned())
    }
}

fn is_excluded(path: &Path, exclude: &[PathBuf]) -> bool {
    exclude.iter().any(|candidate| same_path(candidate, path))
}

fn same_path(left: &Path, right: &Path) -> bool {
    if cfg!(windows) {
        left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
    } else {
        left == right
    }
}

fn mtime(metadata: &fs::Metadata) -> Option<i64> {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
}

/// 新建一个归档；追加在后续任务里接入。
pub fn run_create(
    request: &CreateRequest,
    progress: &mut dyn FnMut(CreateProgress),
    cancel: &CancelToken,
) -> Result<CreateReport, CreateError> {
    if request.sources.is_empty() {
        return Err(CreateError::NoSources);
    }

    let is_append = request.append_to.is_some();
    let target = request.append_to.as_deref().unwrap_or(&request.output);
    if !format_matches(target, request.format) {
        return Err(CreateError::UnsupportedFormat(target.display().to_string()));
    }
    if !is_append && !request.overwrite && target.exists() {
        return Err(CreateError::OutputExists);
    }
    if request
        .sources
        .iter()
        .any(|source| same_path(source, target))
    {
        return Err(CreateError::OutputIsSource);
    }

    let temp = temp_path(target)?;
    let exclude = [target.to_path_buf(), temp.clone()];
    let (plans, skipped_symlinks, _append_guard) = if let Some(archive) = &request.append_to {
        let (plans, skipped, guard) = prepare_append(archive, request, &exclude, cancel)?;
        (plans, skipped, Some(guard))
    } else {
        let (plans, skipped) = plan_with_stats(&source_roots(&request.sources), &exclude)?;
        (plans, skipped, None)
    };

    if plans.is_empty() {
        return Err(CreateError::NoEntries);
    }
    let total = plans.iter().map(|plan| plan.size).sum::<u64>();

    let result = write_archive(
        &temp,
        request.format,
        request.level,
        &plans,
        total,
        progress,
        cancel,
    );
    let result = match result {
        Ok(()) => {
            if !is_append && !request.overwrite && target.exists() {
                Err(CreateError::OutputExists)
            } else {
                atomic_replace(&temp, target)
            }
        }
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }

    Ok(CreateReport {
        output: target.to_path_buf(),
        entries: plans.len(),
        bytes: total,
        skipped_symlinks,
    })
}

fn format_matches(path: &Path, format: OutputFormat) -> bool {
    format_from_path(path) == Some(format)
}

pub(crate) fn format_from_path(path: &Path) -> Option<OutputFormat> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Some(OutputFormat::TarGz)
    } else if name.ends_with(".zip") {
        Some(OutputFormat::Zip)
    } else if name.ends_with(".7z") {
        Some(OutputFormat::SevenZ)
    } else if name.ends_with(".tar") {
        Some(OutputFormat::Tar)
    } else {
        None
    }
}

fn prepare_append(
    archive: &Path,
    request: &CreateRequest,
    exclude: &[PathBuf],
    cancel: &CancelToken,
) -> Result<(Vec<EntryPlan>, usize, TempDirGuard), CreateError> {
    if !archive.is_file() {
        return Err(CreateError::SourceMissing(archive.to_path_buf()));
    }
    if format_from_path(archive) != Some(request.format) {
        return Err(CreateError::UnsupportedFormat(
            archive.display().to_string(),
        ));
    }

    let listing = list_archive(archive, None, request.encoding.as_deref())
        .map_err(|error| map_archive(error, cancel))?;
    if listing.entries.iter().any(|entry| entry.encrypted) {
        return Err(CreateError::EncryptedAppend);
    }

    let temp_dir = create_temp_dir()?;
    let guard = TempDirGuard(temp_dir.clone());
    extract_old(
        archive,
        &listing,
        &temp_dir,
        request.encoding.as_deref(),
        cancel,
    )?;
    let (plans, skipped) = plan_append(&temp_dir, &listing, &request.sources, exclude)?;
    Ok((plans, skipped, guard))
}

pub(crate) fn extract_old(
    archive: &Path,
    listing: &ArchiveListing,
    dest: &Path,
    encoding: Option<&str>,
    cancel: &CancelToken,
) -> Result<(), CreateError> {
    let hint = parse_encoding_slug(encoding).map_err(|error| map_archive(error, cancel))?;
    let mut reader = open_reader_with_encoding(archive, None, hint)
        .map_err(|error| map_archive(error, cancel))?;
    let old_bytes = listing
        .entries
        .iter()
        .filter_map(|entry| entry.size)
        .sum::<u64>();
    let default = Limits::default();
    let limits = Limits {
        max_total_bytes: old_bytes
            .saturating_add(1 << 30)
            .max(default.max_total_bytes),
        max_ratio: default.max_ratio,
        max_entries: (listing.entries.len() + 1024).max(default.max_entries),
    };
    let options = ExtractOptions {
        dest: dest.to_path_buf(),
        conflict: ConflictPolicy::Overwrite,
        password: None,
        limits,
        preserve_mtime: false,
        encoding: hint,
    };
    extract(
        reader.as_mut(),
        &listing.entries,
        &options,
        &NoopProgress,
        cancel,
    )
    .map_err(|error| map_archive(error, cancel))?;
    Ok(())
}

fn plan_append(
    temp_dir: &Path,
    listing: &ArchiveListing,
    sources: &[PathBuf],
    exclude: &[PathBuf],
) -> Result<(Vec<EntryPlan>, usize), CreateError> {
    let old_root = SourceRoot {
        path: temp_dir.to_path_buf(),
        include_root: false,
    };
    let (mut old_plans, skipped_old) = plan_with_stats(std::slice::from_ref(&old_root), exclude)?;
    let old_meta: HashMap<String, (Option<i64>, MtimeKind)> = listing
        .entries
        .iter()
        .map(|entry| {
            (
                entry.path.as_str().trim_end_matches('/').to_lowercase(),
                (entry.mtime, entry.mtime_kind),
            )
        })
        .collect();
    for plan in &mut old_plans {
        if let Some((mtime, kind)) = old_meta.get(&plan_key(plan)) {
            plan.mtime = *mtime;
            plan.mtime_kind = *kind;
        }
    }

    let (new_plans, skipped_new) = plan_with_stats(&source_roots(sources), exclude)?;
    let new_keys: HashMap<String, bool> = new_plans
        .iter()
        .map(|plan| (plan_key(plan), plan.is_dir))
        .collect();
    let mut plans: Vec<EntryPlan> = old_plans
        .into_iter()
        .filter(|plan| !is_shadowed(plan, &new_keys))
        .collect();
    plans.extend(new_plans);
    Ok((plans, skipped_old + skipped_new))
}

fn plan_key(plan: &EntryPlan) -> String {
    plan.archive_path.trim_end_matches('/').to_lowercase()
}

/// 新源优先：同路径、或旧条目位于新文件路径之下时丢弃旧条目。
fn is_shadowed(old: &EntryPlan, new: &HashMap<String, bool>) -> bool {
    let key = plan_key(old);
    if new.contains_key(&key) {
        return true;
    }
    let mut prefix = key.as_str();
    while let Some((parent, _)) = prefix.rsplit_once('/') {
        if new.get(parent) == Some(&false) {
            return true;
        }
        prefix = parent;
    }
    false
}

pub(crate) struct TempDirGuard(pub(crate) PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn create_temp_dir() -> Result<PathBuf, CreateError> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir()
        .join("ZexArch")
        .join("create")
        .join(format!("{}-{nanos}", std::process::id()));
    fs::create_dir_all(&path).map_err(|error| CreateError::Io(error.to_string()))?;
    Ok(path)
}

pub(crate) fn temp_path(output: &Path) -> Result<PathBuf, CreateError> {
    let name = output
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CreateError::Io("invalid output path".to_owned()))?;
    Ok(output.with_file_name(format!("{name}.zexpart")))
}

pub(crate) fn write_archive(
    temp: &Path,
    format: OutputFormat,
    level: CompressionLevel,
    plans: &[EntryPlan],
    total: u64,
    progress: &mut dyn FnMut(CreateProgress),
    cancel: &CancelToken,
) -> Result<(), CreateError> {
    let mut writer =
        create_writer(temp, format, level).map_err(|error| map_archive(error, cancel))?;
    let mut processed = 0u64;
    let mut last_emit = Instant::now();
    let mut last_bytes = 0u64;

    for plan in plans {
        if cancel.is_cancelled() {
            return Err(CreateError::Cancelled);
        }
        let mtime = plan.mtime.map(|seconds| (seconds, plan.mtime_kind));
        if plan.is_dir {
            writer
                .add_dir(&plan.archive_path, mtime)
                .map_err(|error| map_archive(error, cancel))?;
            continue;
        }

        let source = plan
            .source
            .as_ref()
            .ok_or_else(|| CreateError::Io("entry has no source".to_owned()))?;
        progress(CreateProgress {
            processed,
            total,
            current: plan.archive_path.clone(),
        });
        let file = File::open(source).map_err(|_| CreateError::SourceMissing(source.clone()))?;
        let mut reader = ProgressReader {
            file,
            entry: plan,
            processed: &mut processed,
            total,
            progress: &mut *progress,
            last_emit: &mut last_emit,
            last_bytes: &mut last_bytes,
            cancel,
        };
        writer
            .add_file(&plan.archive_path, mtime, plan.size, &mut reader)
            .map_err(|error| map_archive(error, cancel))?;
    }

    writer
        .finish()
        .map_err(|error| map_archive(error, cancel))?;
    progress(CreateProgress {
        processed: total,
        total,
        current: String::new(),
    });
    Ok(())
}

struct ProgressReader<'a> {
    file: File,
    entry: &'a EntryPlan,
    processed: &'a mut u64,
    total: u64,
    progress: &'a mut dyn FnMut(CreateProgress),
    last_emit: &'a mut Instant,
    last_bytes: &'a mut u64,
    cancel: &'a CancelToken,
}

impl Read for ProgressReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.is_cancelled() {
            // 不能用 Interrupted：`io::copy` 会把它当作可重试错误无限重试。
            return Err(std::io::Error::other("cancelled"));
        }
        let read = self.file.read(buf)?;
        if read > 0 {
            *self.processed += read as u64;
            let due = self.last_emit.elapsed() >= Duration::from_millis(100)
                || *self.processed - *self.last_bytes >= 1024 * 1024;
            if due {
                (self.progress)(CreateProgress {
                    processed: *self.processed,
                    total: self.total,
                    current: self.entry.archive_path.clone(),
                });
                *self.last_emit = Instant::now();
                *self.last_bytes = *self.processed;
            }
        }
        Ok(read)
    }
}

pub(crate) fn map_archive(error: ArchiveError, cancel: &CancelToken) -> CreateError {
    if cancel.is_cancelled() || error.kind == ErrorKind::Cancelled {
        return CreateError::Cancelled;
    }
    match error.kind {
        ErrorKind::Unsupported => CreateError::UnsupportedFormat(error.detail),
        ErrorKind::LimitExceeded => CreateError::LimitExceeded(error.detail),
        ErrorKind::PasswordRequired | ErrorKind::WrongPassword => CreateError::EncryptedAppend,
        _ => CreateError::Io(error.detail),
    }
}

/// 删除超过 `max_age` 的创建临时目录。
pub fn cleanup_create_cache(max_age: Duration) {
    let root = std::env::temp_dir().join("ZexArch").join("create");
    cleanup_create_cache_in(&root, max_age);
}

fn cleanup_create_cache_in(root: &Path, max_age: Duration) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let expired = entry
            .metadata()
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|age| age >= max_age);
        if expired {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(windows)]
pub(crate) fn atomic_replace(temp: &Path, target: &Path) -> Result<(), CreateError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let temp: Vec<u16> = temp.as_os_str().encode_wide().chain([0]).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain([0]).collect();
    let result = unsafe {
        MoveFileExW(
            temp.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result != 0 {
        Ok(())
    } else {
        Err(CreateError::Io(std::io::Error::last_os_error().to_string()))
    }
}

#[cfg(not(windows))]
pub(crate) fn atomic_replace(temp: &Path, target: &Path) -> Result<(), CreateError> {
    fs::rename(temp, target).map_err(|error| CreateError::Io(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_removes_expired_create_directories() {
        let root = tempfile::tempdir().unwrap();
        let child = root.path().join("old");
        fs::create_dir(&child).unwrap();
        fs::write(child.join("file"), b"x").unwrap();

        cleanup_create_cache_in(root.path(), Duration::ZERO);
        assert!(!child.exists());
    }
}
