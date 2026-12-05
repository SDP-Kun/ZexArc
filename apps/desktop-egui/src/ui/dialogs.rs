//! 密码输入、右键动作确认与可执行文件运行确认对话框。

use zex_app::{ConflictSetting, EncodingSetting, ExtractRequest, LanguageSetting};

use crate::i18n::{t, Key};
use crate::jobs::{EntryOpenRequest, OpenRequest};

/// 等待用户输入密码的解压请求。
pub struct PasswordPrompt {
    pub request: ExtractRequest,
    pub input: String,
    pub error: String,
}

/// 密码窗口的动作。
pub enum PasswordAction {
    None,
    Cancel,
    Submit(String),
}

/// 「先询问」时用户选择的处理方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskChoice {
    ExtractHere,
    ExtractToFolder,
}

/// 「先询问」双击动作的确认状态。
pub struct AskPrompt {
    pub archive: String,
    pub here_dest: String,
    pub folder_dest: String,
    pub conflict: ConflictSetting,
    pub encoding: EncodingSetting,
    pub open_folder_after: bool,
    /// `None` 时显示处理方式选择；选定解压方式后才显示参数。
    pub choice: Option<AskChoice>,
    /// 勾选后把本次选择写回「打开压缩包时」设置，不再重复询问。
    pub remember: bool,
    /// 启动询问窗是否已经居中到屏幕。
    pub centered: bool,
}

/// 「先询问」确认后的参数。
pub struct AskConfirmation {
    pub choice: AskChoice,
    pub conflict: ConflictSetting,
    pub encoding: EncodingSetting,
    pub open_folder_after: bool,
}

/// 询问窗口的动作。
pub enum AskAction {
    None,
    Cancel,
    OpenList,
    Confirm(AskConfirmation),
}

fn show_ask_body(ui: &mut egui::Ui, prompt: &mut AskPrompt, action: &mut AskAction) {
    ui.set_min_width(400.0);
    ui.label(&prompt.archive);

    if prompt.choice.is_none() {
        ui.label("选择处理方式；取消会退出方寸，且不保存这次选择。");
        ui.checkbox(&mut prompt.remember, "记住我的选择（以后不再询问）");
        ui.add_space(8.0);
        if ui
            .add_sized([400.0, 30.0], egui::Button::new("打开列表"))
            .clicked()
        {
            *action = AskAction::OpenList;
        }
        if ui
            .add_sized([400.0, 30.0], egui::Button::new("解压到当前文件夹"))
            .clicked()
        {
            prompt.choice = Some(AskChoice::ExtractHere);
        }
        if ui
            .add_sized([400.0, 30.0], egui::Button::new("解压到独立文件夹"))
            .clicked()
        {
            prompt.choice = Some(AskChoice::ExtractToFolder);
        }
        if ui
            .add_sized([400.0, 30.0], egui::Button::new("取消"))
            .clicked()
        {
            *action = AskAction::Cancel;
        }
        return;
    }

    let (title, dest) = match prompt.choice {
        Some(AskChoice::ExtractHere) => ("解压到当前文件夹", &prompt.here_dest),
        Some(AskChoice::ExtractToFolder) => ("解压到独立文件夹", &prompt.folder_dest),
        None => unreachable!(),
    };
    ui.strong(title);
    ui.label(format!("目标：{dest}"));

    ui.label("冲突策略");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut prompt.conflict, ConflictSetting::Overwrite, "覆盖");
        ui.selectable_value(&mut prompt.conflict, ConflictSetting::Skip, "跳过");
    });

    ui.label("文件名编码");
    ui.horizontal(|ui| {
        for value in [
            EncodingSetting::Auto,
            EncodingSetting::Utf8,
            EncodingSetting::Gbk,
            EncodingSetting::Big5,
            EncodingSetting::ShiftJis,
            EncodingSetting::Cp437,
        ] {
            ui.selectable_value(&mut prompt.encoding, value, encoding_label(value));
        }
    });

    ui.checkbox(&mut prompt.open_folder_after, "解压后打开文件夹");
    ui.checkbox(&mut prompt.remember, "记住我的选择（以后不再询问）");

    ui.horizontal(|ui| {
        if ui.button("返回").clicked() {
            prompt.choice = None;
        }
        if ui.button("取消").clicked() {
            *action = AskAction::Cancel;
        }
        if ui.button("开始解压").clicked() {
            *action = AskAction::Confirm(AskConfirmation {
                choice: prompt.choice.unwrap(),
                conflict: prompt.conflict,
                encoding: prompt.encoding,
                open_folder_after: prompt.open_folder_after,
            });
        }
    });
}

/// 主界面里的浮层询问框。
pub fn show_ask_prompt(ctx: &egui::Context, prompt: &mut AskPrompt) -> AskAction {
    let mut action = AskAction::None;
    egui::Window::new("如何处理这个压缩包？")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| show_ask_body(ui, prompt, &mut action));
    action
}

/// 启动时直接显示询问框：窗口本身就是询问面板，不画主界面背景。
pub fn show_ask_startup(ctx: &egui::Context, prompt: &mut AskPrompt) -> AskAction {
    let mut action = AskAction::None;
    let mut content_height = 0.0;
    let panel_fill = ctx.global_style().visuals.panel_fill;
    egui::Area::new(egui::Id::unique("zx-ask-startup"))
        .fixed_pos([0.0, 0.0])
        .show(ctx, |ui| {
            egui::Frame::default()
                .fill(panel_fill)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(400.0);
                    let (drag_rect, drag) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Sense::drag(),
                    );
                    let drag = drag.on_hover_cursor(egui::CursorIcon::Move);
                    ui.painter().text(
                        egui::pos2(drag_rect.left(), drag_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        "如何处理这个压缩包？",
                        egui::FontId::proportional(20.0),
                        ui.visuals().strong_text_color(),
                    );
                    crate::ui::header::begin_window_drag(&drag);
                    ui.add_space(6.0);
                    show_ask_body(ui, prompt, &mut action);
                    content_height = ui.min_rect().height();
                });
        });

    // 窗口高度跟随内容，避免询问框外多出一截空白背景。
    let desired = (content_height + 36.0).max(200.0);
    let current = ctx.viewport_rect().height();
    if (desired - current).abs() > 2.0 {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(436.0, desired)));
        ctx.request_repaint();
    }
    if !prompt.centered {
        if let Some(monitor) = ctx.input(|input| input.viewport().monitor_size) {
            let position = ((monitor - egui::vec2(436.0, desired)) / 2.0).max(egui::Vec2::ZERO);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                position.x, position.y,
            )));
            prompt.centered = true;
            ctx.request_repaint();
        }
    }
    action
}

/// 画出解压密码窗口。
pub fn show_password_prompt(ctx: &egui::Context, prompt: &mut PasswordPrompt) -> PasswordAction {
    let mut action = PasswordAction::None;

    egui::Window::new("输入密码")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.label(&prompt.error);
            let response = ui.add(
                egui::TextEdit::singleline(&mut prompt.input)
                    .password(true)
                    .hint_text("密码"),
            );
            response.request_focus();

            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    action = PasswordAction::Cancel;
                }
                if ui.button("继续").clicked() {
                    action = PasswordAction::Submit(prompt.input.clone());
                }
            });
        });

    action
}

/// 可执行条目的运行确认状态。
pub struct OpenExecutablePrompt {
    pub archive_name: String,
    pub entry_path: String,
    pub error: Option<String>,
    pub busy: bool,
}

/// 可执行条目运行窗口的动作。
pub enum OpenExecutableAction {
    None,
    Cancel,
    RunInTemp,
    RunInFolder,
}

/// 画出可执行条目的运行确认框。
pub fn show_open_executable(
    ctx: &egui::Context,
    prompt: &OpenExecutablePrompt,
) -> OpenExecutableAction {
    let mut action = OpenExecutableAction::None;

    egui::Window::new("运行该文件")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.label(&prompt.archive_name);
            ui.label(&prompt.entry_path);
            ui.label("归档内文件可能包含不可信内容，运行前请确认。");
            if let Some(error) = &prompt.error {
                ui.label(egui::RichText::new(error).color(egui::Color32::from_rgb(200, 60, 60)));
            }
            if prompt.busy {
                ui.label("正在处理，请稍候…");
            }

            ui.horizontal(|ui| {
                if ui.button("临时目录运行").clicked() {
                    action = OpenExecutableAction::RunInTemp;
                }
                if ui.button("指定目录运行").clicked() {
                    action = OpenExecutableAction::RunInFolder;
                }
                if ui.button("取消").clicked() {
                    action = OpenExecutableAction::Cancel;
                }
            });
        });

    action
}

/// 打开归档的密码提示。
pub struct OpenPasswordPrompt {
    pub request: OpenRequest,
    pub input: String,
    pub error: String,
}

/// 打开归档密码窗口的动作。
pub enum OpenPasswordAction {
    None,
    Cancel,
    Submit(String),
}

/// 画出打开归档的密码窗口。
pub fn show_open_password(
    ctx: &egui::Context,
    prompt: &mut OpenPasswordPrompt,
) -> OpenPasswordAction {
    let mut action = OpenPasswordAction::None;

    egui::Window::new("输入密码")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.label(&prompt.error);
            let response = ui.add(
                egui::TextEdit::singleline(&mut prompt.input)
                    .password(true)
                    .hint_text("密码"),
            );
            response.request_focus();

            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    action = OpenPasswordAction::Cancel;
                }
                if ui.button("继续").clicked() {
                    action = OpenPasswordAction::Submit(prompt.input.clone());
                }
            });
        });

    action
}

/// 打开归档内条目的密码提示。
pub struct EntryPasswordPrompt {
    pub request: EntryOpenRequest,
    pub input: String,
    pub error: String,
}

/// 打开条目密码窗口的动作。
pub enum EntryPasswordAction {
    None,
    Cancel,
    Submit(String),
}

/// 画出打开归档内条目的密码窗口。
pub fn show_entry_password(
    ctx: &egui::Context,
    prompt: &mut EntryPasswordPrompt,
) -> EntryPasswordAction {
    let mut action = EntryPasswordAction::None;

    egui::Window::new("输入密码")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.label(&prompt.error);
            let response = ui.add(
                egui::TextEdit::singleline(&mut prompt.input)
                    .password(true)
                    .hint_text("密码"),
            );
            response.request_focus();

            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    action = EntryPasswordAction::Cancel;
                }
                if ui.button("继续").clicked() {
                    action = EntryPasswordAction::Submit(prompt.input.clone());
                }
            });
        });

    action
}

/// 重命名条目的输入状态。
pub struct RenamePrompt {
    pub from: String,
    pub to: String,
    pub error: Option<String>,
}

/// 重命名窗口的动作。
pub enum RenameAction {
    None,
    Cancel,
    Submit,
}

/// 画出重命名窗口；`to` 可在窗口内直接编辑。
pub fn show_rename_prompt(
    ctx: &egui::Context,
    prompt: &mut RenamePrompt,
    language: LanguageSetting,
) -> RenameAction {
    let mut action = RenameAction::None;

    egui::Window::new(t(language, Key::RenameTitle))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.label(&prompt.from);
            let response = ui.add(
                egui::TextEdit::singleline(&mut prompt.to)
                    .desired_width(390.0)
                    .hint_text(t(language, Key::RenameHint)),
            );
            response.request_focus();
            if response.changed() {
                prompt.error = None;
            }
            if let Some(error) = &prompt.error {
                ui.colored_label(egui::Color32::from_rgb(200, 60, 60), error);
            }

            let submitted =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui.button(t(language, Key::Cancel)).clicked() {
                    action = RenameAction::Cancel;
                }
                if ui.button(t(language, Key::Rename)).clicked() || submitted {
                    action = RenameAction::Submit;
                }
            });
        });

    action
}

/// 删除条目的确认动作。
pub enum DeleteAction {
    None,
    Cancel,
    Confirm,
}

/// 画出删除确认窗口。
pub fn show_delete_confirm(
    ctx: &egui::Context,
    entry: &str,
    language: LanguageSetting,
) -> DeleteAction {
    let mut action = DeleteAction::None;

    egui::Window::new(t(language, Key::Delete))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            ui.label(t(language, Key::DeleteConfirm));
            ui.label(egui::RichText::new(entry).strong());
            ui.horizontal(|ui| {
                if ui.button(t(language, Key::Cancel)).clicked() {
                    action = DeleteAction::Cancel;
                }
                if ui.button(t(language, Key::Delete)).clicked() {
                    action = DeleteAction::Confirm;
                }
            });
        });

    action
}

fn encoding_label(value: EncodingSetting) -> &'static str {
    match value {
        EncodingSetting::Auto => "自动",
        EncodingSetting::Utf8 => "UTF-8",
        EncodingSetting::Gbk => "GBK",
        EncodingSetting::Big5 => "Big5",
        EncodingSetting::ShiftJis => "Shift-JIS",
        EncodingSetting::Cp437 => "CP437",
    }
}
