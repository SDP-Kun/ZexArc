//! 应用状态与 eframe 入口。

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};

use zex_app::{
    is_supported_archive, load_settings, save_settings, settings_path, ArchiveListing,
    LanguageSetting, Settings, ViewMode,
};
use zex_core::progress::CancelToken;

use crate::fonts::install_cjk_fonts;
use crate::jobs::{first_archive_arg, spawn_worker, Command, Event};
use crate::theme::apply_theme;
use crate::ui::dialogs::{show_password_prompt, PasswordAction, PasswordPrompt};
use crate::ui::file_table::show_file_table;
use crate::ui::header::{show_header, HeaderAction, HeaderState};
use crate::ui::progress::{show_progress, ExtractUiState, ProgressAction};
use crate::ui::settings::{show_settings, SettingsAction};
use crate::ui::status_bar::show_status_bar;
use crate::ui::tree::{build_tree, show_tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Archive,
    Settings,
}

pub struct ZexApp {
    settings: Settings,
    listing: Option<ArchiveListing>,
    view: View,
    view_mode: ViewMode,
    current_dir: String,
    expanded: HashSet<String>,
    selected: Option<String>,
    command_tx: Sender<Command>,
    event_rx: Receiver<Event>,
    error: Option<String>,
    extract: ExtractUiState,
    cancel: Option<CancelToken>,
    password: Option<PasswordPrompt>,
}

impl ZexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        let settings = load_settings(&settings_path());
        apply_theme(&cc.egui_ctx, settings.theme);

        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        spawn_worker(command_rx, event_tx, cc.egui_ctx.clone());

        if let Some(path) = first_archive_arg(std::env::args().skip(1)) {
            let _ = command_tx.send(Command::OpenPath(path));
        }

        Self {
            view_mode: settings.default_view_mode,
            settings,
            listing: None,
            view: View::Archive,
            current_dir: String::new(),
            expanded: HashSet::new(),
            selected: None,
            command_tx,
            event_rx,
            error: None,
            extract: ExtractUiState::default(),
            cancel: None,
            password: None,
        }
    }

    fn brand(&self) -> &'static str {
        match self.settings.language {
            LanguageSetting::ZhCn => "方寸",
            LanguageSetting::En => "ZexArch",
        }
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                Event::Opened(listing) => {
                    self.expanded = first_level_dirs(&listing);
                    self.current_dir.clear();
                    self.selected = None;
                    self.error = None;
                    self.listing = Some(listing);
                }
                Event::OpenFailed(kind) => {
                    self.error = Some(format!("打开失败：{kind}"));
                }
                Event::ExtractProgress(progress) => {
                    self.extract.apply_progress(progress);
                }
                Event::ExtractDone(report) => {
                    self.extract.apply_done(&report);
                    self.cancel = None;
                }
                Event::ExtractFailed { kind, request } => {
                    let password_error =
                        matches!(kind.as_str(), "PasswordRequired" | "WrongPassword");
                    self.extract.apply_error(kind.clone());
                    self.cancel = None;
                    if password_error {
                        self.password = Some(PasswordPrompt {
                            request,
                            input: String::new(),
                            error: if kind == "WrongPassword" {
                                "密码错误，请重试。".to_owned()
                            } else {
                                "该归档需要密码。".to_owned()
                            },
                        });
                    }
                }
                Event::ExtractCancelled => {
                    self.extract = ExtractUiState::default();
                    self.cancel = None;
                }
            }
        }
    }

    fn start_extract_dialog(&mut self) {
        let Some(listing) = &self.listing else {
            return;
        };
        let cancel = CancelToken::new();
        self.cancel = Some(cancel.clone());
        self.extract = ExtractUiState {
            running: true,
            ..ExtractUiState::default()
        };
        let _ = self.command_tx.send(Command::ExtractDialog {
            archive: listing.path.clone(),
            entries: None,
            cancel,
        });
    }

    fn show_overlays(&mut self, ctx: &egui::Context) {
        match show_progress(ctx, &self.extract) {
            ProgressAction::Cancel => {
                if let Some(cancel) = &self.cancel {
                    cancel.cancel();
                }
            }
            ProgressAction::Dismiss => {
                self.extract = ExtractUiState::default();
            }
            ProgressAction::None => {}
        }

        if let Some(mut prompt) = self.password.take() {
            match show_password_prompt(ctx, &mut prompt) {
                PasswordAction::Submit(password) => {
                    let mut request = prompt.request;
                    request.password = Some(password);
                    let cancel = CancelToken::new();
                    self.cancel = Some(cancel.clone());
                    self.extract = ExtractUiState {
                        running: true,
                        ..ExtractUiState::default()
                    };
                    let _ = self.command_tx.send(Command::Extract { request, cancel });
                }
                PasswordAction::Cancel => {}
                PasswordAction::None => {
                    self.password = Some(prompt);
                }
            }
        }
    }
}

/// 默认展开第一层目录，让树一打开就能看到内容。
fn first_level_dirs(listing: &ArchiveListing) -> HashSet<String> {
    let mut expanded = HashSet::new();
    for entry in &listing.entries {
        let path = entry.path.as_str();
        if let Some((first, rest)) = path.split_once('/') {
            if !rest.is_empty() {
                expanded.insert(first.to_owned());
            }
        }
    }
    expanded
}

impl eframe::App for ZexApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();

        // 拖入归档：只取第一个受支持的路径。
        let dropped: Vec<std::path::PathBuf> = ui.ctx().input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped
            .into_iter()
            .find(|path| is_supported_archive(path))
        {
            let _ = self.command_tx.send(Command::OpenPath(path));
        }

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
            HeaderAction::Open => {
                let _ = self.command_tx.send(Command::OpenDialog);
            }
            HeaderAction::Extract => self.start_extract_dialog(),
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
            if show_status_bar(ui, entries, &mut self.view_mode, self.settings.language) {
                self.view = View::Settings;
            }
        });

        if matches!(self.view, View::Archive) {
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
        }

        egui::CentralPanel::default().show(ui, |ui| {
            if matches!(self.view, View::Settings) {
                match show_settings(ui, self.settings.language, &mut self.settings) {
                    SettingsAction::Back => self.view = View::Archive,
                    SettingsAction::Changed => {
                        let _ = save_settings(&settings_path(), &self.settings);
                        apply_theme(ui.ctx(), self.settings.theme);
                    }
                    SettingsAction::None => {}
                }
            } else {
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(200, 60, 60), error);
                }

                if let Some(listing) = &self.listing {
                    let _ = show_file_table(ui, &listing.entries, &mut self.selected);
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label("拖入压缩包，或点击「打开」");
                    });
                }
            }
        });

        let ctx = ui.ctx().clone();
        self.show_overlays(&ctx);
    }
}
