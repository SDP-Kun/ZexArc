//! 应用状态与 eframe 入口。

use zex_app::{LanguageSetting, ThemeSetting};

use crate::fonts::install_cjk_fonts;
use crate::theme::apply_theme;

pub struct ZexApp {
    language: LanguageSetting,
    theme: ThemeSetting,
}

impl ZexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        let theme = ThemeSetting::System;
        apply_theme(&cc.egui_ctx, theme);
        Self {
            language: LanguageSetting::ZhCn,
            theme,
        }
    }

    fn brand(&self) -> &'static str {
        match self.language {
            LanguageSetting::ZhCn => "方寸",
            LanguageSetting::En => "ZexArch",
        }
    }
}

impl eframe::App for ZexApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // 主题变化时立即生效（设置页会在后续任务接入）。
        let _ = self.theme;

        egui::CentralPanel::default().show(ui, |ui| {
            ui.centered_and_justified(|ui| {
                ui.heading(self.brand());
            });
        });
    }
}
