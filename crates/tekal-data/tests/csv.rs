//! CSV 解析与序列化测试。

use tekal_data::csv::{parse, write, CsvFormat, CsvReader, RecordSep};
use tekal_data::TekalError;

fn format_default() -> CsvFormat {
    CsvFormat::default()
}

fn format_lf() -> CsvFormat {
    CsvFormat {
        record_sep: RecordSep::Lf,
        ..CsvFormat::default()
    }
}

fn rows(values: &[&[&str]]) -> Vec<Vec<String>> {
    values
        .iter()
        .map(|row| row.iter().map(|v| v.to_string()).collect())
        .collect()
}

#[test]
fn default_uses_rfc4180_crlf_record_separator() {
    let format = CsvFormat::default();
    assert_eq!(format.record_sep, RecordSep::CrLf);

    let data = rows(&[&["a", "b"], &["c", "d"]]);
    let text = write(&data, &format);
    assert_eq!(text, "a,b\r\nc,d");
    assert_eq!(parse(&text, &format).expect("解析失败"), data);
}

#[test]
fn parses_simple_rows() {
    let text = "a,b,c\n1,2,3\n";
    let parsed = parse(text, &format_lf()).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b", "c"], &["1", "2", "3"]]));
}

#[test]
fn parses_quoted_field_with_delimiter() {
    let text = "a,\"b,c\",d\n";
    let parsed = parse(text, &format_lf()).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b,c", "d"]]));
}

#[test]
fn parses_embedded_newline_in_quoted_field() {
    let text = "a,\"b\nc\",d\n";
    let parsed = parse(text, &format_lf()).expect("解析失败");
    // 引用字段内的换行属于字段内容，整条记录仍然只有一条。
    assert_eq!(parsed, rows(&[&["a", "b\nc", "d"]]));
    assert_eq!(parsed.len(), 1);
}

#[test]
fn reports_record_start_line_for_embedded_newline() {
    let text = "a,\"b\nc\",d\ne,f\n";
    let mut reader = CsvReader::new(text, &format_lf());
    let first = reader.next_record().expect("应有记录").expect("解析失败");
    assert_eq!(first.0, 0);
    let second = reader.next_record().expect("应有记录").expect("解析失败");
    // 第一条记录跨越两个物理行，第二条记录从第 2 行（0 起）开始。
    assert_eq!(second.0, 2);
    assert_eq!(second.1, vec!["e".to_string(), "f".to_string()]);
    assert!(reader.next_record().is_none());
}

#[test]
fn parses_doubled_quotes() {
    let text = "a,\"b\"\"c\",d\n";
    let parsed = parse(text, &format_lf()).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b\"c", "d"]]));
}

#[test]
fn parses_escaped_quote() {
    let mut format = format_lf();
    format.escape = Some('\\');
    let text = "a,\"b\\\"c\",d\n";
    let parsed = parse(text, &format).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b\"c", "d"]]));
}

#[test]
fn parses_ragged_rows() {
    let text = "a,b,c\n1,2\n3,4,5,6\n";
    let parsed = parse(text, &format_lf()).expect("解析失败");
    assert_eq!(
        parsed,
        rows(&[&["a", "b", "c"], &["1", "2"], &["3", "4", "5", "6"]])
    );
}

#[test]
fn parses_empty_fields() {
    let text = "a,,b\n,,\n";
    let parsed = parse(text, &format_lf()).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "", "b"], &["", "", ""]]));
}

#[test]
fn parses_crlf_input() {
    let mut format = format_default();
    format.record_sep = RecordSep::CrLf;
    let text = "a,b\r\nc,d\r\n";
    let parsed = parse(text, &format).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b"], &["c", "d"]]));

    // 即使格式声明为 LF，也应兼容 CRLF 输入。
    let parsed_lf = parse(text, &format_lf()).expect("解析失败");
    assert_eq!(parsed_lf, rows(&[&["a", "b"], &["c", "d"]]));
}

#[test]
fn trim_leading_space_applies_to_plain_and_quoted_fields() {
    let mut format = format_lf();
    format.trim_leading_space = true;
    let parsed = parse("  a  ,\t b ,\t\"c\" \t, \t ,d\n", &format).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a  ", "b ", "c", "", "d"]]));

    // 未开启裁剪时，前导空白属于字段内容。
    let parsed_raw = parse("a, \"b\" ,c\n", &format_lf()).expect("解析失败");
    assert_eq!(parsed_raw, rows(&[&["a", " \"b\" ", "c"]]));
}

#[test]
fn unterminated_quote_returns_error() {
    let result = parse("a,\"b\n", &format_lf());
    match result {
        Err(TekalError::Io(message)) => {
            assert!(message.contains("引用字段"), "错误信息: {message}")
        }
        other => panic!("期望引用字段未闭合错误，实际: {other:?}"),
    }
}

#[test]
fn reader_returns_none_at_end_of_input() {
    let mut reader = CsvReader::new("", &format_default());
    assert!(reader.next_record().is_none());

    let mut reader = CsvReader::new("a,b\n", &format_lf());
    assert!(reader.next_record().expect("应有记录").is_ok());
    // 末尾的换行不应产生空记录。
    assert!(reader.next_record().is_none());
}

#[test]
fn write_quotes_fields_when_needed() {
    let format = format_lf();
    let text = write(
        &rows(&[
            &[
                "plain",
                "with,comma",
                "with\"quote",
                " leading",
                "trailing ",
            ],
            &["multi\nline"],
        ]),
        &format,
    );
    assert_eq!(
        text,
        "plain,\"with,comma\",\"with\"\"quote\",\" leading\",\"trailing \"\n\"multi\nline\""
    );
}

#[test]
fn write_escapes_escape_quote_and_delimiter() {
    let mut format = format_lf();
    format.escape = Some('\\');
    let data = rows(&[&["plain", "a\\b", "a\"b", "a,b", "\\"]]);
    let text = write(&data, &format);
    assert_eq!(text, r#"plain,"a\\b","a\"b","a\,b","\\""#);
    assert_eq!(parse(&text, &format).expect("解析失败"), data);

    let tricky = rows(&[&["\\", "\\\\", "\\\"", "\\,", "\\n", "end\\\""]]);
    let text = write(&tricky, &format);
    assert_eq!(parse(&text, &format).expect("解析失败"), tricky);
}

#[test]
fn escape_equal_to_quote_uses_doubled_quotes() {
    let mut format = format_lf();
    format.escape = Some(format.quote);
    let data = rows(&[&["a\"b", "\"", "a,b", "a\\b"]]);
    let text = write(&data, &format);
    assert_eq!(text, r#""a""b","""","a,b",a\b"#);
    assert_eq!(parse(&text, &format).expect("解析失败"), data);
}

#[test]
fn escape_equal_to_delimiter_round_trips() {
    let format = CsvFormat {
        escape: Some(','),
        ..CsvFormat::default()
    };

    let simple = rows(&[&["a", "b"]]);
    let text = write(&simple, &format);
    assert_eq!(parse(&text, &format).expect("解析失败"), simple);

    let data = rows(&[&["a,b", "with\"quote", ",", "plain"]]);
    let text = write(&data, &format);
    assert_eq!(parse(&text, &format).expect("解析失败"), data);
}

#[test]
fn round_trips_rfc4180_rows() {
    let format = format_default();
    let data = rows(&[
        &["a", "b", "c"],
        &["with,comma", "with\"quote", "with\nnewline"],
        &["", " leading space", "trailing space "],
        &["普通中文", "emoji🙂", "tab\tvalue"],
    ]);
    let text = write(&data, &format);
    let parsed = parse(&text, &format).expect("解析失败");
    assert_eq!(parsed, data);
}

#[test]
fn parses_text_without_trailing_newline() {
    let parsed = parse("a,b", &format_default()).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b"]]));
}

#[test]
fn round_trips_with_crlf_record_separator() {
    let mut format = format_default();
    format.record_sep = RecordSep::CrLf;
    let data = rows(&[&["a", "b"], &["c", "d"]]);
    let text = write(&data, &format);
    assert!(text.contains("\r\n"), "应使用 CRLF 分隔记录");
    assert_eq!(parse(&text, &format).expect("解析失败"), data);
}

#[test]
fn supports_custom_delimiter_and_quote() {
    let mut format = format_lf();
    format.delimiter = ';';
    format.quote = '\'';
    let text = "a;'b;c';d\n";
    let parsed = parse(text, &format).expect("解析失败");
    assert_eq!(parsed, rows(&[&["a", "b;c", "d"]]));
}

#[test]
fn parses_long_unicode_field() {
    let field = "汉🙂".repeat(4096);
    let text = format!("{field},tail\n");
    let parsed = parse(&text, &format_lf()).expect("解析失败");
    assert_eq!(parsed, rows(&[&[field.as_str(), "tail"]]));
}

#[test]
fn round_trips_multibyte_delimiter_quote_and_escape() {
    let mut format = format_lf();
    format.delimiter = '、';
    format.quote = '「';
    format.escape = Some('＼');
    let data = rows(&[&["普通文本", "含、分隔符", "含「引用符", "含＼转义符", "🙂"]]);
    let text = write(&data, &format);
    assert_eq!(parse(&text, &format).expect("解析失败"), data);
}
