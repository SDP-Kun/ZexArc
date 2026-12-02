//! ZexArch Tauri 应用。
//!
//! 业务逻辑位于 [`service`]（可单测）与 [`commands`]（依据 Tauri 状态与事件
//! 做转发）；本模块只组装运行时并注册命令。

pub mod service;

mod commands;

pub use commands::AppState;

/// 启动 ZexArch 桌面应用。
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::AppState::default())
        .setup(|app| {
            use tauri::Manager;

            // 临时打开目录只在启动时清理，避免启动时删除正在被其他窗口
            // 打开的文件；失败（目录不存在、文件占用）都不影响启动。
            if let Ok(cache) = app.path().app_cache_dir() {
                commands::cleanup_old_open_dirs(&cache.join("open"));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_entries,
            commands::extract_archive,
            commands::cancel_extract,
            commands::open_folder,
            commands::open_entry,
            commands::open_entry_in,
            commands::open_path,
            commands::open_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
