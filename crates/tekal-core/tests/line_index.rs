//! 行索引行为测试。

use tekal_core::{Buffer, Eol, LineIndex, Position, TekalError};

fn index_of(bytes: &[u8]) -> LineIndex {
    LineIndex::build(&Buffer::from_bytes(bytes.to_vec()))
}

#[test]
fn empty_content_has_one_empty_line() {
    let index = index_of(b"");
    assert_eq!(index.line_count(), 1);
    assert_eq!(index.line_span(0).unwrap(), 0..0);
    assert_eq!(
        index.line_text(&Buffer::empty(), 0).unwrap(),
        Vec::<u8>::new()
    );
}

#[test]
fn trailing_newline_yields_extra_empty_line() {
    let buf = Buffer::from_bytes(
        b"a
"
        .to_vec(),
    );
    let index = LineIndex::build(&buf);
    // 约定：以换行符结尾会多出一个空的末尾行。
    assert_eq!(index.line_count(), 2);
    assert_eq!(index.line_span(0).unwrap(), 0..2);
    assert_eq!(index.line_span(1).unwrap(), 2..2);
    assert_eq!(index.line_text(&buf, 0).unwrap(), b"a".to_vec());
    assert_eq!(index.line_text(&buf, 1).unwrap(), Vec::<u8>::new());
    assert_eq!(index.line_ending(&buf, 0).unwrap(), Eol::Lf);
    assert_eq!(index.line_ending(&buf, 1).unwrap(), Eol::Lf);
}

#[test]
fn multiple_lines_with_mixed_endings() {
    let buf = Buffer::from_bytes(b"a\r\nb\rc\nd".to_vec());
    let index = LineIndex::build(&buf);
    assert_eq!(index.line_count(), 4);
    assert_eq!(index.line_text(&buf, 0).unwrap(), b"a".to_vec());
    assert_eq!(index.line_text(&buf, 1).unwrap(), b"b".to_vec());
    assert_eq!(index.line_text(&buf, 2).unwrap(), b"c".to_vec());
    assert_eq!(index.line_text(&buf, 3).unwrap(), b"d".to_vec());
    assert_eq!(index.line_ending(&buf, 0).unwrap(), Eol::CrLf);
    assert_eq!(index.line_ending(&buf, 1).unwrap(), Eol::Cr);
    assert_eq!(index.line_ending(&buf, 2).unwrap(), Eol::Lf);
    // 末行没有行尾符，按约定返回 Lf。
    assert_eq!(index.line_ending(&buf, 3).unwrap(), Eol::Lf);
}

#[test]
fn line_span_includes_terminator() {
    let buf = Buffer::from_bytes(b"ab\r\ncd".to_vec());
    let index = LineIndex::build(&buf);
    assert_eq!(index.line_span(0).unwrap(), 0..4);
    assert_eq!(index.line_span(1).unwrap(), 4..6);
}

#[test]
fn line_out_of_range_is_error() {
    let buf = Buffer::from_bytes(
        b"a
b"
        .to_vec(),
    );
    let index = LineIndex::build(&buf);
    assert_eq!(index.line_span(2).unwrap_err(), TekalError::InvalidRange);
    assert_eq!(
        index.line_text(&buf, 5).unwrap_err(),
        TekalError::InvalidRange
    );
    assert_eq!(
        index.line_ending(&buf, 9).unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn offset_to_line_finds_containing_line() {
    let index = index_of(
        b"aa
bbb
c",
    );
    assert_eq!(index.offset_to_line(0).unwrap(), 0);
    assert_eq!(index.offset_to_line(2).unwrap(), 0);
    assert_eq!(index.offset_to_line(3).unwrap(), 1);
    assert_eq!(index.offset_to_line(5).unwrap(), 1);
    assert_eq!(index.offset_to_line(6).unwrap(), 1);
    assert_eq!(index.offset_to_line(7).unwrap(), 2);
    assert_eq!(index.offset_to_line(8).unwrap(), 2);
}

#[test]
fn offset_out_of_range_is_error() {
    let index = index_of(b"abc");
    assert_eq!(
        index.offset_to_line(4).unwrap_err(),
        TekalError::InvalidRange
    );
    assert_eq!(
        index.offset_to_position(4).unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn offset_to_position_uses_utf16_columns() {
    // "a😀b"：6 字节，UTF-16 列共 4（emoji 占 2）。
    let index = index_of("a😀b".as_bytes());
    assert_eq!(index.offset_to_position(0).unwrap(), Position::new(0, 0));
    assert_eq!(index.offset_to_position(1).unwrap(), Position::new(0, 1));
    assert_eq!(index.offset_to_position(5).unwrap(), Position::new(0, 3));
    assert_eq!(index.offset_to_position(6).unwrap(), Position::new(0, 4));
}

#[test]
fn position_to_offset_round_trips() {
    let index = index_of(
        "a😀b
xy"
        .as_bytes(),
    );
    assert_eq!(index.position_to_offset(Position::new(0, 0)).unwrap(), 0);
    assert_eq!(index.position_to_offset(Position::new(0, 1)).unwrap(), 1);
    assert_eq!(index.position_to_offset(Position::new(0, 3)).unwrap(), 5);
    assert_eq!(index.position_to_offset(Position::new(0, 4)).unwrap(), 6);
    assert_eq!(index.position_to_offset(Position::new(1, 0)).unwrap(), 7);
    assert_eq!(index.position_to_offset(Position::new(1, 2)).unwrap(), 9);
}

#[test]
fn position_inside_multibyte_char_is_error() {
    let index = index_of("a😀b".as_bytes());
    // 第 2 个 UTF-16 码元落在 emoji 内部。
    assert_eq!(
        index.position_to_offset(Position::new(0, 2)).unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn position_past_line_end_is_error() {
    let index = index_of(
        "ab
cd"
        .as_bytes(),
    );
    assert_eq!(
        index.position_to_offset(Position::new(0, 3)).unwrap_err(),
        TekalError::InvalidRange
    );
    assert_eq!(
        index.position_to_offset(Position::new(5, 0)).unwrap_err(),
        TekalError::InvalidRange
    );
}

#[test]
fn position_equal_to_line_length_maps_to_line_end() {
    let index = index_of(
        "ab
cd"
        .as_bytes(),
    );
    assert_eq!(index.position_to_offset(Position::new(0, 2)).unwrap(), 2);
    assert_eq!(index.position_to_offset(Position::new(1, 2)).unwrap(), 5);
}

#[test]
fn rebuild_replaces_content() {
    let buf = Buffer::from_bytes(
        b"a
b"
        .to_vec(),
    );
    let mut index = LineIndex::build(&buf);
    assert_eq!(index.line_count(), 2);
    let other = Buffer::from_bytes(b"x\r\ny\r\nz".to_vec());
    index.rebuild(&other);
    assert_eq!(index.line_count(), 3);
    assert_eq!(index.line_span(0).unwrap(), 0..3);
    assert_eq!(index.offset_to_line(4).unwrap(), 1);
}

#[test]
fn many_lines_are_indexed_correctly() {
    let mut content = Vec::new();
    for i in 0..2500 {
        content.extend_from_slice(format!("line{}\n", i).as_bytes());
    }
    let buf = Buffer::from_bytes(content.clone());
    let index = LineIndex::build(&buf);
    // 2500 行带行尾符 + 1 个空的末尾行。
    assert_eq!(index.line_count(), 2501);
    assert_eq!(index.line_text(&buf, 1023).unwrap(), b"line1023".to_vec());
    assert_eq!(index.line_text(&buf, 2048).unwrap(), b"line2048".to_vec());
    let off = content.len() as u64 - 1;
    assert_eq!(index.offset_to_line(off).unwrap(), 2499);
    assert_eq!(index.offset_to_line(content.len() as u64).unwrap(), 2500);
}

#[test]
fn eol_bytes_match_each_variant() {
    assert_eq!(Eol::Lf.as_bytes(), b"\n");
    assert_eq!(Eol::Cr.as_bytes(), b"\r");
    assert_eq!(Eol::CrLf.as_bytes(), b"\r\n");
    assert_eq!(Eol::detect(b"a\nb"), Eol::Lf);
    assert_eq!(Eol::detect(b"a\rb"), Eol::Cr);
    assert_eq!(Eol::detect(b"a\r\nb"), Eol::CrLf);
    assert_eq!(Eol::default(), Eol::Lf);
}
