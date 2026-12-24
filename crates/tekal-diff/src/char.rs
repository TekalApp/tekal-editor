//! 字符级差异比较。

use crate::line::{diff_items, DiffKind, Op};

/// 字符级差异比较。
///
/// 返回的分块按顺序拼接后，等价内容可以还原 `left`（Equal/Delete）
/// 或 `right`（Equal/Insert）；相邻同类型分块会被合并。
pub fn diff_chars(left: &str, right: &str) -> Vec<(DiffKind, String)> {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let script = diff_items(&left_chars, &right_chars);

    let mut out: Vec<(DiffKind, String)> = Vec::new();
    let mut li = 0usize;
    let mut ri = 0usize;
    for op in script {
        match op {
            Op::Keep => {
                push_chunk(&mut out, DiffKind::Equal, left_chars[li]);
                li += 1;
                ri += 1;
            }
            Op::Del => {
                push_chunk(&mut out, DiffKind::Delete, left_chars[li]);
                li += 1;
            }
            Op::Ins => {
                push_chunk(&mut out, DiffKind::Insert, right_chars[ri]);
                ri += 1;
            }
        }
    }
    out
}

/// 追加一个字符分块，并与前一个同类型分块合并。
fn push_chunk(out: &mut Vec<(DiffKind, String)>, kind: DiffKind, ch: char) {
    match out.last_mut() {
        Some((last_kind, text)) if *last_kind == kind => text.push(ch),
        _ => out.push((kind, ch.to_string())),
    }
}
