//! 撤消栈行为测试。

use tekal_core::{EditKind, EditRecord, UndoStack};

fn insert(start: u64, text: &[u8]) -> EditRecord {
    EditRecord {
        kind: EditKind::Insert,
        start,
        removed: Vec::new(),
        inserted: text.to_vec(),
        caret: start + text.len() as u64,
    }
}

fn delete(start: u64, text: &[u8]) -> EditRecord {
    EditRecord {
        kind: EditKind::Delete,
        start,
        removed: text.to_vec(),
        inserted: Vec::new(),
        caret: start,
    }
}

#[test]
fn new_stack_is_empty() {
    let mut stack = UndoStack::new(10, 1024);
    assert_eq!(stack.len(), 0);
    assert!(stack.is_empty());
    assert!(!stack.can_undo());
    assert!(!stack.can_redo());
    assert_eq!(stack.memory_bytes(), 0);
    assert!(stack.undo().is_none());
    assert!(stack.redo().is_none());
}

#[test]
fn push_then_undo_then_redo() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push(insert(0, b"abc"));
    assert_eq!(stack.len(), 1);
    assert!(stack.can_undo());
    assert!(!stack.can_redo());

    let rec = stack.undo().unwrap();
    assert_eq!(rec.inserted, b"abc".to_vec());
    assert_eq!(stack.len(), 0);
    assert!(stack.can_redo());

    let rec = stack.redo().unwrap();
    assert_eq!(rec.inserted, b"abc".to_vec());
    assert_eq!(stack.len(), 1);
    assert!(stack.can_undo());
}

#[test]
fn push_clears_redo_stack() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push(insert(0, b"a"));
    stack.undo().unwrap();
    assert!(stack.can_redo());
    stack.push(insert(0, b"b"));
    assert!(!stack.can_redo());
    assert_eq!(stack.len(), 1);
}

#[test]
fn consecutive_inserts_are_coalesced() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push_coalescing(insert(0, b"a"));
    stack.push_coalescing(insert(1, b"b"));
    stack.push_coalescing(insert(2, b"c"));
    assert_eq!(stack.len(), 1);
    let rec = stack.undo().unwrap();
    assert_eq!(rec.inserted, b"abc".to_vec());
    assert_eq!(rec.caret, 3);
}

#[test]
fn discontinuous_inserts_are_not_coalesced() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push_coalescing(insert(0, b"a"));
    stack.push_coalescing(insert(5, b"b"));
    assert_eq!(stack.len(), 2);
}

#[test]
fn delete_is_not_coalesced() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push_coalescing(insert(0, b"a"));
    stack.push_coalescing(delete(1, b"b"));
    assert_eq!(stack.len(), 2);
}

#[test]
fn oversized_coalescing_falls_back_to_new_record() {
    let mut stack = UndoStack::new(10, 1 << 20);
    let big = vec![b'x'; 4096];
    stack.push_coalescing(insert(0, &big));
    stack.push_coalescing(insert(4096, b"y"));
    assert_eq!(stack.len(), 2);
}

#[test]
fn max_steps_drops_oldest_records() {
    let mut stack = UndoStack::new(2, 1 << 20);
    stack.push(insert(0, b"a"));
    stack.push(insert(1, b"b"));
    stack.push(insert(2, b"c"));
    assert_eq!(stack.len(), 2);
    // 最旧的一条已被丢弃。
    assert_eq!(stack.undo().unwrap().inserted, b"c".to_vec());
    assert_eq!(stack.undo().unwrap().inserted, b"b".to_vec());
    assert!(stack.undo().is_none());
}

#[test]
fn max_bytes_drops_oldest_records() {
    let mut stack = UndoStack::new(100, 4);
    stack.push(insert(0, b"aaaa"));
    stack.push(insert(4, b"bbbb"));
    assert!(stack.memory_bytes() <= 4);
    assert_eq!(stack.len(), 1);
    // 最旧的一条已被丢弃，剩下的是后一条。
    assert_eq!(stack.undo().unwrap().inserted, b"bbbb".to_vec());
}

#[test]
fn state_sequence_survives_eviction_and_history_navigation() {
    let mut stack = UndoStack::new(1, 1024);
    stack.push(insert(0, b"a"));
    let saved_seq = stack.current_seq();
    stack.push(insert(1, b"b"));
    assert_ne!(stack.current_seq(), saved_seq);

    assert_eq!(stack.undo().unwrap().inserted, b"b".to_vec());
    assert_eq!(stack.current_seq(), saved_seq);
    assert_eq!(stack.redo().unwrap().inserted, b"b".to_vec());
    assert_ne!(stack.current_seq(), saved_seq);
}

#[test]
fn memory_bytes_counts_removed_and_inserted() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push(EditRecord {
        kind: EditKind::Replace,
        start: 0,
        removed: b"12345".to_vec(),
        inserted: b"abc".to_vec(),
        caret: 3,
    });
    assert_eq!(stack.memory_bytes(), 8);
}

#[test]
fn clear_empties_both_stacks() {
    let mut stack = UndoStack::new(10, 1024);
    stack.push(insert(0, b"a"));
    stack.undo().unwrap();
    assert!(stack.can_redo());
    stack.clear_redo();
    assert!(!stack.can_redo());
    assert_eq!(stack.len(), 0);

    stack.push(insert(0, b"a"));
    stack.clear();
    assert!(!stack.can_undo());
    assert!(!stack.can_redo());
    assert_eq!(stack.memory_bytes(), 0);
}
