//! 压缩创建：源路径规划、写入、进度与取消。
//!
//! 本模块不依赖 UI；路径遍历、冲突判定与临时文件替换都在这里完成。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use zex_core::path::ArcPath;
use zex_core::MtimeKind;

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
        let key = entry
            .archive_path
            .trim_end_matches('/')
            .to_lowercase();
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
    let metadata =
        fs::symlink_metadata(&root.path).map_err(|_| CreateError::SourceMissing(root.path.clone()))?;

    if metadata.file_type().is_symlink() || (!metadata.is_dir() && !metadata.is_file()) {
        *skipped += 1;
        return Ok(());
    }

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
        let metadata = fs::symlink_metadata(&path)
            .map_err(|_| CreateError::SourceMissing(path.clone()))?;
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
    let parsed =
        ArcPath::parse(rel).map_err(|_| CreateError::InvalidName(path.to_path_buf()))?;
    if is_dir {
        Ok(format!("{}/", parsed.as_str()))
    } else {
        Ok(parsed.as_str().to_owned())
    }
}

fn is_excluded(path: &Path, exclude: &[PathBuf]) -> bool {
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zexpart"))
    {
        return true;
    }
    exclude.iter().any(|candidate| candidate == path)
}

fn mtime(metadata: &fs::Metadata) -> Option<i64> {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
}
