//! 属性测试：守护缓冲区与行索引的不变量。

use proptest::prelude::*;
use tekal_core::{Buffer, Document, Encoding, Eol};

/// 随机文本片段。
fn text_strategy() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        proptest::sample::select(vec![
            "a", "b", "c", " ", "\t", "\n", "\r\n", "\r", "é", "😀",
        ]),
        0..24,
    )
    .prop_map(|parts| parts.concat())
}

/// 一次随机编辑。
#[derive(Debug, Clone)]
struct Edit {
    /// 起始位置（按当前长度取模）。
    at: u16,
    /// 删除字节数。
    del: u16,
    /// 插入文本。
    text: String,
}

fn edit_strategy() -> impl Strategy<Value = Edit> {
    (0u16..1024, 0u16..8, text_strategy()).prop_map(|(at, del, text)| Edit { at, del, text })
}

/// 把一次编辑作用到文档上（字节级，允许切开多字节字符）。
fn apply(doc: &mut Document, edit: &Edit) -> (u64, u64, u64) {
    let len = doc.len() as usize;
    let start = (edit.at as usize) % (len + 1);
    let end = (start + edit.del as usize).min(len);
    let removed = (end - start) as u64;
    let inserted = edit.text.len() as u64;
    doc.replace(start as u64..end as u64, &edit.text).unwrap();
    (start as u64, removed, inserted)
}

/// 朴素分行实现（与行索引的约定一致：以换行符结尾会多出一个空的末尾行）。
fn naive_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\n' => {
                lines.push(std::mem::take(&mut current));
                index += 1;
            }
            b'\r' => {
                lines.push(std::mem::take(&mut current));
                if index + 1 < bytes.len() && bytes[index + 1] == b'\n' {
                    index += 2;
                } else {
                    index += 1;
                }
            }
            byte => {
                current.push(byte);
                index += 1;
            }
        }
    }
    lines.push(current);
    lines
}

fn doc_of(text: &str) -> Document {
    Document::from_bytes(text.as_bytes().to_vec(), Encoding::Utf8, Eol::Lf).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// 不变量 1：撤消 + 重做必须精确还原字节序列。
    #[test]
    fn undo_redo_restores_exact_bytes(
        initial in text_strategy(),
        edits in proptest::collection::vec(edit_strategy(), 0..8),
    ) {
        let mut doc = doc_of(&initial);
        let original = doc.bytes();
        let mut effective_edits = 0usize;
        for edit in &edits {
            let before = doc.bytes();
            apply(&mut doc, edit);
            if doc.bytes() != before {
                effective_edits += 1;
            }
        }
        let edited = doc.bytes();

        for _ in 0..effective_edits {
            prop_assert!(doc.undo());
        }
        prop_assert_eq!(doc.bytes(), original);

        for _ in 0..effective_edits {
            prop_assert!(doc.redo());
        }
        prop_assert_eq!(doc.bytes(), edited);
    }

    /// 不变量 2：缓冲区长度守恒（len = old_len + inserted - removed）。
    #[test]
    fn buffer_length_is_conserved(
        initial in text_strategy(),
        edit in edit_strategy(),
    ) {
        let mut doc = doc_of(&initial);
        let old_len = doc.len();
        let (_, removed, inserted) = apply(&mut doc, &edit);
        prop_assert_eq!(doc.buffer().len(), old_len + inserted - removed);
    }

    /// 不变量 3：行索引与缓冲区内容始终一致。
    #[test]
    fn line_index_matches_naive_recomputation(
        initial in text_strategy(),
        edits in proptest::collection::vec(edit_strategy(), 0..8),
    ) {
        let mut doc = doc_of(&initial);
        for edit in &edits {
            apply(&mut doc, edit);
        }
        let bytes = doc.bytes();
        let expected = naive_lines(&bytes);
        prop_assert_eq!(doc.line_count() as usize, expected.len());
        let mut cursor = 0u64;
        for (index, line) in expected.iter().enumerate() {
            let line_no = index as u32;
            let span = doc.line_index().line_span(line_no).unwrap();
            prop_assert_eq!(span.start, cursor);
            let full_line = doc.buffer().slice(span.clone()).unwrap();
            let content = doc.line_text(line_no).unwrap();
            prop_assert_eq!(&content, line);
            prop_assert_eq!(&full_line[..content.len()], content.as_slice());
            let ending = doc
                .line_index()
                .line_ending(doc.buffer(), line_no)
                .unwrap();
            if full_line.len() == content.len() {
                prop_assert_eq!(index + 1, expected.len());
            } else {
                prop_assert_eq!(&full_line[content.len()..], ending.as_bytes());
            }
            cursor = span.end;
        }
        prop_assert_eq!(cursor, bytes.len() as u64);
    }

    /// 不变量 4：字节切片与全文同区间完全一致。
    #[test]
    fn buffer_slice_matches_full_copy(
        initial in text_strategy(),
        edits in proptest::collection::vec(edit_strategy(), 0..4),
        a in 0u64..512,
        b in 0u64..512,
    ) {
        let mut doc = doc_of(&initial);
        for edit in &edits {
            apply(&mut doc, edit);
        }
        let bytes = doc.bytes();
        let start = a.min(b) % (bytes.len() as u64 + 1);
        let end = a.max(b).min(bytes.len() as u64);
        let expected = bytes[start as usize..end as usize].to_vec();
        prop_assert_eq!(doc.buffer().slice(start..end).unwrap(), expected);
    }

    /// 缓冲区自身的插入/删除保持长度守恒。
    #[test]
    fn buffer_insert_and_remove_conserve_length(
        initial in text_strategy(),
        edit in edit_strategy(),
    ) {
        let mut buf = Buffer::from_bytes(initial.as_bytes().to_vec());
        let len = buf.len() as usize;
        let start = (edit.at as usize) % (len + 1);
        let inserted = edit.text.len() as u64;
        buf.insert(start as u64, edit.text.as_bytes()).unwrap();
        prop_assert_eq!(buf.len(), len as u64 + inserted);
        let end = (start + edit.del as usize).min(buf.len() as usize);
        buf.remove(start as u64..end as u64).unwrap();
        prop_assert_eq!(buf.len(), len as u64 + inserted - (end - start) as u64);
    }
}
