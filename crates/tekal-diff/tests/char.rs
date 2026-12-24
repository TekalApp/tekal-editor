//! 字符级差异测试。

use tekal_diff::{diff_chars, DiffKind};

fn join(chunks: &[(DiffKind, String)], kinds: &[DiffKind]) -> String {
    chunks
        .iter()
        .filter(|(kind, _)| kinds.contains(kind))
        .map(|(_, text)| text.as_str())
        .collect()
}

#[test]
fn chunks_recombine_to_left_and_right() {
    let left = "hello world";
    let right = "hello brave world";
    let chunks = diff_chars(left, right);
    assert_eq!(join(&chunks, &[DiffKind::Equal, DiffKind::Delete]), left);
    assert_eq!(join(&chunks, &[DiffKind::Equal, DiffKind::Insert]), right);
}

#[test]
fn identical_strings_produce_single_equal_chunk() {
    let chunks = diff_chars("abc", "abc");
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].0, DiffKind::Equal);
    assert_eq!(chunks[0].1, "abc");
}

#[test]
fn works_on_unicode_scalar_values() {
    let left = "中文🙂文本";
    let right = "中文🚀文本";
    let chunks = diff_chars(left, right);
    assert_eq!(join(&chunks, &[DiffKind::Equal, DiffKind::Delete]), left);
    assert_eq!(join(&chunks, &[DiffKind::Equal, DiffKind::Insert]), right);
    // 差异只应出现在 emoji 上。
    let deleted: String = chunks
        .iter()
        .filter(|(kind, _)| *kind == DiffKind::Delete)
        .map(|(_, text)| text.as_str())
        .collect();
    assert_eq!(deleted, "🙂");
}

#[test]
fn empty_inputs_are_handled() {
    let chunks = diff_chars("", "abc");
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].0, DiffKind::Insert);
    assert_eq!(chunks[0].1, "abc");

    let chunks = diff_chars("abc", "");
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].0, DiffKind::Delete);
    assert_eq!(chunks[0].1, "abc");
}
