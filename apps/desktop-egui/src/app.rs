//! 应用状态与 eframe 入口。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use zex_app::{
    is_supported_archive, load_settings, resolve_double_click, save_settings, settings_path,
    ArchiveListing, ConflictSetting, DoubleClickAction, EncodingSetting, LanguageSetting, Settings,
    ViewMode,
};
use zex_core::extract::ConflictPolicy;
use zex_core::progress::CancelToken;

use crate::fonts::install_cjk_fonts;
use crate::jobs::{first_archive_arg, spawn_worker, Command, Event};
use crate::theme::{apply_theme, palette};
use crate::ui::dialogs::{
    show_ask_prompt, show_password_prompt, AskAction, AskPrompt, PasswordAction, PasswordPrompt,
};
use crate::ui::file_table::{parent_dir, show_file_table, TableActivation};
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

/// 「先询问」确认所需的上下文。
struct AskState {
    path: PathBuf,
    dest: PathBuf,
    conflict: ConflictSetting,
    encoding: EncodingSetting,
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
    forward_rx: Receiver<String>,
    error: Option<String>,
    extract: ExtractUiState,
    cancel: Option<CancelToken>,
    password: Option<PasswordPrompt>,
    ask: Option<AskState>,
    dark: bool,
}

impl ZexApp {
    pub fn new(cc: &eframe::CreationContext<'_>, forward_rx: Receiver<String>) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        let settings = load_settings(&settings_path());
        apply_theme(&cc.egui_ctx, settings.theme);
        let dark = cc.egui_ctx.theme() == egui::Theme::Dark;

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
            forward_rx,
            error: None,
            extract: ExtractUiState::default(),
            cancel: None,
            password: None,
            ask: None,
            dark,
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

    /// 按设置执行一次双击动作。
    fn handle_double_click_path(&mut self, path: String) {
        let decision = resolve_double_click(&self.settings.double_click, Path::new(&path), None);
        match decision.action {
            DoubleClickAction::Open => {
                let _ = self.command_tx.send(Command::OpenPath(PathBuf::from(path)));
            }
            DoubleClickAction::ExtractHere | DoubleClickAction::ExtractToFolder => {
                if let Some(dest) = decision.dest {
                    self.start_extract(
                        PathBuf::from(path),
                        dest,
                        decision.conflict,
                        decision.encoding,
                    );
                }
            }
            DoubleClickAction::Ask => {
                if let Some(dest) = decision.dest {
                    self.ask = Some(AskState {
                        path: PathBuf::from(path),
                        dest,
                        conflict: decision.conflict,
                        encoding: decision.encoding,
                    });
                }
            }
            DoubleClickAction::None => {}
        }
    }

    fn start_extract(
        &mut self,
        archive: PathBuf,
        dest: PathBuf,
        conflict: ConflictSetting,
        encoding: EncodingSetting,
    ) {
        let cancel = CancelToken::new();
        self.cancel = Some(cancel.clone());
        self.extract = ExtractUiState {
            running: true,
            ..ExtractUiState::default()
        };
        let request = zex_app::ExtractRequest {
            archive,
            dest,
            conflict: conflict_policy(conflict),
            entries: None,
            password: None,
            encoding: encoding_slug(encoding).map(str::to_owned),
        };
        let _ = self.command_tx.send(Command::Extract { request, cancel });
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

        if let Some(ask) = self.ask.take() {
            let prompt = AskPrompt {
                archive: ask.path.display().to_string(),
                dest: ask.dest.display().to_string(),
            };
            match show_ask_prompt(ctx, &prompt) {
                AskAction::Confirm => {
                    self.start_extract(ask.path, ask.dest, ask.conflict, ask.encoding);
                }
                AskAction::Cancel => {}
                AskAction::None => {
                    self.ask = Some(ask);
                }
            }
        }
    }
}

fn conflict_policy(conflict: ConflictSetting) -> ConflictPolicy {
    match conflict {
        ConflictSetting::Overwrite => ConflictPolicy::Overwrite,
        ConflictSetting::Skip => ConflictPolicy::Skip,
    }
}

fn encoding_slug(encoding: EncodingSetting) -> Option<&'static str> {
    match encoding {
        EncodingSetting::Auto => None,
        EncodingSetting::Utf8 => Some("utf-8"),
        EncodingSetting::Gbk => Some("gbk"),
        EncodingSetting::Big5 => Some("big5"),
        EncodingSetting::ShiftJis => Some("shift-jis"),
        EncodingSetting::Cp437 => Some("cp437"),
    }
}

/// 默认只展开压缩包根节点。
fn first_level_dirs(_listing: &ArchiveListing) -> HashSet<String> {
    HashSet::from([String::new()])
}

impl ZexApp {
    fn draw(&mut self, ui: &mut egui::Ui) {
        self.drain_events();
        let dark = ui.ctx().theme() == egui::Theme::Dark;
        if dark != self.dark {
            self.dark = dark;
            apply_theme(ui.ctx(), self.settings.theme);
        }
        let p = palette(ui.ctx());

        while let Ok(path) = self.forward_rx.try_recv() {
            self.handle_double_click_path(path);
        }

        // 拖入归档：只取第一个受支持的路径。
        let dropped: Vec<PathBuf> = ui.ctx().input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped.into_iter().find(|path| is_supported_archive(path)) {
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
            language: self.settings.language,
            archive_name: archive_name.as_deref(),
            can_open: true,
            can_extract: self.listing.is_some(),
        };

        egui::Panel::bottom("zx-status")
            .default_size(36.0)
            .min_size(36.0)
            .max_size(36.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::default()
                    .fill(p.panel)
                    .inner_margin(egui::Margin::symmetric(14, 2)),
            )
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter()
                    .hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, p.border));
                let entries = self
                    .listing
                    .as_ref()
                    .map(|listing| listing.entries.as_slice())
                    .unwrap_or(&[]);
                let encoding = self
                    .listing
                    .as_ref()
                    .map(|listing| listing.encoding.clone())
                    .unwrap_or_else(|| "auto".to_owned());
                let outcome = show_status_bar(
                    ui,
                    entries,
                    &encoding,
                    &mut self.view_mode,
                    &mut self.settings,
                );
                if outcome.open_settings {
                    self.view = View::Settings;
                }
                if outcome.changed {
                    let _ = save_settings(&settings_path(), &self.settings);
                    apply_theme(ui.ctx(), self.settings.theme);
                }
            });

        let mut header_action = HeaderAction::None;
        egui::Panel::top("zx-header")
            .exact_size(52.0)
            .frame(
                egui::Frame::default()
                    .fill(p.panel)
                    .inner_margin(egui::Margin::symmetric(14, 0)),
            )
            .show(ui, |ui| {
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
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }

        if matches!(self.view, View::Archive) && self.view_mode == ViewMode::Tree {
            if let Some(listing) = &self.listing {
                let nodes = build_tree(
                    &listing.entries,
                    archive_name.as_deref().unwrap_or("archive"),
                );
                egui::Panel::left("zx-tree")
                    .exact_size(220.0)
                    .resizable(false)
                    .frame(
                        egui::Frame::default()
                            .fill(p.panel)
                            .inner_margin(egui::Margin::symmetric(6, 6)),
                    )
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            show_tree(ui, &nodes, &mut self.expanded, &mut self.current_dir);
                        });
                    });
            }
        }

        let mut navigate = None;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(if matches!(self.view, View::Settings) {
                        p.bg
                    } else {
                        p.panel
                    })
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ui, |ui| {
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
                        egui::Frame::default()
                            .inner_margin(egui::Margin::symmetric(12, 0))
                            .show(ui, |ui| {
                                ui.set_height(36.0);
                                ui.horizontal_centered(|ui| {
                                    ui.label(
                                        egui::RichText::new(if self.current_dir.is_empty() {
                                            "根目录"
                                        } else {
                                            self.current_dir.as_str()
                                        })
                                        .size(12.5)
                                        .color(p.text2),
                                    );
                                });
                            });
                        ui.separator();

                        let visible = crate::ui::file_table::entries_in_dir(
                            &listing.entries,
                            &self.current_dir,
                        );
                        match show_file_table(ui, &visible, &self.current_dir, &mut self.selected) {
                            Some(TableActivation::Up) => {
                                navigate = Some(parent_dir(&self.current_dir));
                            }
                            Some(TableActivation::Open(path))
                                if visible
                                    .iter()
                                    .any(|entry| entry.path.as_str() == path && entry.is_dir) =>
                            {
                                navigate = Some(path);
                            }
                            Some(TableActivation::Open(_)) => {}
                            None => {}
                        }
                    } else {
                        ui.centered_and_justified(|ui| {
                            ui.label("拖入压缩包，或点击「打开」");
                        });
                    }
                }
            });

        if let Some(path) = navigate {
            self.current_dir = path;
            self.selected = None;
        }

        let ctx = ui.ctx().clone();
        self.show_overlays(&ctx);
    }
}

impl eframe::App for ZexApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        enable_native_resize(frame);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ui, |ui| self.draw(ui));
    }
}

/// 给无边框窗口补上原生可缩放边框，让 Windows 处理边缘拖动。
fn enable_native_resize(frame: &eframe::Frame) {
    #[cfg(windows)]
    {
        use std::sync::Once;
        use windows_sys::Win32::UI::Shell::SetWindowSubclass;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOMOVE,
            SWP_NOSIZE, SWP_NOZORDER, WS_THICKFRAME,
        };

        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let Some(hwnd) = native_window_handle(frame) else {
                return;
            };
            let hwnd = hwnd as *mut std::ffi::c_void;
            unsafe {
                let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                SetWindowLongW(hwnd, GWL_STYLE, (style | WS_THICKFRAME) as i32);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                SetWindowSubclass(hwnd, Some(resize_subclass), 1, 0);
            }
        });
    }
}

#[cfg(windows)]
unsafe extern "system" fn resize_subclass(
    hwnd: *mut std::ffi::c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _data: usize,
) -> isize {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP,
        HTTOPLEFT, HTTOPRIGHT, WM_NCHITTEST,
    };

    if msg == WM_NCHITTEST {
        let result = DefSubclassProc(hwnd, msg, wparam, lparam);
        if result == HTCLIENT as isize {
            let x = (lparam & 0xffff) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as u16 as i16 as i32;
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut rect) != 0 {
                let grip = 8;
                let left = x - rect.left < grip;
                let right = rect.right - x < grip;
                let top = y - rect.top < grip;
                let bottom = rect.bottom - y < grip;
                let hit_test = match (left, right, top, bottom) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ => HTCLIENT,
                };
                if hit_test != HTCLIENT {
                    return hit_test as isize;
                }
            }
        }
        return result;
    }

    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// 取 eframe 窗口的原生 HWND。
fn native_window_handle(frame: &eframe::Frame) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}
