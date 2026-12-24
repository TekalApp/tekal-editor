//! 语言映射的行为测试。

use std::path::Path;

use tekal_highlight::{language_for_name, language_for_path};

#[test]
fn maps_common_extensions() {
    assert_eq!(
        language_for_path(Path::new("src/main.rs")).map(|lang| lang.name),
        Some("Rust")
    );
    assert_eq!(
        language_for_path(Path::new("a.py")).map(|lang| lang.name),
        Some("Python")
    );
    assert_eq!(
        language_for_path(Path::new("a.json")).map(|lang| lang.name),
        Some("JSON")
    );
}

#[test]
fn extension_matching_is_case_insensitive() {
    assert_eq!(
        language_for_path(Path::new("MAIN.RS")).map(|lang| lang.name),
        Some("Rust")
    );
}

#[test]
fn header_extensions_follow_convention() {
    assert_eq!(
        language_for_path(Path::new("a.h")).map(|lang| lang.name),
        Some("C")
    );
    assert_eq!(
        language_for_path(Path::new("a.hpp")).map(|lang| lang.name),
        Some("C++")
    );
    assert_eq!(
        language_for_path(Path::new("a.hxx")).map(|lang| lang.name),
        Some("C++")
    );
}

#[test]
fn unknown_paths_and_names_return_none() {
    assert!(language_for_path(Path::new("a.unknown")).is_none());
    assert!(language_for_path(Path::new("noextension")).is_none());
    assert!(language_for_name("Brainfuck").is_none());
}

#[test]
fn names_are_case_insensitive() {
    assert_eq!(
        language_for_name("rust").map(|lang| lang.name),
        Some("Rust")
    );
    assert_eq!(language_for_name("C++").map(|lang| lang.name), Some("C++"));
    assert_eq!(
        language_for_name("javascript").map(|lang| lang.name),
        Some("JavaScript")
    );
}

#[test]
fn all_required_languages_are_registered() {
    for name in [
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
    ] {
        let language = language_for_name(name).unwrap_or_else(|| panic!("缺少语言 {name}"));
        assert_eq!(language.name, name);
        assert!(!language.extensions.is_empty(), "{name} 应当有扩展名");
    }
}

#[test]
fn languages_have_comment_and_string_information() {
    let rust = language_for_name("Rust").expect("应当存在 Rust 语言定义");
    assert_eq!(rust.line_comment, Some("//"));
    assert_eq!(rust.block_comment, Some(("/*", "*/")));
    assert!(rust.string_delims.contains(&'"'));

    let python = language_for_name("Python").expect("应当存在 Python 语言定义");
    assert_eq!(python.line_comment, Some("#"));
    assert_eq!(python.block_comment, None);

    let json = language_for_name("JSON").expect("应当存在 JSON 语言定义");
    assert_eq!(json.line_comment, None);
    assert_eq!(json.block_comment, None);
}
