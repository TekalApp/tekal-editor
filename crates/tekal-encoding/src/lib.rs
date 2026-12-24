//! tekal-encoding —— 字符编码检测与编解码。
//!
//! 本 crate 提供三组能力：
//!
//! - **检测**：[`detect`] / [`detect_all`]：按「BOM → UTF-16 启发式 → 严格 UTF-8 →
//!   传统多字节编码 → Latin-1」的优先级判定输入编码，并给出置信度。
//! - **转换**：[`decode`] / [`encode`]：在 UTF-8 与目标编码之间互转；[`is_valid_utf8`]
//!   判断字节序列是否为合法 UTF-8。
//! - **BOM 辅助**：[`strip_bom`] / [`with_bom`]：去掉或补上 BOM。
//!
//! 约定：
//!
//! - 所有公开函数都不会 panic，失败路径统一返回 [`tekal_core::error::Result`]。
//! - `Encoding::SystemDefault` 在本层按 UTF-8 处理，真正的系统默认编码由更高层按平台解析。
//! - 编码到 UTF-16 / UTF-7 / 传统多字节编码时，无法表示的字符会被替换成 `?`（有损），
//!   详见 [`encode`] 的文档。
//!
//! 契约见 `docs/03-design/crate-contracts.md`。

pub mod bom;
pub mod convert;
pub mod detect;

pub use bom::{strip_bom, with_bom};
pub use convert::{decode, encode, is_valid_utf8};
pub use detect::{detect, detect_all, Detection};
pub use tekal_core::encoding_enum::Encoding;
