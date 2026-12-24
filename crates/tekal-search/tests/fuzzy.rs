//! 模糊匹配的行为测试。

use tekal_core::Span;
use tekal_search::{fuzzy_find, MatchMode, MatchOptions, Searcher};

#[test]
fn finds_close_token() {
    let spans = fuzzy_find(b"hello world", "helo", 2);
    assert_eq!(spans, vec![Span::new(0, 5)]);
}

#[test]
fn unrelated_token_is_not_matched() {
    assert!(fuzzy_find(b"hello world", "zzz", 2).is_empty());
    assert!(fuzzy_find(b"hello world", "el", 0).is_empty());
}

#[test]
fn empty_pattern_matches_nothing() {
    assert!(fuzzy_find(b"hello world", "", 2).is_empty());
}

#[test]
fn distance_limit_is_respected() {
    // "helo" 与 "hello" 的距离是 1；距离上限为 0 时不应命中。
    assert!(fuzzy_find(b"hello", "helo", 0).is_empty());
    assert_eq!(fuzzy_find(b"hello", "helo", 1), vec![Span::new(0, 5)]);
}

#[test]
fn searcher_fuzzy_mode_matches() {
    let options = MatchOptions {
        fuzzy_max_distance: 1,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("helo", MatchMode::Fuzzy, options).expect("应当构造成功");
    let spans = searcher.find_all(b"hello world", 0..11).expect("不应报错");
    assert_eq!(spans, vec![Span::new(0, 5)]);
}

#[test]
fn searcher_fuzzy_mode_honours_max_distance() {
    let options = MatchOptions {
        fuzzy_max_distance: 1,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("helo", MatchMode::Fuzzy, options).expect("应当构造成功");
    let spans = searcher.find_all(b"hello world", 0..11).expect("不应报错");
    assert_eq!(spans, vec![Span::new(0, 5)]);
}

#[test]
fn fuzzy_spans_cover_complete_unicode_tokens() {
    assert_eq!(
        fuzzy_find("中 hello 文".as_bytes(), "中", 0),
        vec![Span::new(0, 3)]
    );
    assert_eq!(
        fuzzy_find("中 hello 文".as_bytes(), "文", 0),
        vec![Span::new(10, 13)]
    );
}

#[test]
fn single_match_lookup_is_ordered() {
    let options = MatchOptions {
        case_sensitive: true,
        fuzzy_max_distance: 1,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("helo", MatchMode::Fuzzy, options).expect("应当构造成功");
    let haystack = b"hello world hello";
    assert_eq!(
        searcher.find_next(haystack, 0).expect("不应报错"),
        Some(Span::new(0, 5))
    );
    assert_eq!(
        searcher.find_next(haystack, 6).expect("不应报错"),
        Some(Span::new(12, 17))
    );
    assert_eq!(
        searcher.find_prev(haystack, 17).expect("不应报错"),
        Some(Span::new(12, 17))
    );
    assert_eq!(
        searcher.find_prev(haystack, 12).expect("不应报错"),
        Some(Span::new(0, 5))
    );
}

#[test]
fn fuzzy_range_lookup_does_not_match_partial_tokens() {
    let options = MatchOptions {
        case_sensitive: true,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("hello", MatchMode::Fuzzy, options).expect("应当构造成功");
    let haystack = b"hello";
    assert!(searcher
        .find_all(haystack, 1..4)
        .expect("不应报错")
        .is_empty());
    assert_eq!(searcher.find_next(haystack, 2).expect("不应报错"), None);
    assert_eq!(searcher.find_prev(haystack, 4).expect("不应报错"), None);
    assert_eq!(
        searcher.find_next(haystack, 0).expect("不应报错"),
        Some(Span::new(0, 5))
    );
    assert_eq!(
        searcher.find_prev(haystack, 5).expect("不应报错"),
        Some(Span::new(0, 5))
    );
}

#[test]
fn find_prev_fuzzy_handles_unicode_and_cutoffs() {
    let options = MatchOptions {
        case_sensitive: true,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("中", MatchMode::Fuzzy, options).expect("应当构造成功");
    let haystack = "中 文 中".as_bytes();
    assert_eq!(
        searcher.find_prev(haystack, 11).expect("不应报错"),
        Some(Span::new(8, 11))
    );
    assert_eq!(
        searcher.find_prev(haystack, 8).expect("不应报错"),
        Some(Span::new(0, 3))
    );

    let options = MatchOptions {
        case_sensitive: true,
        fuzzy_max_distance: 1,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("helo", MatchMode::Fuzzy, options).expect("应当构造成功");
    assert_eq!(
        searcher
            .find_prev(b"hello world hello", 16)
            .expect("不应报错"),
        Some(Span::new(0, 5))
    );
}

#[test]
fn find_prev_matches_find_all_for_unicode_fuzzy_tokens() {
    let options = MatchOptions {
        case_sensitive: true,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("中", MatchMode::Fuzzy, options).expect("应当构造成功");
    let haystack = "中 文 中".as_bytes();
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
