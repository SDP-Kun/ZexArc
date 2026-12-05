pub mod breadcrumbs;
pub mod compress_dialog;
pub mod context_menu;
pub mod dialogs;
pub mod file_table;
pub mod header;
pub mod icons;
pub mod progress;
pub mod settings;
pub mod status_bar;
pub mod tree;

/// 把字节数格式化成紧凑的展示文本。
pub fn format_bytes(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes else {
        return "—".to_owned();
    };
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        value /= 1024.0;
        unit = next;
        if value < 1024.0 {
            break;
        }
    }
    format!("{value:.1} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_with_units() {
        assert_eq!(format_bytes(Some(0)), "0 B");
        assert_eq!(format_bytes(Some(1023)), "1023 B");
        assert_eq!(format_bytes(Some(1024)), "1.0 KB");
        assert_eq!(format_bytes(Some(1024 * 1024)), "1.0 MB");
        assert_eq!(format_bytes(None), "—");
    }
}
