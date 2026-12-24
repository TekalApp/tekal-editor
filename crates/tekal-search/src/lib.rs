//! `tekal-search` —— 搜索引擎。
//!
//! 提供五种搜索模式：字面量、正则、转义序列、数字范围与模糊匹配。
//! 全部工作在**字节层**（`&[u8]`）上，命中结果以 `tekal_core::Span`（字节区间）返回。
//!
//! ## 正则引擎的能力边界（UI 需如实提示用户）
//!
//! 正则模式由 `regex` crate（RE2 风格）编译，**刻意不支持反向引用（backreference）
//! 与前后瞻（look-around）**。这是有意为之的设计取舍：RE2 保证线性时间复杂度，
//! 不存在灾难性回溯（ReDoS）风险，搜索不会因为病态输入而卡死编辑器。
//! 用户若输入 `(a)\1` 这类模式，会得到 `TekalError::RegexInvalid`，UI 应提示
//! 「本引擎不支持反向引用与前后瞻」。
//!
//! ## 大小写敏感性
//!
//! 字面量与正则的「大小写不敏感」是 **ASCII 语义**：只折叠 `A-Z` / `a-z`，
//! **不是完整的 Unicode 大小写折叠**（例如 `ß` 与 `SS` 不会被视为相等）。
//! 完整的 Unicode 折叠是后续增强项，届时会在契约中补充说明。
//!
//! ## 安全性
//!
//! - 所有公开函数均不 panic，失败路径返回 `Result`。
//! - **空模式永远返回空结果**，既不匹配任何位置，也不会出现死循环。

pub mod fuzzy;
pub mod mode;
pub mod number;

pub use fuzzy::fuzzy_find;
pub use mode::{MatchMode, MatchOptions, Searcher};
pub use number::{parse_escapes, parse_number_range};

pub use tekal_core::{Offset, Span};
