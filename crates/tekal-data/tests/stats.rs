//! 列统计测试。

use tekal_data::stats::column_stats;

fn rows(values: &[&[&str]]) -> Vec<Vec<String>> {
    values
        .iter()
        .map(|row| row.iter().map(|v| v.to_string()).collect())
        .collect()
}

#[test]
fn computes_stats_for_numeric_column() {
    let data = rows(&[&["1", "x"], &["2", "y"], &["3", "z"]]);
    let stats = column_stats(&data, 0).expect("应有统计结果");
    assert!(stats.numeric);
    assert_eq!(stats.count, 3);
    assert_eq!(stats.sum, 6.0);
    assert_eq!(stats.mean, 2.0);
    assert_eq!(stats.min, 1.0);
    assert_eq!(stats.max, 3.0);
}

#[test]
fn mixed_column_is_not_numeric() {
    let data = rows(&[&["1"], &["abc"], &["3"]]);
    let stats = column_stats(&data, 0).expect("应有统计结果");
    assert!(!stats.numeric);
    assert_eq!(stats.count, 2);
    assert_eq!(stats.sum, 4.0);
}

#[test]
fn empty_column_has_zero_stats() {
    let data = rows(&[&[""], &[""], &[""]]);
    let stats = column_stats(&data, 0).expect("应有统计结果");
    assert!(stats.numeric);
    assert_eq!(stats.count, 0);
    assert_eq!(stats.sum, 0.0);
    assert_eq!(stats.mean, 0.0);
    assert_eq!(stats.min, 0.0);
    assert_eq!(stats.max, 0.0);
}

#[test]
fn empty_cells_are_skipped() {
    let data = rows(&[&["1"], &[""], &["3"]]);
    let stats = column_stats(&data, 0).expect("应有统计结果");
    assert!(stats.numeric);
    assert_eq!(stats.count, 2);
    assert_eq!(stats.sum, 4.0);
    assert_eq!(stats.mean, 2.0);
}

#[test]
fn out_of_range_column_returns_none() {
    let data = rows(&[&["1", "a"], &["2", "b"]]);
    assert!(column_stats(&data, 5).is_none());
    assert!(column_stats(&[], 0).is_none());
}
