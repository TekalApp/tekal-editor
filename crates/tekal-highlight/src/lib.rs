//! `tekal-highlight` —— 语法高亮与折叠。
//!
//! 提供两层能力：
//!
//! - **词法级高亮**：把文本行切分为带样式类别的片段（注释、字符串、关键字、
//!   数字、标识符等）。这是一个轻量词法分析器，不做完整语法解析。
//! - **折叠区间**：按缩进层级计算可折叠区域，与语言无关。
//!
//! 本 crate **不依赖任何外部库**，分词器为手写实现。
//!
//! 样式类别编号是稳定契约，见 `tokenize::StyleClass` 的文档。

pub mod fold;
pub mod lang;
pub mod tokenize;

pub use fold::{compute_fold_regions, FoldRegion};
pub use lang::{language_for_name, language_for_path, LanguageDef};
pub use tokenize::{highlight_lines, StyleClass, Token};

pub use tekal_core::{Offset, Span};
