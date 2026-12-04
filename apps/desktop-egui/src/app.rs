//! 应用状态与 eframe 入口。

use std::collections::HashSet;

use zex_app::{
    load_settings, settings_path, ArchiveListing, LanguageSetting, Settings, ViewMode,
};

use crate::fonts::install_cjk_fonts;
use crate::theme::apply_theme;
use crate::ui::file_table::show_file_table;
use crate::ui::header::{show_header, HeaderAction, HeaderState};
use crate::ui::status_bar::show_status_bar;
use crate::ui::tree::{build_tree, show_tree};

pub struct ZexApp {
    settings: Settings,
    listing: Option<ArchiveListing>,
    view_mode: ViewMode,
    current_dir: String,
    expanded: HashSet<String>,
    selected: Option<String>,
}

impl ZexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        let settings = load_settings(&settings_path());
        apply_theme(&cc.egui_ctx, settings.theme);

        Self {
            view_mode: settings.default_view_mode,
            settings,
            listing: None,
            current_dir: String::new(),
            expanded: HashSet::new(),
            selected: None,
        }
    }

    fn brand(&self) -> &'static str {
        match self.settings.language {
            LanguageSetting::ZhCn => "方寸",
            LanguageSetting::En => "ZexArch",
        }
    }
}

impl eframe::App for ZexApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let brand = self.brand();
        let archive_name = self
            .listing
            .as_ref()
            .and_then(|listing| listing.path.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_owned);
        let header_state = HeaderState {
            brand,
            archive_name: archive_name.as_deref(),
            can_open: true,
            can_extract: self.listing.is_some(),
        };

        let mut header_action = HeaderAction::None;
        egui::Panel::top("zx-header").show(ui, |ui| {
            header_action = show_header(ui, &header_state);
        });

        match header_action {
            HeaderAction::Minimize => {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            HeaderAction::Maximize => {
                let maximized = ui
                    .ctx()
                    .input(|input| input.viewport().maximized)
                    .unwrap_or(false);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            HeaderAction::Close => {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }

        egui::Panel::bottom("zx-status").show(ui, |ui| {
            let entries = self
                .listing
                .as_ref()
                .map(|listing| listing.entries.as_slice())
                .unwrap_or(&[]);
            show_status_bar(ui, entries, &mut self.view_mode);
        });

        if let Some(listing) = &self.listing {
            let nodes = build_tree(&listing.entries);
            egui::Panel::left("zx-tree")
                .resizable(true)
                .default_size(240.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        show_tree(ui, &nodes, &mut self.expanded, &mut self.current_dir);
                    });
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(listing) = &self.listing {
                let _ = show_file_table(ui, &listing.entries, &mut self.selected);
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label("拖入压缩包，或点击「打开」");
                });
            }
        });
    }
}
