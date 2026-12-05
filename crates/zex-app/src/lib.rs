//! ZexArch 应用服务层。
//!
//! 本 crate 不依赖任何 UI 框架：列表、解压、设置与双击决策以纯 Rust API
//! 暴露，供桌面壳与单元测试直接使用。

pub mod archive;
pub mod create_job;
pub mod double_click;
pub mod extract_job;
pub mod open_cache;
pub mod settings;
pub mod single_instance;

pub use archive::{encoding_slug, list_archive, parse_encoding_slug, ArchiveListing};
pub use create_job::{
    cleanup_create_cache, run_create, CompressionLevel, CreateError, CreateProgress, CreateReport,
    CreateRequest, EntryPlan, OutputFormat, SourceRoot,
};
pub use double_click::{
    archive_extension_key, expand_destination, is_executable_entry, is_supported_archive,
    resolve_double_click, DoubleClickDecision, ARCHIVE_EXTENSIONS,
};
pub use extract_job::{
    extract_entry_to, filter_entries, run_extract, ExtractProgress, ExtractRequest,
};
pub use open_cache::{cleanup_open_cache, open_cache_dir, unique_open_dir, unique_open_dir_in};
pub use settings::{
    load_settings, save_settings, settings_path, ConflictSetting, DoubleClickAction,
    DoubleClickOverride, DoubleClickParams, DoubleClickSettings, EncodingSetting, LanguageSetting,
    Settings, ThemeSetting, ViewMode,
};
pub use single_instance::{
    acquire, acquire_on, archive_from_args, forward, forward_show, forward_show_to, forward_to,
    SingleInstance, SHOW_SENTINEL,
};
