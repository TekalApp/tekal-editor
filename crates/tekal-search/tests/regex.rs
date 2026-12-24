//! 正则搜索的行为测试，重点验证 RE2 风格引擎的能力边界。

use tekal_core::error::TekalError;
use tekal_core::Span;
use tekal_search::{MatchMode, MatchOptions, Searcher};

#[test]
fn valid_pattern_matches() {
    let searcher =
        Searcher::new("\\d+", MatchMode::Regex, MatchOptions::default()).expect("正则应编译成功");
    let spans = searcher
        .find_all(b"a1 b22 c333", 0..11)
        .expect("查找不应失败");
    assert_eq!(
        spans,
        vec![Span::new(1, 2), Span::new(4, 6), Span::new(8, 11)]
    );
}

#[test]
fn invalid_pattern_returns_regex_invalid() {
    let error = Searcher::new("a(", MatchMode::Regex, MatchOptions::default())
        .expect_err("非法正则应当报错");
    match error {
        TekalError::RegexInvalid(message) => {
            assert!(!message.is_empty(), "错误信息不应为空");
        }
        other => panic!("期望 RegexInvalid，实际得到 {other:?}"),
    }
}

#[test]
fn backreference_is_rejected() {
    // RE2 风格引擎不支持反向引用：这既证明了引擎选型，也避免了 ReDoS 风险。
    let error = Searcher::new("(a)\\1", MatchMode::Regex, MatchOptions::default())
        .expect_err("反向引用应当被拒绝");
    assert!(matches!(error, TekalError::RegexInvalid(_)));
}

#[test]
fn lookahead_is_rejected() {
    let error = Searcher::new("(?=foo)", MatchMode::Regex, MatchOptions::default())
        .expect_err("前后瞻应当被拒绝");
    assert!(matches!(error, TekalError::RegexInvalid(_)));
}

#[test]
fn regex_case_insensitive_option() {
    let options = MatchOptions {
        case_sensitive: false,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("abc", MatchMode::Regex, options).expect("应编译成功");
    let spans = searcher.find_all(b"ABC abc", 0..7).expect("不应报错");
    assert_eq!(spans, vec![Span::new(0, 3), Span::new(4, 7)]);
}

#[test]
fn regex_mode_can_be_selected_by_option() {
    let options = MatchOptions {
        regex: true,
        ..MatchOptions::default()
    };
    let searcher = Searcher::new("a.c", MatchMode::Literal, options).expect("应构造成功");
    let spans = searcher.find_all(b"abc axc", 0..7).expect("查找不应失败");
    assert_eq!(spans, vec![Span::new(0, 3), Span::new(4, 7)]);
}

#[test]
fn single_match_lookup_is_ordered() {
    let searcher =
        Searcher::new("\\d+", MatchMode::Regex, MatchOptions::default()).expect("正则应编译成功");
    let haystack = b"a1 b22 c333";
    assert_eq!(
        searcher.find_next(haystack, 0).expect("不应报错"),
        Some(Span::new(1, 2))
    );
    assert_eq!(
        searcher.find_next(haystack, 2).expect("不应报错"),
        Some(Span::new(4, 6))
    );
    assert_eq!(
        searcher.find_prev(haystack, 11).expect("不应报错"),
        Some(Span::new(8, 11))
    );
    assert_eq!(
        searcher.find_prev(haystack, 8).expect("不应报错"),
        Some(Span::new(4, 6))
    );
}

#[test]
fn zero_width_regex_matches_remain_supported() {
    let searcher =
        Searcher::new("^", MatchMode::Regex, MatchOptions::default()).expect("正则应编译成功");
    assert_eq!(
        searcher.find_all(b"abc", 0..3).expect("不应报错"),
        vec![Span::new(0, 0)]
    );
    assert_eq!(
        searcher.find_next(b"abc", 0).expect("不应报错"),
        Some(Span::new(0, 0))
    );
    assert_eq!(
        searcher.find_prev(b"abc", 3).expect("不应报错"),
        Some(Span::new(0, 0))
    );
}

#[test]
fn find_prev_handles_long_regex_match() {
    let searcher =
        Searcher::new("\\d+", MatchMode::Regex, MatchOptions::default()).expect("正则应编译成功");
    let haystack = vec![b'1'; 1500];
    assert_eq!(
        searcher
            .find_prev(&haystack, haystack.len() as u64)
            .expect("不应报错"),
        Some(Span::new(0, 1500))
    );
}

#[test]
fn find_prev_supports_end_anchored_zero_width_match() {
    let searcher =
        Searcher::new("$", MatchMode::Regex, MatchOptions::default()).expect("正则应编译成功");
    assert_eq!(
        searcher.find_prev(b"abc", 3).expect("不应报错"),
        Some(Span::new(3, 3))
    );
    assert_eq!(
        searcher.find_prev(b"abc", 2).expect("不应报错"),
        Some(Span::new(2, 2))
    );
}

#[test]
fn find_prev_matches_find_all_for_greedy_regex_across_large_prefix() {
    let searcher =
        Searcher::new("a.*b", MatchMode::Regex, MatchOptions::default()).expect("正则应编译成功");
    let mut haystack = vec![b'a'; 1500];
    haystack.push(b'b');
    for before in [0, 1, 1024, 1500, haystack.len() as u64] {
        let all = searcher
            .find_all(&haystack, 0..before)
            .expect("查找不应失败");
        assert_eq!(
            searcher.find_prev(&haystack, before).expect("查找不应失败"),
            all.last().copied(),
            "before={before}"
        );
    }
    assert_eq!(
        searcher
            .find_all(&haystack, 0..haystack.len() as u64)
            .expect("查找不应失败"),
        vec![Span::new(0, 1501)]
    );
}
