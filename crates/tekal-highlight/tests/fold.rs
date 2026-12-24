//! 折叠区间的行为测试。

use tekal_highlight::{compute_fold_regions, FoldRegion};

#[test]
fn nested_indentation_produces_expected_regions() {
    let lines = vec![
        "fn main() {",     // 0
        "    let x = 1;",  // 1
        "    if x {",      // 2
        "        work();", // 3
        "    }",           // 4
        "",                // 5
        "    other();",    // 6
        "}",               // 7
    ];
    let regions = compute_fold_regions(&lines);
    // 区域首行是开启块的下一行，末行是区域内最后一个非空行；
    // 更深的一层不会单独开启区域，以保证区域之间不重叠。
    assert_eq!(
        regions,
        vec![FoldRegion {
            start_line: 1,
            end_line: 6,
            indent: 4
        }]
    );
}

#[test]
fn blank_lines_do_not_break_a_region() {
    let lines = vec!["a {", "    x", "", "    y", "}"];
    let regions = compute_fold_regions(&lines);
    assert_eq!(
        regions,
        vec![FoldRegion {
            start_line: 1,
            end_line: 3,
            indent: 4
        }]
    );
}

#[test]
fn sibling_regions_are_returned_in_ascending_order() {
    let lines = vec!["a {", "    x", "}", "b {", "    y", "}"];
    let regions = compute_fold_regions(&lines);
    assert_eq!(
        regions,
        vec![
            FoldRegion {
                start_line: 1,
                end_line: 1,
                indent: 4
            },
            FoldRegion {
                start_line: 4,
                end_line: 4,
                indent: 4
            },
        ]
    );
}

#[test]
fn flat_text_has_no_regions() {
    let lines = vec!["a", "b", "c"];
    assert!(compute_fold_regions(&lines).is_empty());
}

#[test]
fn regions_do_not_overlap() {
    let lines = vec!["root {", "    a {", "        b", "    }", "    c", "}"];
    let regions = compute_fold_regions(&lines);
    for pair in regions.windows(2) {
        assert!(
            pair[0].end_line < pair[1].start_line,
            "区域 {:?} 与 {:?} 不应重叠",
            pair[0],
            pair[1]
        );
    }
}
