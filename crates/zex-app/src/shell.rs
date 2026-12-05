//! Windows 资源管理器集成：右键菜单、COM 注册与文件关联。
//!
//! 所有写入都在 HKCU 下，不需要管理员。注册函数幂等；注销只删除本应用的
//! CLSID / verb / ProgID。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::double_click::is_supported_archive;

/// COM 服务器 CLSID（固定值）。
pub const SHELL_CLSID: &str = "{7B3C9A4E-2F6D-4C8B-9E1A-5D2F8C7A6B10}";

/// 可关联的归档扩展名（不带点）。
pub const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "tgz", "tbz2", "txz",
];

/// 当前绿色版的可执行文件与 shell DLL 路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPaths {
    pub exe: PathBuf,
    pub dll: PathBuf,
}

/// 由资源管理器菜单触发的命令。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellCommand {
    /// 裸路径 / 文件关联：按「双击压缩包」设置执行。
    Activate(PathBuf),
    /// 强制在主窗口打开列表。
    Open(PathBuf),
    ExtractHere(Vec<PathBuf>),
    ExtractTo(Vec<PathBuf>),
    Compress(Vec<PathBuf>),
    Append(Vec<PathBuf>),
}

/// 当前选择可用的菜单项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellMenuCommand {
    Open,
    ExtractHere,
    ExtractTo,
    Compress,
    Append,
}

/// 根据选择决定菜单项。
pub fn menu_commands(items: &[PathBuf]) -> Vec<ShellMenuCommand> {
    if items.is_empty() {
        return Vec::new();
    }
    let all_archives = items.iter().all(|path| is_supported_archive(path));
    if all_archives {
        let mut commands = Vec::new();
        if items.len() == 1 {
            commands.push(ShellMenuCommand::Open);
        }
        commands.extend([
            ShellMenuCommand::ExtractHere,
            ShellMenuCommand::ExtractTo,
            ShellMenuCommand::Compress,
            ShellMenuCommand::Append,
        ]);
        commands
    } else {
        vec![ShellMenuCommand::Compress, ShellMenuCommand::Append]
    }
}

/// 解析 shell 子命令；非 shell 参数返回 `None`，交给现有启动逻辑。
pub fn parse_shell_args(args: &[String]) -> Result<Option<ShellCommand>, String> {
    let Some(first) = args.first() else {
        return Ok(None);
    };
    let paths = || -> Result<Vec<PathBuf>, String> {
        if args.len() < 2 {
            return Err(format!("{first} requires at least one path"));
        }
        Ok(args[1..].iter().map(PathBuf::from).collect())
    };
    let command = match first.as_str() {
        "--shell-open" => {
            if args.len() != 2 {
                return Err("--shell-open requires exactly one path".to_owned());
            }
            ShellCommand::Open(PathBuf::from(&args[1]))
        }
        "--shell-extract-here" => ShellCommand::ExtractHere(paths()?),
        "--shell-extract-to" => ShellCommand::ExtractTo(paths()?),
        "--shell-compress" => ShellCommand::Compress(paths()?),
        "--shell-append" => ShellCommand::Append(paths()?),
        _ => return Ok(None),
    };
    Ok(Some(command))
}

#[derive(Serialize, Deserialize)]
struct ForwardMessage {
    command: String,
    paths: Vec<PathBuf>,
}

/// 把 shell 命令编码成单实例转发的 JSON 行。
pub fn encode_forward(command: &ShellCommand) -> String {
    let message = match command {
        ShellCommand::Activate(path) => ForwardMessage {
            command: "activate".to_owned(),
            paths: vec![path.clone()],
        },
        ShellCommand::Open(path) => ForwardMessage {
            command: "open".to_owned(),
            paths: vec![path.clone()],
        },
        ShellCommand::ExtractHere(paths) => ForwardMessage {
            command: "extract-here".to_owned(),
            paths: paths.clone(),
        },
        ShellCommand::ExtractTo(paths) => ForwardMessage {
            command: "extract-to".to_owned(),
            paths: paths.clone(),
        },
        ShellCommand::Compress(paths) => ForwardMessage {
            command: "compress".to_owned(),
            paths: paths.clone(),
        },
        ShellCommand::Append(paths) => ForwardMessage {
            command: "append".to_owned(),
            paths: paths.clone(),
        },
    };
    serde_json::to_string(&message).unwrap_or_default()
}

/// 解码转发内容；旧版本的单路径格式按 `Open` 处理。
pub fn decode_forward(raw: &str) -> Option<ShellCommand> {
    let raw = raw.trim();
    if raw.is_empty() || raw == crate::single_instance::SHOW_SENTINEL {
        return None;
    }
    if !raw.starts_with('{') {
        return Some(ShellCommand::Activate(PathBuf::from(raw)));
    }
    let message: ForwardMessage = serde_json::from_str(raw).ok()?;
    let paths = message.paths;
    match message.command.as_str() {
        "activate" => paths.into_iter().next().map(ShellCommand::Activate),
        "open" => paths.into_iter().next().map(ShellCommand::Open),
        "extract-here" => Some(ShellCommand::ExtractHere(paths)),
        "extract-to" => Some(ShellCommand::ExtractTo(paths)),
        "compress" => Some(ShellCommand::Compress(paths)),
        "append" => Some(ShellCommand::Append(paths)),
        _ => None,
    }
}

/// 注册右键菜单（HKCU）。
pub fn register_context_menu(paths: &ShellPaths) -> Result<(), String> {
    #[cfg(windows)]
    {
        let result = register_context_menu_at("Software\\Classes", paths);
        if result.is_ok() {
            notify_shell();
        }
        result
    }
    #[cfg(not(windows))]
    {
        let _ = paths;
        Err(unsupported())
    }
}

/// 注销右键菜单。
pub fn unregister_context_menu() -> Result<(), String> {
    #[cfg(windows)]
    {
        let result = unregister_context_menu_at("Software\\Classes");
        if result.is_ok() {
            notify_shell();
        }
        result
    }
    #[cfg(not(windows))]
    Err(unsupported())
}

/// 注册文件关联（只加 OpenWithProgids，不覆盖默认程序），并登记默认应用能力。
pub fn register_file_associations(paths: &ShellPaths) -> Result<(), String> {
    #[cfg(windows)]
    {
        let result = register_file_associations_at("Software\\Classes", paths)
            .and_then(|()| register_capabilities(paths));
        if result.is_ok() {
            notify_shell();
        } else {
            let _ = unregister_file_associations_at("Software\\Classes");
            let _ = unregister_capabilities();
        }
        result
    }
    #[cfg(not(windows))]
    {
        let _ = paths;
        Err(unsupported())
    }
}

/// 注销文件关联与默认应用能力登记。
pub fn unregister_file_associations() -> Result<(), String> {
    #[cfg(windows)]
    {
        let result = unregister_file_associations_at("Software\\Classes");
        let capabilities = unregister_capabilities();
        if result.is_ok() {
            notify_shell();
        }
        result.and(capabilities)
    }
    #[cfg(not(windows))]
    Err(unsupported())
}

/// 是否已经注册了右键菜单 COM 服务器。
pub fn context_menu_registered() -> bool {
    registered_context_menu_dll().is_some()
}

/// 当前注册的 shell DLL 路径；未注册时为 `None`。
pub fn registered_context_menu_dll() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(format!(
                "Software\\Classes\\CLSID\\{SHELL_CLSID}\\InprocServer32"
            ))
            .ok()?;
        key.get_value::<String, _>("").ok().map(PathBuf::from)
    }
    #[cfg(not(windows))]
    None
}

/// 是否已经注册了任一归档 ProgID。
pub fn associations_registered() -> bool {
    #[cfg(windows)]
    {
        associations_registered_at("Software\\Classes")
    }
    #[cfg(not(windows))]
    false
}

/// 某个扩展名当前默认程序是否指向方寸。
pub fn is_progid_default(extension: &str) -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let ext = extension.trim_start_matches('.').to_ascii_lowercase();
        let path = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{ext}\\UserChoice"
        );
        let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&path) else {
            return false;
        };
        key.get_value::<String, _>("ProgId")
            .is_ok_and(|progid| progid == format!("ZexArch.{ext}"))
    }
    #[cfg(not(windows))]
    {
        let _ = extension;
        false
    }
}

/// 打开 Windows 默认应用设置。
pub fn open_default_apps_settings() -> Result<(), String> {
    let target = "ms-settings:defaultapps?registeredAppUser=ZexArch";
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let operation: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain([0])
            .collect();
        let file: Vec<u16> = std::ffi::OsStr::new(target)
            .encode_wide()
            .chain([0])
            .collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW returned {}", result as isize))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        Err(unsupported())
    }
}

#[cfg(not(windows))]
fn unsupported() -> String {
    "shell integration is only supported on Windows".to_owned()
}

#[cfg(windows)]
fn notify_shell() {
    use windows_sys::Win32::UI::Shell::SHChangeNotify;
    // SHCNE_ASSOCCHANGED, SHCNF_IDLIST
    unsafe { SHChangeNotify(0x0800_0000, 0x0000, std::ptr::null(), std::ptr::null()) };
}

#[cfg(windows)]
fn register_context_menu_at(root: &str, paths: &ShellPaths) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let result = (|| -> Result<(), String> {
        let classes = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(root)
            .map_err(|error| error.to_string())?
            .0;

        let clsid_path = format!("CLSID\\{SHELL_CLSID}\\InprocServer32");
        let (clsid, _) = classes
            .create_subkey(&clsid_path)
            .map_err(|error| error.to_string())?;
        clsid
            .set_value("", &paths.dll.to_string_lossy().to_string())
            .map_err(|error| error.to_string())?;
        clsid
            .set_value("ThreadingModel", &"Apartment")
            .map_err(|error| error.to_string())?;

        for verb in [r"*\shell\ZexArch", r"Directory\shell\ZexArch"] {
            write_verb(&classes, verb, paths)?;
        }
        for extension in ARCHIVE_EXTENSIONS {
            write_verb(
                &classes,
                &format!(r"SystemFileAssociations\.{extension}\shell\ZexArch"),
                paths,
            )?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = unregister_context_menu_at(root);
    }
    result
}

#[cfg(windows)]
fn unregister_context_menu_at(root: &str) -> Result<(), String> {
    use winreg::enums::{DELETE, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    let classes = match RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(root, KEY_READ | KEY_WRITE | DELETE)
    {
        Ok(classes) => classes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    let mut errors = Vec::new();
    for path in [
        format!("CLSID\\{SHELL_CLSID}"),
        r"*\shell\ZexArch".to_owned(),
        r"Directory\shell\ZexArch".to_owned(),
    ] {
        if let Err(error) = delete_tree(&classes, &path) {
            errors.push(error);
        }
    }
    for extension in ARCHIVE_EXTENSIONS {
        if let Err(error) = delete_tree(
            &classes,
            &format!(r"SystemFileAssociations\.{extension}\shell\ZexArch"),
        ) {
            errors.push(error);
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[cfg(windows)]
fn delete_tree(classes: &winreg::RegKey, path: &str) -> Result<(), String> {
    match classes.delete_subkey_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("{path}: {error}")),
    }
}

#[cfg(windows)]
fn write_verb(classes: &winreg::RegKey, path: &str, paths: &ShellPaths) -> Result<(), String> {
    let (verb, _) = classes
        .create_subkey(path)
        .map_err(|error| error.to_string())?;
    verb.set_value("MUIVerb", &"方寸")
        .map_err(|error| error.to_string())?;
    verb.set_value("Icon", &format!("{},0", paths.exe.display()))
        .map_err(|error| error.to_string())?;
    verb.set_value("ExplorerCommandHandler", &SHELL_CLSID)
        .map_err(|error| error.to_string())
}

/// 登记“默认应用”能力，让 `ms-settings:defaultapps?registeredAppUser=ZexArch`
/// 能定位到方寸。
#[cfg(windows)]
fn register_capabilities(paths: &ShellPaths) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let (capabilities, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\ZexArch\\Capabilities")
        .map_err(|error| format!("Capabilities: {error}"))?;
    capabilities
        .set_value("ApplicationName", &"方寸 ZexArch")
        .map_err(|error| format!("Capabilities ApplicationName: {error}"))?;
    capabilities
        .set_value("ApplicationDescription", &"轻量、离线的压缩包管理器")
        .map_err(|error| format!("Capabilities ApplicationDescription: {error}"))?;
    capabilities
        .set_value(
            "ApplicationIcon",
            &format!("{},0", paths.exe.to_string_lossy()),
        )
        .map_err(|error| format!("Capabilities ApplicationIcon: {error}"))?;
    let (associations, _) = capabilities
        .create_subkey("FileAssociations")
        .map_err(|error| format!("Capabilities FileAssociations: {error}"))?;
    for extension in ARCHIVE_EXTENSIONS {
        associations
            .set_value(format!(".{extension}"), &format!("ZexArch.{extension}"))
            .map_err(|error| format!("Capabilities .{extension}: {error}"))?;
    }
    let (registered, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\RegisteredApplications")
        .map_err(|error| format!("RegisteredApplications: {error}"))?;
    registered
        .set_value("ZexArch", &"Software\\ZexArch\\Capabilities")
        .map_err(|error| format!("RegisteredApplications ZexArch: {error}"))?;
    Ok(())
}

#[cfg(windows)]
fn unregister_capabilities() -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    let mut errors = Vec::new();
    if let Ok(software) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Software", KEY_READ | KEY_WRITE)
    {
        if let Err(error) = software.delete_subkey_all("ZexArch") {
            if error.kind() != std::io::ErrorKind::NotFound {
                errors.push(format!("Software\\ZexArch: {error}"));
            }
        }
    }
    if let Ok(registered) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Software\\RegisteredApplications", KEY_READ | KEY_WRITE)
    {
        if let Err(error) = registered.delete_value("ZexArch") {
            if error.kind() != std::io::ErrorKind::NotFound {
                errors.push(format!("RegisteredApplications\\ZexArch: {error}"));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[cfg(windows)]
fn register_file_associations_at(root: &str, paths: &ShellPaths) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, REG_NONE};
    use winreg::{RegKey, RegValue};

    let result = (|| -> Result<(), String> {
        let classes = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(root)
            .map_err(|error| error.to_string())?
            .0;
        let exe = paths.exe.to_string_lossy();

        for extension in ARCHIVE_EXTENSIONS {
            let progid = format!("ZexArch.{extension}");
            // 先创建 ProgID，再挂 OpenWith；失败时回滚，避免留下指向不存在 ProgID 的值。
            let (progid_key, _) = classes
                .create_subkey(&progid)
                .map_err(|error| format!("ProgID {progid}: {error}"))?;
            progid_key
                .set_value("", &format!("ZexArch {extension} archive"))
                .map_err(|error| format!("ProgID default {progid}: {error}"))?;
            progid_key
                .set_value("DefaultIcon", &format!("{exe},0"))
                .map_err(|error| format!("ProgID icon {progid}: {error}"))?;
            let (command, _) = progid_key
                .create_subkey(r"shell\open\command")
                .map_err(|error| format!("ProgID command {progid}: {error}"))?;
            command
                .set_value("", &format!("\"{exe}\" \"%1\""))
                .map_err(|error| format!("ProgID command value {progid}: {error}"))?;

            let (open_with, _) = classes
                .create_subkey(format!(r".{extension}\OpenWithProgids"))
                .map_err(|error| format!("OpenWithProgids .{extension}: {error}"))?;
            open_with
                .set_raw_value(
                    &progid,
                    &RegValue {
                        bytes: Vec::new().into(),
                        vtype: REG_NONE,
                    },
                )
                .map_err(|error| format!("OpenWithProgids value {progid}: {error}"))?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = unregister_file_associations_at(root);
    }
    result
}

#[cfg(windows)]
fn unregister_file_associations_at(root: &str) -> Result<(), String> {
    use winreg::enums::{DELETE, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    let classes = match RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(root, KEY_READ | KEY_WRITE | DELETE)
    {
        Ok(classes) => classes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    let mut errors = Vec::new();
    for extension in ARCHIVE_EXTENSIONS {
        let progid = format!("ZexArch.{extension}");
        if let Err(error) = delete_tree(&classes, &progid) {
            errors.push(error);
        }
        match classes.open_subkey_with_flags(
            format!(r".{extension}\OpenWithProgids"),
            KEY_READ | KEY_WRITE,
        ) {
            Ok(open_with) => {
                if let Err(error) = open_with.delete_value(&progid) {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        errors.push(format!(r".{extension}\OpenWithProgids\{progid}: {error}"));
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => errors.push(format!(r".{extension}\OpenWithProgids: {error}")),
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[cfg(windows)]
fn associations_registered_at(root: &str) -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let Ok(classes) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(root) else {
        return false;
    };
    ARCHIVE_EXTENSIONS
        .iter()
        .any(|extension| classes.open_subkey(format!("ZexArch.{extension}")).is_ok())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    struct TestRoot(String);

    impl TestRoot {
        fn new(name: &str) -> Self {
            let root = format!("Software\\ZexArchTest\\{}-{name}", std::process::id());
            unregister_context_menu_at(&root).ok();
            unregister_file_associations_at(&root).ok();
            Self(root)
        }

        fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl std::ops::Deref for TestRoot {
        type Target = str;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            use winreg::enums::{DELETE, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
            use winreg::RegKey;

            let Some((parent, child)) = self.0.rsplit_once('\\') else {
                return;
            };
            if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey_with_flags(parent, KEY_READ | KEY_WRITE | DELETE)
            {
                let _ = key.delete_subkey_all(child);
            }
        }
    }

    fn paths() -> ShellPaths {
        ShellPaths {
            exe: PathBuf::from(r"C:\Apps\ZexArch.exe"),
            dll: PathBuf::from(r"C:\Apps\zex-shell-win-0.1.0.dll"),
        }
    }

    #[test]
    fn registers_and_unregisters_context_menu_idempotently() {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let root = TestRoot::new("context-menu");
        register_context_menu_at(&root, &paths()).unwrap();
        register_context_menu_at(&root, &paths()).unwrap();

        let classes = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(root.as_str())
            .unwrap();
        let clsid = classes
            .open_subkey(format!("CLSID\\{SHELL_CLSID}\\InprocServer32"))
            .unwrap();
        assert_eq!(
            clsid.get_value::<String, _>("").unwrap(),
            r"C:\Apps\zex-shell-win-0.1.0.dll"
        );
        assert_eq!(
            clsid.get_value::<String, _>("ThreadingModel").unwrap(),
            "Apartment"
        );

        unregister_context_menu_at(&root).unwrap();
        unregister_context_menu_at(&root).unwrap();
        assert!(classes
            .open_subkey(format!("CLSID\\{SHELL_CLSID}"))
            .is_err());
    }

    #[test]
    fn file_associations_only_add_open_with_and_keep_existing_default() {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let root = TestRoot::new("associations");
        let classes = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(root.as_str())
            .unwrap()
            .0;
        let (zip, _) = classes.create_subkey(".zip").unwrap();
        zip.set_value("", &"Other.Zip").unwrap();

        register_file_associations_at(&root, &paths()).unwrap();
        assert_eq!(zip.get_value::<String, _>("").unwrap(), "Other.Zip");
        assert!(classes
            .open_subkey(r".zip\OpenWithProgids")
            .unwrap()
            .get_raw_value("ZexArch.zip")
            .is_ok());
        let command = classes
            .open_subkey(r"ZexArch.zip\shell\open\command")
            .unwrap()
            .get_value::<String, _>("")
            .unwrap();
        assert!(command.contains("ZexArch.exe"));
        assert!(command.contains("%1"));

        unregister_file_associations_at(&root).unwrap();
        assert!(classes.open_subkey("ZexArch.zip").is_err());
        assert!(classes
            .open_subkey(r".zip\OpenWithProgids")
            .unwrap()
            .get_raw_value("ZexArch.zip")
            .is_err());
    }

    #[test]
    fn associations_registered_detects_partial_registration() {
        let root = TestRoot::new("registered");
        assert!(!associations_registered_at(&root));
        register_file_associations_at(&root, &paths()).unwrap();
        assert!(associations_registered_at(&root));
        unregister_file_associations_at(&root).unwrap();
        assert!(!associations_registered_at(&root));
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    #[test]
    fn menu_for_mixed_selection_only_offers_compress() {
        let items = [PathBuf::from("a.zip"), PathBuf::from("b.txt")];
        assert_eq!(
            menu_commands(&items),
            vec![ShellMenuCommand::Compress, ShellMenuCommand::Append]
        );
    }

    #[test]
    fn menu_for_multiple_archives_hides_open() {
        let items = [PathBuf::from("a.zip"), PathBuf::from("b.7z")];
        assert_eq!(
            menu_commands(&items),
            vec![
                ShellMenuCommand::ExtractHere,
                ShellMenuCommand::ExtractTo,
                ShellMenuCommand::Compress,
                ShellMenuCommand::Append
            ]
        );
    }

    #[test]
    fn menu_for_single_archive_includes_open() {
        assert_eq!(
            menu_commands(&[PathBuf::from("a.zip")]),
            vec![
                ShellMenuCommand::Open,
                ShellMenuCommand::ExtractHere,
                ShellMenuCommand::ExtractTo,
                ShellMenuCommand::Compress,
                ShellMenuCommand::Append
            ]
        );
    }

    #[test]
    fn parses_shell_extract_here_paths() {
        let args = vec![
            "--shell-extract-here".to_owned(),
            "a.zip".to_owned(),
            "b.rar".to_owned(),
        ];
        assert_eq!(
            parse_shell_args(&args).unwrap(),
            Some(ShellCommand::ExtractHere(vec![
                PathBuf::from("a.zip"),
                PathBuf::from("b.rar")
            ]))
        );
    }

    #[test]
    fn forward_round_trips_and_accepts_legacy_paths() {
        let command = ShellCommand::Compress(vec![PathBuf::from("a.txt")]);
        assert_eq!(decode_forward(&encode_forward(&command)), Some(command));
        assert_eq!(
            decode_forward(r"C:\归档\示例.zip"),
            Some(ShellCommand::Activate(PathBuf::from(r"C:\归档\示例.zip")))
        );
        assert_eq!(decode_forward(crate::single_instance::SHOW_SENTINEL), None);
    }
}
