//! unified diff 文本生成。

use crate::line::{DiffKind, DiffOp};

/// 差异条目类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    /// 上下文行。
    Context,
    /// 删除行（仅左侧存在）。
    Remove,
    /// 新增行（仅右侧存在）。
    Add,
}

/// 差异条目。
struct Entry {
    /// 条目类型。
    kind: EntryKind,
    /// 该条目之前已消费的左侧行数。
    left_cursor: usize,
    /// 该条目之前已消费的右侧行数。
    right_cursor: usize,
    /// 行内容。
    text: String,
}

/// 生成 unified diff 文本（可被 `git apply` / `patch` 使用）。
///
/// - 文件头为 `--- a/<left_name>` 与 `+++ b/<right_name>`；
/// - 变更按 `context` 行上下文分组，相邻的变更会合并到同一块；
/// - 输出统一使用 `\n` 换行。
///
/// # 限制
///
/// 输入是已经去除行结束符的逻辑行，函数签名不包含文件末尾是否有换行，因此输出
/// 无法表达 `\ No newline at end of file`，所有条目都按以 LF 结尾处理。需要保留
/// 文件末尾无换行状态的调用方不能直接使用本函数生成可精确回环的补丁。
pub fn to_unified_diff(
    left_name: &str,
    left: &[&str],
    right_name: &str,
    right: &[&str],
    ops: &[DiffOp],
    context: usize,
) -> String {
    let entries = build_entries(left, right, ops);
    let mut out = String::new();
    out.push_str(&format!("--- a/{}\n", left_name));
    out.push_str(&format!("+++ b/{}\n", right_name));

    // 收集所有变更条目的下标。
    let mut changes: Vec<usize> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if entry.kind != EntryKind::Context {
            changes.push(index);
        }
    }
    if changes.is_empty() {
        return out;
    }

    // 上下文不会扩大实际条目范围；先限制可避免巨大 context 触发算术溢出。
    let context = context.min(entries.len());

    // 按上下文分组：两条变更之间的间隔不超过 2*context 时合并到同一块。
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut start = changes[0];
    let mut end = changes[0];
    for &index in &changes[1..] {
        if index - end <= context.saturating_mul(2).saturating_add(1) {
            end = index;
        } else {
            groups.push((start, end));
            start = index;
            end = index;
        }
    }
    groups.push((start, end));

    for (group_start, group_end) in groups {
        let lo = group_start.saturating_sub(context);
        let hi = group_end.saturating_add(context).min(entries.len() - 1);
        let mut left_count = 0usize;
        let mut right_count = 0usize;
        for entry in &entries[lo..=hi] {
            match entry.kind {
                EntryKind::Context => {
                    left_count += 1;
                    right_count += 1;
                }
                EntryKind::Remove => left_count += 1,
                EntryKind::Add => right_count += 1,
            }
        }
        let left_start = entries[lo].left_cursor;
        let right_start = entries[lo].right_cursor;
        // 行号从 1 起；空侧使用插入点之前的行数（与 git 一致）。
        let left_line = if left_count > 0 {
            left_start + 1
        } else {
            left_start
        };
        let right_line = if right_count > 0 {
            right_start + 1
        } else {
            right_start
        };
        out.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            left_line, left_count, right_line, right_count
        ));
        for entry in &entries[lo..=hi] {
            match entry.kind {
                EntryKind::Context => {
                    out.push(' ');
                    out.push_str(&entry.text);
                    out.push('\n');
                }
                EntryKind::Remove => {
                    out.push('-');
                    out.push_str(&entry.text);
                    out.push('\n');
                }
                EntryKind::Add => {
                    out.push('+');
                    out.push_str(&entry.text);
                    out.push('\n');
                }
            }
        }
    }
    out
}

/// 把差异操作展开为带游标的条目序列。
fn build_entries(left: &[&str], right: &[&str], ops: &[DiffOp]) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::with_capacity(ops.len());
    let mut left_cursor = 0usize;
    let mut right_cursor = 0usize;
    for op in ops {
        match op.kind {
            DiffKind::Equal => {
                let l = op.left_line.map(|v| v as usize).unwrap_or(left_cursor);
                let r = op.right_line.map(|v| v as usize).unwrap_or(right_cursor);
                let text = left.get(l).copied().unwrap_or("").to_string();
                entries.push(Entry {
                    kind: EntryKind::Context,
                    left_cursor: l,
                    right_cursor: r,
                    text,
                });
                left_cursor = l + 1;
                right_cursor = r + 1;
            }
            DiffKind::Delete => {
                let l = op.left_line.map(|v| v as usize).unwrap_or(left_cursor);
                let text = left.get(l).copied().unwrap_or("").to_string();
                entries.push(Entry {
                    kind: EntryKind::Remove,
                    left_cursor: l,
                    right_cursor,
                    text,
                });
                left_cursor = l + 1;
            }
            DiffKind::Insert => {
                let r = op.right_line.map(|v| v as usize).unwrap_or(right_cursor);
                let text = right.get(r).copied().unwrap_or("").to_string();
                entries.push(Entry {
                    kind: EntryKind::Add,
                    left_cursor,
                    right_cursor: r,
                    text,
                });
                right_cursor = r + 1;
            }
            DiffKind::Modify => {
                let l = op.left_line.map(|v| v as usize).unwrap_or(left_cursor);
                let r = op.right_line.map(|v| v as usize).unwrap_or(right_cursor);
                let left_text = left.get(l).copied().unwrap_or("").to_string();
                let right_text = right.get(r).copied().unwrap_or("").to_string();
                entries.push(Entry {
                    kind: EntryKind::Remove,
                    left_cursor: l,
                    right_cursor,
                    text: left_text,
                });
                entries.push(Entry {
                    kind: EntryKind::Add,
                    left_cursor: l + 1,
                    right_cursor: r,
                    text: right_text,
                });
                left_cursor = l + 1;
                right_cursor = r + 1;
            }
        }
    }
    entries
}
