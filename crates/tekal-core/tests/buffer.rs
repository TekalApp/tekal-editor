//! 缓冲区（分段表）行为测试。

use tekal_core::{Buffer, TekalError};

#[test]
fn empty_buffer_has_no_content() {
    let buf = Buffer::empty();
    assert_eq!(buf.len(), 0);
    assert!(buf.is_empty());
    assert_eq!(buf.to_vec(), Vec::<u8>::new());
    assert_eq!(buf.piece_count(), 0);
}

#[test]
fn from_bytes_keeps_content() {
    let buf = Buffer::from_bytes(b"hello".to_vec());
    assert_eq!(buf.len(), 5);
    assert!(!buf.is_empty());
    assert_eq!(buf.to_vec(), b"hello".to_vec());
    assert_eq!(buf.piece_count(), 1);
}

#[test]
fn insert_at_head_middle_and_tail() {
    let mut buf = Buffer::from_bytes(b"ac".to_vec());
    // 返回值是插入内容的末尾偏移。
    assert_eq!(buf.insert(1, b"b").unwrap(), 2);
    assert_eq!(buf.to_vec(), b"abc".to_vec());
    assert_eq!(buf.insert(3, b"d").unwrap(), 4);
    assert_eq!(buf.to_vec(), b"abcd".to_vec());
    assert_eq!(buf.insert(1, b"X").unwrap(), 2);
    assert_eq!(buf.to_vec(), b"aXbcd".to_vec());
}

#[test]
fn insert_at_end_is_valid() {
    let mut buf = Buffer::from_bytes(b"ab".to_vec());
    assert_eq!(buf.insert(2, b"c").unwrap(), 3);
    assert_eq!(buf.to_vec(), b"abc".to_vec());
}

#[test]
fn insert_out_of_range_is_error() {
    let mut buf = Buffer::from_bytes(b"ab".to_vec());
    assert_eq!(buf.insert(3, b"c").unwrap_err(), TekalError::InvalidRange);
    assert_eq!(buf.to_vec(), b"ab".to_vec());
}

#[test]
fn insert_empty_data_keeps_content() {
    let mut buf = Buffer::from_bytes(b"ab".to_vec());
    assert_eq!(buf.insert(1, b"").unwrap(), 1);
    assert_eq!(buf.to_vec(), b"ab".to_vec());
}

#[test]
fn remove_returns_removed_bytes() {
    let mut buf = Buffer::from_bytes(b"abcdef".to_vec());
    assert_eq!(buf.remove(1..4).unwrap(), b"bcd".to_vec());
    assert_eq!(buf.to_vec(), b"aef".to_vec());
    assert_eq!(buf.len(), 3);
}

#[test]
fn remove_empty_range_is_noop() {
    let mut buf = Buffer::from_bytes(b"abc".to_vec());
    assert_eq!(buf.remove(1..1).unwrap(), Vec::<u8>::new());
    assert_eq!(buf.to_vec(), b"abc".to_vec());
}

#[test]
fn remove_out_of_range_is_error() {
    let mut buf = Buffer::from_bytes(b"abc".to_vec());
    assert_eq!(buf.remove(0..4).unwrap_err(), TekalError::InvalidRange);
    assert_eq!(
        buf.remove(std::ops::Range { start: 2, end: 1 })
            .unwrap_err(),
        TekalError::InvalidRange
    );
    assert_eq!(buf.to_vec(), b"abc".to_vec());
}

#[test]
fn replace_returns_removed_bytes() {
    let mut buf = Buffer::from_bytes(b"abcdef".to_vec());
    assert_eq!(buf.replace(2..5, b"XY").unwrap(), b"cde".to_vec());
    assert_eq!(buf.to_vec(), b"abXYf".to_vec());
    assert_eq!(buf.len(), 5);
}

#[test]
fn replace_with_invalid_range_is_error() {
    let mut buf = Buffer::from_bytes(b"abc".to_vec());
    assert_eq!(
        buf.replace(1..9, b"x").unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn slice_returns_requested_range() {
    let buf = Buffer::from_bytes(b"0123456789".to_vec());
    assert_eq!(buf.slice(2..5).unwrap(), b"234".to_vec());
    assert_eq!(buf.slice(0..0).unwrap(), Vec::<u8>::new());
    assert_eq!(buf.slice(4..10).unwrap(), b"456789".to_vec());
}

#[test]
fn slice_out_of_range_is_error() {
    let buf = Buffer::from_bytes(b"0123".to_vec());
    assert_eq!(buf.slice(0..5).unwrap_err(), TekalError::InvalidRange);
    assert_eq!(
        buf.slice(std::ops::Range { start: 3, end: 1 }).unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn slice_str_rejects_invalid_utf8() {
    let buf = Buffer::from_bytes(vec![0xE4, 0xB8]); // “中”的前两个字节
    assert_eq!(buf.slice_str(0..2).unwrap_err(), TekalError::InvalidUtf8);
    assert_eq!(buf.slice_str(0..1).unwrap_err(), TekalError::InvalidUtf8);
}

#[test]
fn slice_str_accepts_valid_utf8() {
    let buf = Buffer::from_bytes("中文abc".as_bytes().to_vec());
    assert_eq!(buf.slice_str(0..6).unwrap(), "中文");
    assert_eq!(buf.slice_str(6..9).unwrap(), "abc");
}

#[test]
fn adjacent_edits_are_coalesced() {
    let mut buf = Buffer::empty();
    buf.insert(0, b"abc").unwrap();
    buf.insert(3, b"def").unwrap();
    // 两段都来自 added 且在内存中相邻，应合并为一段。
    assert_eq!(buf.piece_count(), 1);
    assert_eq!(buf.to_vec(), b"abcdef".to_vec());
}

#[test]
fn non_adjacent_edits_keep_separate_pieces() {
    let mut buf = Buffer::from_bytes(b"0123456789".to_vec());
    buf.insert(0, b"a").unwrap();
    buf.insert(5, b"b").unwrap();
    // 原始段被切成两段，共 4 段。
    assert_eq!(buf.piece_count(), 4);
    assert_eq!(buf.to_vec(), b"a0123b456789".to_vec());
}

#[test]
fn many_edits_preserve_content() {
    let mut buf = Buffer::from_bytes(b"0123456789".to_vec());
    for i in 0..20u8 {
        let at = (i as u64) % (buf.len() + 1);
        buf.insert(at, &[b'A' + i]).unwrap();
    }
    let expected: Vec<u8> = {
        let mut v = b"0123456789".to_vec();
        for i in 0..20u8 {
            let at = (i as usize) % (v.len() + 1);
            v.insert(at, b'A' + i);
        }
        v
    };
    assert_eq!(buf.to_vec(), expected);
}
