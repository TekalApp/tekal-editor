//! 行级差异测试。

use tekal_diff::{diff_lines, diff_lines_with_status, DiffKind, DiffOp, DiffOptions, DiffStatus};

fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(|s| s.as_str()).collect()
}

fn rebuild(left: &[&str], right: &[&str], ops: &[DiffOp]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for op in ops {
        match op.kind {
            DiffKind::Equal => out.push(left[op.left_line.expect("左侧行号") as usize].to_string()),
            DiffKind::Modify => {
                out.push(right[op.right_line.expect("右侧行号") as usize].to_string())
            }
            DiffKind::Delete => {}
            DiffKind::Insert => {
                out.push(right[op.right_line.expect("右侧行号") as usize].to_string())
            }
        }
    }
    out
}

#[test]
fn identical_inputs_produce_all_equal() {
    let lines = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let view = refs(&lines);
    let ops = diff_lines(&view, &view, DiffOptions::default());
    assert_eq!(ops.len(), 3);
    assert!(ops.iter().all(|op| op.kind == DiffKind::Equal));
    assert_eq!(ops[0].left_line, Some(0));
    assert_eq!(ops[0].right_line, Some(0));
    assert_eq!(ops[2].left_line, Some(2));
}

#[test]
fn detects_single_line_insertion() {
    let left = vec!["a".to_string(), "b".to_string()];
    let right = vec!["a".to_string(), "x".to_string(), "b".to_string()];
    let lv = refs(&left);
    let rv = refs(&right);
    let ops = diff_lines(&lv, &rv, DiffOptions::default());
    assert_eq!(ops.len(), 3);
    assert_eq!(ops[0].kind, DiffKind::Equal);
    assert_eq!(ops[1].kind, DiffKind::Insert);
    assert_eq!(ops[1].left_line, None);
    assert_eq!(ops[1].right_line, Some(1));
    assert_eq!(ops[2].kind, DiffKind::Equal);
    assert_eq!(rebuild(&lv, &rv, &ops), right);
}

#[test]
fn detects_single_line_deletion() {
    let left = vec!["a".to_string(), "b".to_string()];
    let right = vec!["a".to_string()];
    let lv = refs(&left);
    let rv = refs(&right);
    let ops = diff_lines(&lv, &rv, DiffOptions::default());
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].kind, DiffKind::Equal);
    assert_eq!(ops[1].kind, DiffKind::Delete);
    assert_eq!(ops[1].left_line, Some(1));
    assert_eq!(ops[1].right_line, None);
    assert_eq!(rebuild(&lv, &rv, &ops), right);
}

#[test]
fn detects_single_line_modification() {
    let left = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let right = vec!["a".to_string(), "x".to_string(), "c".to_string()];
    let lv = refs(&left);
    let rv = refs(&right);
    let ops = diff_lines(&lv, &rv, DiffOptions::default());
    assert_eq!(ops.len(), 3);
    assert_eq!(ops[1].kind, DiffKind::Modify);
    assert_eq!(ops[1].left_line, Some(1));
    assert_eq!(ops[1].right_line, Some(1));
    assert_eq!(rebuild(&lv, &rv, &ops), right);
}

#[test]
fn options_make_different_lines_equal() {
    let left = vec!["  Hello  ".to_string()];
    let right = vec!["hello".to_string()];
    let lv = refs(&left);
    let rv = refs(&right);

    let strict = diff_lines(&lv, &rv, DiffOptions::default());
    assert!(strict.iter().any(|op| op.kind != DiffKind::Equal));

    let opts = DiffOptions {
        ignore_leading_whitespace: true,
        ignore_trailing_whitespace: true,
        ignore_all_whitespace: false,
        ignore_case: true,
    };
    let relaxed = diff_lines(&lv, &rv, opts);
    assert_eq!(relaxed.len(), 1);
    assert_eq!(relaxed[0].kind, DiffKind::Equal);
}

#[test]
fn ignore_all_whitespace_option() {
    let left = vec!["a b c".to_string()];
    let right = vec!["abc".to_string()];
    let lv = refs(&left);
    let rv = refs(&right);
    let opts = DiffOptions {
        ignore_all_whitespace: true,
        ..DiffOptions::default()
    };
    let ops = diff_lines(&lv, &rv, opts);
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].kind, DiffKind::Equal);
}

#[test]
fn normalize_line_is_idempotent() {
    let opts = DiffOptions {
        ignore_leading_whitespace: true,
        ignore_trailing_whitespace: true,
        ignore_all_whitespace: true,
        ignore_case: true,
    };
    for text in ["  Hello  World ", "混合 Case", "  ", "\tX\n"] {
        let once = tekal_diff::normalize_line(text, opts);
        let twice = tekal_diff::normalize_line(&once, opts);
        assert_eq!(once, twice, "归一化不是幂等的: {text:?}");
    }
}

#[test]
fn handles_ten_thousand_lines() {
    let left: Vec<String> = (0..10_000).map(|i| format!("line {i}")).collect();
    let mut right = left.clone();
    right[5_000] = "changed".to_string();
    right.insert(7_000, "inserted".to_string());
    right.remove(123);

    let lv = refs(&left);
    let rv = refs(&right);
    let ops = diff_lines(&lv, &rv, DiffOptions::default());
    // 差异应当是局部的。
    let changes = ops.iter().filter(|op| op.kind != DiffKind::Equal).count();
    assert!(changes <= 10, "差异行数过多: {changes}");
    assert_eq!(rebuild(&lv, &rv, &ops), right);
}

#[test]
fn handles_ten_thousand_completely_different_lines() {
    let left: Vec<String> = (0..10_000).map(|i| format!("left {i}")).collect();
    let right: Vec<String> = (0..10_000).map(|i| format!("right {i}")).collect();
    let lv = refs(&left);
    let rv = refs(&right);
    let ops = diff_lines(&lv, &rv, DiffOptions::default());
    assert_eq!(rebuild(&lv, &rv, &ops), right);
}

/// 动态规划求最长公共子序列长度（用于校验 Myers 结果的最优性）。
fn lcs_len(a: &[String], b: &[String]) -> usize {
    let mut dp = vec![0usize; (a.len() + 1) * (b.len() + 1)];
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let idx = i * (b.len() + 1) + j;
            dp[idx] = if a[i - 1] == b[j - 1] {
                dp[(i - 1) * (b.len() + 1) + (j - 1)] + 1
            } else {
                dp[(i - 1) * (b.len() + 1) + j].max(dp[i * (b.len() + 1) + (j - 1)])
            };
        }
    }
    dp[a.len() * (b.len() + 1) + b.len()]
}

#[test]
fn diff_is_optimal_for_random_inputs() {
    // 线性同余伪随机数，保证可复现。
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize
    };
    for _ in 0..200 {
        let alphabet = 1 + next() % 4;
        let len_a = next() % 12;
        let len_b = next() % 12;
        let left: Vec<String> = (0..len_a)
            .map(|_| format!("v{}", next() % alphabet))
            .collect();
        let right: Vec<String> = (0..len_b)
            .map(|_| format!("v{}", next() % alphabet))
            .collect();
        let lv = refs(&left);
        let rv = refs(&right);
        let ops = diff_lines(&lv, &rv, DiffOptions::default());
        let equal = ops.iter().filter(|op| op.kind == DiffKind::Equal).count();
        assert_eq!(
            equal,
            lcs_len(&left, &right),
            "差异不是最优的: {left:?} vs {right:?}"
        );
        assert_eq!(rebuild(&lv, &rv, &ops), right);
    }
}

#[test]
fn large_repeated_input_preserves_common_lines_with_exact_fallback() {
    // 2200^2 超过 DP 上限，且交替修改使 Myers 超过距离上限；两侧没有唯一公共行。
    let left: Vec<String> = (0..2_200).map(|i| format!("v{}", i % 16)).collect();
    let mut right = left.clone();
    for index in (0..right.len()).step_by(2) {
        right[index] = format!("v{}", (index + 3) % 16);
    }
    right[0] = "left-edge-change".to_string();
    let last = right.len() - 1;
    right[last] = "right-edge-change".to_string();

    let lv = refs(&left);
    let rv = refs(&right);
    let result = diff_lines_with_status(&lv, &rv, DiffOptions::default());
    assert_eq!(result.status, DiffStatus::Exact);
    assert_eq!(rebuild(&lv, &rv, &result.ops), right);

    let equal = result
        .ops
        .iter()
        .filter(|op| op.kind == DiffKind::Equal)
        .count();
    assert!(equal > left.len() / 4, "公共行被整段标为修改: {equal}");
    for op in result.ops.iter().filter(|op| op.kind == DiffKind::Equal) {
        let left_line = op.left_line.expect("公共行应有左侧行号") as usize;
        let right_line = op.right_line.expect("公共行应有右侧行号") as usize;
        assert_eq!(left[left_line], right[right_line]);
    }
}

#[test]
fn truly_large_input_marks_greedy_fallback_as_approximate() {
    // 25000^2 的 bitset 状态超过资源上限，但仍有大量可保留的公共行。
    let left: Vec<String> = (0..25_000).map(|i| format!("v{}", i % 16)).collect();
    let mut right = left.clone();
    for index in (0..right.len()).step_by(2) {
        right[index] = format!("v{}", (index + 3) % 16);
    }

    let lv = refs(&left);
    let rv = refs(&right);
    let result = diff_lines_with_status(&lv, &rv, DiffOptions::default());
    assert_eq!(result.status, DiffStatus::Approximate);
    assert_eq!(rebuild(&lv, &rv, &result.ops), right);
    assert!(
        result.ops.iter().any(|op| op.kind == DiffKind::Equal),
        "近似回退仍未保留任何公共锚点"
    );
}
