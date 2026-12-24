//! 排序与自然序比较测试。

use std::cmp::Ordering;

use tekal_data::sort::{dedup_rows, natural_cmp, sort_rows, SortDir};
use tekal_data::TekalError;

fn rows(values: &[&[&str]]) -> Vec<Vec<String>> {
    values
        .iter()
        .map(|row| row.iter().map(|v| v.to_string()).collect())
        .collect()
}

fn first_column(data: &[Vec<String>]) -> Vec<String> {
    data.iter().map(|row| row[0].clone()).collect()
}

#[test]
fn sorts_numeric_columns_numerically() {
    let mut data = rows(&[&["10"], &["2"], &["1"], &["20"]]);
    sort_rows(&mut data, &[(0, SortDir::Asc)]).expect("排序失败");
    assert_eq!(first_column(&data), vec!["1", "2", "10", "20"]);
}

#[test]
fn sorts_descending() {
    let mut data = rows(&[&["10"], &["2"], &["1"]]);
    sort_rows(&mut data, &[(0, SortDir::Desc)]).expect("排序失败");
    assert_eq!(first_column(&data), vec!["10", "2", "1"]);
}

#[test]
fn sorts_natural_version_strings() {
    let mut data = rows(&[&["v10"], &["v2"], &["v1"], &["file10"], &["file2"]]);
    sort_rows(&mut data, &[(0, SortDir::Asc)]).expect("排序失败");
    assert_eq!(
        first_column(&data),
        vec!["file2", "file10", "v1", "v2", "v10"]
    );
}

#[test]
fn natural_cmp_orders_digit_runs_numerically() {
    assert_eq!(natural_cmp("v2", "v10"), Ordering::Less);
    assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
    assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
    assert_eq!(natural_cmp("abc", "abc"), Ordering::Equal);
    assert_eq!(natural_cmp("007", "7"), Ordering::Equal);
    assert_eq!(natural_cmp("a10b", "a9b"), Ordering::Greater);
}

#[test]
fn sorts_by_multiple_keys() {
    let mut data = rows(&[&["b", "2"], &["a", "3"], &["b", "1"], &["a", "1"]]);
    sort_rows(&mut data, &[(0, SortDir::Asc), (1, SortDir::Asc)]).expect("排序失败");
    assert_eq!(
        data,
        rows(&[&["a", "1"], &["a", "3"], &["b", "1"], &["b", "2"]])
    );
}

#[test]
fn sort_is_stable() {
    let mut data = rows(&[&["same", "1"], &["same", "2"], &["same", "3"]]);
    sort_rows(&mut data, &[(0, SortDir::Asc)]).expect("排序失败");
    assert_eq!(
        data,
        rows(&[&["same", "1"], &["same", "2"], &["same", "3"]])
    );
}

#[test]
fn out_of_range_column_returns_error() {
    let mut data = rows(&[&["a", "b"], &["c"]]);
    let result = sort_rows(&mut data, &[(3, SortDir::Asc)]);
    assert_eq!(result, Err(TekalError::InvalidRange));
}

#[test]
fn sorts_large_integers_without_f64_precision_loss() {
    let base = 9_007_199_254_740_992u64;
    let mut data: Vec<Vec<String>> = (0..=1_000)
        .map(|offset| vec![(base + offset).to_string()])
        .collect();
    data.reverse();

    sort_rows(&mut data, &[(0, SortDir::Asc)]).expect("排序失败");
    let values: Vec<u64> = data
        .iter()
        .map(|row| row[0].parse::<u64>().expect("应为整数"))
        .collect();
    assert!(values.windows(2).all(|pair| pair[0] < pair[1]));

    sort_rows(&mut data, &[(0, SortDir::Desc)]).expect("排序失败");
    let values: Vec<u64> = data
        .iter()
        .map(|row| row[0].parse::<u64>().expect("应为整数"))
        .collect();
    assert!(values.windows(2).all(|pair| pair[0] > pair[1]));
}

#[test]
fn mixed_numeric_and_text_order_is_input_independent() {
    let values = [
        "1.2",
        "1.10",
        "1.05x",
        "v2",
        "v10",
        "9007199254740993",
        "9007199254740992",
    ];
    let mut first: Vec<Vec<String>> = values
        .iter()
        .map(|value| vec![(*value).to_string()])
        .collect();
    let mut second = first.clone();
    second.reverse();

    sort_rows(&mut first, &[(0, SortDir::Asc)]).expect("排序失败");
    sort_rows(&mut second, &[(0, SortDir::Asc)]).expect("排序失败");
    assert_eq!(first, second);
    assert_eq!(
        first_column(&first),
        vec![
            "1.10",
            "1.2",
            "9007199254740992",
            "9007199254740993",
            "1.05x",
            "v2",
            "v10",
        ]
    );
}

#[test]
fn dedup_keeps_first_occurrence() {
    let data = rows(&[&["a"], &["b"], &["a"], &["c"], &["b"]]);
    assert_eq!(dedup_rows(&data), vec![0, 1, 3]);
}
