//! 编解码转换：字节序列 ⇄ UTF-8 字符串。

use encoding_rs::{BIG5, EUC_JP, GBK, SHIFT_JIS, UTF_16BE, UTF_16LE, WINDOWS_1252};
use tekal_core::error::{Result, TekalError};

use crate::bom::{strip_bom, with_bom};
use crate::Encoding;

/// 判断字节序列是否是合法的 UTF-8。
pub fn is_valid_utf8(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok()
}

/// 按指定编码把字节序列解码为 UTF-8 字符串。
///
/// - 若字节以该编码家族的 BOM 开头，会先去掉 BOM。即使 `encoding` 本身未标记带 BOM
///   （例如 `Encoding::Utf8`）也会去掉，这样 [`crate::detect`] 的检测结果可以直接用于解码。
/// - `Encoding::SystemDefault` 在本层按 UTF-8 处理：真正的系统默认编码需要在更高层按平台解析。
/// - UTF-8 字节非法时返回 [`TekalError::InvalidUtf8`]。
/// - 传统多字节编码采用宽松解码，无法映射的字节会变成 U+FFFD 而不会报错。
pub fn decode(bytes: &[u8], encoding: Encoding) -> Result<String> {
    match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom | Encoding::SystemDefault => {
            let data = strip_bom(bytes, Encoding::Utf8);
            String::from_utf8(data).map_err(|_| TekalError::InvalidUtf8)
        }
        Encoding::Utf16Le | Encoding::Utf16LeBom => {
            let data = strip_bom(bytes, Encoding::Utf16Le);
            Ok(UTF_16LE.decode_without_bom_handling(&data).0.into_owned())
        }
        Encoding::Utf16Be | Encoding::Utf16BeBom => {
            let data = strip_bom(bytes, Encoding::Utf16Be);
            Ok(UTF_16BE.decode_without_bom_handling(&data).0.into_owned())
        }
        Encoding::Utf7 => decode_utf7(bytes),
        Encoding::ShiftJis => Ok(SHIFT_JIS.decode_without_bom_handling(bytes).0.into_owned()),
        Encoding::EucJp => Ok(EUC_JP.decode_without_bom_handling(bytes).0.into_owned()),
        Encoding::Gbk => Ok(GBK.decode_without_bom_handling(bytes).0.into_owned()),
        Encoding::Big5 => Ok(BIG5.decode_without_bom_handling(bytes).0.into_owned()),
        Encoding::Latin1 => Ok(WINDOWS_1252
            .decode_without_bom_handling(bytes)
            .0
            .into_owned()),
    }
}

/// 把字符串编码为指定编码的字节序列。
///
/// **有损**：目标编码无法表示的字符会被替换成 `?`（经典编辑器的行为），
/// 因此「编码 → 解码」不保证与原文逐字相同；调用方若需要感知损失，
/// 应自行比较解码结果或改用 UTF-8 保存。
///
/// - `Encoding::Utf8` / `Encoding::SystemDefault` 输出 UTF-8 字节。
/// - `Encoding::Utf8Bom` / `Encoding::Utf16LeBom` / `Encoding::Utf16BeBom` 会带上前导 BOM。
/// - UTF-16 由本 crate 自行实现（`encoding_rs` 不提供 UTF-16 编码器）。
/// - UTF-7 由本 crate 自行实现（`encoding_rs` 不提供 UTF-7）。
pub fn encode(text: &str, encoding: Encoding) -> Result<Vec<u8>> {
    Ok(match encoding {
        Encoding::Utf8 | Encoding::SystemDefault => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => with_bom(text.as_bytes().to_vec(), Encoding::Utf8, true),
        Encoding::Utf16Le => utf16_bytes(text, true),
        Encoding::Utf16Be => utf16_bytes(text, false),
        Encoding::Utf16LeBom => with_bom(utf16_bytes(text, true), Encoding::Utf16Le, true),
        Encoding::Utf16BeBom => with_bom(utf16_bytes(text, false), Encoding::Utf16Be, true),
        Encoding::Utf7 => encode_utf7(text),
        Encoding::ShiftJis => encode_legacy(text, SHIFT_JIS),
        Encoding::EucJp => encode_legacy(text, EUC_JP),
        Encoding::Gbk => encode_legacy(text, GBK),
        Encoding::Big5 => encode_legacy(text, BIG5),
        Encoding::Latin1 => encode_legacy(text, WINDOWS_1252),
    })
}

/// 生成 UTF-16 字节序列（16 位码元，大端或小端）。
fn utf16_bytes(text: &str, little_endian: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        if little_endian {
            out.extend_from_slice(&unit.to_le_bytes());
        } else {
            out.extend_from_slice(&unit.to_be_bytes());
        }
    }
    out
}

/// 按目标传统编码输出字节，无法映射的字符替换成 `?`。
fn encode_legacy(text: &str, target: &'static encoding_rs::Encoding) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut utf8_buf = [0u8; 4];
    let mut encoded = [0u8; 16];
    for ch in text.chars() {
        let src = ch.encode_utf8(&mut utf8_buf);
        let mut encoder = target.new_encoder();
        let (result, _read, written) =
            encoder.encode_from_utf8_without_replacement(src, &mut encoded, true);
        match result {
            encoding_rs::EncoderResult::InputEmpty => out.extend_from_slice(&encoded[..written]),
            // 不可映射（或输出缓冲区不足）时退化为 `?`
            _ => out.push(b'?'),
        }
    }
    out
}

/// UTF-7（RFC 2152）使用的改进 Base64 字母表（无填充字符）。
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 字符的数值。
fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// UTF-7 中可以直接编码的字符：除 `+` 外的可打印 ASCII，以及空格、制表符与换行。
fn is_utf7_direct(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n') || ('!'..='~').contains(&ch)
}

/// 按 UTF-7（RFC 2152）编码字符串。
///
/// - 可直接编码的字符原样输出；`+` 输出为 `+-`。
/// - 其余字符按 UTF-16 大端码元分组，用改进 Base64（`A-Za-z0-9+/`，无填充）表示，
///   前面加 `+`，后面加 `-` 终止符。
/// - 终止符是必需的：紧随其后的直接字符若落在 Base64 字母表内会被并入 Base64 段。
///   紧跟 Base64 段的字面 `-` 因此会输出成 `--`。
pub fn encode_utf7(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut units: Vec<u16> = Vec::new();
    for ch in text.chars() {
        if ch == '+' {
            flush_utf7_block(&mut out, &mut units);
            out.extend_from_slice(b"+-");
        } else if is_utf7_direct(ch) {
            flush_utf7_block(&mut out, &mut units);
            out.push(ch as u8);
        } else {
            let mut buf = [0u16; 2];
            units.extend_from_slice(ch.encode_utf16(&mut buf));
        }
    }
    flush_utf7_block(&mut out, &mut units);
    out
}

/// 输出一个 UTF-7 Base64 段（若有码元待编码）。
fn flush_utf7_block(out: &mut Vec<u8>, units: &mut Vec<u16>) {
    if units.is_empty() {
        return;
    }
    out.push(b'+');
    let mut buf: u64 = 0;
    let mut bits: u32 = 0;
    for &unit in units.iter() {
        buf = (buf << 16) | u64::from(unit);
        bits += 16;
        while bits >= 6 {
            bits -= 6;
            out.push(BASE64_ALPHABET[((buf >> bits) & 0x3F) as usize]);
        }
        buf &= (1u64 << bits) - 1;
    }
    if bits > 0 {
        out.push(BASE64_ALPHABET[((buf << (6 - bits)) & 0x3F) as usize]);
    }
    // 终止符：保证后面的直接字符不会被并入 Base64 段
    out.push(b'-');
    units.clear();
}

/// 按 UTF-7（RFC 2152）解码字节序列。
///
/// - `+-` 表示字面的 `+`。
/// - `+` 之后是改进 Base64 段，遇到非 Base64 字符结束；若结束符是 `-` 则一并消费。
/// - Base64 段按 16 位大端码元还原，再按 UTF-16 组合成字符。
/// - 非法序列（Base64 段为空、无法组成完整码元、出现非 ASCII 直接字节等）返回
///   [`TekalError::InvalidUtf8`]。
pub fn decode_utf7(bytes: &[u8]) -> Result<String> {
    let mut out = String::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'+' {
            index += 1;
            if index < bytes.len() && bytes[index] == b'-' {
                out.push('+');
                index += 1;
                continue;
            }
            let mut buf: u64 = 0;
            let mut bits: u32 = 0;
            let mut count = 0usize;
            let mut units: Vec<u16> = Vec::new();
            while index < bytes.len() {
                match base64_value(bytes[index]) {
                    Some(value) => {
                        buf = (buf << 6) | u64::from(value);
                        bits += 6;
                        count += 1;
                        index += 1;
                        // 随时取出完整的 16 位码元，避免累积位移溢出
                        if bits >= 16 {
                            bits -= 16;
                            units.push(((buf >> bits) & 0xFFFF) as u16);
                            buf &= (1u64 << bits) - 1;
                        }
                    }
                    None => break,
                }
            }
            // `-` 是 Base64 段的终止符
            if index < bytes.len() && bytes[index] == b'-' {
                index += 1;
            }
            if count == 0 || units.is_empty() {
                return Err(TekalError::InvalidUtf8);
            }
            for item in char::decode_utf16(units.iter().copied()) {
                match item {
                    Ok(ch) => out.push(ch),
                    Err(_) => return Err(TekalError::InvalidUtf8),
                }
            }
        } else if byte == b'\t' || byte == b'\n' || byte == b'\r' || (0x20..=0x7E).contains(&byte) {
            out.push(byte as char);
            index += 1;
        } else {
            return Err(TekalError::InvalidUtf8);
        }
    }
    Ok(out)
}
