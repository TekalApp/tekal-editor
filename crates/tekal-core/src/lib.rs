//! tekal-core —— 文本模型核心。
//!
//! 本 crate 是整个产品的地基：缓冲区、行索引、位置换算、选区、撤消栈与文档。
//! **不依赖任何 GUI 框架**，全部类型可在无界面环境下单元测试。
//!
//! 契约见 `docs/03-design/crate-contracts.md`。

pub mod buffer;
pub mod document;
pub mod encoding_enum;
pub mod error;
pub mod line_index;
pub mod position;
pub mod selection;
pub mod undo;

pub use document::Document;
pub use encoding_enum::Encoding;
pub use error::{Result, TekalError};
pub use position::{ColNo, Eol, LineNo, Offset, Position, Span};
pub use selection::{Selection, SelectionMode};
pub use undo::{EditKind, EditRecord, UndoStack};

/// 缓冲区。
pub use buffer::Buffer;
/// 行索引。
pub use line_index::LineIndex;
