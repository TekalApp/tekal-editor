//! 词法级高亮的行为测试。

use tekal_highlight::{highlight_lines, language_for_name, LanguageDef, StyleClass, Token};

/// 找到与 `needle` 完全对应的片段，并返回它的样式类别。
fn class_of(tokens: &[Token], line: &str, needle: &str) -> StyleClass {
    let offset = line
        .find(needle)
        .unwrap_or_else(|| panic!("行中找不到 {needle}"));
    tokens
        .iter()
        .find(|token| {
            token.range.start as usize == offset
                && token.range.end as usize == offset + needle.len()
        })
        .map(|token| token.class)
        .unwrap_or_else(|| panic!("{needle} 没有对应的片段"))
}

#[test]
fn rust_code_produces_expected_classes() {
    let code = "fn main() {\n    let x = 42; // note\n    let s = \"hi\";\n}";
    let lines: Vec<&str> = code.lines().collect();
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);

    assert_eq!(highlighted.len(), lines.len());

    // 关键字
    assert_eq!(
        class_of(&highlighted[0], lines[0], "fn"),
        StyleClass::KEYWORD
    );
    assert_eq!(
        class_of(&highlighted[1], lines[1], "let"),
        StyleClass::KEYWORD
    );
    // 函数名（紧跟左括号）
    assert_eq!(
        class_of(&highlighted[0], lines[0], "main"),
        StyleClass::FUNCTION
    );
    // 数字
    assert_eq!(
        class_of(&highlighted[1], lines[1], "42"),
        StyleClass::NUMBER
    );
    // 行注释
    assert_eq!(
        class_of(&highlighted[1], lines[1], "// note"),
        StyleClass::COMMENT
    );
    // 字符串
    assert_eq!(
        class_of(&highlighted[2], lines[2], "\"hi\""),
        StyleClass::STRING
    );
}

#[test]
fn style_class_ids_are_stable() {
    assert_eq!(StyleClass::PLAIN.id, 0);
    assert_eq!(StyleClass::KEYWORD.id, 1);
    assert_eq!(StyleClass::TYPE.id, 2);
    assert_eq!(StyleClass::FUNCTION.id, 3);
    assert_eq!(StyleClass::STRING.id, 4);
    assert_eq!(StyleClass::NUMBER.id, 5);
    assert_eq!(StyleClass::COMMENT.id, 6);
    assert_eq!(StyleClass::OPERATOR.id, 7);
    assert_eq!(StyleClass::PUNCTUATION.id, 8);
    assert_eq!(StyleClass::CONSTANT.id, 9);
    assert_eq!(StyleClass::PROPERTY.id, 10);
    assert_eq!(StyleClass::TAG.id, 11);
    assert_eq!(StyleClass::ATTRIBUTE.id, 12);
}

#[test]
fn block_comment_spanning_three_lines_is_tagged() {
    let lines = vec!["/* 第一行", "第二行", "第三行 */"];
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);

    assert_eq!(highlighted.len(), 3);
    for (index, tokens) in highlighted.iter().enumerate() {
        assert!(
            tokens
                .iter()
                .any(|token| token.class == StyleClass::COMMENT),
            "第 {index} 行应当包含注释片段"
        );
    }
    // 注释之后的状态被重置，后续内容不再算注释。
    let after = vec!["/* 注释 */ let x = 1;"];
    let highlighted = highlight_lines(&after, rust);
    assert_eq!(
        class_of(&highlighted[0], after[0], "let"),
        StyleClass::KEYWORD
    );
}

#[test]
fn keyword_must_match_whole_word() {
    let lines = vec!["let letter = 1;"];
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);
    assert_eq!(
        class_of(&highlighted[0], lines[0], "let"),
        StyleClass::KEYWORD
    );
    assert_eq!(
        class_of(&highlighted[0], lines[0], "letter"),
        StyleClass::PLAIN
    );
}

#[test]
fn constants_types_and_properties_are_distinguished() {
    let lines = vec!["let MAX_SIZE = 1; let value = obj.field; let x: MyType = y;"];
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);
    assert_eq!(
        class_of(&highlighted[0], lines[0], "MAX_SIZE"),
        StyleClass::CONSTANT
    );
    assert_eq!(
        class_of(&highlighted[0], lines[0], "MyType"),
        StyleClass::TYPE
    );
    assert_eq!(
        class_of(&highlighted[0], lines[0], "field"),
        StyleClass::PROPERTY
    );
}

#[test]
fn unterminated_string_stops_at_line_end() {
    let lines = vec!["let s = \"oops"];
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);
    assert_eq!(
        class_of(&highlighted[0], lines[0], "\"oops"),
        StyleClass::STRING
    );
    assert_eq!(highlighted.len(), 1);
}

#[test]
fn empty_input_yields_empty_output() {
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&[], rust);
    assert!(highlighted.is_empty());
}

fn language_with_block_comment(block_comment: Option<(&'static str, &'static str)>) -> LanguageDef {
    LanguageDef {
        name: "Custom",
        extensions: &[],
        line_comment: Some("//"),
        block_comment,
        keywords: &["let"],
        string_delims: &['"'],
    }
}

#[test]
fn empty_block_comment_markers_are_rejected_without_stalling() {
    for block_comment in [Some(("", "")), Some(("", "*/")), Some(("/*", ""))] {
        let language = language_with_block_comment(block_comment);
        let lines = ["let value = 1; /* note */"];
        let highlighted = highlight_lines(&lines, &language);

        assert_eq!(highlighted.len(), 1);
        assert_eq!(
            class_of(&highlighted[0], lines[0], "let"),
            StyleClass::KEYWORD,
            "空块注释标记应当被忽略：{block_comment:?}"
        );
        assert_eq!(
            class_of(&highlighted[0], lines[0], "1"),
            StyleClass::NUMBER,
            "空块注释标记不应当吞掉后续代码：{block_comment:?}"
        );
        assert!(
            highlighted[0]
                .iter()
                .all(|token| token.class != StyleClass::COMMENT),
            "空块注释标记不应当产生注释片段：{block_comment:?}"
        );
    }
}

fn assert_tokens_cover_line_without_overlap(tokens: &[Token], line: &str) {
    let mut next_offset = 0usize;
    for token in tokens {
        let start = token.range.start as usize;
        let end = token.range.end as usize;
        assert!(start >= next_offset, "片段发生重叠：{token:?}，行={line:?}");
        assert_eq!(
            start, next_offset,
            "片段之间存在空隙：{token:?}，行={line:?}"
        );
        assert!(end > start, "片段不应当为空：{token:?}，行={line:?}");
        assert!(end <= line.len(), "片段越界：{token:?}，行={line:?}");
        assert!(line.is_char_boundary(start) && line.is_char_boundary(end));
        next_offset = end;
    }
    assert_eq!(next_offset, line.len(), "行尾没有被片段覆盖：{line:?}");
}

fn next_random(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state as usize
}

#[test]
fn tokens_cover_generated_lines_without_gaps_or_overlap() {
    const LANGUAGES: &[&str] = &[
        "Rust",
        "C",
        "C++",
        "Java",
        "JavaScript",
        "TypeScript",
        "Python",
        "Go",
        "JSON",
        "YAML",
        "TOML",
        "HTML",
        "CSS",
        "Shell",
        "Markdown",
        "XML",
        "SQL",
    ];
    const ALPHABET: &[char] = &[
        'a', 'Z', '_', '0', '9', ' ', '\t', '\'', '"', '\\', '/', '*', '<', '>', '!', '=', '(',
        ')', '{', '}', '[', ']', '.', ',', ';', ':', '#', '-', '+', '&', '|', 'é', '中', '🦀',
    ];

    let mut random_state = 0x4d59_5df4_d0f3_3173;
    for name in LANGUAGES {
        let language = language_for_name(name).expect("应当存在语言定义");
        for _ in 0..128 {
            let mut lines = Vec::with_capacity(3);
            for _ in 0..3 {
                let length = next_random(&mut random_state) % 48;
                let line: String = (0..length)
                    .map(|_| ALPHABET[next_random(&mut random_state) % ALPHABET.len()])
                    .collect();
                lines.push(line);
            }
            let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let highlighted = highlight_lines(&line_refs, language);

            assert_eq!(highlighted.len(), line_refs.len());
            for (tokens, line) in highlighted.iter().zip(&line_refs) {
                assert_tokens_cover_line_without_overlap(tokens, line);
            }
        }
    }
}

#[test]
fn rust_lifetimes_are_not_highlighted_as_strings() {
    let lines = [
        "fn borrow<'a>(value: &'a str) -> &'a str { value }",
        "fn label() { 'outer: loop { break 'outer; } }",
        "fn infer(value: &'_ str) {}",
    ];
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);

    assert_eq!(class_of(&highlighted[0], lines[0], "'a"), StyleClass::PLAIN);
    assert_eq!(
        class_of(&highlighted[1], lines[1], "'outer"),
        StyleClass::PLAIN
    );
    assert_eq!(class_of(&highlighted[2], lines[2], "'_"), StyleClass::PLAIN);
    assert!(highlighted
        .iter()
        .flatten()
        .all(|token| token.class != StyleClass::STRING));
}

#[test]
fn rust_character_literals_remain_strings() {
    let lines = [
        "let a = 'a';",
        "let quote = '\\'';",
        "let unicode = '🦀';",
        "let underscore = '_';",
        "let hex = '\\x41';",
        "let unicode_escape = '\\u{1F980}';",
    ];
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    let highlighted = highlight_lines(&lines, rust);
    let literals = ["'a'", "'\\''", "'🦀'", "'_'", "'\\x41'", "'\\u{1F980}'"];

    for ((tokens, line), literal) in highlighted.iter().zip(&lines).zip(literals) {
        assert_eq!(class_of(tokens, line, literal), StyleClass::STRING);
    }
}

#[test]
fn non_rust_character_literals_keep_existing_behavior() {
    let lines = ["char c = 'a';"];
    let c = language_for_name("C").expect("应当存在 C 语言定义");
    let highlighted = highlight_lines(&lines, c);
    assert_eq!(
        class_of(&highlighted[0], lines[0], "'a'"),
        StyleClass::STRING
    );
}
