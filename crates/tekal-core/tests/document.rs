//! 文档行为测试。

use tekal_core::{Document, Encoding, Eol, Position, TekalError};

fn doc_of(bytes: &[u8]) -> Document {
    Document::from_bytes(bytes.to_vec(), Encoding::Utf8, Eol::Lf).unwrap()
}

#[test]
fn empty_document_is_blank_and_clean() {
    let doc = Document::empty();
    assert_eq!(doc.len(), 0);
    assert_eq!(doc.line_count(), 1);
    assert!(!doc.is_dirty());
    assert!(!doc.is_readonly());
    assert_eq!(doc.encoding(), Encoding::Utf8);
    assert_eq!(doc.eol(), Eol::Lf);
    assert_eq!(doc.text().unwrap(), "");
}

#[test]
fn from_bytes_detects_dominant_eol() {
    let crlf = Document::from_bytes(b"a\r\nb\r\nc".to_vec(), Encoding::Utf8, Eol::Lf).unwrap();
    assert_eq!(crlf.eol(), Eol::CrLf);

    let lf = Document::from_bytes(
        b"a
b
c"
        .to_vec(),
        Encoding::Utf8,
        Eol::CrLf,
    )
    .unwrap();
    assert_eq!(lf.eol(), Eol::Lf);

    let cr = Document::from_bytes(b"a\rb\rc".to_vec(), Encoding::Utf8, Eol::Lf).unwrap();
    assert_eq!(cr.eol(), Eol::Cr);
}

#[test]
fn from_bytes_uses_given_eol_when_no_newline() {
    let doc = Document::from_bytes(b"abc".to_vec(), Encoding::Utf8, Eol::CrLf).unwrap();
    assert_eq!(doc.eol(), Eol::CrLf);
    assert_eq!(doc.line_count(), 1);
}

#[test]
fn text_and_bytes_reflect_content() {
    let doc = doc_of(b"hello\nworld");
    assert_eq!(doc.text().unwrap(), "hello\nworld");
    assert_eq!(doc.bytes(), b"hello\nworld".to_vec());
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_text(0).unwrap(), b"hello".to_vec());
    assert_eq!(doc.line_text(1).unwrap(), b"world".to_vec());
}

#[test]
fn text_rejects_invalid_utf8() {
    let doc = doc_of(&[0xff, 0xfe]);
    assert_eq!(doc.text().unwrap_err(), TekalError::InvalidUtf8);
}

#[test]
fn insert_updates_content_and_dirty_state() {
    let mut doc = doc_of(b"ac");
    assert!(!doc.is_dirty());
    doc.insert(1, "b").unwrap();
    assert_eq!(doc.text().unwrap(), "abc");
    assert!(doc.is_dirty());
    assert!(doc.can_undo());
    assert_eq!(doc.len(), 3);
}

#[test]
fn insert_out_of_range_is_error() {
    let mut doc = doc_of(b"abc");
    assert_eq!(doc.insert(9, "x").unwrap_err(), TekalError::InvalidRange);
    assert_eq!(doc.text().unwrap(), "abc");
}

#[test]
fn delete_removes_range() {
    let mut doc = doc_of(b"abcdef");
    doc.delete(1..4).unwrap();
    assert_eq!(doc.text().unwrap(), "aef");
    assert!(doc.is_dirty());
}

#[test]
fn delete_out_of_range_is_error() {
    let mut doc = doc_of(b"abc");
    assert_eq!(doc.delete(0..9).unwrap_err(), TekalError::InvalidRange);
    assert_eq!(
        doc.delete(std::ops::Range { start: 2, end: 1 })
            .unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn replace_swaps_range() {
    let mut doc = doc_of(b"abcdef");
    doc.replace(2..5, "XY").unwrap();
    assert_eq!(doc.text().unwrap(), "abXYf");
}

#[test]
fn replace_silently_leaves_no_history() {
    let mut doc = doc_of(b"abcdef");
    doc.replace_silently(2..5, "XY").unwrap();
    assert_eq!(doc.text().unwrap(), "abXYf");
    assert!(!doc.can_undo());
    assert!(!doc.is_dirty());
}

#[test]
fn undo_and_redo_restore_content() {
    let mut doc = doc_of(b"hello");
    doc.insert(5, " world").unwrap();
    assert_eq!(doc.text().unwrap(), "hello world");
    assert!(doc.undo());
    assert_eq!(doc.text().unwrap(), "hello");
    assert!(doc.can_redo());
    assert!(doc.redo());
    assert_eq!(doc.text().unwrap(), "hello world");
    assert!(!doc.can_redo());
}

#[test]
fn undo_of_delete_restores_bytes() {
    let mut doc = doc_of(b"hello world");
    doc.delete(5..11).unwrap();
    assert_eq!(doc.text().unwrap(), "hello");
    assert!(doc.undo());
    assert_eq!(doc.text().unwrap(), "hello world");
    assert!(doc.redo());
    assert_eq!(doc.text().unwrap(), "hello");
}

#[test]
fn undo_returns_to_saved_state_clears_dirty() {
    let mut doc = doc_of(b"hello");
    doc.insert(5, "!").unwrap();
    assert!(doc.is_dirty());
    assert!(doc.undo());
    // 撤消回到保存点状态序号 → 不再是脏文档。
    assert!(!doc.is_dirty());
    assert!(doc.redo());
    assert!(doc.is_dirty());
}

#[test]
fn dirty_state_survives_undo_step_limit_eviction() {
    let mut doc = Document::empty();
    for _ in 0..200 {
        let len = doc.len();
        doc.insert(len, "x").unwrap();
    }
    doc.set_dirty(false);
    assert!(!doc.is_dirty());

    let len = doc.len();
    doc.insert(len, "x").unwrap();
    assert!(doc.is_dirty());
}

#[test]
fn set_dirty_marks_explicit_changes() {
    let mut doc = doc_of(b"hello");
    doc.set_dirty(true);
    assert!(doc.is_dirty());
    doc.set_dirty(false);
    assert!(!doc.is_dirty());
}

#[test]
fn readonly_document_rejects_edits() {
    let mut doc = doc_of(b"hello");
    doc.set_readonly(true);
    assert!(doc.is_readonly());
    assert_eq!(
        doc.insert(0, "x").unwrap_err(),
        TekalError::PermissionDenied
    );
    assert_eq!(doc.delete(0..1).unwrap_err(), TekalError::PermissionDenied);
    assert_eq!(
        doc.replace(0..1, "x").unwrap_err(),
        TekalError::PermissionDenied
    );
    assert_eq!(
        doc.replace_silently(0..1, "x").unwrap_err(),
        TekalError::PermissionDenied
    );
    assert_eq!(doc.text().unwrap(), "hello");
}

#[test]
fn position_and_offset_delegate_to_line_index() {
    let doc = doc_of(b"ab\ncd");
    assert_eq!(doc.position(0).unwrap(), Position::new(0, 0));
    assert_eq!(doc.position(4).unwrap(), Position::new(1, 1));
    assert_eq!(doc.offset(Position::new(1, 1)).unwrap(), 4);
    assert_eq!(doc.position(99).unwrap_err(), TekalError::InvalidRange);
}

#[test]
fn edits_keep_line_index_in_sync() {
    let mut doc = doc_of(b"one\ntwo\nthree");
    doc.insert(0, "zero\n").unwrap();
    assert_eq!(doc.line_count(), 4);
    assert_eq!(doc.line_text(0).unwrap(), b"zero".to_vec());
    assert_eq!(doc.line_text(3).unwrap(), b"three".to_vec());

    doc.delete(0..5).unwrap();
    assert_eq!(doc.line_count(), 3);
    assert_eq!(doc.line_text(0).unwrap(), b"one".to_vec());
}

#[test]
fn inserted_lf_merges_with_preceding_cr() {
    // "a\rb" 的第 0 行以 CR 结尾；在行首插入 LF 后应合并成 CRLF。
    let mut doc = doc_of(b"a\rb");
    doc.insert(2, "\n").unwrap();
    assert_eq!(doc.text().unwrap(), "a\r\nb");
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_text(0).unwrap(), b"a".to_vec());
    assert_eq!(doc.line_text(1).unwrap(), b"b".to_vec());
}

#[test]
fn inserted_cr_merges_with_following_lf() {
    // 在 "a\n\nb" 的第一行末尾插入 CR，与后面的 LF 合并成 CRLF。
    let mut doc = doc_of(b"a\n\nb");
    doc.insert(1, "x\r").unwrap();
    assert_eq!(doc.text().unwrap(), "ax\r\n\nb");
    assert_eq!(doc.line_count(), 3);
    assert_eq!(doc.line_text(0).unwrap(), b"ax".to_vec());
    assert_eq!(doc.line_text(1).unwrap(), Vec::<u8>::new());
    assert_eq!(doc.line_text(2).unwrap(), b"b".to_vec());
}

#[test]
fn merge_edit_can_be_undone() {
    let mut doc = doc_of(b"a\rb");
    doc.insert(2, "\n").unwrap();
    assert!(doc.undo());
    assert_eq!(doc.text().unwrap(), "a\rb");
    assert_eq!(doc.line_count(), 2);
    assert!(doc.redo());
    assert_eq!(doc.text().unwrap(), "a\r\nb");
    assert_eq!(doc.line_count(), 2);
}

#[test]
fn appending_at_document_end() {
    let mut doc = doc_of(b"abc");
    doc.insert(3, "d").unwrap();
    assert_eq!(doc.text().unwrap(), "abcd");
    assert_eq!(doc.line_count(), 1);
}

#[test]
fn appending_after_trailing_newline() {
    // 末尾的换行会多出一个空行，追加内容后该空行被填上。
    let mut doc = doc_of(b"abc\n");
    assert_eq!(doc.line_count(), 2);
    doc.insert(4, "d").unwrap();
    assert_eq!(doc.text().unwrap(), "abc\nd");
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_text(1).unwrap(), b"d".to_vec());
}

#[test]
fn deleting_everything_leaves_one_empty_line() {
    let mut doc = doc_of(b"a\nb\nc");
    doc.delete(0..5).unwrap();
    assert_eq!(doc.text().unwrap(), "");
    assert_eq!(doc.line_count(), 1);
    assert_eq!(doc.line_text(0).unwrap(), Vec::<u8>::new());
}

#[test]
fn buffer_and_line_index_are_exposed() {
    let doc = doc_of(b"abc");
    assert_eq!(doc.buffer().len(), 3);
    assert_eq!(doc.line_index().line_count(), 1);
}

#[test]
fn empty_edits_do_not_create_history_or_dirty_state() {
    let mut doc = doc_of(b"a\r\nb");
    doc.insert(1, "").unwrap();
    doc.delete(2..2).unwrap();
    doc.replace(3..3, "").unwrap();
    doc.replace_silently(4..4, "").unwrap();
    doc.replace(0..3, "a\r\n").unwrap();

    assert_eq!(doc.text().unwrap(), "a\r\nb");
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_index().line_span(0).unwrap(), 0..3);
    assert!(!doc.can_undo());
    assert!(!doc.can_redo());
    assert!(!doc.is_dirty());
}

#[test]
fn readonly_document_rejects_undo_and_redo() {
    let mut doc = doc_of(b"abc");
    doc.insert(3, "d").unwrap();
    doc.set_readonly(true);

    assert!(!doc.undo());
    assert_eq!(doc.text().unwrap(), "abcd");
    assert!(doc.can_undo());

    doc.set_readonly(false);
    assert!(doc.undo());
    doc.set_readonly(true);

    assert!(!doc.redo());
    assert_eq!(doc.text().unwrap(), "abc");
    assert!(doc.can_redo());

    doc.set_readonly(false);
    assert!(doc.redo());
    assert_eq!(doc.text().unwrap(), "abcd");
}

#[test]
fn undoing_insert_between_cr_and_lf_restores_crlf_index() {
    let mut doc = doc_of(b"\r\n");
    doc.insert(1, "\r").unwrap();
    assert_eq!(doc.bytes(), b"\r\r\n".to_vec());
    assert_eq!(doc.line_count(), 3);
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 0).unwrap(),
        Eol::Cr
    );
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 1).unwrap(),
        Eol::CrLf
    );

    assert!(doc.undo());
    assert_eq!(doc.bytes(), b"\r\n".to_vec());
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_index().line_span(0).unwrap(), 0..2);
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 0).unwrap(),
        Eol::CrLf
    );
    assert_eq!(doc.line_text(1).unwrap(), Vec::<u8>::new());

    assert!(doc.redo());
    assert_eq!(doc.bytes(), b"\r\r\n".to_vec());
    assert_eq!(doc.line_count(), 3);
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 1).unwrap(),
        Eol::CrLf
    );
}

#[test]
fn deleting_text_can_merge_preceding_cr_with_following_lf() {
    let mut doc = doc_of(b"\rX\n");
    doc.delete(1..2).unwrap();

    assert_eq!(doc.text().unwrap(), "\r\n");
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_index().line_span(0).unwrap(), 0..2);
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 0).unwrap(),
        Eol::CrLf
    );
    assert_eq!(doc.line_text(1).unwrap(), Vec::<u8>::new());

    assert!(doc.undo());
    assert_eq!(doc.text().unwrap(), "\rX\n");
    assert_eq!(doc.line_count(), 3);
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 0).unwrap(),
        Eol::Cr
    );
}

#[test]
fn appending_lf_after_trailing_cr_creates_crlf() {
    let mut doc = doc_of(b"a\r");
    doc.insert(2, "\n").unwrap();

    assert_eq!(doc.text().unwrap(), "a\r\n");
    assert_eq!(doc.line_count(), 2);
    assert_eq!(doc.line_index().line_span(0).unwrap(), 0..3);
    assert_eq!(
        doc.line_index().line_ending(doc.buffer(), 0).unwrap(),
        Eol::CrLf
    );
    assert_eq!(doc.line_text(1).unwrap(), Vec::<u8>::new());
}
