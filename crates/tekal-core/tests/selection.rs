//! 选区行为测试。

use tekal_core::{Buffer, LineIndex, Selection, SelectionMode, Span, TekalError};

fn index_of(bytes: &[u8]) -> LineIndex {
    LineIndex::build(&Buffer::from_bytes(bytes.to_vec()))
}

#[test]
fn new_selection_is_empty() {
    let sel = Selection::new();
    assert!(sel.is_empty());
    assert!(sel.ranges().is_empty());
    assert_eq!(sel.anchor(), None);
    assert_eq!(sel.active(), None);
    assert_eq!(sel.caret(), None);
    assert_eq!(sel.mode(), SelectionMode::Char);
}

#[test]
fn single_selection_keeps_anchor_and_caret() {
    let sel = Selection::single(3, 9);
    assert_eq!(sel.ranges(), &[Span::new(3, 9)]);
    assert_eq!(sel.anchor(), Some(3));
    assert_eq!(sel.active(), Some(9));
    assert_eq!(sel.caret(), Some(9));
    assert!(!sel.is_empty());
    assert_eq!(sel.mode(), SelectionMode::Char);
}

#[test]
fn multiple_selection_keeps_all_ranges() {
    let sel = Selection::multiple(vec![Span::new(10, 12), Span::new(0, 3)]);
    assert_eq!(sel.ranges().len(), 2);
    assert_eq!(sel.anchor(), None);
    assert_eq!(sel.active(), None);
    assert!(!sel.is_empty());
}

#[test]
fn normalized_sorts_and_merges() {
    let sel = Selection::multiple(vec![
        Span::new(10, 14),
        Span::new(0, 3),
        Span::new(2, 5),
        Span::new(20, 22),
    ]);
    assert_eq!(
        sel.normalized(),
        vec![Span::new(0, 5), Span::new(10, 14), Span::new(20, 22)]
    );
}

#[test]
fn normalized_drops_empty_spans() {
    let sel = Selection::multiple(vec![Span::new(4, 4), Span::new(1, 3)]);
    assert_eq!(sel.normalized(), vec![Span::new(1, 3)]);
}

#[test]
fn block_selection_clips_to_line_length() {
    // 行 0 = "abcdef"，行 1 = "ghi"，行 2 = "jklmno"
    let index = index_of(b"abcdef\nghi\njklmno");
    let sel = Selection::block(0, 2, 1, 4, &index).unwrap();
    assert_eq!(sel.ranges().len(), 3);
    assert_eq!(sel.ranges()[0], Span::new(1, 4));
    // 行 1 只有 3 个字符，列号被夹到行尾。
    assert_eq!(sel.ranges()[1], Span::new(8, 10));
    assert_eq!(sel.ranges()[2], Span::new(12, 15));
    assert_eq!(sel.mode(), SelectionMode::Block { anchor_col: 1 });
}

#[test]
fn block_selection_of_single_line() {
    let index = index_of(b"hello\nworld");
    let sel = Selection::block(1, 1, 0, 5, &index).unwrap();
    assert_eq!(sel.ranges(), &[Span::new(6, 11)]);
}

#[test]
fn block_selection_out_of_range_line_is_error() {
    let index = index_of(b"hello");
    assert_eq!(
        Selection::block(0, 9, 0, 1, &index).unwrap_err(),
        TekalError::InvalidRange
    );
    assert_eq!(
        Selection::block(3, 1, 0, 1, &index).unwrap_err(),
        TekalError::InvalidRange
    );
}
