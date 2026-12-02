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
        .invoke_handler(tauri::generate_handler![
            commands::list_entries,
            commands::extract_archive,
            commands::cancel_extract,
            commands::open_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
