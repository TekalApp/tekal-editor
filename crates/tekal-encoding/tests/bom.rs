//! BOM 处理测试。

use tekal_encoding::{strip_bom, with_bom, Encoding};

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];

#[test]
fn strips_utf8_bom() {
    let bytes = [UTF8_BOM.as_slice(), b"hello".as_slice()].concat();
    assert_eq!(strip_bom(&bytes, Encoding::Utf8), b"hello");
    assert_eq!(strip_bom(&bytes, Encoding::Utf8Bom), b"hello");
}

#[test]
fn strips_utf16_boms() {
    let le = [UTF16_LE_BOM.as_slice(), &[0x41, 0x00][..]].concat();
    assert_eq!(strip_bom(&le, Encoding::Utf16Le), vec![0x41, 0x00]);
    assert_eq!(strip_bom(&le, Encoding::Utf16LeBom), vec![0x41, 0x00]);

    let be = [UTF16_BE_BOM.as_slice(), &[0x00, 0x41][..]].concat();
    assert_eq!(strip_bom(&be, Encoding::Utf16Be), vec![0x00, 0x41]);
    assert_eq!(strip_bom(&be, Encoding::Utf16BeBom), vec![0x00, 0x41]);
}

#[test]
fn strip_bom_keeps_bytes_without_bom() {
    assert_eq!(strip_bom(b"hello", Encoding::Utf8), b"hello");
    assert_eq!(strip_bom(b"hello", Encoding::Utf16Le), b"hello");
    // BOM 与编码不匹配时不去除
    assert_eq!(strip_bom(&UTF8_BOM, Encoding::Utf16Le), UTF8_BOM.to_vec());
}

#[test]
fn strip_bom_is_idempotent() {
    let bytes = [UTF8_BOM.as_slice(), b"hello".as_slice()].concat();
    let once = strip_bom(&bytes, Encoding::Utf8);
    let twice = strip_bom(&once, Encoding::Utf8);
    assert_eq!(once, twice);
}

#[test]
fn with_bom_adds_family_bom() {
    assert_eq!(
        with_bom(b"hello".to_vec(), Encoding::Utf8, true),
        [UTF8_BOM.as_slice(), b"hello".as_slice()].concat()
    );
    assert_eq!(
        with_bom(b"hello".to_vec(), Encoding::Utf8Bom, true),
        [UTF8_BOM.as_slice(), b"hello".as_slice()].concat()
    );
    assert_eq!(
        with_bom(vec![0x41, 0x00], Encoding::Utf16Le, true),
        [UTF16_LE_BOM.as_slice(), &[0x41, 0x00][..]].concat()
    );
    assert_eq!(
        with_bom(vec![0x00, 0x41], Encoding::Utf16Be, true),
        [UTF16_BE_BOM.as_slice(), &[0x00, 0x41][..]].concat()
    );
}

#[test]
fn with_bom_false_never_adds_bom() {
    for encoding in Encoding::all() {
        let result = with_bom(b"hello".to_vec(), *encoding, false);
        assert_eq!(result, b"hello".to_vec(), "{:?} 不应添加 BOM", encoding);
        assert!(!result.starts_with(&UTF8_BOM));
        assert!(!result.starts_with(&UTF16_LE_BOM));
        assert!(!result.starts_with(&UTF16_BE_BOM));
    }
}

#[test]
fn encodings_without_bom_are_unchanged() {
    for encoding in [
        Encoding::Utf7,
        Encoding::ShiftJis,
        Encoding::EucJp,
        Encoding::Gbk,
        Encoding::Big5,
        Encoding::Latin1,
        Encoding::SystemDefault,
    ] {
        assert_eq!(
            with_bom(b"hello".to_vec(), encoding, true),
            b"hello".to_vec(),
            "{:?} 不应有 BOM",
            encoding
        );
        assert_eq!(strip_bom(b"hello", encoding), b"hello".to_vec());
    }
}
