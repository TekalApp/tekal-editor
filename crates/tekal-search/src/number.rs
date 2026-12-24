//! 数字范围表达式与转义序列的解析。

use tekal_core::error::{Result, TekalError};

/// 已解析的数字范围类型。
///
/// 保留 IPv4 与普通整数的类型信息，避免把 IPv4 地址降级成十进制整数后
/// 无法在文本中识别完整地址。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NumberRange {
    Integer { min: i64, max: i64 },
    Ipv4 { min: u32, max: u32 },
}

impl NumberRange {
    pub(crate) fn bounds(self) -> (i64, i64) {
        match self {
            Self::Integer { min, max } => (min, max),
            Self::Ipv4 { min, max } => (i64::from(min), i64::from(max)),
        }
    }
}

/// 解析数字范围表达式。
///
/// 支持的写法：
///
/// | 写法 | 含义 |
/// | --- | --- |
/// | `"5"` | 单个数字，等价于 `(5, 5)` |
/// | `"1-100"` | 闭区间 `[1, 100]` |
/// | `"1..100"` | 闭区间 `[1, 100]`（`..` 写法） |
/// | `"-10--1"` | 负数边界，等价于 `[-10, -1]` |
/// | `"192.168.0.1-192.168.0.255"` | IPv4 区间，转换为两地址对应的 32 位整数区间 |
///
/// 上下界均为**闭区间端点**。若解析出的下界大于上界，或语法不合法，
/// 返回 `Err(TekalError::InvalidRange)`。
///
/// > 说明：`TekalError::InvalidRange` 是 `tekal-core` 中的无载荷变体，
/// > 无法携带额外文本，因此这里只能返回该变体本身，具体原因见本文档。
pub fn parse_number_range(pattern: &str) -> Result<(i64, i64)> {
    parse_number_range_typed(pattern).map(NumberRange::bounds)
}

/// 解析数字范围，并保留 IPv4 / 整数类型信息。
pub(crate) fn parse_number_range_typed(pattern: &str) -> Result<NumberRange> {
    let text = pattern.trim();
    if text.is_empty() {
        return Err(TekalError::InvalidRange);
    }

    // 单个整数（包括负数与 i64::MIN）优先于区间分隔符解析。
    if let Ok(value) = text.parse::<i64>() {
        return Ok(NumberRange::Integer {
            min: value,
            max: value,
        });
    }

    // "a..b" 写法
    if text.contains("..") {
        let parts: Vec<&str> = text.split("..").collect();
        if parts.len() != 2 {
            return Err(TekalError::InvalidRange);
        }
        let min = parts[0]
            .trim()
            .parse::<i64>()
            .map_err(|_| TekalError::InvalidRange)?;
        let max = parts[1]
            .trim()
            .parse::<i64>()
            .map_err(|_| TekalError::InvalidRange)?;
        if min > max {
            return Err(TekalError::InvalidRange);
        }
        return Ok(NumberRange::Integer { min, max });
    }

    if text.contains('-') {
        // 先尝试 IPv4 区间写法
        for (idx, _) in text.match_indices('-') {
            let left = text[..idx].trim();
            let right = text[idx + 1..].trim();
            if let (Some(start), Some(end)) = (parse_ipv4(left), parse_ipv4(right)) {
                if start > end {
                    return Err(TekalError::InvalidRange);
                }
                return Ok(NumberRange::Ipv4 {
                    min: start,
                    max: end,
                });
            }
        }
        // 再尝试普通整数区间（允许负数边界）
        for (idx, _) in text.match_indices('-') {
            let left = text[..idx].trim();
            let right = text[idx + 1..].trim();
            if let (Ok(min), Ok(max)) = (left.parse::<i64>(), right.parse::<i64>()) {
                if min > max {
                    return Err(TekalError::InvalidRange);
                }
                return Ok(NumberRange::Integer { min, max });
            }
        }
        return Err(TekalError::InvalidRange);
    }

    Err(TekalError::InvalidRange)
}

/// 解析 IPv4 地址，返回其对应的 32 位整数（大端序）。
fn parse_ipv4(text: &str) -> Option<u32> {
    let mut value: u32 = 0;
    let mut parts = 0usize;
    for part in text.split('.') {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let octet: u32 = part.parse().ok()?;
        if octet > 255 {
            return None;
        }
        value = (value << 8) | octet;
        parts += 1;
        if parts > 4 {
            return None;
        }
    }
    if parts != 4 {
        return None;
    }
    Some(value)
}

/// 解析转义序列，把模式转换为待匹配的字节序列。
///
/// 支持的转义：
///
/// | 转义 | 含义 |
/// | --- | --- |
/// | `\n` | 换行（0x0A） |
/// | `\r` | 回车（0x0D） |
/// | `\t` | 制表符（0x09） |
/// | `\\` | 反斜杠本身 |
/// | `\0` | NUL（0x00） |
/// | `\xHH` | 单字节十六进制转义（恰好两位十六进制数字） |
/// | `\uXXXX` | Unicode 码点（恰好四位十六进制数字） |
/// | `\u{XXXX}` | Unicode 码点（花括号内 1~6 位十六进制数字） |
///
/// 不参与转义的字符按 UTF-8 原样拷贝。任何其它 `\X` 组合（含末尾孤立的反斜杠）
/// 都会返回 `Err(TekalError::InvalidRange)`，以便及时发现拼写错误，而不是被静默忽略。
pub fn parse_escapes(pattern: &str) -> Result<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        let Some(escape) = chars.next() else {
            // 末尾孤立的反斜杠
            return Err(TekalError::InvalidRange);
        };
        match escape {
            'n' => out.push(b'\n'),
            'r' => out.push(b'\r'),
            't' => out.push(b'\t'),
            '\\' => out.push(b'\\'),
            '0' => out.push(0),
            'x' => {
                let hi = hex_value(chars.next())?;
                let lo = hex_value(chars.next())?;
                out.push((hi * 16 + lo) as u8);
            }
            'u' => {
                let code = if chars.peek() == Some(&'{') {
                    chars.next();
                    let mut value: u32 = 0;
                    let mut digits = 0usize;
                    loop {
                        match chars.next() {
                            Some('}') => break,
                            Some(h) if h.is_ascii_hexdigit() => {
                                digits += 1;
                                if digits > 6 {
                                    return Err(TekalError::InvalidRange);
                                }
                                value = value * 16 + h.to_digit(16).unwrap_or(0);
                            }
                            _ => return Err(TekalError::InvalidRange),
                        }
                    }
                    if digits == 0 {
                        return Err(TekalError::InvalidRange);
                    }
                    value
                } else {
                    let mut value: u32 = 0;
                    for _ in 0..4 {
                        let digit = hex_value(chars.next())?;
                        value = value * 16 + digit;
                    }
                    value
                };
                let ch = char::from_u32(code).ok_or(TekalError::InvalidRange)?;
                let mut buf = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            }
            _ => return Err(TekalError::InvalidRange),
        }
    }
    Ok(out)
}

/// 读取一个十六进制数字，非十六进制字符返回错误。
fn hex_value(c: Option<char>) -> Result<u32> {
    let c = c.ok_or(TekalError::InvalidRange)?;
    c.to_digit(16).ok_or(TekalError::InvalidRange)
}
