//! Explorer 右键菜单 COM 服务器。
//!
//! 只做菜单与启动参数拼接；解压/压缩由主程序 CLI 完成。

#![cfg(windows)]

use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::core::{implement, Interface, Ref, BOOL, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOTIMPL, HMODULE, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{
    CoTaskMemAlloc, CoTaskMemFree, IBindCtx, IClassFactory, IClassFactory_Impl,
};
use windows::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IEnumExplorerCommand_Impl, IExplorerCommand, IExplorerCommand_Impl,
    IShellItemArray, ShellExecuteW, ECF_HASSUBCOMMANDS, ECS_ENABLED, ECS_HIDDEN, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, SW_SHOWNORMAL};
use zex_app::is_supported_archive;
use zex_app::shell::ShellMenuCommand;

const CLSID_U128: u128 = 0x7B3C_9A4E_2F6D_4C8B_9E1A_5D2F_8C7A_6B10;
const CLSID: GUID = GUID::from_u128(CLSID_U128);

/// 存活的 COM 对象数；归零后允许 Explorer 卸载 DLL，避免升级/移动时文件被锁。
static OBJECT_COUNT: AtomicUsize = AtomicUsize::new(0);

struct ObjectGuard;

impl ObjectGuard {
    fn new() -> Self {
        OBJECT_COUNT.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for ObjectGuard {
    fn drop(&mut self) {
        OBJECT_COUNT.fetch_sub(1, Ordering::SeqCst);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn to_pwstr(text: &str) -> PWSTR {
    let text = wide(text);
    unsafe {
        let memory = CoTaskMemAlloc(text.len() * 2) as *mut u16;
        std::ptr::copy_nonoverlapping(text.as_ptr(), memory, text.len());
        PWSTR(memory)
    }
}

fn module_exe() -> Option<PathBuf> {
    unsafe {
        let address = DllGetClassObject as *const () as *const u16;
        let mut module = HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(address),
            &mut module,
        )
        .ok()?;
        let mut buffer = vec![0u16; 32_768];
        let length = GetModuleFileNameW(Some(module), &mut buffer);
        if length == 0 {
            return None;
        }
        let dll = PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize]));
        Some(dll.with_file_name("ZexArch.exe"))
    }
}

fn paths_from_array(array: Ref<IShellItemArray>) -> Vec<PathBuf> {
    let Some(array) = array.as_ref() else {
        return Vec::new();
    };
    let count = unsafe { array.GetCount().unwrap_or(0) };
    let mut seen = std::collections::HashSet::new();
    (0..count)
        .filter_map(|index| unsafe {
            let item = array.GetItemAt(index).ok()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok()?;
            CoTaskMemFree(Some(name.0 as *const c_void));
            Some(PathBuf::from(path))
        })
        .filter(|path| seen.insert(path.to_string_lossy().to_lowercase()))
        .collect()
}

fn icon_path() -> String {
    module_exe()
        .map(|exe| format!("{},0", exe.to_string_lossy()))
        .unwrap_or_default()
}

fn visible(kind: ShellMenuCommand, paths: &[PathBuf]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let all_archives = paths.iter().all(|path| is_supported_archive(path));
    match kind {
        ShellMenuCommand::Open => paths.len() == 1 && all_archives,
        ShellMenuCommand::ExtractHere | ShellMenuCommand::ExtractTo => all_archives,
        ShellMenuCommand::Compress | ShellMenuCommand::Append => true,
    }
}

fn quote_arg(path: &Path) -> String {
    let text = path.to_string_lossy();
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    let mut backslashes = 0usize;
    for character in text.chars() {
        match character {
            '\\' => {
                backslashes += 1;
                quoted.push(character);
            }
            '"' => {
                quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.push(character);
                backslashes = 0;
            }
        }
    }
    if backslashes > 0 {
        quoted.push_str(&"\\".repeat(backslashes));
    }
    quoted.push('"');
    quoted
}

fn launch(kind: ShellMenuCommand, paths: &[PathBuf]) -> Result<(), String> {
    let exe =
        module_exe().ok_or_else(|| "ZexArch.exe was not found next to the shell DLL".to_owned())?;
    let flag = match kind {
        ShellMenuCommand::Open => "--shell-open",
        ShellMenuCommand::ExtractHere => "--shell-extract-here",
        ShellMenuCommand::ExtractTo => "--shell-extract-to",
        ShellMenuCommand::Compress => "--shell-compress",
        ShellMenuCommand::Append => "--shell-append",
    };
    let mut parameters = flag.to_owned();
    for path in paths {
        parameters.push(' ');
        parameters.push_str(&quote_arg(path));
    }
    if parameters.len() > 30_000 {
        return Err("Too many or too long paths for one command.".to_owned());
    }
    let operation = wide("open");
    let file = wide(&exe.to_string_lossy());
    let parameters = wide(&parameters);
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(parameters.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW returned {}", result.0 as isize))
    }
}

fn message_box(message: &str) {
    let message = wide(message);
    let title = wide("方寸");
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[implement(IExplorerCommand)]
struct RootCommand {
    _guard: ObjectGuard,
}

impl IExplorerCommand_Impl for RootCommand_Impl {
    fn GetTitle(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        Ok(to_pwstr("方寸"))
    }

    fn GetIcon(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        let icon = icon_path();
        if icon.is_empty() {
            Err(E_NOTIMPL.into())
        } else {
            Ok(to_pwstr(&icon))
        }
    }

    fn GetToolTip(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        Ok(to_pwstr("用方寸处理"))
    }

    fn GetCanonicalName(&self) -> windows::core::Result<GUID> {
        Ok(CLSID)
    }

    fn GetState(&self, items: Ref<IShellItemArray>, _slow: BOOL) -> windows::core::Result<u32> {
        if paths_from_array(items).is_empty() {
            Ok(ECS_HIDDEN.0 as u32)
        } else {
            Ok(ECS_ENABLED.0 as u32)
        }
    }

    fn Invoke(
        &self,
        _items: Ref<IShellItemArray>,
        _bind: Ref<IBindCtx>,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn GetFlags(&self) -> windows::core::Result<u32> {
        Ok(ECF_HASSUBCOMMANDS.0 as u32)
    }

    fn EnumSubCommands(&self) -> windows::core::Result<IEnumExplorerCommand> {
        let commands = [
            ShellMenuCommand::Open,
            ShellMenuCommand::ExtractHere,
            ShellMenuCommand::ExtractTo,
            ShellMenuCommand::Compress,
            ShellMenuCommand::Append,
        ]
        .into_iter()
        .map(|kind| {
            let command: IExplorerCommand = SubCommand {
                kind,
                _guard: ObjectGuard::new(),
            }
            .into();
            command
        })
        .collect();
        Ok(SubCommandEnum {
            commands,
            index: Cell::new(0),
            _guard: ObjectGuard::new(),
        }
        .into())
    }
}

#[implement(IExplorerCommand)]
struct SubCommand {
    kind: ShellMenuCommand,
    _guard: ObjectGuard,
}

impl IExplorerCommand_Impl for SubCommand_Impl {
    fn GetTitle(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        let title = match self.kind {
            ShellMenuCommand::Open => "打开",
            ShellMenuCommand::ExtractHere => "解压到当前文件夹",
            ShellMenuCommand::ExtractTo => "解压到独立文件夹",
            ShellMenuCommand::Compress => "用方寸压缩…",
            ShellMenuCommand::Append => "添加到压缩包…",
        };
        Ok(to_pwstr(title))
    }

    fn GetIcon(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        let icon = icon_path();
        if icon.is_empty() {
            Err(E_NOTIMPL.into())
        } else {
            Ok(to_pwstr(&icon))
        }
    }

    fn GetToolTip(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        self.GetTitle(Ref::default())
    }

    fn GetCanonicalName(&self) -> windows::core::Result<GUID> {
        Ok(GUID::from_u128(CLSID_U128 + 1 + self.kind as u128))
    }

    fn GetState(&self, items: Ref<IShellItemArray>, _slow: BOOL) -> windows::core::Result<u32> {
        let paths = paths_from_array(items);
        if visible(self.kind, &paths) {
            Ok(ECS_ENABLED.0 as u32)
        } else {
            Ok(ECS_HIDDEN.0 as u32)
        }
    }

    fn Invoke(
        &self,
        items: Ref<IShellItemArray>,
        _bind: Ref<IBindCtx>,
    ) -> windows::core::Result<()> {
        let paths = paths_from_array(items);
        if visible(self.kind, &paths) {
            if let Err(error) = launch(self.kind, &paths) {
                message_box(&error);
            }
        }
        Ok(())
    }

    fn GetFlags(&self) -> windows::core::Result<u32> {
        Ok(0)
    }

    fn EnumSubCommands(&self) -> windows::core::Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IEnumExplorerCommand)]
struct SubCommandEnum {
    commands: Vec<IExplorerCommand>,
    index: Cell<usize>,
    _guard: ObjectGuard,
}

impl IEnumExplorerCommand_Impl for SubCommandEnum_Impl {
    fn Next(
        &self,
        celt: u32,
        commands: *mut Option<IExplorerCommand>,
        fetched: *mut u32,
    ) -> windows::core::HRESULT {
        let start = self.index.get();
        let mut count = 0usize;
        for offset in 0..celt as usize {
            if let Some(command) = self.commands.get(start + offset) {
                unsafe { commands.add(offset).write(Some(command.clone())) };
                count += 1;
            }
        }
        self.index.set(start + count);
        if !fetched.is_null() {
            unsafe { fetched.write(count as u32) };
        }
        if count == celt as usize {
            S_OK
        } else {
            S_FALSE
        }
    }

    fn Skip(&self, celt: u32) -> windows::core::Result<()> {
        self.index
            .set((self.index.get() + celt as usize).min(self.commands.len()));
        Ok(())
    }

    fn Reset(&self) -> windows::core::Result<()> {
        self.index.set(0);
        Ok(())
    }

    fn Clone(&self) -> windows::core::Result<IEnumExplorerCommand> {
        Ok(SubCommandEnum {
            commands: self.commands.clone(),
            index: Cell::new(self.index.get()),
            _guard: ObjectGuard::new(),
        }
        .into())
    }
}

#[implement(IClassFactory)]
struct Factory {
    _guard: ObjectGuard,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<windows::core::IUnknown>,
        riid: *const GUID,
        object: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if outer.as_ref().is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let command: IExplorerCommand = RootCommand {
            _guard: ObjectGuard::new(),
        }
        .into();
        unsafe { command.query(riid, object) }.ok()
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

/// # Safety
///
/// COM 调用方必须传入有效的 CLSID / IID 指针与输出指针。
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    riid: *const GUID,
    object: *mut *mut c_void,
) -> windows::core::HRESULT {
    unsafe {
        if clsid.is_null() || *clsid != CLSID {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = Factory {
            _guard: ObjectGuard::new(),
        }
        .into();
        factory.query(riid, object)
    }
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> windows::core::HRESULT {
    if OBJECT_COUNT.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
