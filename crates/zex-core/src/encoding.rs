//! 文件名编码探测与解码。
//!
//! ZIP 文件名以原始字节存储：现代归档通常写入 UTF-8（并设置 EFS 标志），旧式
//! 归档则可能使用本地代码页（GBK、Big5、Shift_JIS、CP437）。[`guess_encoding`]
//! 用确定性打分在候选编码间选择，[`decode_name`] 把原始字节还原为字符串。

use encoding_rs::Encoding as RsEncoding;

/// 文件名可能使用的编码。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8。
    Utf8,
    /// 简体中文 GBK（GB2312 的超集）。
    Gbk,
    /// 繁体中文 Big5。
    Big5,
    /// 日文 Shift_JIS。
    ShiftJis,
    /// 旧式 DOS 代码页 437。
    Cp437,
}

/// 候选编码，按同分时的决胜优先级排列。
const CANDIDATES: [Encoding; 4] = [
    Encoding::Gbk,
    Encoding::Cp437,
    Encoding::Big5,
    Encoding::ShiftJis,
];

/// CP437 中字节 `0x80..=0xFF` 对应的 Unicode 字符。
///
/// `encoding_rs` 遵循 WHATWG Encoding Standard，不包含 CP437，因此在这里内置
/// 映射表；`0x00..=0x7F` 按 ASCII 处理。
const CP437_HIGH: [char; 128] = [
    // 0x80
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å',
    // 0x90
    'É', 'æ', 'Æ', 'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ',
    // 0xA0
    'á', 'í', 'ó', 'ú', 'ñ', 'Ñ', 'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»',
    // 0xB0
    '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕', '╣', '║', '╗', '╝', '╜', '╛', '┐',
    // 0xC0
    '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦', '╠', '═', '╬', '╧',
    // 0xD0
    '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐', '▀',
    // 0xE0
    'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩',
    // 0xF0
    '≡', '±', '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{00A0}',
];

/// 用 CP437 解码原始字节。
fn decode_cp437(raw: &[u8]) -> String {
    raw.iter()
        .map(|&byte| {
            if byte < 0x80 {
                char::from(byte)
            } else {
                CP437_HIGH[usize::from(byte - 0x80)]
            }
        })
        .collect()
}

/// 用 `encoding_rs` 解码原始字节：优先严格解码，遇到非法序列时退回有损解码。
fn decode_with_rs(raw: &[u8], rs_encoding: &'static RsEncoding) -> String {
    match rs_encoding.decode_without_bom_handling_and_without_replacement(raw) {
        Some(decoded) => decoded.into_owned(),
        None => rs_encoding.decode(raw).0.into_owned(),
    }
}

/// 把原始文件名字节解码为字符串。
///
/// [`Encoding::Utf8`] 非法时使用有损解码并插入 `U+FFFD`；其余编码遇到非法序列
/// 时同样退回有损解码，因此本函数不会 panic。
pub fn decode_name(raw: &[u8], enc: Encoding) -> String {
    match enc {
        Encoding::Utf8 => match std::str::from_utf8(raw) {
            Ok(text) => text.to_owned(),
            Err(_) => String::from_utf8_lossy(raw).into_owned(),
        },
        Encoding::Gbk => decode_with_rs(raw, encoding_rs::GBK),
        Encoding::Big5 => decode_with_rs(raw, encoding_rs::BIG5),
        Encoding::ShiftJis => decode_with_rs(raw, encoding_rs::SHIFT_JIS),
        Encoding::Cp437 => decode_cp437(raw),
    }
}

/// 对单个名字按指定编码解码并累计得分与字符数。
///
/// CJK 统一表意文字、日文假名、韩文音节各 `+1.0`；`U+FFFD` 每个 `-5.0`；
/// 除制表符外的控制字符每个 `-2.0`；其余字符不计分。
fn score_name(raw: &[u8], enc: Encoding) -> (f32, usize) {
    let text = decode_name(raw, enc);
    let mut points = 0.0f32;
    let mut chars = 0usize;

    for ch in text.chars() {
        chars += 1;
        let code = ch as u32;
        if (0x4E00..=0x9FFF).contains(&code)
            || (0x3040..=0x30FF).contains(&code)
            || (0xAC00..=0xD7AF).contains(&code)
        {
            points += 1.0;
        } else if ch == '\u{FFFD}' {
            points -= 5.0;
        } else if code < 0x20 && ch != '\t' {
            points -= 2.0;
        }
    }

    (points, chars)
}

/// 推测一批文件名的编码，并给出 `0.0..=1.0` 的置信度。
///
/// 规则是确定性的：`utf8_flag` 为真、或所有名字都是合法 UTF-8 时直接返回
/// [`Encoding::Utf8`]；否则在 `GBK`、`Big5`、`Shift_JIS`、`CP437` 中按字符
/// 类别打分，取最高分（同分按 `GBK > CP437 > Big5 > Shift_JIS`），最高分不高于
/// `0.0` 时回退到 [`Encoding::Cp437`]。
pub fn guess_encoding(names: &[Vec<u8>], utf8_flag: bool) -> (Encoding, f32) {
    if utf8_flag {
        return (Encoding::Utf8, 1.0);
    }

    if names.iter().all(|name| std::str::from_utf8(name).is_ok()) {
        return (Encoding::Utf8, 1.0);
    }

    let mut best: Option<(Encoding, f32)> = None;
    for candidate in CANDIDATES {
        let mut points = 0.0f32;
        let mut chars = 0usize;
        for name in names {
            let (name_points, name_chars) = score_name(name, candidate);
            points += name_points;
            chars += name_chars;
        }

        let score = if chars == 0 {
            0.0
        } else {
            (points / chars as f32).clamp(0.0, 1.0)
        };

        let should_replace = match best {
            None => true,
            Some((_, best_score)) => score > best_score,
        };
        if should_replace {
            best = Some((candidate, score));
        }
    }

    match best {
        Some((encoding, score)) if score > 0.0 => (encoding, score),
        _ => (Encoding::Cp437, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gbk(s: &str) -> Vec<u8> {
        encoding_rs::GBK.encode(s).0.into_owned()
    }

    #[test]
    fn utf8_flag_wins_even_with_cjk() {
        let names = vec!["中文.txt".as_bytes().to_vec()];
        assert_eq!(guess_encoding(&names, true).0, Encoding::Utf8);
    }

    #[test]
    fn pure_ascii_is_utf8() {
        let names = vec![b"readme.txt".to_vec()];
        assert_eq!(guess_encoding(&names, false).0, Encoding::Utf8);
    }

    #[test]
    fn gbk_names_without_flag_are_detected() {
        let names = vec![
            gbk("会议记录.docx"),
            gbk("报价单_终版.xlsx"),
            gbk("设计稿/首页.png"),
        ];
        assert_eq!(guess_encoding(&names, false).0, Encoding::Gbk);
    }

    #[test]
    fn decode_gbk_produces_chinese() {
        assert_eq!(
            decode_name(&gbk("合同扫描件.pdf"), Encoding::Gbk),
            "合同扫描件.pdf"
        );
    }

    #[test]
    fn cp437_fallback_decodes_top_bit_bytes() {
        assert_eq!(
            decode_name(&[0x82, 0x2E, 0x74, 0x78, 0x74], Encoding::Cp437),
            "é.txt"
        );
    }

    #[test]
    fn invalid_utf8_without_hint_falls_back_and_never_panics() {
        let names = vec![vec![0xFF, 0xFE, 0x00]];
        let (enc, _) = guess_encoding(&names, false);
        let _ = decode_name(&names[0], enc);
    }
}
