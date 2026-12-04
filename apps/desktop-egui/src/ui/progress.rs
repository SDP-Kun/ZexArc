//! 解压进度状态与对话框。

use zex_app::ExtractProgress;
use zex_core::extract::ExtractReport;

/// UI 侧的解压状态。
#[derive(Debug, Default)]
pub struct ExtractUiState {
    pub running: bool,
    pub entry: String,
    pub bytes: u64,
    pub total: Option<u64>,
    pub error: Option<String>,
    pub done: bool,
}

impl ExtractUiState {
    pub fn apply_progress(&mut self, progress: ExtractProgress) {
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
    }

    pub fn apply_error(&mut self, kind: String) {
        self.running = false;
        self.error = Some(kind);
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
    Dismiss,
}

/// 画出进度窗口。
pub fn show_progress(ctx: &egui::Context, state: &ExtractUiState) -> ProgressAction {
    if !state.running && !state.done && state.error.is_none() {
        return ProgressAction::None;
    }

    let mut action = ProgressAction::None;
    egui::Window::new(if state.done { "解压完成" } else { "正在解压" })
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(if state.entry.is_empty() {
                "准备中…"
            } else {
                state.entry.as_str()
            });
            ui.add(egui::ProgressBar::new(state.fraction()).show_percentage());

            if let Some(error) = &state.error {
                ui.colored_label(egui::Color32::from_rgb(200, 60, 60), error);
            }

            if state.running {
                if ui.button("取消").clicked() {
                    action = ProgressAction::Cancel;
                }
            } else if ui.button("关闭").clicked() {
                action = ProgressAction::Dismiss;
            }
        });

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
}
