use std::collections::HashMap;

use zex_core::progress::CancelToken;
use zex_core::{ArcPath, ArchiveError, ArchiveReader, Entry, EntrySink, ErrorKind, MtimeKind};

/// 只实现随机访问接口；`stream_entries` 使用 trait 提供的默认实现。
struct MapReader {
    order: Vec<String>,
    files: HashMap<String, Vec<u8>>,
    dirs: Vec<String>,
    reads: Vec<String>,
}

impl MapReader {
    fn new(entries: &[(&str, &[u8])]) -> Self {
        Self {
            order: entries.iter().map(|(path, _)| path.to_string()).collect(),
            files: entries
                .iter()
                .map(|(path, data)| (path.to_string(), data.to_vec()))
                .collect(),
            dirs: Vec::new(),
            reads: Vec::new(),
        }
    }

    fn with_dir(mut self, path: &str) -> Self {
        self.order.push(path.to_owned());
        self.dirs.push(path.to_owned());
        self
    }
}

impl ArchiveReader for MapReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        Ok(self
            .order
            .iter()
            .map(|path| Entry {
                path: ArcPath::parse(path).unwrap(),
                size: Some(self.files.get(path).map_or(0, |data| data.len() as u64)),
                compressed: None,
                mtime: None,
                mtime_kind: MtimeKind::Unix,
                is_dir: self.dirs.contains(path),
                encrypted: false,
            })
            .collect())
    }

    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError> {
        self.reads.push(path.as_str().to_owned());
        let data = self
            .files
            .get(path.as_str())
            .ok_or_else(|| ArchiveError::new(ErrorKind::Corrupt, "not found"))?;
        out.write_all(data)
            .map_err(|error| ArchiveError::new(ErrorKind::Io, error.to_string()))
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        Ok(self.files.get(path.as_str()).cloned().unwrap_or_default())
    }
}

#[derive(Default)]
struct RecordingSink {
    entries: Vec<(String, Vec<u8>)>,
    current: String,
    data: Vec<u8>,
    only: Option<&'static str>,
    cancel_after_first: Option<CancelToken>,
}

impl EntrySink for RecordingSink {
    fn begin_entry(&mut self, entry: &Entry) -> Result<(), ArchiveError> {
        self.current = entry.path.as_str().to_owned();
        self.data.clear();
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
        self.data.extend_from_slice(data);
        Ok(())
    }

    fn end_entry(&mut self) -> Result<(), ArchiveError> {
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

    fn wants_entry(&self, entry: &Entry) -> bool {
        self.only.is_none_or(|only| entry.path.as_str() == only)
    }
}

#[test]
fn default_stream_entries_reads_each_entry_once_in_order() {
    let mut reader = MapReader::new(&[("a.txt", b"aaa"), ("b.txt", b"bbb")]);
    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries,
        vec![
            ("a.txt".to_string(), b"aaa".to_vec()),
            ("b.txt".to_string(), b"bbb".to_vec()),
        ]
    );
    assert_eq!(reader.reads, ["a.txt", "b.txt"]);
}

#[test]
fn default_stream_entries_honours_wants_entry() {
    let mut reader = MapReader::new(&[("a.txt", b"aaa"), ("b.txt", b"bbb")]);
    let mut sink = RecordingSink {
        only: Some("b.txt"),
        ..RecordingSink::default()
    };
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(sink.entries, vec![("b.txt".to_string(), b"bbb".to_vec())]);
    assert_eq!(reader.reads, ["b.txt"], "unwanted entries must not be read");
}

#[test]
fn default_stream_entries_skips_read_entry_for_directories() {
    let mut reader = MapReader::new(&[("a.txt", b"aaa")]).with_dir("nested");
    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries,
        vec![
            ("a.txt".to_string(), b"aaa".to_vec()),
            ("nested".to_string(), Vec::new()),
        ]
    );
    assert_eq!(
        reader.reads,
        ["a.txt"],
        "directories have no content to read"
    );
}

#[test]
fn default_stream_entries_stops_after_cancellation() {
    let mut reader = MapReader::new(&[("a.txt", b"aaa"), ("b.txt", b"bbb")]);
    let token = CancelToken::new();
    let mut sink = RecordingSink {
        cancel_after_first: Some(token.clone()),
        ..RecordingSink::default()
    };

    let error = reader.stream_entries(&mut sink, &token).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert_eq!(sink.entries.len(), 1);
    assert_eq!(reader.reads, ["a.txt"]);
}
