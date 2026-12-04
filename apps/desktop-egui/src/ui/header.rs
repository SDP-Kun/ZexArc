//! 合并标题栏 + 工具栏。

use egui::{Align, Button, Layout, RichText, Sense, ViewportCommand};
use zex_app::LanguageSetting;

use crate::i18n::{t, Key};

/// 合并行的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderAction {
    None,
    Open,
    Extract,
    Minimize,
    Maximize,
    Close,
}

/// 渲染合并行所需的只读状态。
pub struct HeaderState<'a> {
    pub brand: &'a str,
    pub language: LanguageSetting,
    pub archive_name: Option<&'a str>,
    pub can_open: bool,
    pub can_extract: bool,
}

/// 画出合并行并返回用户动作。
pub fn show_header(ui: &mut egui::Ui, state: &HeaderState<'_>) -> HeaderAction {
    let mut action = HeaderAction::None;

    ui.horizontal(|ui| {
        ui.label(RichText::new(state.brand).size(15.0).strong());
        ui.add_space(6.0);

        if ui
            .add_enabled(state.can_open, Button::new(t(state.language, Key::Open)))
            .clicked()
        {
            action = HeaderAction::Open;
        }
        if ui
            .add_enabled(
                state.can_extract,
                Button::new(t(state.language, Key::Extract)),
            )
            .clicked()
        {
            action = HeaderAction::Extract;
        }

        if let Some(name) = state.archive_name {
            ui.add_space(8.0);
            ui.label(RichText::new(name).weak());
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(Button::new("×").frame(false))
                .on_hover_text("关闭")
                .clicked()
            {
                action = HeaderAction::Close;
            }
            if ui
                .add(Button::new("□").frame(false))
                .on_hover_text("最大化 / 还原")
                .clicked()
            {
                action = HeaderAction::Maximize;
            }
            if ui
                .add(Button::new("—").frame(false))
                .on_hover_text("最小化")
                .clicked()
            {
                action = HeaderAction::Minimize;
            }
        });
    });

    // 按钮之外的整行作为无边框窗口的拖拽区。
    let response = ui.interact(
        ui.max_rect(),
        ui.scope_id().with("zx-header-drag"),
        Sense::drag(),
    );
    if response.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    action
}
