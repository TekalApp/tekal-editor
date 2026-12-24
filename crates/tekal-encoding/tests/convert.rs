//! 编解码转换测试。

use tekal_core::error::TekalError;
use tekal_encoding::{decode, encode, is_valid_utf8, Encoding};

/// 编码 → 解码 往返必须完全一致。
fn assert_round_trip(text: &str, encoding: Encoding) {
    let bytes = encode(text, encoding).expect("编码失败");
    let decoded = decode(&bytes, encoding).expect("解码失败");
    assert_eq!(decoded, text, "{:?} 往返失败", encoding);
}

#[test]
fn round_trip_utf8() {
    assert_round_trip("Hello, world!\n日本語のテキスト\n", Encoding::Utf8);
}

#[test]
fn round_trip_utf8_with_bom() {
    assert_round_trip("Hello, world!\n日本語\n", Encoding::Utf8Bom);
    let bytes = encode("A", Encoding::Utf8Bom).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
}

#[test]
fn round_trip_utf16() {
    assert_round_trip("Hello, world!\n日本語\n", Encoding::Utf16Le);
    assert_round_trip("Hello, world!\n日本語\n", Encoding::Utf16Be);
    assert_round_trip("Hello, world!\n日本語\n", Encoding::Utf16LeBom);
    assert_round_trip("Hello, world!\n日本語\n", Encoding::Utf16BeBom);
}

#[test]
fn utf16_uses_correct_byte_order() {
    assert_eq!(encode("A", Encoding::Utf16Le).unwrap(), vec![0x41, 0x00]);
    assert_eq!(encode("A", Encoding::Utf16Be).unwrap(), vec![0x00, 0x41]);
    assert_eq!(
        encode("A", Encoding::Utf16LeBom).unwrap(),
        vec![0xFF, 0xFE, 0x41, 0x00]
    );
    assert_eq!(
        encode("A", Encoding::Utf16BeBom).unwrap(),
        vec![0xFE, 0xFF, 0x00, 0x41]
    );
}

#[test]
fn round_trip_utf7() {
    assert_round_trip("Hi Mom -☺-\n日本語のテキスト\n", Encoding::Utf7);
}

#[test]
fn round_trip_shift_jis() {
    assert_round_trip("Hello, world!\n", Encoding::ShiftJis);
    assert_round_trip("日本語のテキストです。\n", Encoding::ShiftJis);
}

#[test]
fn round_trip_euc_jp() {
    assert_round_trip("Hello, world!\n", Encoding::EucJp);
    assert_round_trip("日本語のテキストです。\n", Encoding::EucJp);
}

#[test]
fn round_trip_gbk() {
    assert_round_trip("简体中文编码测试。\n", Encoding::Gbk);
}

#[test]
fn round_trip_big5() {
    assert_round_trip("繁體中文編碼測試。\n", Encoding::Big5);
}

#[test]
fn round_trip_latin1() {
    assert_round_trip("Hello, café\n", Encoding::Latin1);
}

#[test]
fn round_trip_system_default_behaves_like_utf8() {
    assert_round_trip("Hello, world!\n日本語\n", Encoding::SystemDefault);
    let bytes = b"hello".to_vec();
    assert_eq!(
        decode(&bytes, Encoding::SystemDefault).unwrap(),
        decode(&bytes, Encoding::Utf8).unwrap()
    );
}

#[test]
fn decode_strips_bom_even_without_bom_variant() {
    let bytes = vec![0xEF, 0xBB, 0xBF, b'h', b'i'];
    assert_eq!(decode(&bytes, Encoding::Utf8).unwrap(), "hi");
    let bytes = vec![0xFF, 0xFE, 0x41, 0x00];
    assert_eq!(decode(&bytes, Encoding::Utf16Le).unwrap(), "A");
}

#[test]
fn decode_invalid_utf8_is_an_error() {
    let error = decode(&[0xFF, 0xFE, 0x41], Encoding::Utf8).unwrap_err();
    assert_eq!(error, TekalError::InvalidUtf8);
}

#[test]
fn encode_replaces_unmappable_characters_with_question_mark() {
    let bytes = encode("😀", Encoding::Gbk).unwrap();
    assert_eq!(bytes, vec![b'?']);
    let bytes = encode("😀", Encoding::Latin1).unwrap();
    assert_eq!(bytes, vec![b'?']);
    // 可表示的字符仍然保持原样
    assert_eq!(encode("中", Encoding::Gbk).unwrap().len(), 2);
}

#[test]
fn is_valid_utf8_works() {
    assert!(is_valid_utf8("日本語".as_bytes()));
    assert!(is_valid_utf8(b""));
    assert!(!is_valid_utf8(&[0xFF, 0xFE]));
    assert!(!is_valid_utf8(&[0x93, 0xFA, 0x96, 0x7B]));
}
