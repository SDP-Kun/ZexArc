//! 系统级拖出：把归档条目解压到缓存目录，再用 `CF_HDROP` 交给 Windows 拖放。
//!
//! 解压发生在 Explorer 第一次调用 `IDataObject::GetData` 时，因此
//! `DoDragDrop` 会阻塞 UI 线程；这与 Windows 文件管理器的行为一致。

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 一次系统拖出请求。
#[derive(Debug, Clone)]
pub struct DragRequest {
    /// 归档文件路径。
    pub archive: PathBuf,
    /// 要拖出的归档内路径；结尾 `/` 表示目录。
    pub entries: Vec<String>,
    /// 文件名编码标识；`None` 表示自动探测。
    pub encoding: Option<String>,
    /// 未压缩总大小，用于拒绝过大的拖出。
    pub total_bytes: u64,
}

/// 系统拖出上限：2 GiB。
pub const MAX_SYSTEM_DRAG_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Explorer 复制文件可能晚于 `DoDragDrop` 返回，延后清理避免竞态。
const CACHE_CLEANUP_DELAY: Duration = Duration::from_secs(120);

/// 总大小是否允许走 Windows 系统拖放。
pub fn system_drag_allowed(total_bytes: u64) -> bool {
    total_bytes <= MAX_SYSTEM_DRAG_BYTES
}

/// 拖出缓存根目录：`%LOCALAPPDATA%\ZexArch\cache\drag`。
pub fn drag_cache_dir() -> PathBuf {
    drag_cache_dir_from(std::env::var_os("LOCALAPPDATA"))
}

fn drag_cache_dir_from(local_appdata: Option<std::ffi::OsString>) -> PathBuf {
    let base = local_appdata
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("ZexArch").join("cache").join("drag")
}

/// 删除超过 `max_age` 的拖出缓存目录；失败不阻塞启动。
pub fn cleanup_drag_cache(max_age: Duration) {
    let base = drag_cache_dir();
    let Ok(entries) = std::fs::read_dir(&base) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }
        let expired = metadata
            .modified()
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > max_age);
        if expired {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// 生成 `CF_HDROP` 使用的 `DROPFILES` 字节块。
///
/// 前 20 字节是 `DROPFILES`：`pFiles = 20`、`fWide = 1`；随后是
/// UTF-16LE 路径，每条路径以 NUL 结尾，整个列表再补一个 NUL。
pub fn dropfiles_bytes(paths: &[PathBuf]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&20u32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&1i32.to_le_bytes());
    for path in paths {
        for unit in path.to_string_lossy().encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(&[0, 0]);
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

/// 把归档内路径映射到缓存目录中的实际落盘路径。
fn drop_paths(cache_dir: &Path, entries: &[String]) -> Vec<PathBuf> {
    entries
        .iter()
        .filter_map(|entry| {
            let trimmed = entry.trim_end_matches('/');
            if trimmed.is_empty() {
                return None;
            }
            let mut path = cache_dir.to_path_buf();
            for segment in trimmed.split('/').filter(|segment| !segment.is_empty()) {
                path.push(segment);
            }
            Some(path)
        })
        .collect()
}

/// 每次拖出使用独立目录，避免并发或重试互相覆盖。
fn unique_drag_cache_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    drag_cache_dir().join(format!("{}-{nanos}", std::process::id()))
}

/// 启动一次系统拖出；成功返回表示拖放已结束（可能被取消）。
#[cfg(windows)]
pub fn start_system_drag(request: DragRequest) -> Result<(), String> {
    if !system_drag_allowed(request.total_bytes) {
        return Err(format!(
            "selection exceeds the {} byte limit",
            MAX_SYSTEM_DRAG_BYTES
        ));
    }
    if request.entries.is_empty() {
        return Err("nothing to drag".to_owned());
    }
    platform::start(request)
}

/// 非 Windows 平台没有系统拖出。
#[cfg(not(windows))]
pub fn start_system_drag(_request: DragRequest) -> Result<(), String> {
    Err("system drag-out is only supported on Windows".to_owned())
}

#[cfg(windows)]
mod platform {
    use std::mem::ManuallyDrop;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use windows::core::{implement, Error, Ref, Result as WinResult, BOOL, HRESULT};
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, DV_E_DVASPECT,
        DV_E_FORMATETC, DV_E_TYMED, E_FAIL, E_NOTIMPL, E_OUTOFMEMORY, E_POINTER, S_OK,
    };
    use windows::Win32::System::Com::{
        IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, DATADIR_GET,
        DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::{
        DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, CF_HDROP, DROPEFFECT,
        DROPEFFECT_COPY, DROPEFFECT_NONE,
    };
    use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
    use windows::Win32::UI::Shell::SHCreateStdEnumFmtEtc;
    use zex_app::ExtractRequest;
    use zex_core::extract::ConflictPolicy;
    use zex_core::progress::CancelToken;

    use super::{
        drop_paths, dropfiles_bytes, unique_drag_cache_dir, DragRequest, CACHE_CLEANUP_DELAY,
    };

    thread_local! {
        static OLE_INIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    fn init_ole() {
        OLE_INIT.with(|initialized| {
            if initialized.get() {
                return;
            }
            // winit 通常已经初始化 OLE；这里只做兜底，失败交给 DoDragDrop 报错。
            unsafe {
                let _ = OleInitialize(None);
            }
            initialized.set(true);
        });
    }

    fn hdrop_format() -> FORMATETC {
        FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    fn hglobal_medium(bytes: &[u8]) -> WinResult<STGMEDIUM> {
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            let pointer = GlobalLock(handle);
            if pointer.is_null() {
                let _ = windows::Win32::Foundation::GlobalFree(Some(handle));
                return Err(Error::from(E_OUTOFMEMORY));
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(handle);
            Ok(STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: STGMEDIUM_0 { hGlobal: handle },
                pUnkForRelease: ManuallyDrop::new(None),
            })
        }
    }

    #[implement(IDataObject)]
    struct FileDataObject {
        request: DragRequest,
        cache_dir: PathBuf,
        extracted: Mutex<Option<Vec<PathBuf>>>,
        error: Arc<Mutex<Option<String>>>,
    }

    impl FileDataObject {
        fn check_format(&self, format: *const FORMATETC) -> HRESULT {
            let Some(format) = (unsafe { format.as_ref() }) else {
                return E_POINTER;
            };
            if format.cfFormat != CF_HDROP.0 {
                return DV_E_FORMATETC;
            }
            if format.dwAspect != DVASPECT_CONTENT.0 {
                return DV_E_DVASPECT;
            }
            if format.tymed & TYMED_HGLOBAL.0 as u32 == 0 {
                return DV_E_TYMED;
            }
            S_OK
        }

        fn extract(&self) -> Result<Vec<PathBuf>, String> {
            let mut slot = self
                .extracted
                .lock()
                .map_err(|_| "drag cache state is poisoned".to_owned())?;
            if let Some(paths) = slot.as_ref() {
                return Ok(paths.clone());
            }
            if let Err(error) = std::fs::create_dir_all(&self.cache_dir) {
                return Err(format!("cannot create drag cache: {error}"));
            }
            let request = ExtractRequest {
                archive: self.request.archive.clone(),
                dest: self.cache_dir.clone(),
                conflict: ConflictPolicy::Overwrite,
                entries: Some(self.request.entries.clone()),
                password: None,
                encoding: self.request.encoding.clone(),
            };
            match zex_app::run_extract(request, &|_| {}, CancelToken::new()) {
                Ok(_) => {
                    let paths: Vec<PathBuf> = drop_paths(&self.cache_dir, &self.request.entries)
                        .into_iter()
                        .filter(|path| path.exists())
                        .collect();
                    if paths.is_empty() {
                        let message = "no extracted files to drag".to_owned();
                        if let Ok(mut slot) = self.error.lock() {
                            *slot = Some(message.clone());
                        }
                        return Err(message);
                    }
                    *slot = Some(paths.clone());
                    Ok(paths)
                }
                Err(error) => {
                    let message = error.to_string();
                    if let Ok(mut slot) = self.error.lock() {
                        *slot = Some(message.clone());
                    }
                    Err(message)
                }
            }
        }
    }

    impl IDataObject_Impl for FileDataObject_Impl {
        fn GetData(&self, pformatetcin: *const FORMATETC) -> WinResult<STGMEDIUM> {
            let status = self.check_format(pformatetcin);
            if status.is_err() {
                return Err(status.into());
            }
            let paths = self.extract().map_err(|_| Error::from(E_FAIL))?;
            hglobal_medium(&dropfiles_bytes(&paths))
        }

        fn GetDataHere(
            &self,
            _pformatetc: *const FORMATETC,
            _pmedium: *mut STGMEDIUM,
        ) -> WinResult<()> {
            Err(E_NOTIMPL.into())
        }

        fn QueryGetData(&self, pformatetc: *const FORMATETC) -> HRESULT {
            self.check_format(pformatetc)
        }

        fn GetCanonicalFormatEtc(
            &self,
            _pformatectin: *const FORMATETC,
            _pformatetcout: *mut FORMATETC,
        ) -> HRESULT {
            E_NOTIMPL
        }

        fn SetData(
            &self,
            _pformatetc: *const FORMATETC,
            _pmedium: *const STGMEDIUM,
            _frelease: BOOL,
        ) -> WinResult<()> {
            Err(E_NOTIMPL.into())
        }

        fn EnumFormatEtc(&self, dwdirection: u32) -> WinResult<IEnumFORMATETC> {
            if dwdirection != DATADIR_GET.0 as u32 {
                return Err(E_NOTIMPL.into());
            }
            unsafe { SHCreateStdEnumFmtEtc(&[hdrop_format()]) }
        }

        fn DAdvise(
            &self,
            _pformatetc: *const FORMATETC,
            _advf: u32,
            _padvsink: Ref<IAdviseSink>,
        ) -> WinResult<u32> {
            Err(E_NOTIMPL.into())
        }

        fn DUnadvise(&self, _dwconnection: u32) -> WinResult<()> {
            Err(E_NOTIMPL.into())
        }

        fn EnumDAdvise(&self) -> WinResult<IEnumSTATDATA> {
            Err(E_NOTIMPL.into())
        }
    }

    #[implement(IDropSource)]
    struct FileDropSource;

    impl IDropSource_Impl for FileDropSource_Impl {
        fn QueryContinueDrag(
            &self,
            fescapepressed: BOOL,
            grfkeystate: MODIFIERKEYS_FLAGS,
        ) -> HRESULT {
            if fescapepressed.as_bool() {
                DRAGDROP_S_CANCEL
            } else if grfkeystate.contains(MK_LBUTTON) {
                S_OK
            } else {
                DRAGDROP_S_DROP
            }
        }

        fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    pub(super) fn start(request: DragRequest) -> Result<(), String> {
        init_ole();
        let cache_dir = unique_drag_cache_dir();
        let error = Arc::new(Mutex::new(None));
        let data: IDataObject = FileDataObject {
            request,
            cache_dir: cache_dir.clone(),
            extracted: Mutex::new(None),
            error: error.clone(),
        }
        .into();
        let source: IDropSource = FileDropSource.into();
        let mut effect = DROPEFFECT_NONE;
        let status = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };

        if let Some(message) = error.lock().ok().and_then(|mut slot| slot.take()) {
            // 解压失败时保留缓存，方便用户找回已落盘的部分。
            return Err(message);
        }
        if status.is_err() {
            if !cache_dir.exists() {
                let _ = std::fs::remove_dir_all(&cache_dir);
            }
            return Err(format!("DoDragDrop failed: 0x{:08X}", status.0 as u32));
        }
        if effect.0 & DROPEFFECT_COPY.0 != 0 {
            schedule_cleanup(cache_dir);
        } else {
            let _ = std::fs::remove_dir_all(&cache_dir);
        }
        Ok(())
    }

    fn schedule_cleanup(path: PathBuf) {
        let _ = std::thread::spawn(move || {
            std::thread::sleep(CACHE_CLEANUP_DELAY);
            let _ = std::fs::remove_dir_all(path);
        });
    }

    #[cfg(test)]
    pub(super) fn data_object_for_test(request: DragRequest, cache_dir: PathBuf) -> IDataObject {
        FileDataObject {
            request,
            cache_dir,
            extracted: Mutex::new(None),
            error: Arc::new(Mutex::new(None)),
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropfiles_layout_is_wide_and_null_terminated() {
        let bytes = dropfiles_bytes(&[PathBuf::from(r"C:\a\b.txt")]);
        assert_eq!(
            bytes.len(),
            20 + ("C:\\a\\b.txt".encode_utf16().count() + 2) * 2
        );
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 20);
        assert_eq!(i32::from_le_bytes(bytes[4..8].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(bytes[8..12].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(bytes[12..16].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(bytes[16..20].try_into().unwrap()), 1);
        let tail: Vec<u16> = bytes[20..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        assert_eq!(tail.last().copied(), Some(0));
        assert_eq!(tail.get(tail.len() - 2).copied(), Some(0));
        let path = String::from_utf16_lossy(&tail[..tail.len() - 2]);
        assert_eq!(path, "C:\\a\\b.txt");
    }

    #[test]
    fn drag_cache_dir_uses_local_appdata() {
        let expected = PathBuf::from(r"C:\Users\tester\AppData\Local")
            .join("ZexArch")
            .join("cache")
            .join("drag");
        assert_eq!(
            drag_cache_dir_from(Some(r"C:\Users\tester\AppData\Local".into())),
            expected
        );
        assert!(drag_cache_dir().ends_with(Path::new("ZexArch").join("cache").join("drag")));
    }

    #[test]
    fn rejects_system_drag_over_two_gibibytes() {
        assert!(system_drag_allowed(1024));
        assert!(system_drag_allowed(MAX_SYSTEM_DRAG_BYTES));
        assert!(!system_drag_allowed(MAX_SYSTEM_DRAG_BYTES + 1));
    }

    #[test]
    fn start_system_drag_refuses_oversized_requests() {
        let request = DragRequest {
            archive: PathBuf::from("a.zip"),
            entries: vec!["a.txt".to_owned()],
            encoding: None,
            total_bytes: MAX_SYSTEM_DRAG_BYTES + 1,
        };
        assert!(start_system_drag(request).is_err());
    }

    #[test]
    fn drop_paths_keep_entry_names_and_folders() {
        let cache = PathBuf::from("cache");
        assert_eq!(
            drop_paths(
                &cache,
                &["docs/a.txt".to_owned(), "empty/".to_owned(), "/".to_owned()]
            ),
            vec![cache.join("docs").join("a.txt"), cache.join("empty"),]
        );
    }

    #[cfg(windows)]
    #[test]
    fn data_object_extracts_entries_and_exposes_cf_hdrop() {
        use std::io::Write;

        use windows::Win32::Foundation::S_OK;
        use windows::Win32::System::Com::{
            IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
        };
        use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
        use windows::Win32::System::Ole::{ReleaseStgMedium, CF_HDROP};

        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        {
            let file = std::fs::File::create(&archive).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("docs/inner.txt", options).unwrap();
            zip.write_all(b"hello").unwrap();
            zip.finish().unwrap();
        }
        let cache = dir.path().join("cache");
        let request = DragRequest {
            archive,
            entries: vec!["docs/inner.txt".to_owned()],
            encoding: None,
            total_bytes: 5,
        };
        let object: IDataObject = platform::data_object_for_test(request, cache.clone());
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        assert_eq!(unsafe { object.QueryGetData(&format) }, S_OK);
        let unsupported = FORMATETC {
            cfFormat: 1,
            ..format
        };
        assert_ne!(unsafe { object.QueryGetData(&unsupported) }, S_OK);

        let mut medium = unsafe { object.GetData(&format) }.unwrap();
        let handle = unsafe { medium.u.hGlobal };
        let pointer = unsafe { GlobalLock(handle) };
        assert!(!pointer.is_null());
        let size = unsafe { GlobalSize(handle) };
        let bytes = unsafe { std::slice::from_raw_parts(pointer.cast::<u8>(), size) };
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 20);
        assert_eq!(i32::from_le_bytes(bytes[16..20].try_into().unwrap()), 1);
        let units: Vec<u16> = bytes[20..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let end = units.iter().position(|&unit| unit == 0).unwrap();
        let path = PathBuf::from(String::from_utf16_lossy(&units[..end]));
        assert!(path.is_file(), "{}", path.display());
        assert_eq!(path.file_name().unwrap(), "inner.txt");
        assert_eq!(std::fs::read(&path).unwrap(), b"hello");
        assert!(cache.join("docs").is_dir());
        let _ = unsafe { GlobalUnlock(handle) };
        unsafe { ReleaseStgMedium(&mut medium) };
    }
}
