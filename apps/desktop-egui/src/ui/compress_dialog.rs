//! 新建压缩包 / 添加到当前压缩包的对话框。

use std::path::{Path, PathBuf};

use egui::{Align, Color32, Layout, RichText};
use zex_app::create_job::{CreateError, CreateRequest};
use zex_app::{CompressionLevel, LanguageSetting, OutputFormat};

use crate::i18n::{t, Key};
use crate::theme::{palette, Palette};

/// 对话框状态。
pub struct CompressState {
    pub sources: Vec<PathBuf>,
    pub output: String,
    pub format: OutputFormat,
    pub level: CompressionLevel,
    /// `Some` 表示追加到当前归档。
    pub append_to: Option<PathBuf>,
    pub encoding: Option<String>,
    pub overwrite_pending: bool,
    pub output_auto: bool,
    pub error: Option<String>,
    pub language: LanguageSetting,
}

/// 对话框动作。
#[derive(Debug, Clone)]
pub enum CompressOutcome {
    None,
    Cancel,
    PickFiles,
    PickFolder,
    PickOutput,
    Start(Box<CreateRequest>),
}

impl CompressState {
    /// 新建模式。
    pub fn new(language: LanguageSetting, sources: Vec<PathBuf>) -> Self {
        let mut state = Self {
            sources: Vec::new(),
            output: String::new(),
            format: OutputFormat::Zip,
            level: CompressionLevel::Normal,
            append_to: None,
            encoding: None,
            overwrite_pending: false,
            output_auto: true,
            error: None,
            language,
        };
        state.add_sources(sources);
        state
    }

    /// 追加模式。
    pub fn append(
        language: LanguageSetting,
        archive: PathBuf,
        format: OutputFormat,
        encoding: Option<String>,
        sources: Vec<PathBuf>,
    ) -> Self {
        let mut state = Self {
            sources: Vec::new(),
            output: archive.display().to_string(),
            format,
            level: CompressionLevel::Normal,
            append_to: Some(archive),
            encoding,
            overwrite_pending: true,
            output_auto: false,
            error: None,
            language,
        };
        state.add_sources(sources);
        state
    }

    pub fn add_sources(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if !self.sources.iter().any(|existing| existing == &path) {
                self.sources.push(path);
            }
        }
        if self.output_auto {
            self.refresh_default_output();
        }
        if self.append_to.is_none() {
            self.overwrite_pending = false;
        }
        self.error = None;
    }

    pub fn remove_source(&mut self, index: usize) {
        if index < self.sources.len() {
            self.sources.remove(index);
        }
        if self.output_auto {
            self.refresh_default_output();
        }
        if self.append_to.is_none() {
            self.overwrite_pending = false;
        }
    }

    pub fn set_format(&mut self, format: OutputFormat) {
        if self.format != format {
            self.format = format;
            if self.output_auto {
                self.refresh_default_output();
            }
        }
    }

    fn refresh_default_output(&mut self) {
        self.output = default_output_name(&self.sources, self.format)
            .map(|path| path.display().to_string())
            .unwrap_or_default();
    }

    fn build_request(&self) -> CreateRequest {
        CreateRequest {
            sources: self.sources.clone(),
            output: PathBuf::from(self.output.trim()),
            format: self.format,
            level: self.level,
            append_to: self.append_to.clone(),
            encoding: self.encoding.clone(),
            overwrite: self.overwrite_pending || self.append_to.is_some(),
        }
    }
}

/// 默认输出路径：单文件夹用文件夹名，单文件用文件名，多个源用 archive。
pub fn default_output_name(sources: &[PathBuf], format: OutputFormat) -> Option<PathBuf> {
    let extension = format_extension(format);
    let first = sources.first()?;
    let parent = first.parent().unwrap_or_else(|| Path::new("."));
    let stem = if sources.len() == 1 {
        if first.is_dir() {
            first.file_name()?.to_string_lossy().into_owned()
        } else {
            first.file_stem()?.to_string_lossy().into_owned()
        }
    } else {
        "archive".to_owned()
    };

    let mut candidate = parent.join(format!("{stem}{extension}"));
    let mut suffix = 1;
    while sources.iter().any(|source| same_path(source, &candidate)) {
        candidate = parent.join(format!("{stem} ({suffix}){extension}"));
        suffix += 1;
    }
    Some(candidate)
}

fn same_path(left: &Path, right: &Path) -> bool {
    if cfg!(windows) {
        left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
    } else {
        left == right
    }
}

pub fn format_extension(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Zip => ".zip",
        OutputFormat::TarGz => ".tar.gz",
        OutputFormat::Tar => ".tar",
        OutputFormat::SevenZ => ".7z",
    }
}

/// 按扩展名判断可追加的格式。
pub fn format_for_archive(path: &Path) -> Option<OutputFormat> {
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

/// 把创建错误映射成界面文案。
pub fn error_text(language: LanguageSetting, error: &CreateError) -> String {
    match error {
        CreateError::NoSources => t(language, Key::CompressEmptySources).to_owned(),
        CreateError::SourceMissing(path) => {
            format!("{} {}", t(language, Key::CompressFailed), path.display())
        }
        CreateError::DuplicateEntry(name) => {
            format!("{} {name}", t(language, Key::DuplicateEntryNames))
        }
        CreateError::InvalidName(path) => {
            format!("{} {}", t(language, Key::InvalidSourceName), path.display())
        }
        CreateError::UnsupportedFormat(_) => t(language, Key::AppendUnsupported).to_owned(),
        CreateError::EncryptedAppend => t(language, Key::AppendEncrypted).to_owned(),
        CreateError::OutputExists => t(language, Key::CompressOutputExists).to_owned(),
        CreateError::OutputIsSource => t(language, Key::CompressOutputIsSource).to_owned(),
        CreateError::NoEntries => t(language, Key::CompressNoEntries).to_owned(),
        CreateError::LimitExceeded(detail) | CreateError::Io(detail) => {
            format!("{} {detail}", t(language, Key::CompressFailed))
        }
        CreateError::Cancelled => String::new(),
    }
}

/// 画出对话框。
pub fn show_compress_dialog(
    ctx: &egui::Context,
    state: &mut CompressState,
    task: bool,
) -> CompressOutcome {
    let p = palette(ctx);
    let language = state.language;
    let title = if state.append_to.is_some() {
        t(language, Key::AddToArchiveTitle)
    } else {
        t(language, Key::CreateArchive)
    };
    let mut outcome = CompressOutcome::None;

    let window = egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(560.0);
            ui.label(
                RichText::new(t(language, Key::Sources))
                    .size(12.0)
                    .color(p.text2),
            );
            ui.add_space(4.0);

            let mut remove = None;
            egui::ScrollArea::vertical()
                .max_height(170.0)
                .show(ui, |ui| {
                    for (index, source) in state.sources.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(source.display().to_string())
                                        .size(12.0)
                                        .color(p.text),
                                )
                                .truncate(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button(t(language, Key::Remove)).clicked() {
                                    remove = Some(index);
                                }
                            });
                        });
                    }
                });
            if let Some(index) = remove {
                state.remove_source(index);
            }

            ui.horizontal(|ui| {
                if ui.button(t(language, Key::AddFiles)).clicked() {
                    outcome = CompressOutcome::PickFiles;
                }
                if ui.button(t(language, Key::AddFolder)).clicked() {
                    outcome = CompressOutcome::PickFolder;
                }
            });

            ui.add_space(8.0);
            if state.append_to.is_some() {
                ui.label(
                    RichText::new(t(language, Key::AppendKeepsEntries))
                        .size(11.5)
                        .color(p.text2),
                );
                ui.label(
                    RichText::new(t(language, Key::AppendLimits))
                        .size(11.5)
                        .color(p.text2),
                );
            } else {
                ui.label(
                    RichText::new(t(language, Key::Output))
                        .size(12.0)
                        .color(p.text2),
                );
                ui.horizontal(|ui| {
                    let edited = ui
                        .add(
                            egui::TextEdit::singleline(&mut state.output)
                                .desired_width(430.0)
                                .font(egui::FontId::proportional(12.5)),
                        )
                        .changed();
                    if edited {
                        state.output_auto = false;
                        state.overwrite_pending = false;
                        state.error = None;
                    }
                    if ui.button(t(language, Key::Browse)).clicked() {
                        outcome = CompressOutcome::PickOutput;
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new(t(language, Key::Format))
                        .size(12.0)
                        .color(p.text2),
                );
                ui.horizontal(|ui| {
                    format_choice(ui, &p, "ZIP", OutputFormat::Zip, state);
                    format_choice(ui, &p, "TAR.GZ", OutputFormat::TarGz, state);
                    format_choice(ui, &p, "TAR", OutputFormat::Tar, state);
                    format_choice(ui, &p, "7Z", OutputFormat::SevenZ, state);
                });
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new(t(language, Key::Level))
                    .size(12.0)
                    .color(p.text2),
            );
            ui.horizontal(|ui| {
                level_choice(
                    ui,
                    &p,
                    t(language, Key::LevelFast),
                    CompressionLevel::Fast,
                    state,
                );
                level_choice(
                    ui,
                    &p,
                    t(language, Key::LevelNormal),
                    CompressionLevel::Normal,
                    state,
                );
                level_choice(
                    ui,
                    &p,
                    t(language, Key::LevelMax),
                    CompressionLevel::Max,
                    state,
                );
            });

            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.colored_label(egui::Color32::from_rgb(200, 60, 60), error);
            }

            ui.add_space(12.0);
            let start_label = if state.overwrite_pending && state.append_to.is_none() {
                t(language, Key::OverwriteAndStart)
            } else {
                t(language, Key::StartCompress)
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(start_label).color(p.accent_contrast))
                            .fill(p.accent),
                    )
                    .clicked()
                {
                    if state.sources.is_empty() {
                        state.error = Some(t(language, Key::CompressEmptySources).to_owned());
                    } else if state.output.trim().is_empty() {
                        state.error = Some(t(language, Key::CompressOutputEmpty).to_owned());
                    } else if state.append_to.is_none()
                        && !state.overwrite_pending
                        && Path::new(state.output.trim()).exists()
                    {
                        state.overwrite_pending = true;
                        state.error = Some(t(language, Key::CompressOutputExists).to_owned());
                    } else {
                        outcome = CompressOutcome::Start(Box::new(state.build_request()));
                    }
                }
                if ui.button(t(language, Key::Cancel)).clicked() {
                    outcome = CompressOutcome::Cancel;
                }
            });
        });

    if task {
        if let Some(window) = &window {
            crate::ui::fit_task_window(ctx, window.response.rect.size());
        }
    }

    outcome
}

fn format_choice(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    format: OutputFormat,
    state: &mut CompressState,
) {
    let selected = state.format == format;
    let response = ui.add(
        egui::Button::new(RichText::new(label).size(12.0).color(if selected {
            p.text
        } else {
            p.text2
        }))
        .fill(if selected { p.bg } else { Color32::TRANSPARENT })
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(6),
    );
    if response.clicked() {
        state.set_format(format);
    }
}

fn level_choice(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    level: CompressionLevel,
    state: &mut CompressState,
) {
    let selected = state.level == level;
    let response = ui.add(
        egui::Button::new(RichText::new(label).size(12.0).color(if selected {
            p.text
        } else {
            p.text2
        }))
        .fill(if selected { p.bg } else { Color32::TRANSPARENT })
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(6),
    );
    if response.clicked() {
        state.level = level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_output_name_for_single_folder_uses_folder_name() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("photos");
        std::fs::create_dir(&folder).unwrap();
        let out = default_output_name(std::slice::from_ref(&folder), OutputFormat::Zip).unwrap();
        assert_eq!(out.file_name().unwrap(), "photos.zip");
    }

    #[test]
    fn default_output_name_for_multiple_sources_uses_archive_zip() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let out = default_output_name(&[a, b], OutputFormat::Zip).unwrap();
        assert_eq!(out.file_name().unwrap(), "archive.zip");
    }

    #[test]
    fn default_output_name_avoids_the_source_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        std::fs::write(&archive, b"zip").unwrap();
        let out = default_output_name(std::slice::from_ref(&archive), OutputFormat::Zip).unwrap();
        assert_ne!(out, archive);
        assert_eq!(out.file_name().unwrap(), "a (1).zip");
    }

    #[test]
    fn archive_formats_are_detected_by_extension() {
        assert_eq!(
            format_for_archive(Path::new("a.tar.gz")),
            Some(OutputFormat::TarGz)
        );
        assert_eq!(
            format_for_archive(Path::new("a.7z")),
            Some(OutputFormat::SevenZ)
        );
        assert_eq!(
            format_for_archive(Path::new("a.tar")),
            Some(OutputFormat::Tar)
        );
        assert_eq!(format_for_archive(Path::new("a.rar")), None);
    }
}
