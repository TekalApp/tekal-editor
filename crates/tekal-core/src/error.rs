//! 统一错误类型。

use std::fmt;

/// 引擎层统一错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TekalError {
    /// 偏移或区间越界。
    InvalidRange,
    /// 字节序列不是合法 UTF-8。
    InvalidUtf8,
    /// 不支持的编码。
    EncodingUnsupported,
    /// 正则表达式非法。
    RegexInvalid(String),
    /// IO 失败。
    Io(String),
    /// 目标不存在。
    NotFound,
    /// 权限不足。
    PermissionDenied,
    /// 操作被取消。
    Cancelled,
    /// 内存不足。
    OutOfMemory,
    /// 平台或版本不支持该能力。
    Unsupported(String),
}

impl fmt::Display for TekalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TekalError::InvalidRange => write!(f, "区间越界"),
            TekalError::InvalidUtf8 => write!(f, "不是合法的 UTF-8 字节序列"),
            TekalError::EncodingUnsupported => write!(f, "不支持的编码"),
            TekalError::RegexInvalid(msg) => write!(f, "正则表达式非法: {msg}"),
            TekalError::Io(msg) => write!(f, "IO 失败: {msg}"),
            TekalError::NotFound => write!(f, "目标不存在"),
            TekalError::PermissionDenied => write!(f, "权限不足"),
            TekalError::Cancelled => write!(f, "操作已取消"),
            TekalError::OutOfMemory => write!(f, "内存不足"),
            TekalError::Unsupported(msg) => write!(f, "不支持: {msg}"),
        }
    }
}

impl std::error::Error for TekalError {}

impl From<std::io::Error> for TekalError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => TekalError::NotFound,
            std::io::ErrorKind::PermissionDenied => TekalError::PermissionDenied,
            _ => TekalError::Io(e.to_string()),
        }
    }
}

/// 引擎层 Result 别名。
pub type Result<T> = std::result::Result<T, TekalError>;
