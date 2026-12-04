//! 密码输入与通用确认对话框。

use zex_app::ExtractRequest;

/// 等待用户输入密码的请求。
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

/// 「先询问」双击动作的确认状态。
pub struct AskPrompt {
    pub archive: String,
    pub dest: String,
}

/// 询问窗口的动作。
pub enum AskAction {
    None,
    Confirm,
    Cancel,
}

/// 画出「先询问」窗口。
pub fn show_ask_prompt(ctx: &egui::Context, prompt: &AskPrompt) -> AskAction {
    let mut action = AskAction::None;

    egui::Window::new("解压这个压缩包？")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.label(&prompt.archive);
            ui.label(format!("目标：{}", prompt.dest));
            ui.horizontal(|ui| {
                if ui.button("取消").clicked() {
                    action = AskAction::Cancel;
                }
                if ui.button("解压").clicked() {
                    action = AskAction::Confirm;
                }
            });
        });

    action
}

/// 画出密码窗口。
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
