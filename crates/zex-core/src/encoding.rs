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

/// 文件名编码的覆盖提示：自动探测或强制指定。
///
/// 各读取器在 `open` 时解析一批原始文件名，[`EncodingHint::resolve`] 决定
/// 该批名称使用的编码：[`EncodingHint::Auto`] 保持现有探测逻辑，
/// [`EncodingHint::Fixed`] 直接采用调用方指定的编码（用户手动覆盖）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EncodingHint {
    /// 未覆盖：按 [`guess_encoding`] 探测。
    #[default]
    Auto,
    /// 强制使用指定编码解码文件名。
    Fixed(Encoding),
}

impl EncodingHint {
    /// 解析一批原始文件名应使用的编码，返回编码与 `0.0..=1.0` 置信度。
    ///
    /// [`EncodingHint::Auto`] 未覆盖时走 [`guess_encoding`]；
    /// [`EncodingHint::Fixed`] 覆盖时直接采用（置信度固定 `1.0`）。
    pub fn resolve(&self, names: &[Vec<u8>], utf8_flag: bool) -> (Encoding, f32) {
        match self {
            Self::Auto => guess_encoding(names, utf8_flag),
            Self::Fixed(encoding) => (*encoding, 1.0),
        }
    }

    /// 对「已经解码成 Unicode」的名称应用覆盖，返回重解读后的名称。
    ///
    /// 语义与影响范围见 [`redecode_name`]：只修复「单字节代码页逐码位
    /// 提升」的乱码，正常的 Latin-1 名会被重解读、受损。
    /// [`EncodingHint::Auto`] 原样返回（名称本身就是自动解码的结果）。
    pub fn redecode(&self, name: &str) -> String {
        match self {
            Self::Auto => name.to_owned(),
            Self::Fixed(encoding) => redecode_name(name, *encoding),
        }
    }
}

/// 对「已经解码成 Unicode」的名称按指定编码重解读，返回解码后的名称。
///
/// 7z 名称以 UTF-16 存储、单文件压缩流的条目名来自宿主文件系统，两者都
/// 没有可直接解码的原始字节。本函数**只修复一种乱码形态**：成型于单字节
/// 代码页的名称被逐字节提升为码位（如 GBK 字节按 Latin-1 显示），且码位
/// 全部 `<= U+00FF`——此时可以还原出原始字节，再按 `encoding` 重新解码。
/// [`Encoding::Utf8`] 原样返回（名称本身就是该编码的解码结果）；本函数
/// 无法校验结果对不对，用户只能换编码重试。
///
/// # 影响范围（务必知晓）
///
/// - **正常 Latin-1 名会被重解读、受损**：正确存储的 `caf\u{00E9}.docx`
///   在 [`Encoding::Gbk`] 覆盖下变成 `caf\u{FFFD}.docx`（`0xE9` 是孤立的
///   GBK 前导字节，有损解码出 `U+FFFD`）。只有纯 ASCII 名不受影响；
///   Latin-1 区间的重音字符会被静默破坏。
/// - **其他乱码形态会得到貌似合理但错误的名字**：「双重编码 UTF-8」的
///   乱码（`ä¼½è®®.docx`）同样落在 `<= U+00FF` 区间，按
///   [`Encoding::Gbk`] 解出会是**看起来像中文、实际错误**的字符；而
///   [`Encoding::Utf8`] 覆盖对这种形态恒等，重解读没有修复路径。
/// - 含超出 `U+00FF` 码位的名称无法还原字节，原样返回（这条才是真正
///   「不动」的分支，例如含 CJK 的名称）。
pub fn redecode_name(name: &str, encoding: Encoding) -> String {
    if encoding == Encoding::Utf8 {
        return name.to_owned();
    }
    let bytes: Option<Vec<u8>> = name
        .chars()
        .map(|ch| u8::try_from(ch as u32).ok())
        .collect();
    match bytes {
        Some(bytes) => decode_name(&bytes, encoding),
        None => name.to_owned(),
    }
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

    #[test]
    fn auto_hint_resolves_like_guess_encoding() {
        let names = vec![gbk("会议记录.docx"), gbk("报价单_终版.xlsx")];
        let utf8_flag = true;
        assert_eq!(
            EncodingHint::Auto.resolve(&names, utf8_flag),
            guess_encoding(&names, utf8_flag)
        );
        assert_eq!(
            EncodingHint::Auto.resolve(&names, false),
            guess_encoding(&names, false)
        );
    }

    #[test]
    fn fixed_hint_overrides_the_guess_with_full_confidence() {
        // 名字全是 ASCII，探测会得到 UTF-8；覆盖必须赢。
        let names = vec![b"readme.txt".to_vec()];
        assert_eq!(
            EncodingHint::Fixed(Encoding::Gbk).resolve(&names, true),
            (Encoding::Gbk, 1.0)
        );
    }

    #[test]
    fn encoding_hint_defaults_to_auto() {
        assert_eq!(EncodingHint::default(), EncodingHint::Auto);
    }

    #[test]
    fn redecode_repairs_single_byte_range_mojibake() {
        // GBK 字节逐字节提升为码位（Latin-1 形态乱码），覆盖后还原。
        let mojibake: String = gbk("会议记录.docx")
            .iter()
            .map(|&byte| byte as char)
            .collect();
        assert_eq!(
            EncodingHint::Fixed(Encoding::Gbk).redecode(&mojibake),
            "会议记录.docx"
        );
    }

    #[test]
    fn redecode_keeps_names_beyond_the_single_byte_range() {
        // 含 CJK 码位的名称无法还原为字节流，原样返回。
        assert_eq!(
            EncodingHint::Fixed(Encoding::Gbk).redecode("会议记录.docx"),
            "会议记录.docx"
        );
    }

    #[test]
    fn redecode_is_identity_for_auto_and_utf8() {
        let mojibake: String = gbk("会议记录.docx")
            .iter()
            .map(|&byte| byte as char)
            .collect();
        assert_eq!(EncodingHint::Auto.redecode(&mojibake), mojibake);
        assert_eq!(
            EncodingHint::Fixed(Encoding::Utf8).redecode(&mojibake),
            mojibake
        );
    }

    /// 钉住文档声明的局限：正常的 Latin-1 名也会被重解读、受损。
    ///
    /// `caf\u{00E9}.docx` 是正确存储的名称，但 `é` 的字节 `0xE9` 在 GBK 里
    /// 是孤立的前导字节，有损解码成 `U+FFFD`；纯 ASCII 名不受影响。这是
    /// [`redecode_name`] 影响范围的一部分（见其文档），不是修复失败。
    #[test]
    fn redecode_reinterprets_plain_latin1_names_a_documented_limitation() {
        assert_eq!(
            EncodingHint::Fixed(Encoding::Gbk).redecode("caf\u{00E9}.docx"),
            "caf\u{FFFD}.docx"
        );
        assert_eq!(
            EncodingHint::Fixed(Encoding::Gbk).redecode("cafe.docx"),
            "cafe.docx"
        );
    }
}
