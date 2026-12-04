//! 设置页。

use zex_app::{
    ConflictSetting, DoubleClickAction, EncodingSetting, LanguageSetting, Settings, ThemeSetting,
    ViewMode,
};

use crate::i18n::{t, Key};

/// 设置页的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Back,
    Changed,
}

/// 画出设置页；任何字段变化都返回 [`SettingsAction::Changed`]。
pub fn show_settings(
    ui: &mut egui::Ui,
    language: LanguageSetting,
    settings: &mut Settings,
) -> SettingsAction {
    let mut action = SettingsAction::None;

    ui.horizontal(|ui| {
        if ui.button(format!("← {}", t(language, Key::Back))).clicked() {
            action = SettingsAction::Back;
        }
        ui.heading(t(language, Key::Settings));
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.group(|ui| {
            ui.label(egui::RichText::new(t(language, Key::Appearance)).strong());
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Theme));
                egui::ComboBox::from_id_salt("zx-theme")
                    .selected_text(theme_label(language, settings.theme))
                    .show_ui(ui, |ui| {
                        for value in [
                            ThemeSetting::System,
                            ThemeSetting::Light,
                            ThemeSetting::Dark,
                        ] {
                            if ui
                                .selectable_value(
                                    &mut settings.theme,
                                    value,
                                    theme_label(language, value),
                                )
                                .changed()
                            {
                                action = SettingsAction::Changed;
                            }
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Language));
                if ui
                    .selectable_value(
                        &mut settings.language,
                        LanguageSetting::ZhCn,
                        t(language, Key::LanguageZh),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.language,
                        LanguageSetting::En,
                        t(language, Key::LanguageEn),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
            });
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new(t(language, Key::Browsing)).strong());
            ui.horizontal(|ui| {
                ui.label(t(language, Key::DefaultView));
                if ui
                    .selectable_value(
                        &mut settings.default_view_mode,
                        ViewMode::Tree,
                        t(language, Key::ViewTree),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.default_view_mode,
                        ViewMode::Browser,
                        t(language, Key::ViewBrowser),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
            });
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Encoding));
                egui::ComboBox::from_id_salt("zx-encoding")
                    .selected_text(encoding_label(language, settings.default_encoding))
                    .show_ui(ui, |ui| {
                        for value in [
                            EncodingSetting::Auto,
                            EncodingSetting::Utf8,
                            EncodingSetting::Gbk,
                            EncodingSetting::Big5,
                            EncodingSetting::ShiftJis,
                            EncodingSetting::Cp437,
                        ] {
                            if ui
                                .selectable_value(
                                    &mut settings.default_encoding,
                                    value,
                                    encoding_label(language, value),
                                )
                                .changed()
                            {
                                action = SettingsAction::Changed;
                            }
                        }
                    });
            });
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new(t(language, Key::Extraction)).strong());
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Conflict));
                if ui
                    .selectable_value(
                        &mut settings.conflict,
                        ConflictSetting::Overwrite,
                        t(language, Key::ConflictOverwrite),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.conflict,
                        ConflictSetting::Skip,
                        t(language, Key::ConflictSkip),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
            });
            if ui
                .checkbox(
                    &mut settings.open_folder_after_extract,
                    t(language, Key::OpenFolderAfterExtract),
                )
                .changed()
            {
                action = SettingsAction::Changed;
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new(t(language, Key::DoubleClick)).strong());
            ui.horizontal(|ui| {
                ui.label(t(language, Key::DefaultAction));
                egui::ComboBox::from_id_salt("zx-double-click")
                    .selected_text(action_label(language, settings.double_click.default_action))
                    .show_ui(ui, |ui| {
                        for value in [
                            DoubleClickAction::Open,
                            DoubleClickAction::ExtractHere,
                            DoubleClickAction::ExtractToFolder,
                            DoubleClickAction::Ask,
                            DoubleClickAction::None,
                        ] {
                            if ui
                                .selectable_value(
                                    &mut settings.double_click.default_action,
                                    value,
                                    action_label(language, value),
                                )
                                .changed()
                            {
                                action = SettingsAction::Changed;
                            }
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Destination));
                if ui
                    .text_edit_singleline(&mut settings.double_click.params.destination)
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
            });
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Conflict));
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.conflict,
                        ConflictSetting::Overwrite,
                        t(language, Key::ConflictOverwrite),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.conflict,
                        ConflictSetting::Skip,
                        t(language, Key::ConflictSkip),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
            });
            ui.horizontal(|ui| {
                ui.label(t(language, Key::Encoding));
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.encoding,
                        EncodingSetting::Auto,
                        t(language, Key::EncodingAuto),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.encoding,
                        EncodingSetting::Utf8,
                        t(language, Key::EncodingUtf8),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.encoding,
                        EncodingSetting::Gbk,
                        t(language, Key::EncodingGbk),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.encoding,
                        EncodingSetting::Big5,
                        t(language, Key::EncodingBig5),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.encoding,
                        EncodingSetting::ShiftJis,
                        t(language, Key::EncodingShiftJis),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
                if ui
                    .selectable_value(
                        &mut settings.double_click.params.encoding,
                        EncodingSetting::Cp437,
                        t(language, Key::EncodingCp437),
                    )
                    .changed()
                {
                    action = SettingsAction::Changed;
                }
            });
            if ui
                .checkbox(
                    &mut settings.double_click.params.open_folder_after,
                    t(language, Key::OpenFolderAfterExtract),
                )
                .changed()
            {
                action = SettingsAction::Changed;
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new(t(language, Key::About)).strong());
            ui.label(format!("{} 0.1.0", t(language, Key::Version)));
        });
    });

    action
}

fn theme_label(language: LanguageSetting, value: ThemeSetting) -> &'static str {
    match value {
        ThemeSetting::System => t(language, Key::ThemeSystem),
        ThemeSetting::Light => t(language, Key::ThemeLight),
        ThemeSetting::Dark => t(language, Key::ThemeDark),
    }
}

fn encoding_label(language: LanguageSetting, value: EncodingSetting) -> &'static str {
    match value {
        EncodingSetting::Auto => t(language, Key::EncodingAuto),
        EncodingSetting::Utf8 => t(language, Key::EncodingUtf8),
        EncodingSetting::Gbk => t(language, Key::EncodingGbk),
        EncodingSetting::Big5 => t(language, Key::EncodingBig5),
        EncodingSetting::ShiftJis => t(language, Key::EncodingShiftJis),
        EncodingSetting::Cp437 => t(language, Key::EncodingCp437),
    }
}

fn action_label(language: LanguageSetting, value: DoubleClickAction) -> &'static str {
    match value {
        DoubleClickAction::Open => t(language, Key::DoubleClickOpen),
        DoubleClickAction::ExtractHere => t(language, Key::DoubleClickExtractHere),
        DoubleClickAction::ExtractToFolder => t(language, Key::DoubleClickExtractToFolder),
        DoubleClickAction::Ask => t(language, Key::DoubleClickAsk),
        DoubleClickAction::None => t(language, Key::DoubleClickNone),
    }
}
