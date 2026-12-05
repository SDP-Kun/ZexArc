//! 解压/压缩任务浮窗的状态与界面。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use zex_app::create_job::{CreateProgress, CreateReport};
use zex_app::{ExtractProgress, LanguageSetting};
use zex_core::extract::ExtractReport;

use crate::i18n::{t, Key};

use super::format_bytes;

/// UI 侧的解压状态。
#[derive(Debug, Default)]
pub struct ExtractUiState {
    pub running: bool,
    pub entry: String,
    pub bytes: u64,
    pub total: Option<u64>,
    pub error: Option<String>,
    pub done: bool,
    /// 本次任务开始时间，用于计算平均速度。
    pub started_at: Option<Instant>,
    /// 成功后自动关闭的剩余秒数；`None` 表示不自动关闭。
    pub countdown: Option<f32>,
    /// 鼠标是否停在浮窗上；悬停时暂停倒计时。
    pub hovered: bool,
}

impl ExtractUiState {
    pub fn apply_progress(&mut self, progress: ExtractProgress) {
        if self.started_at.is_none() {
            self.started_at = Some(Instant::now());
        }
        match progress {
            ExtractProgress::Entry(path) => self.entry = path,
            ExtractProgress::Bytes(bytes) => self.bytes += bytes,
            ExtractProgress::Done => {}
        }
    }

    pub fn apply_done(&mut self, report: &ExtractReport) {
        self.running = false;
        self.done = true;
        self.error = None;
        self.bytes = report.bytes;
        if self.started_at.is_none() {
            self.started_at = Some(Instant::now());
        }
    }

    pub fn apply_error(&mut self, kind: String) {
        self.running = false;
        self.error = Some(kind);
        self.countdown = None;
    }

    /// 进度比例；总量未知时返回 0。
    pub fn fraction(&self) -> f32 {
        if self.done {
            return 1.0;
        }
        match self.total {
            Some(total) if total > 0 => (self.bytes as f32 / total as f32).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
}

/// 进度窗口的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressAction {
    None,
    Cancel,
    Retry,
    OpenFolder,
    ViewLog,
    Close,
}

/// 计算倒计时剩余秒数；悬停时暂停，返回值 `<= 0.0` 表示到期。
pub fn countdown_remaining(remaining: f32, hovered: bool, dt: f32) -> f32 {
    if hovered {
        remaining
    } else {
        remaining - dt
    }
}

/// 关闭主窗口前是否需要确认：有任务运行或 shell 队列非空。
pub fn should_confirm_close(running: bool, queue_len: usize) -> bool {
    running || queue_len > 0
}

/// 追加一行错误日志（时间 + 消息）；调用方只传错误类型与路径摘要。
pub fn append_error_log(path: &Path, message: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "[{}] {message}", log_timestamp())
}

fn log_timestamp() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

fn processed_text(state: &ExtractUiState) -> String {
    match state.total {
        Some(total) => format!(
            "{} / {}",
            format_bytes(Some(state.bytes)),
            format_bytes(Some(total))
        ),
        None => format_bytes(Some(state.bytes)),
    }
}

fn speed_text(state: &ExtractUiState) -> Option<String> {
    let elapsed = state.started_at?.elapsed().as_secs_f32();
    if elapsed < 0.2 || state.bytes == 0 {
        return None;
    }
    Some(format!(
        "{} /s",
        format_bytes(Some((state.bytes as f64 / f64::from(elapsed)) as u64))
    ))
}

/// 按平均速度估算剩余秒数；样本不足或总量未知时返回 `None`。
fn estimate_remaining_seconds(bytes: u64, total: u64, elapsed: f32) -> Option<f32> {
    if bytes == 0 || elapsed < 0.5 {
        return None;
    }
    if total <= bytes {
        return Some(0.0);
    }
    Some(elapsed * (total - bytes) as f32 / bytes as f32)
}

fn format_duration(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

fn eta_text(state: &ExtractUiState, language: LanguageSetting) -> Option<String> {
    let total = state.total?;
    let elapsed = state.started_at?.elapsed().as_secs_f32();
    let remaining = estimate_remaining_seconds(state.bytes, total, elapsed)?;
    Some(format!(
        "{} {}",
        t(language, Key::TaskRemaining),
        format_duration(remaining.ceil() as u64)
    ))
}

/// 画出解压任务浮窗。
pub fn show_progress(
    ctx: &egui::Context,
    state: &mut ExtractUiState,
    language: LanguageSetting,
    task: bool,
) -> ProgressAction {
    if !state.running && !state.done && state.error.is_none() {
        return ProgressAction::None;
    }

    let mut action = ProgressAction::None;
    let window = egui::Window::new(t(language, Key::TaskExtractTitle))
        .fixed_size(egui::vec2(420.0, 260.0))
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(6.0);

            let name = if state.entry.is_empty() {
                t(language, Key::CompressPreparing)
            } else {
                state.entry.as_str()
            };
            ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
            ui.add(egui::ProgressBar::new(state.fraction()).show_percentage());
            ui.label(processed_text(state));
            // 完成后保留最终结果，不再显示会随 elapsed 变化的速度/剩余时间。
            if state.running {
                let speed = speed_text(state);
                let eta = eta_text(state, language);
                if speed.is_some() || eta.is_some() {
                    ui.horizontal(|ui| {
                        if let Some(speed) = &speed {
                            ui.label(speed);
                        }
                        if speed.is_some() && eta.is_some() {
                            ui.label("·");
                        }
                        if let Some(eta) = &eta {
                            ui.label(eta);
                        }
                    });
                }
            }

            ui.add_space(6.0);
            if let Some(error) = &state.error {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{}: {error}", t(language, Key::TaskFailed)))
                            .color(egui::Color32::from_rgb(200, 60, 60)),
                    )
                    .truncate(),
                );
            } else if state.done {
                ui.label(format!(
                    "{} · {}",
                    t(language, Key::TaskDone),
                    format_bytes(Some(state.bytes))
                ));
            }

            ui.add_space(8.0);
            if state.running {
                if ui.button(t(language, Key::Cancel)).clicked() {
                    action = ProgressAction::Cancel;
                }
            } else if state.error.is_some() {
                ui.horizontal(|ui| {
                    if ui.button(t(language, Key::TaskRetry)).clicked() {
                        action = ProgressAction::Retry;
                    }
                    if ui.button(t(language, Key::TaskViewLog)).clicked() {
                        action = ProgressAction::ViewLog;
                    }
                    if ui.button(t(language, Key::Close)).clicked() {
                        action = ProgressAction::Close;
                    }
                });
            } else if state.done {
                ui.horizontal(|ui| {
                    if ui.button(t(language, Key::TaskOpenFolder)).clicked() {
                        action = ProgressAction::OpenFolder;
                    }
                    if let Some(remaining) = state.countdown {
                        ui.label(format!(
                            "{} {}",
                            remaining.ceil().max(0.0) as i64,
                            t(language, Key::TaskSecondsToClose)
                        ));
                    }
                    if ui.button(t(language, Key::Close)).clicked() {
                        action = ProgressAction::Close;
                    }
                });
            }
        });

    // 先拿到本帧的 hover 状态，再扣倒计时；悬停当帧就会暂停。
    if task {
        if let Some(window) = &window {
            crate::ui::fit_task_window(ctx, window.response.rect.size());
        }
    }
    if let Some(window) = window {
        state.hovered = window.response.hovered();
    }
    if state.done {
        if let Some(remaining) = state.countdown {
            let dt = ctx.input(|input| input.stable_dt).min(0.25);
            state.countdown = Some(countdown_remaining(remaining, state.hovered, dt));
        }
    }
    if state.countdown.is_some() {
        // egui 默认按需重绘；倒计时需要持续刷新才能前进。
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
    if state.done && state.countdown.is_some_and(|remaining| remaining <= 0.0) {
        return ProgressAction::Close;
    }

    action
}

/// UI 侧的压缩状态。
#[derive(Debug, Default)]
pub struct CreateUiState {
    pub running: bool,
    pub done: bool,
    pub append: bool,
    pub output: Option<PathBuf>,
    pub processed: u64,
    pub total: u64,
    pub current: String,
    pub entries: usize,
    pub skipped: usize,
    pub error: Option<String>,
}

impl CreateUiState {
    pub fn apply_progress(&mut self, progress: CreateProgress) {
        self.processed = progress.processed;
        self.total = progress.total;
        self.current = progress.current;
    }

    pub fn apply_done(&mut self, report: &CreateReport) {
        self.running = false;
        self.done = true;
        self.error = None;
        self.output = Some(report.output.clone());
        self.entries = report.entries;
        self.skipped = report.skipped_symlinks;
        self.processed = report.bytes;
        self.total = report.bytes;
        self.current.clear();
    }

    pub fn apply_error(&mut self, message: String) {
        self.running = false;
        self.error = Some(message);
    }

    pub fn fraction(&self) -> f32 {
        if self.done {
            return 1.0;
        }
        if self.total > 0 {
            (self.processed as f32 / self.total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// 压缩进度窗口的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateProgressAction {
    None,
    Cancel,
    OpenFolder,
    OpenArchive,
    Dismiss,
}

/// 画出压缩任务浮窗。
pub fn show_create_progress(
    ctx: &egui::Context,
    state: &CreateUiState,
    language: LanguageSetting,
    task: bool,
) -> CreateProgressAction {
    if !state.running && !state.done && state.error.is_none() {
        return CreateProgressAction::None;
    }

    let mut action = CreateProgressAction::None;
    let window = egui::Window::new(t(language, Key::TaskCreateTitle))
        .fixed_size(egui::vec2(420.0, 260.0))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(6.0);
            let status = if state.done {
                Key::CompressDone
            } else if state.error.is_some() {
                Key::CompressFailed
            } else {
                Key::CompressRunning
            };
            ui.label(egui::RichText::new(t(language, status)).strong());
            if state.done {
                ui.label(format!("{}: {}", t(language, Key::Entries), state.entries));
            } else {
                ui.add(
                    egui::Label::new(egui::RichText::new(if state.current.is_empty() {
                        t(language, Key::CompressPreparing)
                    } else {
                        state.current.as_str()
                    }))
                    .truncate(),
                );
            }
            ui.add(egui::ProgressBar::new(state.fraction()).show_percentage());
            if state.total > 0 {
                ui.label(format!(
                    "{} / {}",
                    format_bytes(Some(state.processed)),
                    format_bytes(Some(state.total))
                ));
            }

            ui.add_space(6.0);
            if state.skipped > 0 {
                ui.label(format!(
                    "{}{}",
                    t(language, Key::SkippedSymlinks),
                    state.skipped
                ));
            }
            if let Some(error) = &state.error {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(error).color(egui::Color32::from_rgb(200, 60, 60)),
                    )
                    .truncate(),
                );
            }

            ui.add_space(8.0);
            if state.running {
                if ui.button(t(language, Key::Cancel)).clicked() {
                    action = CreateProgressAction::Cancel;
                }
            } else if state.done {
                ui.horizontal(|ui| {
                    if !state.append && ui.button(t(language, Key::OpenArchiveTitle)).clicked() {
                        action = CreateProgressAction::OpenArchive;
                    }
                    if ui.button(t(language, Key::OpenOutputFolder)).clicked() {
                        action = CreateProgressAction::OpenFolder;
                    }
                    if ui.button(t(language, Key::Close)).clicked() {
                        action = CreateProgressAction::Dismiss;
                    }
                });
            } else if ui.button(t(language, Key::Close)).clicked() {
                action = CreateProgressAction::Dismiss;
            }
        });

    if task {
        if let Some(window) = &window {
            crate::ui::fit_task_window(ctx, window.response.rect.size());
        }
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_progress_and_completion_events() {
        let mut state = ExtractUiState {
            running: true,
            total: Some(256),
            ..ExtractUiState::default()
        };

        state.apply_progress(ExtractProgress::Entry("docs/a.txt".into()));
        state.apply_progress(ExtractProgress::Bytes(128));

        assert_eq!(state.entry, "docs/a.txt");
        assert_eq!(state.bytes, 128);
        assert_eq!(state.fraction(), 0.5);

        state.apply_done(&ExtractReport {
            written: 1,
            skipped: 0,
            bytes: 128,
            renamed: Vec::new(),
        });

        assert!(!state.running);
        assert!(state.done);
        assert_eq!(state.fraction(), 1.0);
    }

    #[test]
    fn records_errors_and_stops_running() {
        let mut state = ExtractUiState {
            running: true,
            ..ExtractUiState::default()
        };

        state.apply_error("WrongPassword".to_owned());

        assert!(!state.running);
        assert_eq!(state.error.as_deref(), Some("WrongPassword"));
    }

    #[test]
    fn countdown_ticks_and_pauses_on_hover() {
        assert_eq!(countdown_remaining(2.0, false, 0.5), 1.5);
        assert_eq!(countdown_remaining(2.0, true, 0.5), 2.0);
        assert!(countdown_remaining(0.2, false, 0.5) <= 0.0);
    }

    #[test]
    fn estimates_remaining_from_average_speed() {
        assert_eq!(estimate_remaining_seconds(50, 100, 10.0), Some(10.0));
        assert_eq!(estimate_remaining_seconds(100, 100, 10.0), Some(0.0));
        assert_eq!(estimate_remaining_seconds(0, 100, 10.0), None);
        assert_eq!(estimate_remaining_seconds(10, 100, 0.2), None);
    }

    #[test]
    fn formats_remaining_duration() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(65), "1:05");
        assert_eq!(format_duration(3661), "1:01:01");
    }

    #[test]
    fn asks_before_closing_when_busy_or_queued() {
        assert!(should_confirm_close(true, 0));
        assert!(should_confirm_close(false, 2));
        assert!(!should_confirm_close(false, 0));
    }

    #[test]
    fn appends_timestamped_error_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("error.log");

        append_error_log(&path, "extract failed: kind=Io archive=C:\\a.zip").unwrap();
        append_error_log(&path, "extract failed: kind=Corrupt archive=C:\\b.zip").unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with('['));
        assert!(lines[0].contains("kind=Io"));
        assert!(lines[1].contains("kind=Corrupt"));
    }
}
