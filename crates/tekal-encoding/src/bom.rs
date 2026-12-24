//! BOM（字节序标记）的处理。
//!
//! UTF-8 / UTF-16 有 BOM 概念，UTF-7 与传统多字节编码没有。

use crate::Encoding;

/// UTF-8 BOM。
pub const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
/// UTF-16 小端 BOM。
pub const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
/// UTF-16 大端 BOM。
pub const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];

/// 返回该编码所属「家族」的 BOM 字节。
///
/// `Utf8` 与 `Utf8Bom` 属于同一家族，返回相同的 BOM；
/// UTF-7 与传统多字节编码没有 BOM，返回 `None`。
pub fn bom_bytes(encoding: Encoding) -> Option<&'static [u8]> {
    match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => Some(&UTF8_BOM),
        Encoding::Utf16Le | Encoding::Utf16LeBom => Some(&UTF16_LE_BOM),
        Encoding::Utf16Be | Encoding::Utf16BeBom => Some(&UTF16_BE_BOM),
        _ => None,
    }
}

/// 去掉与给定编码匹配的 BOM。
///
/// 只有当字节确实以该编码家族的 BOM 开头时才会被去掉；
/// `Utf8Bom` / `Utf16LeBom` / `Utf16BeBom` 视为「按定义带 BOM」，同样会被去掉。
/// 本函数是幂等的：重复调用结果不变。
pub fn strip_bom(bytes: &[u8], encoding: Encoding) -> Vec<u8> {
    match bom_bytes(encoding) {
        Some(bom) if bytes.starts_with(bom) => bytes[bom.len()..].to_vec(),
        _ => bytes.to_vec(),
    }
}

/// 按需在字节序列前加上 BOM。
///
/// - `bom` 为 `true` 时，按编码家族补上 BOM；该家族没有 BOM 时原样返回。
/// - `bom` 为 `false` 时**原样返回**：既不新增 BOM，也不删除已有 BOM。
///   删除已有 BOM 请使用 [`strip_bom`]。
pub fn with_bom(bytes: Vec<u8>, encoding: Encoding, bom: bool) -> Vec<u8> {
    if !bom {
        return bytes;
    }
    match bom_bytes(encoding) {
        Some(prefix) => {
            let mut out = Vec::with_capacity(prefix.len() + bytes.len());
            out.extend_from_slice(prefix);
            out.extend_from_slice(&bytes);
            out
        }
        None => bytes,
    }
}
