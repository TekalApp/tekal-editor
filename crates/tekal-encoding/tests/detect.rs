//! 编码检测测试。
//!
//! 测试向量里的多字节字节序列由 Python 的标准编码器独立生成，
//! 不依赖本 crate 的编码实现。

use tekal_encoding::{detect, detect_all, Encoding};

/// UTF-8 文本「日本語のテキスト」。
const UTF8_BYTES: &[u8] = &[
    0xE6, 0x97, 0xA5, 0xE6, 0x9C, 0xAC, 0xE8, 0xAA, 0x9E, 0xE3, 0x81, 0xAE, 0xE3, 0x83, 0x86, 0xE3,
    0x82, 0xAD, 0xE3, 0x82, 0xB9, 0xE3, 0x83, 0x88,
];

/// Shift_JIS 文本「日本語のテキストです。」
const SHIFT_JIS_BYTES: &[u8] = &[
    0x93, 0xFA, 0x96, 0x7B, 0x8C, 0xEA, 0x82, 0xCC, 0x83, 0x65, 0x83, 0x4C, 0x83, 0x58, 0x83, 0x67,
    0x82, 0xC5, 0x82, 0xB7, 0x81, 0x42,
];

/// EUC-JP 文本「日本語のテキストです。」
const EUC_JP_BYTES: &[u8] = &[
    0xC6, 0xFC, 0xCB, 0xDC, 0xB8, 0xEC, 0xA4, 0xCE, 0xA5, 0xC6, 0xA5, 0xAD, 0xA5, 0xB9, 0xA5, 0xC8,
    0xA4, 0xC7, 0xA4, 0xB9, 0xA1, 0xA3,
];

/// GBK 文本「简体中文编码测试。」
const GBK_BYTES: &[u8] = &[
    0xBC, 0xF2, 0xCC, 0xE5, 0xD6, 0xD0, 0xCE, 0xC4, 0xB1, 0xE0, 0xC2, 0xEB, 0xB2, 0xE2, 0xCA, 0xD4,
    0xA1, 0xA3,
];

/// Big5 文本「繁體中文編碼測試。」
const BIG5_BYTES: &[u8] = &[
    0xC1, 0x63, 0xC5, 0xE9, 0xA4, 0xA4, 0xA4, 0xE5, 0xBD, 0x73, 0xBD, 0x58, 0xB4, 0xFA, 0xB8, 0xD5,
    0xA1, 0x43,
];

/// UTF-16LE 文本「Hello, world!\n」
const UTF16_LE_BYTES: &[u8] = &[
    0x48, 0x00, 0x65, 0x00, 0x6C, 0x00, 0x6C, 0x00, 0x6F, 0x00, 0x2C, 0x00, 0x20, 0x00, 0x77, 0x00,
    0x6F, 0x00, 0x72, 0x00, 0x6C, 0x00, 0x64, 0x00, 0x21, 0x00, 0x0A, 0x00,
];

/// UTF-16BE 文本「Hello, world!\n」
const UTF16_BE_BYTES: &[u8] = &[
    0x00, 0x48, 0x00, 0x65, 0x00, 0x6C, 0x00, 0x6C, 0x00, 0x6F, 0x00, 0x2C, 0x00, 0x20, 0x00, 0x77,
    0x00, 0x6F, 0x00, 0x72, 0x00, 0x6C, 0x00, 0x64, 0x00, 0x21, 0x00, 0x0A,
];

/// 二进制垃圾数据。
const BINARY_GARBAGE: &[u8] = &[
    0x00, 0x01, 0x02, 0x03, 0xFF, 0xFE, 0xFD, 0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
];

#[test]
fn detects_plain_utf8() {
    let result = detect(UTF8_BYTES);
    assert_eq!(result.encoding, Encoding::Utf8);
    assert!(!result.had_bom);
    assert!(result.confidence > 0.9, "置信度过低: {}", result.confidence);
}

#[test]
fn detects_utf8_with_bom() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(UTF8_BYTES);
    let result = detect(&bytes);
    assert_eq!(result.encoding, Encoding::Utf8);
    assert!(result.had_bom);
    assert_eq!(result.confidence, 1.0);
}

#[test]
fn detects_utf16_little_endian_without_bom() {
    let result = detect(UTF16_LE_BYTES);
    assert_eq!(result.encoding, Encoding::Utf16Le);
    assert!(!result.had_bom);
}

#[test]
fn detects_utf16_little_endian_with_bom() {
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend_from_slice(UTF16_LE_BYTES);
    let result = detect(&bytes);
    assert_eq!(result.encoding, Encoding::Utf16Le);
    assert!(result.had_bom);
    assert_eq!(result.confidence, 1.0);
}

#[test]
fn detects_utf16_big_endian_without_bom() {
    let result = detect(UTF16_BE_BYTES);
    assert_eq!(result.encoding, Encoding::Utf16Be);
    assert!(!result.had_bom);
}

#[test]
fn detects_utf16_big_endian_with_bom() {
    let mut bytes = vec![0xFE, 0xFF];
    bytes.extend_from_slice(UTF16_BE_BYTES);
    let result = detect(&bytes);
    assert_eq!(result.encoding, Encoding::Utf16Be);
    assert!(result.had_bom);
    assert_eq!(result.confidence, 1.0);
}

#[test]
fn detects_shift_jis() {
    let result = detect(SHIFT_JIS_BYTES);
    assert_eq!(result.encoding, Encoding::ShiftJis);
    assert!(!result.had_bom);
}

#[test]
fn detects_euc_jp() {
    let result = detect(EUC_JP_BYTES);
    assert_eq!(result.encoding, Encoding::EucJp);
    assert!(!result.had_bom);
}

#[test]
fn detects_gbk() {
    let result = detect(GBK_BYTES);
    assert_eq!(result.encoding, Encoding::Gbk);
    assert!(!result.had_bom);
}

#[test]
fn detects_big5() {
    let result = detect(BIG5_BYTES);
    assert_eq!(result.encoding, Encoding::Big5);
    assert!(!result.had_bom);
}

#[test]
fn detects_pure_ascii_as_utf8() {
    let result = detect(b"Hello, world!\n");
    assert_eq!(result.encoding, Encoding::Utf8);
    assert!(!result.had_bom);
    assert!(result.confidence > 0.9);
}

#[test]
fn detects_valid_utf8_control_text_as_utf8() {
    let result = detect(b"a\0b\x01c");
    assert_eq!(result.encoding, Encoding::Utf8);
    assert!(!result.had_bom);
}

#[test]
fn detects_empty_input_as_utf8() {
    let result = detect(&[]);
    assert_eq!(result.encoding, Encoding::Utf8);
    assert_eq!(result.confidence, 0.5);
    assert!(!result.had_bom);
}

#[test]
fn detects_binary_garbage_as_latin1() {
    // 二进制数据没有可靠的编码结论，退回 Latin-1
    let result = detect(BINARY_GARBAGE);
    assert_eq!(result.encoding, Encoding::Latin1);
    assert!(result.confidence < 0.5, "置信度过高: {}", result.confidence);
}

#[test]
fn detect_all_is_sorted_and_starts_with_winner() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(UTF8_BYTES);
    let all = detect_all(&bytes);
    assert!(!all.is_empty());
    assert_eq!(all[0].encoding, Encoding::Utf8);
    assert!(all[0].had_bom);
    for pair in all.windows(2) {
        assert!(
            pair[0].confidence >= pair[1].confidence,
            "候选未按置信度降序: {} < {}",
            pair[0].confidence,
            pair[1].confidence
        );
    }
    // BOM 变体也会作为候选提供
    assert!(all.iter().any(|item| item.encoding == Encoding::Utf8Bom));
}

#[test]
fn detect_all_contains_legacy_candidates() {
    let all = detect_all(GBK_BYTES);
    assert_eq!(all[0].encoding, Encoding::Gbk);
    assert!(all.iter().any(|item| item.encoding == Encoding::Big5));
    assert!(all.iter().any(|item| item.encoding == Encoding::Latin1));
}

#[test]
fn detect_all_for_empty_input() {
    let all = detect_all(&[]);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].encoding, Encoding::Utf8);
    assert_eq!(all[0].confidence, 0.5);
}
