//! 按列排序、自然序比较与去重。

use std::cmp::Ordering;
use std::collections::HashSet;

use tekal_core::error::{Result, TekalError};

/// 排序方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    /// 升序。
    Asc,
    /// 降序。
    Desc,
}

/// 自然序比较：数字段按数值比较，其余部分按字典序比较。
///
/// 因此 `"v2" < "v10"`、`"file2" < "file10"`。
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        let (ca, cb) = match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let na = take_digits(&mut ai);
            let nb = take_digits(&mut bi);
            // 去掉前导零后先比长度，再比字典序，等价于数值比较。
            let ta = na.trim_start_matches('0');
            let tb = nb.trim_start_matches('0');
            match ta.len().cmp(&tb.len()) {
                Ordering::Equal => {
                    if ta != tb {
                        return ta.cmp(tb);
                    }
                }
                other => return other,
            }
        } else {
            let ord = ca.cmp(&cb);
            if ord != Ordering::Equal {
                return ord;
            }
            ai.next();
            bi.next();
        }
    }
}

/// 读取一段连续 ASCII 数字。
fn take_digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut out = String::new();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            out.push(c);
            chars.next();
        } else {
            break;
        }
    }
    out
}

/// 精确十进制数：`digits * 10^exponent`，零使用空 `digits` 表示。
#[derive(Debug, PartialEq, Eq)]
struct DecimalNumber {
    negative: bool,
    digits: String,
    exponent: i64,
}

/// 单元格比较：有限数字排在文本之前，同类数字按精确数值比较，文本按自然序比较。
///
/// 比较键相同时再按原始字符串的字典序打破平局，从而为任意两个字符串建立全序。
fn compare_cell(a: &str, b: &str) -> Ordering {
    match (parse_number(a), parse_number(b)) {
        (Some(x), Some(y)) => compare_numbers(&x, &y).then_with(|| a.cmp(b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => natural_cmp(a, b).then_with(|| a.cmp(b)),
    }
}

/// 解析数字并保留精确十进制表示：整数不经过浮点数转换，避免大整数丢精度。
fn parse_number(text: &str) -> Option<DecimalNumber> {
    let trimmed = text.trim();
    let bytes = trimmed.as_bytes();
    let mut pos = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let is_integer = pos < bytes.len() && bytes[pos..].iter().all(u8::is_ascii_digit);
    // 非整数沿用原有有限浮点数的接受范围；整数则支持任意长度。
    if !is_integer && !trimmed.parse::<f64>().is_ok_and(|value| value.is_finite()) {
        return None;
    }

    let negative = match bytes.first().copied() {
        Some(b'-') => {
            pos = 1;
            true
        }
        Some(b'+') => {
            pos = 1;
            false
        }
        _ => false,
    };

    let mantissa_start = pos;
    let mut dot = None;
    let mut digit_count = 0usize;
    while pos < bytes.len() {
        match bytes[pos] {
            b'0'..=b'9' => {
                digit_count += 1;
                pos += 1;
            }
            b'.' if dot.is_none() => {
                dot = Some(pos);
                pos += 1;
            }
            _ => break,
        }
    }
    if digit_count == 0 {
        return None;
    }
    let mantissa_end = pos;

    let mut exponent = 0i64;
    if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        pos += 1;
        let exponent_start = pos;
        if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
            pos += 1;
        }
        let exponent_digits_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == exponent_digits_start {
            return None;
        }
        exponent = trimmed[exponent_start..pos].parse::<i64>().ok()?;
    }
    if pos != bytes.len() {
        return None;
    }

    let fractional_digits = dot.map_or(0, |dot| mantissa_end - dot - 1);
    exponent = exponent.checked_sub(i64::try_from(fractional_digits).ok()?)?;

    let mut digits = String::with_capacity(digit_count);
    for &byte in &bytes[mantissa_start..mantissa_end] {
        if byte != b'.' {
            digits.push(byte as char);
        }
    }
    let Some(first_nonzero) = digits.bytes().position(|byte| byte != b'0') else {
        return Some(DecimalNumber {
            negative: false,
            digits: String::new(),
            exponent: 0,
        });
    };
    digits.replace_range(..first_nonzero, "");

    Some(DecimalNumber {
        negative,
        digits,
        exponent,
    })
}

/// 比较两个精确十进制数。
fn compare_numbers(a: &DecimalNumber, b: &DecimalNumber) -> Ordering {
    let a_zero = a.digits.is_empty();
    let b_zero = b.digits.is_empty();
    if a_zero || b_zero {
        return match (a_zero, b_zero) {
            (true, true) => Ordering::Equal,
            (true, false) => {
                if b.negative {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            (false, true) => {
                if a.negative {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (false, false) => unreachable!(),
        };
    }

    if a.negative != b.negative {
        return if a.negative {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }

    let magnitude = compare_magnitudes(a, b);
    if a.negative {
        magnitude.reverse()
    } else {
        magnitude
    }
}

/// 比较两个非零十进制数的绝对值。
fn compare_magnitudes(a: &DecimalNumber, b: &DecimalNumber) -> Ordering {
    let a_scale = a.digits.len() as i128 + i128::from(a.exponent);
    let b_scale = b.digits.len() as i128 + i128::from(b.exponent);
    let scale_order = a_scale.cmp(&b_scale);
    if scale_order != Ordering::Equal {
        return scale_order;
    }

    let max_len = a.digits.len().max(b.digits.len());
    let a_digits = a.digits.as_bytes();
    let b_digits = b.digits.as_bytes();
    for index in 0..max_len {
        let a_digit = a_digits.get(index).copied().unwrap_or(b'0');
        let b_digit = b_digits.get(index).copied().unwrap_or(b'0');
        let digit_order = a_digit.cmp(&b_digit);
        if digit_order != Ordering::Equal {
            return digit_order;
        }
    }
    Ordering::Equal
}

/// 按给定的列键排序（第一个键为主键）。
///
/// 有限数字排在文本之前；数字按精确十进制值比较，文本按自然序比较。
/// 比较键相同时按原始字符串的字典序打破平局，因此排序结果不依赖输入顺序。
///
/// 列索引越界（任意一行缺少该列）时返回 `Err(TekalError::InvalidRange)`。
/// 排序是稳定的：关键字完全相同的行保持原有相对顺序。
pub fn sort_rows(rows: &mut [Vec<String>], keys: &[(usize, SortDir)]) -> Result<()> {
    for (col, _) in keys {
        for row in rows.iter() {
            if *col >= row.len() {
                return Err(TekalError::InvalidRange);
            }
        }
    }
    if keys.is_empty() || rows.len() < 2 {
        return Ok(());
    }

    let mut index: Vec<usize> = (0..rows.len()).collect();
    index.sort_by(|&x, &y| {
        for (col, dir) in keys {
            let ord = compare_cell(&rows[x][*col], &rows[y][*col]);
            let ord = match dir {
                SortDir::Asc => ord,
                SortDir::Desc => ord.reverse(),
            };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        // 兜底比较原始下标，保证结果稳定。
        x.cmp(&y)
    });

    // 按新顺序搬运数据，避免克隆字段内容。
    let mut owned: Vec<Vec<String>> = Vec::with_capacity(rows.len());
    for row in rows.iter_mut() {
        owned.push(std::mem::take(row));
    }
    let mut reordered: Vec<Vec<String>> = Vec::with_capacity(owned.len());
    for &i in &index {
        reordered.push(std::mem::take(&mut owned[i]));
    }
    for (slot, value) in rows.iter_mut().zip(reordered) {
        *slot = value;
    }
    Ok(())
}

/// 去重：保留首次出现的行，返回这些行在原数组中的下标。
pub fn dedup_rows(rows: &[Vec<String>]) -> Vec<usize> {
    let mut seen: HashSet<&[String]> = HashSet::new();
    let mut out: Vec<usize> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if seen.insert(row.as_slice()) {
            out.push(index);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{compare_cell, natural_cmp};
    use std::cmp::Ordering;

    fn comparator_corpus() -> Vec<&'static str> {
        vec![
            "",
            " ",
            "\t",
            "0",
            "-0",
            "+0",
            "00",
            "1",
            "01",
            "1.0",
            "1.00",
            "1.1",
            "1.10",
            "1.2",
            "1.05x",
            "2",
            "10",
            "-1",
            "-2",
            "-10",
            "+2",
            ".5",
            "1.",
            "1e3",
            "1e-3",
            "v2",
            "v02",
            "v10",
            "file2",
            "file10",
            "9007199254740992",
            "9007199254740993",
            "18446744073709551615",
            "18446744073709551616",
            "-9007199254740993",
            "-9007199254740992",
            "NaN",
            "inf",
            "1e999",
            "!",
            "a",
            "a1",
            "a01",
            " 2 ",
        ]
    }

    #[test]
    fn cell_comparator_is_antisymmetric() {
        let corpus = comparator_corpus();
        for a in &corpus {
            for b in &corpus {
                let ab = compare_cell(a, b);
                assert_eq!(ab, compare_cell(b, a).reverse(), "a={a:?}, b={b:?}");
                assert_eq!(ab == Ordering::Equal, *a == *b, "a={a:?}, b={b:?}");
            }
        }
    }

    #[test]
    fn cell_comparator_is_transitive() {
        let corpus = comparator_corpus();
        for a in &corpus {
            for b in &corpus {
                for c in &corpus {
                    let ab = compare_cell(a, b);
                    let bc = compare_cell(b, c);
                    let ac = compare_cell(a, c);
                    if ab != Ordering::Greater && bc != Ordering::Greater {
                        assert_ne!(
                            ac,
                            Ordering::Greater,
                            "a={a:?}, b={b:?}, c={c:?}, ab={ab:?}, bc={bc:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn cell_comparator_orders_large_integers_exactly() {
        assert_eq!(
            compare_cell("9007199254740992", "9007199254740993"),
            Ordering::Less
        );
        assert_eq!(
            compare_cell("18446744073709551615", "18446744073709551616"),
            Ordering::Less
        );
        assert_eq!(
            compare_cell("-9007199254740993", "-9007199254740992"),
            Ordering::Less
        );
        assert_eq!(
            compare_cell("-18446744073709551616", "-18446744073709551615"),
            Ordering::Less
        );
        assert_eq!(
            compare_cell(
                "999999999999999999999999999999",
                "1000000000000000000000000000000"
            ),
            Ordering::Less
        );

        let smaller_huge = format!("1{}", "0".repeat(400));
        let larger_huge = format!("2{}", "0".repeat(400));
        let negative_huge = format!("-{larger_huge}");
        assert_eq!(compare_cell(&smaller_huge, &larger_huge), Ordering::Less);
        assert_eq!(compare_cell(&negative_huge, "-1"), Ordering::Less);
        assert_eq!(compare_cell(&negative_huge, &smaller_huge), Ordering::Less);
    }

    #[test]
    fn mixed_numeric_and_text_comparison_has_no_cycle() {
        assert_eq!(compare_cell("1.2", "1.10"), Ordering::Greater);
        assert_eq!(compare_cell("1.10", "1.05x"), Ordering::Less);
        assert_eq!(compare_cell("1.05x", "1.2"), Ordering::Greater);
    }

    #[test]
    fn natural_cmp_remains_transitive_with_leading_zero_equivalence() {
        let corpus = comparator_corpus();
        for a in &corpus {
            for b in &corpus {
                for c in &corpus {
                    let ab = natural_cmp(a, b);
                    let bc = natural_cmp(b, c);
                    let ac = natural_cmp(a, c);
                    if ab != Ordering::Greater && bc != Ordering::Greater {
                        assert_ne!(ac, Ordering::Greater, "a={a:?}, b={b:?}, c={c:?}");
                    }
                }
            }
        }
    }
}
