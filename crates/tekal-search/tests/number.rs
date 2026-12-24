//! 数字范围搜索与解析的行为测试。

use tekal_core::error::TekalError;
use tekal_core::Span;
use tekal_search::{parse_number_range, MatchMode, MatchOptions, Searcher};

#[test]
fn parses_range_forms() {
    assert_eq!(parse_number_range("1-100").expect("应解析成功"), (1, 100));
    assert_eq!(parse_number_range("1..100").expect("应解析成功"), (1, 100));
    assert_eq!(parse_number_range("5").expect("应解析成功"), (5, 5));
    assert_eq!(parse_number_range("-10--1").expect("应解析成功"), (-10, -1));
    assert_eq!(parse_number_range("0..0").expect("应解析成功"), (0, 0));
    assert_eq!(
        parse_number_range("-9223372036854775808").expect("应解析成功"),
        (i64::MIN, i64::MIN)
    );
}

#[test]
fn parses_ipv4_range() {
    let (min, max) = parse_number_range("192.168.0.1-192.168.0.255").expect("应解析成功");
    assert_eq!(min, 3232235521);
    assert_eq!(max, 3232235775);
    assert!(min < max);
}

#[test]
fn rejects_malformed_ranges() {
    assert_eq!(
        parse_number_range("abc").expect_err("应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        parse_number_range("").expect_err("应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        parse_number_range("100-1").expect_err("下界大于上界应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        parse_number_range("1-2-3").expect_err("应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        parse_number_range("+1.2.3.4-5.6.7.8").expect_err("带符号的 IPv4 应当报错"),
        TekalError::InvalidRange
    );
}

#[test]
fn matches_only_numbers_inside_range() {
    let searcher = Searcher::new("1-100", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let spans = searcher
        .find_all(b"10 50 200 7", 0..11)
        .expect("查找不应失败");
    assert_eq!(
        spans,
        vec![Span::new(0, 2), Span::new(3, 5), Span::new(10, 11)]
    );
}

#[test]
fn span_covers_exactly_the_digits() {
    let searcher = Searcher::new("1-100", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let spans = searcher.find_all(b"abc42def", 0..8).expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(3, 5)]);
}

#[test]
fn long_digit_run_is_not_partially_matched() {
    let searcher = Searcher::new("1-100", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    // 12345 整体超出范围，不能被拆成 "2345" 之类命中。
    let spans = searcher.find_all(b"12345", 0..5).expect("查找不应失败");
    assert!(spans.is_empty());

    let searcher = Searcher::new("12345", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let spans = searcher.find_all(b"12345", 0..5).expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(0, 5)]);
}

#[test]
fn negative_numbers_are_supported() {
    let searcher = Searcher::new("-100--1", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let spans = searcher
        .find_all(b"a -50 b 50", 0..10)
        .expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(2, 5)]);
}

#[test]
fn number_range_can_be_selected_by_option() {
    let options = MatchOptions {
        number_range: true,
        number_min: Some(1),
        number_max: Some(100),
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("42", MatchMode::Literal, options).expect("应当构造成功");
    let spans = searcher.find_all(b"x 42 y", 0..6).expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(2, 4)]);
}

#[test]
fn ipv4_ranges_match_complete_literals() {
    let searcher = Searcher::new(
        "192.168.0.1-192.168.0.255",
        MatchMode::NumberRange,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = b"192.168.0.1 192.168.0.255 192.168.1.0 192.168.0.256 1.2.3.4.5";
    let spans = searcher
        .find_all(haystack, 0..haystack.len() as u64)
        .expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(0, 11), Span::new(12, 25)]);
}

#[test]
fn ipv4_ranges_do_not_match_invalid_or_partial_literals() {
    let searcher = Searcher::new(
        "0.0.0.0-255.255.255.255",
        MatchMode::NumberRange,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = b"192.168.0.256 1.2.3.4.5 999.168.0.1 x192.168.0.1 192.168.0.1x";
    let spans = searcher
        .find_all(haystack, 0..haystack.len() as u64)
        .expect("查找不应失败");
    assert!(spans.is_empty(), "不应命中非法地址的片段: {spans:?}");
}

#[test]
fn explicit_zero_range_is_not_treated_as_unset() {
    let options = MatchOptions {
        number_range: true,
        number_min: Some(0),
        number_max: Some(0),
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("ignored", MatchMode::Literal, options).expect("应当构造成功");
    assert_eq!(
        searcher.find_all(b"0 1 -1", 0..6).expect("查找不应失败"),
        vec![Span::new(0, 1)]
    );

    let searcher = Searcher::new("0..0", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    assert_eq!(
        searcher.find_all(b"0 1 -1", 0..6).expect("查找不应失败"),
        vec![Span::new(0, 1)]
    );
}

#[test]
fn i64_min_range_matches_minimum_value() {
    let searcher = Searcher::new(
        "-9223372036854775808",
        MatchMode::NumberRange,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = b"-9223372036854775808 -9223372036854775807 9223372036854775807";
    assert_eq!(
        searcher
            .find_all(haystack, 0..haystack.len() as u64)
            .expect("查找不应失败"),
        vec![Span::new(0, 20)]
    );
}

#[test]
fn invalid_explicit_ranges_are_rejected() {
    let options = MatchOptions {
        number_range: true,
        number_min: Some(100),
        number_max: Some(1),
        ..MatchOptions::default()
    };
    assert_eq!(
        Searcher::new("1-100", MatchMode::Literal, options).expect_err("非法显式范围应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        Searcher::new("1-100", MatchMode::NumberRange, options).expect_err("非法显式范围应当报错"),
        TekalError::InvalidRange
    );

    let incomplete = MatchOptions {
        number_min: Some(0),
        number_max: None,
        ..options
    };
    assert_eq!(
        Searcher::new("1-100", MatchMode::NumberRange, incomplete).expect_err("缺失上界应当报错"),
        TekalError::InvalidRange
    );
}

#[test]
fn single_number_match_lookup_is_ordered() {
    let searcher = Searcher::new("1-100", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let haystack = b"0 10 50 200 7";
    assert_eq!(
        searcher.find_next(haystack, 0).expect("不应报错"),
        Some(Span::new(2, 4))
    );
    assert_eq!(
        searcher.find_prev(haystack, 13).expect("不应报错"),
        Some(Span::new(12, 13))
    );
    assert_eq!(
        searcher.find_prev(haystack, 8).expect("不应报错"),
        Some(Span::new(5, 7))
    );
}

#[test]
fn find_prev_ipv4_skips_address_crossing_cutoff() {
    let searcher = Searcher::new(
        "192.168.0.1-192.168.0.255",
        MatchMode::NumberRange,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = b"192.168.0.1 192.168.0.255 192.168.1.0";
    assert_eq!(
        searcher
            .find_prev(haystack, haystack.len() as u64)
            .expect("不应报错"),
        Some(Span::new(12, 25))
    );
    assert_eq!(
        searcher.find_prev(haystack, 20).expect("不应报错"),
        Some(Span::new(0, 11))
    );
}

#[test]
fn find_prev_preserves_signs_and_longest_digit_runs() {
    let searcher = Searcher::new("-100--1", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let haystack = b"10 -20 -30 40";
    assert_eq!(
        searcher.find_prev(haystack, 13).expect("不应报错"),
        Some(Span::new(7, 10))
    );
    assert_eq!(
        searcher.find_prev(haystack, 7).expect("不应报错"),
        Some(Span::new(3, 6))
    );

    let searcher = Searcher::new("1-100", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let haystack = b"12345 42";
    assert_eq!(
        searcher.find_prev(haystack, 8).expect("不应报错"),
        Some(Span::new(6, 8))
    );
    assert_eq!(searcher.find_prev(haystack, 6).expect("不应报错"), None);
}

#[test]
fn find_prev_matches_find_all_for_numbers_and_ipv4() {
    let number = Searcher::new("1-100", MatchMode::NumberRange, MatchOptions::default())
        .expect("应当构造成功");
    let haystack = b"12345 -20 42 7";
    for before in 0..=haystack.len() as u64 {
        let all = number.find_all(haystack, 0..before).expect("查找不应失败");
        assert_eq!(
            number.find_prev(haystack, before).expect("查找不应失败"),
            all.last().copied(),
            "number before={before}"
        );
    }

    let ipv4 = Searcher::new(
        "192.168.0.1-192.168.0.255",
        MatchMode::NumberRange,
        MatchOptions::default(),
    )
    .expect("应当构造成功");
    let haystack = b"192.168.0.1 192.168.0.255 192.168.1.0";
    for before in 0..=haystack.len() as u64 {
        let all = ipv4.find_all(haystack, 0..before).expect("查找不应失败");
        assert_eq!(
            ipv4.find_prev(haystack, before).expect("查找不应失败"),
            all.last().copied(),
            "ipv4 before={before}"
        );
    }
}
