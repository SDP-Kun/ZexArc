//! 主题映射。

use zex_app::ThemeSetting;

/// 把设置里的主题应用到 egui。
pub fn apply_theme(ctx: &egui::Context, theme: ThemeSetting) {
    let preference = match theme {
        ThemeSetting::System => egui::ThemePreference::System,
        ThemeSetting::Light => egui::ThemePreference::Light,
        ThemeSetting::Dark => egui::ThemePreference::Dark,
    };
    ctx.options_mut(|options| options.theme_preference = preference);
}
