//! 转义序列搜索与解析的行为测试。

use tekal_core::error::TekalError;
use tekal_core::Span;
use tekal_search::{parse_escapes, MatchMode, MatchOptions, Searcher};

#[test]
fn parses_common_escapes() {
    assert_eq!(parse_escapes("\\n").expect("应解析成功"), b"\n");
    assert_eq!(parse_escapes("\\r").expect("应解析成功"), b"\r");
    assert_eq!(parse_escapes("\\t").expect("应解析成功"), b"\t");
    assert_eq!(parse_escapes("\\\\").expect("应解析成功"), b"\\");
    assert_eq!(parse_escapes("\\0").expect("应解析成功"), vec![0u8]);
}

#[test]
fn parses_hex_and_unicode_escapes() {
    assert_eq!(parse_escapes("\\x41").expect("应解析成功"), b"A");
    assert_eq!(
        parse_escapes("\\u4e2d").expect("应解析成功"),
        "中".as_bytes()
    );
    assert_eq!(
        parse_escapes("\\u{4e2d}").expect("应解析成功"),
        "中".as_bytes()
    );
}

#[test]
fn invalid_escape_is_rejected() {
    assert_eq!(
        parse_escapes("\\q").expect_err("未知转义应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        parse_escapes("abc\\").expect_err("末尾反斜杠应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        parse_escapes("\\xZZ").expect_err("非法十六进制应当报错"),
        TekalError::InvalidRange
    );
}

#[test]
fn escape_sequence_mode_matches_decoded_bytes() {
    let searcher = Searcher::new("\\n", MatchMode::EscapeSequence, MatchOptions::default())
        .expect("应当构造成功");
    let spans = searcher.find_all(b"a\nb\nc", 0..5).expect("不应报错");
    assert_eq!(spans, vec![Span::new(1, 2), Span::new(3, 4)]);
}

#[test]
fn escape_sequence_mode_matches_unicode_text() {
    let searcher = Searcher::new(
        "\\u4e2d",
        MatchMode::EscapeSequence,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = "中".as_bytes();
    let spans = searcher
        .find_all(haystack, 0..haystack.len() as u64)
        .expect("不应报错");
    assert_eq!(spans, vec![Span::new(0, 3)]);
}

#[test]
fn find_prev_matches_find_all_for_overlapping_escaped_literals() {
    let searcher = Searcher::new(
        "a\\x62a",
        MatchMode::EscapeSequence,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = b"ababa";
    for before in 0..=haystack.len() as u64 {
        let all = searcher
            .find_all(haystack, 0..before)
            .expect("查找不应失败");
        assert_eq!(
            searcher.find_prev(haystack, before).expect("查找不应失败"),
            all.last().copied(),
            "before={before}"
        );
    }
}

#[test]
fn find_prev_matches_find_all_for_unicode_escape_boundaries() {
    let searcher = Searcher::new(
        "\\u4e2d",
        MatchMode::EscapeSequence,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = "中 中".as_bytes();
    for before in 0..=haystack.len() as u64 {
        let all = searcher
            .find_all(haystack, 0..before)
            .expect("查找不应失败");
        assert_eq!(
            searcher.find_prev(haystack, before).expect("查找不应失败"),
            all.last().copied(),
            "before={before}"
        );
    }
}
