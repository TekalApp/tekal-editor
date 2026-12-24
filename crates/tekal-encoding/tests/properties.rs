//! 编码往返与 BOM 检测的属性测试。

use proptest::prelude::*;
use tekal_encoding::{decode, detect, encode, Encoding};

/// 生成任意 Unicode 字符串，覆盖补充平面字符。
fn unicode_text() -> impl Strategy<Value = String> {
    prop::collection::vec(any::<char>(), 0..128).prop_map(|chars| chars.into_iter().collect())
}

/// 无 BOM 变体会把前导 U+FEFF 视为 BOM；该字符与 BOM 在字节层无法区分。
fn unicode_text_without_leading_bom() -> impl Strategy<Value = String> {
    unicode_text().prop_filter("文本不能以 BOM 字符开头", |text| {
        !text.starts_with('\u{FEFF}')
    })
}

/// 从给定字符表生成字符串，用于验证可无损表示的传统编码。
fn alphabet_text(alphabet: &'static [char]) -> impl Strategy<Value = String> {
    prop::collection::vec(any::<u8>(), 0..128).prop_map(move |indices| {
        indices
            .into_iter()
            .map(|index| alphabet[usize::from(index) % alphabet.len()])
            .collect()
    })
}

const JAPANESE: &[char] = &[
    ' ', '\t', '\r', '\n', '!', 'A', 'z', '0', '日', '本', '語', 'の', 'テ', 'キ', 'ス', 'ト',
    'で', 'す', '。', 'あ', 'ア',
];
const SIMPLIFIED: &[char] = &[
    ' ', '\t', '\r', '\n', '!', 'A', 'z', '0', '简', '体', '中', '文', '编', '码', '测', '试', '。',
];
const TRADITIONAL: &[char] = &[
    ' ', '\t', '\r', '\n', '!', 'A', 'z', '0', '繁', '體', '中', '文', '編', '碼', '測', '試', '。',
];
const WESTERN: &[char] = &[
    ' ', '\t', '\r', '\n', '!', 'A', 'z', '0', 'c', 'a', 'f', 'é', 'ñ', 'ü', '£', '¿', '¡',
];

proptest! {
    #[test]
    fn utf8_round_trip_property(text in unicode_text_without_leading_bom()) {
        let bytes = encode(&text, Encoding::Utf8).expect("UTF-8 编码失败");
        prop_assert_eq!(&bytes, text.as_bytes());
        prop_assert_eq!(&decode(&bytes, Encoding::Utf8).expect("UTF-8 解码失败"), &text);
    }

    #[test]
    fn utf16_round_trip_property(text in unicode_text_without_leading_bom()) {
        for encoding in [
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Utf16LeBom,
            Encoding::Utf16BeBom,
        ] {
            let bytes = encode(&text, encoding).expect("UTF-16 编码失败");
            prop_assert_eq!(&decode(&bytes, encoding).expect("UTF-16 解码失败"), &text);
        }
    }

    #[test]
    fn legacy_round_trip_property(
        japanese in alphabet_text(JAPANESE),
        simplified in alphabet_text(SIMPLIFIED),
        traditional in alphabet_text(TRADITIONAL),
        western in alphabet_text(WESTERN),
    ) {
        let cases = [
            (Encoding::ShiftJis, japanese.clone()),
            (Encoding::EucJp, japanese),
            (Encoding::Gbk, simplified),
            (Encoding::Big5, traditional),
            (Encoding::Latin1, western),
        ];
        for (encoding, text) in cases {
            let bytes = encode(&text, encoding).expect("传统编码编码失败");
            prop_assert_eq!(
                &decode(&bytes, encoding).expect("传统编码解码失败"),
                &text,
                "{:?} 往返失败",
                encoding
            );
        }
    }

    #[test]
    fn bom_detection_property(text in unicode_text()) {
        let cases = [
            (Encoding::Utf8Bom, Encoding::Utf8, &b"\xEF\xBB\xBF"[..]),
            (Encoding::Utf16LeBom, Encoding::Utf16Le, &b"\xFF\xFE"[..]),
            (Encoding::Utf16BeBom, Encoding::Utf16Be, &b"\xFE\xFF"[..]),
        ];
        for (encoding, base, bom) in cases {
            let bytes = encode(&text, encoding).expect("带 BOM 编码失败");
            prop_assert!(bytes.starts_with(bom));
            let result = detect(&bytes);
            prop_assert_eq!(result.encoding, base);
            prop_assert!(result.had_bom);
            prop_assert_eq!(result.confidence, 1.0);
            prop_assert_eq!(&decode(&bytes, encoding).expect("带 BOM 解码失败"), &text);
        }
    }
}
