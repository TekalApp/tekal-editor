//! tekal-data —— 表格数据处理。
//!
//! 提供流式 CSV 解析与序列化、按列排序（自然序）、去重与列统计能力。
//! 本 crate 不依赖任何 GUI 框架，公开契约见 `docs/03-design/crate-contracts.md`。

pub mod csv;
pub mod sort;
pub mod stats;

pub use tekal_core::error::{Result, TekalError};
pub use tekal_core::Offset;

pub use csv::{parse, write, CsvFormat, CsvReader, RecordSep};
pub use sort::{dedup_rows, natural_cmp, sort_rows, SortDir};
pub use stats::{column_stats, ColumnStats};
