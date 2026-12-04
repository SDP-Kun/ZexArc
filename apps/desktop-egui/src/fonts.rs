//! 中文字体加载。
//!
//! egui 默认字体只有拉丁/西里尔字母，中文会显示成方块。启动时从系统字体
//! 目录挑一个 CJK 字体注册到 `Proportional` 与 `Monospace` 的首位。

use std::path::PathBuf;
use std::sync::Arc;

/// 按优先级排列的系统中文字体。
pub const CJK_FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyh.ttf",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\Deng.ttf",
];

/// 返回第一个存在的候选字体。
pub fn pick_font_path(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|path| path.is_file()).cloned()
}

/// 尝试安装中文字体；返回是否成功。
pub fn install_cjk_fonts(ctx: &egui::Context) -> bool {
    let candidates: Vec<PathBuf> = CJK_FONT_CANDIDATES.iter().map(PathBuf::from).collect();
    let Some(path) = pick_font_path(&candidates) else {
        return false;
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return false;
    };

    let mut fonts = egui::FontDefinitions::default();
    let data = Arc::new(egui::FontData::from_owned(bytes));
    fonts.font_data.insert("cjk".to_owned(), data);
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&family) {
            list.insert(0, "cjk".to_owned());
        }
    }
    ctx.set_fonts(fonts);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_existing_font() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("msyh.ttc");
        std::fs::write(&existing, b"stub").unwrap();

        let picked = pick_font_path(&[dir.path().join("missing.ttf"), existing.clone()]);

        assert_eq!(picked, Some(existing));
    }

    #[test]
    fn returns_none_when_no_candidate_exists() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(pick_font_path(&[dir.path().join("missing.ttf")]), None);
    }
}
