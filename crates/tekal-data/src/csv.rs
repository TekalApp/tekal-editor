//! CSV 解析与序列化。
//!
//! 解析遵循 RFC 4180 风格，并额外支持：
//!
//! - 自定义分隔符、引用字符与转义字符；
//! - 引用字段内可嵌入记录分隔符（此时一条记录跨多个物理行）；
//! - 引用字段前的前导空白裁剪；
//! - `record_sep` 指定记录分隔符；LF 格式同时兼容 CRLF 输入。

use tekal_core::error::{Result, TekalError};

/// 记录分隔符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordSep {
    /// LF（`\n`）。
    Lf,
    /// CR（`\r`）。
    Cr,
    /// CRLF（`\r\n`）。
    CrLf,
}

impl RecordSep {
    /// 分隔符的字节序列。
    pub fn as_bytes(&self) -> &'static [u8] {
        match self {
            RecordSep::Lf => b"\n",
            RecordSep::Cr => b"\r",
            RecordSep::CrLf => b"\r\n",
        }
    }
}

/// CSV 格式描述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvFormat {
    /// 字段分隔符。
    pub delimiter: char,
    /// 引用字符。
    pub quote: char,
    /// 转义字符；为 `Some(c)` 时，`c` 后的字符按字面量处理。
    /// 若 `c` 与 `quote` 或 `delimiter` 相同，则不启用独立转义语义，引用字符按双写规则转义。
    pub escape: Option<char>,
    /// 记录分隔符。
    pub record_sep: RecordSep,
    /// 首行是否为表头。该标记仅供调用方参考，解析结果始终包含首行记录。
    pub has_header: bool,
    /// 是否丢弃每个字段之前的空格或制表符，包括普通字段和引用字段。
    pub trim_leading_space: bool,
}

impl Default for CsvFormat {
    /// RFC 4180 默认格式：逗号分隔、双引号引用、无转义符、CRLF 换行、无表头。
    fn default() -> Self {
        CsvFormat {
            delimiter: ',',
            quote: '"',
            escape: None,
            record_sep: RecordSep::CrLf,
            has_header: false,
            trim_leading_space: false,
        }
    }
}

/// 返回启用独立转义语义的转义字符；与引用字符或分隔符冲突时返回 `None`。
fn independent_escape(format: &CsvFormat) -> Option<char> {
    format
        .escape
        .filter(|escape| *escape != format.quote && *escape != format.delimiter)
}

/// 流式 CSV 读取器：逐条产出记录，不整体载入结果。
pub struct CsvReader<'a> {
    text: &'a str,
    pos: usize,
    /// 已消费到的物理行号（0 起）。
    line: u64,
    quote: char,
    delimiter_bytes: Vec<u8>,
    quote_bytes: Vec<u8>,
    escape_bytes: Option<Vec<u8>>,
    record_sep: &'static [u8],
    trim_leading_space: bool,
    finished: bool,
}

impl<'a> CsvReader<'a> {
    /// 基于文本与格式创建读取器。
    pub fn new(text: &'a str, format: &CsvFormat) -> Self {
        CsvReader {
            text,
            pos: 0,
            line: 0,
            quote: format.quote,
            delimiter_bytes: format.delimiter.to_string().into_bytes(),
            quote_bytes: format.quote.to_string().into_bytes(),
            escape_bytes: independent_escape(format).map(|c| c.to_string().into_bytes()),
            record_sep: format.record_sep.as_bytes(),
            trim_leading_space: format.trim_leading_space,
            finished: false,
        }
    }

    /// 原始 UTF-8 字节；文本本身保证合法，游标始终停在字符边界。
    fn bytes(&self) -> &'a [u8] {
        self.text.as_bytes()
    }

    /// 读取下一条记录，返回（记录起始行号，字段列表）。
    ///
    /// 行号从 0 开始；若记录内嵌了换行，则返回记录**起始**所在的物理行号。
    /// 输入结束时返回 `None`；解析失败时返回 `Some(Err(..))`，且之后不再产出记录。
    pub fn next_record(&mut self) -> Option<Result<(u64, Vec<String>)>> {
        if self.finished {
            return None;
        }
        if self.pos >= self.bytes().len() {
            self.finished = true;
            return None;
        }
        let line_no = self.line;
        match self.read_record() {
            Ok(fields) => Some(Ok((line_no, fields))),
            Err(err) => {
                self.finished = true;
                Some(Err(err))
            }
        }
    }

    /// 读取一条完整记录。
    fn read_record(&mut self) -> Result<Vec<String>> {
        let mut fields: Vec<String> = Vec::new();
        loop {
            fields.push(self.read_field()?);
            if self.pos >= self.bytes().len() {
                break;
            }
            if self.bytes()[self.pos..].starts_with(&self.delimiter_bytes) {
                self.pos += self.delimiter_bytes.len();
                continue;
            }
            if let Some(len) = self.record_sep_len() {
                self.pos += len;
                self.line += 1;
                break;
            }
            // 理论不可达：字段读取总是停在分隔符、记录分隔符或结尾。
            return Err(TekalError::Io(
                "CSV 解析失败：字段结束后出现非法字符".to_string(),
            ));
        }
        Ok(fields)
    }

    /// 读取单个字段（自动判断是否为引用字段）。
    fn read_field(&mut self) -> Result<String> {
        if self.trim_leading_space {
            while self.pos < self.bytes().len() {
                let b = self.bytes()[self.pos];
                if b == b' ' || b == b'\t' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if self.pos < self.bytes().len() && self.bytes()[self.pos..].starts_with(&self.quote_bytes)
        {
            self.read_quoted_field()
        } else {
            self.read_plain_field()
        }
    }

    /// 读取引用字段：引用内的分隔符与换行均为字面量，`""` 表示一个字面量引用字符。
    fn read_quoted_field(&mut self) -> Result<String> {
        let mut out = String::new();
        self.pos += self.quote_bytes.len();
        loop {
            if self.pos >= self.bytes().len() {
                return Err(TekalError::Io("CSV 解析失败：引用字段未闭合".to_string()));
            }
            if let Some(escape) = &self.escape_bytes {
                if self.bytes()[self.pos..].starts_with(escape) {
                    self.pos += escape.len();
                    if self.pos >= self.bytes().len() {
                        return Err(TekalError::Io(
                            "CSV 解析失败：转义符后缺少被转义字符".to_string(),
                        ));
                    }
                    let ch = self.next_char();
                    out.push(ch);
                    continue;
                }
            }
            if self.bytes()[self.pos..].starts_with(&self.quote_bytes) {
                let after = self.pos + self.quote_bytes.len();
                if self.bytes()[after..].starts_with(&self.quote_bytes) {
                    // 双写引用："" 表示一个字面量引用字符。
                    out.push(self.quote);
                    self.pos = after + self.quote_bytes.len();
                    continue;
                }
                self.pos = after;
                // 引用结束后只允许空白，随后必须是分隔符、记录分隔符或结尾。
                while self.pos < self.bytes().len() {
                    let b = self.bytes()[self.pos];
                    if b == b' ' || b == b'\t' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                if self.pos < self.bytes().len() {
                    let rest = &self.bytes()[self.pos..];
                    if !rest.starts_with(&self.delimiter_bytes) && self.record_sep_len().is_none() {
                        return Err(TekalError::Io(
                            "CSV 解析失败：引用字段结束后出现非法字符".to_string(),
                        ));
                    }
                }
                return Ok(out);
            }
            let b = self.bytes()[self.pos];
            if b == b'\r' {
                if self.pos + 1 < self.bytes().len() && self.bytes()[self.pos + 1] == b'\n' {
                    out.push_str("\r\n");
                    self.pos += 2;
                } else {
                    out.push('\r');
                    self.pos += 1;
                }
                self.line += 1;
                continue;
            }
            if b == b'\n' {
                out.push('\n');
                self.pos += 1;
                self.line += 1;
                continue;
            }
            let ch = self.next_char();
            out.push(ch);
        }
    }

    /// 读取普通字段：读到分隔符、记录分隔符或结尾为止。
    fn read_plain_field(&mut self) -> Result<String> {
        let mut out = String::new();
        loop {
            if self.pos >= self.bytes().len() {
                break;
            }
            if let Some(escape) = &self.escape_bytes {
                if self.bytes()[self.pos..].starts_with(escape) {
                    self.pos += escape.len();
                    if self.pos >= self.bytes().len() {
                        return Err(TekalError::Io(
                            "CSV 解析失败：转义符后缺少被转义字符".to_string(),
                        ));
                    }
                    let ch = self.next_char();
                    out.push(ch);
                    continue;
                }
            }
            if self.bytes()[self.pos..].starts_with(&self.delimiter_bytes) {
                break;
            }
            if self.record_sep_len().is_some() {
                break;
            }
            let ch = self.next_char();
            out.push(ch);
        }
        Ok(out)
    }

    /// 若当前位置是记录分隔符，返回其字节长度。
    fn record_sep_len(&self) -> Option<usize> {
        let rest = &self.bytes()[self.pos..];
        if rest.starts_with(self.record_sep) {
            return Some(self.record_sep.len());
        }
        // LF 格式下兼容 CRLF 输入。
        if matches!(self.record_sep, b"\n") && rest.starts_with(b"\r\n") {
            return Some(2);
        }
        None
    }

    /// 读取下一个 Unicode 字符并前移游标。
    fn next_char(&mut self) -> char {
        if let Some(ch) = self.text[self.pos..].chars().next() {
            self.pos += ch.len_utf8();
            ch
        } else {
            '\u{FFFD}'
        }
    }
}

/// 一次性解析 CSV（仅用于中小文件）。
///
/// 返回全部记录（含表头行）；`format.has_header` 仅作为调用方提示。
pub fn parse(text: &str, format: &CsvFormat) -> Result<Vec<Vec<String>>> {
    let mut reader = CsvReader::new(text, format);
    let mut rows: Vec<Vec<String>> = Vec::new();
    while let Some(record) = reader.next_record() {
        rows.push(record?.1);
    }
    Ok(rows)
}

/// 判断字段是否需要加引号。
fn needs_quote(field: &str, format: &CsvFormat) -> bool {
    if field.contains(format.delimiter) || field.contains(format.quote) {
        return true;
    }
    if independent_escape(format).is_some_and(|escape| field.contains(escape)) {
        return true;
    }
    if field.contains('\n') || field.contains('\r') {
        return true;
    }
    // 前导或尾随空白需要引用保护，否则可能被读取端裁剪。
    field.trim().len() != field.len()
}

/// 写入单个字段，并按格式转义需要保护的内容。
fn write_field(field: &str, format: &CsvFormat, out: &mut String) {
    if !needs_quote(field, format) {
        out.push_str(field);
        return;
    }

    out.push(format.quote);
    match independent_escape(format) {
        Some(escape) => {
            for ch in field.chars() {
                if ch == escape || ch == format.quote || ch == format.delimiter {
                    out.push(escape);
                }
                out.push(ch);
            }
        }
        // 无独立转义符时，引用字符统一采用双写规则。
        _ => {
            for ch in field.chars() {
                out.push(ch);
                if ch == format.quote {
                    out.push(ch);
                }
            }
        }
    }
    out.push(format.quote);
}

/// 序列化为 CSV 文本（记录之间使用格式指定的分隔符，末尾不追加分隔符）。
pub fn write(rows: &[Vec<String>], format: &CsvFormat) -> String {
    let mut out = String::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            // 记录分隔符固定为 ASCII 字节，直接按 UTF-8 还原为字符串。
            let sep = std::str::from_utf8(format.record_sep.as_bytes()).unwrap_or("\n");
            out.push_str(sep);
        }
        for (field_index, field) in row.iter().enumerate() {
            if field_index > 0 {
                out.push(format.delimiter);
            }
            write_field(field, format, &mut out);
        }
    }
    out
}
