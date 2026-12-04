//! 视觉 token 与 egui 主题，数值来自原 React UI 的 tokens.css / app.css。

use egui::{Color32, CornerRadius, FontId, Stroke, TextStyle, Visuals};
use zex_app::ThemeSetting;

/// 一套调色板。
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub accent: Color32,
    #[allow(dead_code)]
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_contrast: Color32,
    pub hover: Color32,
    pub track: Color32,
    #[allow(dead_code)]
    pub danger: Color32,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn light() -> Palette {
    Palette {
        dark: false,
        bg: rgb(0xF3F3F3),
        panel: rgb(0xFFFFFF),
        border: rgb(0xE4E4E4),
        text: rgb(0x1B1B1B),
        text2: rgb(0x6E6E6E),
        accent: rgb(0x0F62C8),
        accent_hover: rgb(0x0B55AF),
        accent_soft: Color32::from_rgba_unmultiplied(0x0F, 0x62, 0xC8, 31),
        accent_contrast: rgb(0xFFFFFF),
        hover: Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1B, 13),
        track: Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1B, 26),
        danger: rgb(0xB3261E),
    }
}

pub fn dark() -> Palette {
    Palette {
        dark: true,
        bg: rgb(0x0E1114),
        panel: rgb(0x14181C),
        border: rgb(0x232A31),
        text: rgb(0xE6EAEE),
        text2: rgb(0x8D97A2),
        accent: rgb(0xE8A33D),
        accent_hover: rgb(0xF2B45C),
        accent_soft: Color32::from_rgba_unmultiplied(0xE8, 0xA3, 0x3D, 46),
        accent_contrast: rgb(0x14181C),
        hover: Color32::from_rgba_unmultiplied(0xE6, 0xEA, 0xEE, 18),
        track: Color32::from_rgba_unmultiplied(0xE6, 0xEA, 0xEE, 36),
        danger: rgb(0xF2A6A0),
    }
}

/// 按当前 egui 主题取调色板。
pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.theme() == egui::Theme::Dark {
        dark()
    } else {
        light()
    }
}

/// 把设置里的主题应用到 egui。
pub fn apply_theme(ctx: &egui::Context, theme: ThemeSetting) {
    let preference = match theme {
        ThemeSetting::System => egui::ThemePreference::System,
        ThemeSetting::Light => egui::ThemePreference::Light,
        ThemeSetting::Dark => egui::ThemePreference::Dark,
    };
    ctx.set_theme(preference);

    let mut light_style = style_common();
    light_style.visuals = visuals(&light());
    let mut dark_style = style_common();
    dark_style.visuals = visuals(&dark());
    ctx.set_style_of(egui::Theme::Light, light_style);
    ctx.set_style_of(egui::Theme::Dark, dark_style);
}

fn style_common() -> egui::Style {
    let mut style = egui::Style::default();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(12);
    style.spacing.menu_margin = egui::Margin::same(6);
    // 桌面壳里的文字都是界面文案，不需要像网页那样可选中。
    style.interaction.selectable_labels = false;
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Body, FontId::proportional(13.0)),
        (TextStyle::Button, FontId::proportional(13.0)),
        (TextStyle::Heading, FontId::proportional(15.0)),
        (TextStyle::Monospace, FontId::monospace(12.0)),
    ]
    .into();
    style
}

fn visuals(p: &Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = p.dark;
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.hover;
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(60),
    };
    v.popup_shadow = v.window_shadow;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);

    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.weak_bg_fill = p.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text2);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = p.accent_soft;
    v.widgets.active.weak_bg_fill = p.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.corner_radius = CornerRadius::same(6);

    v.widgets.open.bg_fill = p.hover;
    v.widgets.open.weak_bg_fill = p.hover;
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.open.corner_radius = CornerRadius::same(6);

    v
}
