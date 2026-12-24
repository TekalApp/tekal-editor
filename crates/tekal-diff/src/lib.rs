//! tekal-diff —— 行列级差异比较。
//!
//! 提供行级差异、字符级差异、归一化选项与 unified diff 输出。
//!
//! 行级差异的便捷接口 [`diff_lines`] 不返回精确性状态；超大规模输入可能得到近似结果。
//! 需要明确区分精确与近似结果时，请使用 [`diff_lines_with_status`]。
//!
//! unified diff 输出要求输入为已去除行结束符的逻辑行，无法表达文件末尾缺少换行的状态。
//! 本 crate 不依赖任何 GUI 框架，公开契约见 `docs/03-design/crate-contracts.md`。

pub mod char;
pub mod line;
pub mod normalize;
pub mod unified;

pub use tekal_core::{Offset, Span};

pub use char::diff_chars;
pub use line::{diff_lines, diff_lines_with_status, DiffKind, DiffOp, DiffResult, DiffStatus};
pub use normalize::{normalize_line, DiffOptions};
pub use unified::to_unified_diff;
