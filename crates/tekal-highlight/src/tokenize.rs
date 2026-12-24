//! 词法级（lexical）语法高亮。
//!
//! 这是一个**轻量词法分析器**，不做完整语法解析：它按行扫描文本，
//! 识别注释、字符串、关键字、数字、标识符与符号，并给出样式类别。
//! 块注释可以跨行（在同一次 `highlight_lines` 调用内保持状态），
//! 字符串不跨行（除块注释外）。

use tekal_core::position::{Offset, Span};

use crate::lang::LanguageDef;

/// 样式类别。
///
/// 类别编号是**稳定契约**，主题令牌按此编号对应语义：
///
/// | 编号 | 类别 | 含义 |
/// | --- | --- | --- |
/// | 0 | Plain | 普通文本 |
/// | 1 | Keyword | 关键字 |
/// | 2 | Type | 类型名（首字母大写的标识符） |
/// | 3 | Function | 函数名（紧跟 `(` 的标识符） |
/// | 4 | String | 字符串 |
/// | 5 | Number | 数字 |
/// | 6 | Comment | 注释 |
/// | 7 | Operator | 运算符 |
/// | 8 | Punctuation | 标点 |
/// | 9 | Constant | 常量（全大写标识符） |
/// | 10 | Property | 属性（成员访问 `obj.name`） |
/// | 11 | Tag | 标签（HTML / XML） |
/// | 12 | Attribute | 属性名（HTML / XML） |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StyleClass {
    /// 样式类别编号。
    pub id: u16,
}

impl StyleClass {
    /// 普通文本。
    pub const PLAIN: StyleClass = StyleClass { id: 0 };
    /// 关键字。
    pub const KEYWORD: StyleClass = StyleClass { id: 1 };
    /// 类型名。
    pub const TYPE: StyleClass = StyleClass { id: 2 };
    /// 函数名。
    pub const FUNCTION: StyleClass = StyleClass { id: 3 };
    /// 字符串。
    pub const STRING: StyleClass = StyleClass { id: 4 };
    /// 数字。
    pub const NUMBER: StyleClass = StyleClass { id: 5 };
    /// 注释。
    pub const COMMENT: StyleClass = StyleClass { id: 6 };
    /// 运算符。
    pub const OPERATOR: StyleClass = StyleClass { id: 7 };
    /// 标点。
    pub const PUNCTUATION: StyleClass = StyleClass { id: 8 };
    /// 常量。
    pub const CONSTANT: StyleClass = StyleClass { id: 9 };
    /// 属性。
    pub const PROPERTY: StyleClass = StyleClass { id: 10 };
    /// 标签。
    pub const TAG: StyleClass = StyleClass { id: 11 };
    /// 属性名。
    pub const ATTRIBUTE: StyleClass = StyleClass { id: 12 };
}

/// 一个高亮片段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// 片段区间：**行内相对**的字节偏移（`[start, end)`）。
    pub range: Span,
    /// 样式类别。
    pub class: StyleClass,
}

/// 对若干行做词法级高亮。
///
/// 返回值与输入行一一对应（`result.len() == lines.len()`）。
/// 块注释状态在调用内部跨行延续，因此多行块注释的每一行都会被标注为注释。
///
/// 约定：
/// - 关键字只在**整词**匹配时成立（`let` 是关键字，`letter` 不是）；
/// - 紧跟 `(` 的标识符标记为函数；
/// - 字符串支持反斜杠转义；行尾未闭合的字符串到行尾结束，不跨行延续；
/// - Rust 生命周期（如 `'a`、`'static`）按普通文本处理，闭合的字符字面量仍按字符串处理；
/// - 块注释起止标记为空时，该语言定义中的块注释规则会被忽略。
pub fn highlight_lines(lines: &[&str], lang: &LanguageDef) -> Vec<Vec<Token>> {
    let mut result: Vec<Vec<Token>> = Vec::with_capacity(lines.len());
    let markup = matches!(lang.name, "HTML" | "XML");
    // 空标记会匹配零长度子串，使 cursor 无法前进。自定义语言定义允许出现这种
    // 值，因此在进入扫描前将其视为未配置块注释。
    let block_comment = lang
        .block_comment
        .filter(|(open, close)| !open.is_empty() && !close.is_empty());
    let mut in_block_comment = false;
    for line in lines {
        let bytes = line.as_bytes();
        let mut tokens: Vec<Token> = Vec::new();
        let mut cursor = 0usize;
        let mut in_tag = false;
        let mut previous_cursor = None;
        while cursor < bytes.len() {
            if let Some(previous) = previous_cursor {
                debug_assert!(
                    cursor > previous,
                    "tokenizer cursor 必须在每轮扫描中前进：{previous} -> {cursor}"
                );
            }
            previous_cursor = Some(cursor);

            // 1. 处于块注释之中
            if in_block_comment {
                let Some((_, close)) = block_comment else {
                    break;
                };
                match find_bytes(&bytes[cursor..], close.as_bytes()) {
                    Some(position) => {
                        let end = cursor + position + close.len();
                        push_token(&mut tokens, cursor, end, StyleClass::COMMENT);
                        cursor = end;
                        in_block_comment = false;
                    }
                    None => {
                        push_token(&mut tokens, cursor, bytes.len(), StyleClass::COMMENT);
                        cursor = bytes.len();
                    }
                }
                continue;
            }

            // 2. 块注释开始
            if let Some((open, close)) = block_comment {
                if bytes[cursor..].starts_with(open.as_bytes()) {
                    let body = cursor + open.len();
                    match find_bytes(&bytes[body..], close.as_bytes()) {
                        Some(position) => {
                            let end = body + position + close.len();
                            push_token(&mut tokens, cursor, end, StyleClass::COMMENT);
                            cursor = end;
                        }
                        None => {
                            push_token(&mut tokens, cursor, bytes.len(), StyleClass::COMMENT);
                            cursor = bytes.len();
                            in_block_comment = true;
                        }
                    }
                    continue;
                }
            }

            // 3. 行注释
            if let Some(marker) = lang.line_comment {
                if bytes[cursor..].starts_with(marker.as_bytes()) {
                    push_token(&mut tokens, cursor, bytes.len(), StyleClass::COMMENT);
                    cursor = bytes.len();
                    continue;
                }
            }

            let (character, width) = decode_char(bytes, cursor);

            // 4. HTML / XML 标签
            if markup && character == '<' {
                let next = bytes.get(cursor + 1).copied();
                if matches!(next, Some(value) if value.is_ascii_alphabetic() || value == b'/' || value == b'!' || value == b'?')
                {
                    push_token(&mut tokens, cursor, cursor + 1, StyleClass::PUNCTUATION);
                    cursor += 1;
                    in_tag = true;
                    continue;
                }
            }
            if markup && in_tag && character == '>' {
                push_token(&mut tokens, cursor, cursor + 1, StyleClass::PUNCTUATION);
                cursor += 1;
                in_tag = false;
                continue;
            }

            // 5. 字符串
            if lang.name == "Rust" && character == '\'' {
                if let Some(end) = rust_char_literal_end(bytes, cursor) {
                    push_token(&mut tokens, cursor, end, StyleClass::STRING);
                    cursor = end;
                    continue;
                }
                if let Some(end) = rust_lifetime_end(bytes, cursor) {
                    push_token(&mut tokens, cursor, end, StyleClass::PLAIN);
                    cursor = end;
                    continue;
                }
            }
            if lang.string_delims.contains(&character) {
                let start = cursor;
                let mut index = cursor + width;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        // 转义：跳过被转义的字符（行尾未闭合时到行尾结束）
                        index = (index + 2).min(bytes.len());
                        continue;
                    }
                    let (inner, inner_width) = decode_char(bytes, index);
                    index += inner_width;
                    if lang.string_delims.contains(&inner) {
                        break;
                    }
                }
                push_token(&mut tokens, start, index, StyleClass::STRING);
                cursor = index;
                continue;
            }

            // 6. 数字
            if character.is_ascii_digit() {
                let start = cursor;
                let mut index = cursor;
                if character == '0'
                    && bytes.get(index + 1).is_some_and(|value| {
                        matches!(value, b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
                    })
                {
                    index += 2;
                    while index < bytes.len()
                        && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
                    {
                        index += 1;
                    }
                } else {
                    while index < bytes.len()
                        && (bytes[index].is_ascii_digit() || bytes[index] == b'_')
                    {
                        index += 1;
                    }
                    if index + 1 < bytes.len()
                        && bytes[index] == b'.'
                        && bytes[index + 1].is_ascii_digit()
                    {
                        index += 1;
                        while index < bytes.len() && bytes[index].is_ascii_digit() {
                            index += 1;
                        }
                    }
                    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
                        let mut exponent = index + 1;
                        if exponent < bytes.len()
                            && (bytes[exponent] == b'+' || bytes[exponent] == b'-')
                        {
                            exponent += 1;
                        }
                        if exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
                            index = exponent;
                            while index < bytes.len() && bytes[index].is_ascii_digit() {
                                index += 1;
                            }
                        }
                    }
                }
                push_token(&mut tokens, start, index, StyleClass::NUMBER);
                cursor = index;
                continue;
            }

            // 7. 标识符 / 关键字
            if character.is_alphabetic() || character == '_' {
                let start = cursor;
                let mut index = cursor;
                while index < bytes.len() {
                    let (inner, inner_width) = decode_char(bytes, index);
                    if inner.is_alphanumeric() || inner == '_' {
                        index += inner_width;
                    } else {
                        break;
                    }
                }
                let word = &line[start..index];
                let class = classify_word(word, lang, bytes, start, index, in_tag);
                push_token(&mut tokens, start, index, class);
                cursor = index;
                continue;
            }

            // 8. 运算符 / 标点 / 普通文本
            let class = if is_operator(character) {
                StyleClass::OPERATOR
            } else if is_punctuation(character) {
                StyleClass::PUNCTUATION
            } else {
                StyleClass::PLAIN
            };
            push_token(&mut tokens, cursor, cursor + width, class);
            cursor += width;
        }
        result.push(tokens);
    }
    result
}

/// 返回 Rust 字符字面量的结束偏移；不是完整字符字面量时返回 `None`。
fn rust_char_literal_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'\'') {
        return None;
    }

    let mut index = start + 1;
    if bytes.get(index) == Some(&b'\\') {
        index += 1;
        let escape = *bytes.get(index)?;
        index += 1;
        match escape {
            b'n' | b'r' | b't' | b'\\' | b'\'' | b'"' | b'0' => {}
            b'x' => {
                for _ in 0..2 {
                    if !bytes.get(index)?.is_ascii_hexdigit() {
                        return None;
                    }
                    index += 1;
                }
            }
            b'u' => {
                if bytes.get(index) != Some(&b'{') {
                    return None;
                }
                index += 1;
                let digits_start = index;
                while bytes
                    .get(index)
                    .is_some_and(|value| value.is_ascii_hexdigit())
                {
                    index += 1;
                    if index - digits_start > 6 {
                        return None;
                    }
                }
                if index == digits_start || bytes.get(index) != Some(&b'}') {
                    return None;
                }
                index += 1;
            }
            _ => return None,
        }
    } else {
        if index >= bytes.len() {
            return None;
        }
        let (inner, width) = decode_char(bytes, index);
        if inner == '\'' {
            return None;
        }
        index += width;
    }

    (bytes.get(index) == Some(&b'\'')).then_some(index + 1)
}

/// 返回 Rust 生命周期的结束偏移；不是生命周期时返回 `None`。
fn rust_lifetime_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'\'') {
        return None;
    }

    let mut index = start + 1;
    if index >= bytes.len() {
        return None;
    }
    let (first, width) = decode_char(bytes, index);
    if first != '_' && !first.is_alphabetic() {
        return None;
    }
    index += width;
    while index < bytes.len() {
        let (inner, inner_width) = decode_char(bytes, index);
        if inner.is_alphanumeric() || inner == '_' {
            index += inner_width;
        } else {
            break;
        }
    }
    Some(index)
}

/// 判定一个标识符的样式类别。
fn classify_word(
    word: &str,
    lang: &LanguageDef,
    bytes: &[u8],
    start: usize,
    end: usize,
    in_tag: bool,
) -> StyleClass {
    // 关键字必须是整词匹配。
    if lang.keywords.contains(&word) {
        return StyleClass::KEYWORD;
    }
    if in_tag {
        // 标签内部：后面跟着 '=' 的是属性名，否则是标签名。
        let mut index = end;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        return if index < bytes.len() && bytes[index] == b'=' {
            StyleClass::ATTRIBUTE
        } else {
            StyleClass::TAG
        };
    }
    // 紧跟 '(' 的标识符是函数名。
    if end < bytes.len() && bytes[end] == b'(' {
        return StyleClass::FUNCTION;
    }
    // 全大写的标识符是常量。
    if is_constant(word) {
        return StyleClass::CONSTANT;
    }
    // 成员访问的属性。
    if preceded_by_dot(bytes, start) {
        return StyleClass::PROPERTY;
    }
    // 首字母大写的标识符按类型名处理。
    if word.chars().next().is_some_and(|c| c.is_uppercase()) {
        return StyleClass::TYPE;
    }
    StyleClass::PLAIN
}

/// 是否为「全大写」的常量名（至少两个字符且含字母）。
fn is_constant(word: &str) -> bool {
    let mut letters = 0usize;
    let mut total = 0usize;
    for c in word.chars() {
        total += 1;
        if c.is_alphabetic() {
            letters += 1;
            if !c.is_uppercase() {
                return false;
            }
        } else if !c.is_ascii_digit() && c != '_' {
            return false;
        }
    }
    total >= 2 && letters > 0
}

/// 标识符之前（忽略空白）是否是 `.`，即成员访问。
fn preceded_by_dot(bytes: &[u8], start: usize) -> bool {
    let mut index = start;
    while index > 0 {
        let byte = bytes[index - 1];
        if byte.is_ascii_whitespace() {
            index -= 1;
            continue;
        }
        return byte == b'.';
    }
    false
}

/// 是否为运算符字符。
fn is_operator(c: char) -> bool {
    matches!(
        c,
        '+' | '-'
            | '*'
            | '/'
            | '%'
            | '='
            | '<'
            | '>'
            | '!'
            | '&'
            | '|'
            | '^'
            | '~'
            | '?'
            | '@'
            | '$'
    )
}

/// 是否为标点字符。
fn is_punctuation(c: char) -> bool {
    matches!(
        c,
        '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | ':' | '.' | '#' | '\\'
    )
}

/// 追加一个片段（长度为 0 的片段会被忽略）。
fn push_token(tokens: &mut Vec<Token>, start: usize, end: usize, class: StyleClass) {
    if end > start {
        tokens.push(Token {
            range: Span::new(start as Offset, end as Offset),
            class,
        });
    }
}

/// 在字节串中查找子串位置。
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// 从字节偏移处解码一个字符，返回（字符，字节宽度）。
///
/// 非法 UTF-8 按单字节处理，保证不会 panic。
fn decode_char(bytes: &[u8], index: usize) -> (char, usize) {
    let first = bytes[index];
    if first < 0x80 {
        return (first as char, 1);
    }
    let width = if first & 0xE0 == 0xC0 {
        2
    } else if first & 0xF0 == 0xE0 {
        3
    } else if first & 0xF8 == 0xF0 {
        4
    } else {
        1
    };
    let end = (index + width).min(bytes.len());
    match std::str::from_utf8(&bytes[index..end])
        .ok()
        .and_then(|text| text.chars().next())
    {
        Some(c) => (c, end - index),
        None => (char::REPLACEMENT_CHARACTER, 1),
    }
}
