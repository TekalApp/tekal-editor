//! 字面量搜索的行为测试。

use tekal_core::error::TekalError;
use tekal_core::Span;
use tekal_search::{MatchMode, MatchOptions, Searcher};

fn searcher(pattern: &str, opts: MatchOptions) -> Searcher {
    Searcher::new(pattern, MatchMode::Literal, opts).expect("字面量模式不应构造失败")
}

#[test]
fn default_options_match_derived_default_contract() {
    let options = MatchOptions::default();
    assert!(!options.case_sensitive);
    assert!(!options.whole_word);
    assert!(!options.whole_string);
    assert!(!options.reverse);
    assert!(!options.regex);
    assert!(!options.escape_sequences);
    assert!(!options.number_range);
    assert!(!options.fuzzy);
    assert_eq!(options.fuzzy_max_distance, 0);
    assert_eq!(options.number_min, None);
    assert_eq!(options.number_max, None);
}

#[test]
fn literal_finds_every_occurrence() {
    let searcher = searcher("cat", MatchOptions::default());
    let spans = searcher
        .find_all(b"the cat sat on the cat", 0..22)
        .expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(4, 7), Span::new(19, 22)]);
}

#[test]
fn literal_is_case_sensitive_when_enabled() {
    let options = MatchOptions {
        case_sensitive: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("cat", options);
    let spans = searcher
        .find_all(b"CAT Cat cat", 0..11)
        .expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(8, 11)]);
}

#[test]
fn literal_case_insensitive_matches_ascii() {
    let options = MatchOptions {
        case_sensitive: false,
        ..MatchOptions::default()
    };
    let searcher = searcher("cat", options);
    let spans = searcher
        .find_all(b"CAT Cat cat", 0..11)
        .expect("查找不应失败");
    assert_eq!(
        spans,
        vec![Span::new(0, 3), Span::new(4, 7), Span::new(8, 11)]
    );
}

#[test]
fn whole_word_rejects_longer_identifiers() {
    let options = MatchOptions {
        whole_word: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("cat", options);
    let spans = searcher
        .find_all(b"the concatenate cat", 0..19)
        .expect("查找不应失败");
    // "concatenate" 中的 "cat" 前后都是词字符，不算整词命中。
    assert_eq!(spans, vec![Span::new(16, 19)]);
}

#[test]
fn without_whole_word_partial_identifier_matches() {
    let searcher = searcher("cat", MatchOptions::default());
    let spans = searcher
        .find_all(b"the concatenate cat", 0..19)
        .expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(7, 10), Span::new(16, 19)]);
}

#[test]
fn empty_pattern_returns_empty_result() {
    let searcher = searcher("", MatchOptions::default());
    let spans = searcher
        .find_all(b"anything at all", 0..15)
        .expect("不应报错");
    assert!(spans.is_empty());
    assert_eq!(
        searcher.find_next(b"anything at all", 0).expect("不应报错"),
        None
    );
    assert_eq!(
        searcher
            .find_prev(b"anything at all", 15)
            .expect("不应报错"),
        None
    );
}

#[test]
fn find_next_and_find_prev_are_ordered() {
    let searcher = searcher("ab", MatchOptions::default());
    let haystack = b"ab__ab__ab";
    let first = searcher.find_next(haystack, 0).expect("不应报错");
    assert_eq!(first, Some(Span::new(0, 2)));
    let second = searcher.find_next(haystack, 1).expect("不应报错");
    assert_eq!(second, Some(Span::new(4, 6)));
    let third = searcher.find_next(haystack, 5).expect("不应报错");
    assert_eq!(third, Some(Span::new(8, 10)));
    let last = searcher.find_prev(haystack, 10).expect("不应报错");
    assert_eq!(last, Some(Span::new(8, 10)));
    let middle = searcher.find_prev(haystack, 8).expect("不应报错");
    assert_eq!(middle, Some(Span::new(4, 6)));
}

#[test]
fn reverse_only_affects_find_all_order() {
    let options = MatchOptions {
        reverse: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("ab", options);
    let spans = searcher.find_all(b"ab__ab__ab", 0..10).expect("不应报错");
    assert_eq!(
        spans,
        vec![Span::new(8, 10), Span::new(4, 6), Span::new(0, 2)]
    );
    // find_next / find_prev 不受 reverse 影响。
    assert_eq!(
        searcher.find_next(b"ab__ab__ab", 0).expect("不应报错"),
        Some(Span::new(0, 2))
    );
    assert_eq!(
        searcher.find_prev(b"ab__ab__ab", 10).expect("不应报错"),
        Some(Span::new(8, 10))
    );
}

#[test]
fn out_of_range_inputs_are_rejected() {
    let searcher = searcher("ab", MatchOptions::default());
    let start = 3u64;
    let end = 2u64;
    assert_eq!(
        searcher
            .find_all(b"abab", start..end)
            .expect_err("应当报错"),
        TekalError::InvalidRange
    );
    assert_eq!(
        searcher.find_all(b"abab", 0..9).expect_err("应当报错"),
        TekalError::InvalidRange
    );
    // 起点超出缓冲区长度不是错误，而是「没有命中」。
    assert_eq!(searcher.find_next(b"abab", 10).expect("不应报错"), None);
}

#[test]
fn whole_string_requires_full_coverage() {
    let options = MatchOptions {
        whole_string: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("abab", options);
    let spans = searcher.find_all(b"abab", 0..4).expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(0, 4)]);
    let spans = searcher.find_all(b"ababX", 0..5).expect("查找不应失败");
    assert!(spans.is_empty());
}

#[test]
fn single_match_lookup_honours_whole_word_filter() {
    let options = MatchOptions {
        case_sensitive: true,
        whole_word: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("cat", options);
    let haystack = b"concatenate cat cat";
    assert_eq!(
        searcher.find_next(haystack, 0).expect("不应报错"),
        Some(Span::new(12, 15))
    );
    assert_eq!(
        searcher.find_prev(haystack, 19).expect("不应报错"),
        Some(Span::new(16, 19))
    );
}

#[test]
fn single_match_lookup_honours_whole_string_filter() {
    let options = MatchOptions {
        whole_string: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("ab", options);
    assert_eq!(searcher.find_next(b"x ab", 0).expect("不应报错"), None);
    assert_eq!(searcher.find_prev(b"ab x", 4).expect("不应报错"), None);
    assert_eq!(
        searcher.find_next(b"ab", 0).expect("不应报错"),
        Some(Span::new(0, 2))
    );
    assert_eq!(
        searcher.find_prev(b"ab", 2).expect("不应报错"),
        Some(Span::new(0, 2))
    );
}

#[test]
fn find_prev_case_insensitive_returns_rightmost_match() {
    let options = MatchOptions {
        case_sensitive: false,
        ..MatchOptions::default()
    };
    let searcher = searcher("cat", options);
    let haystack = b"CAT cat Cat";
    assert_eq!(
        searcher.find_prev(haystack, 11).expect("不应报错"),
        Some(Span::new(8, 11))
    );
    assert_eq!(
        searcher.find_prev(haystack, 8).expect("不应报错"),
        Some(Span::new(4, 7))
    );
}

#[test]
fn find_prev_excludes_matches_crossing_the_cutoff() {
    let options = MatchOptions {
        case_sensitive: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("ab", options);
    let haystack = b"ab__ab";
    assert_eq!(
        searcher.find_prev(haystack, 3).expect("不应报错"),
        Some(Span::new(0, 2))
    );
    assert_eq!(searcher.find_prev(haystack, 1).expect("不应报错"), None);
}

#[test]
fn find_prev_matches_find_all_for_overlapping_literals() {
    let options = MatchOptions {
        case_sensitive: true,
        ..MatchOptions::default()
    };
    let searcher = searcher("aba", options);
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
