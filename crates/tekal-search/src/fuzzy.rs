//! 模糊匹配（fuzzy matching）。

use std::ops::Range;

use tekal_core::position::Span;

/// 模糊查找：返回待搜索文本中与模式「足够接近」的词元区间。
///
/// ## 算法
///
/// 1. **切词**：把待搜索文本切分为词元——连续的字母/数字组成一个词元，
///    其余（非字母数字）字符各自成为一个单字符词元。切分只在字符边界上进行，
///    非 UTF-8 字节按普通字节处理。
/// 2. **预筛**：只有当词元的**字符数**与模式的字符数相差不超过 `max_distance`
///    时，才值得计算编辑距离。编辑距离至少与长度差相等，因此这一步能廉价地
///    排除掉绝大多数候选，是大文本上保持性能的关键。
/// 3. **编辑距离**：用 Levenshtein 距离（插入 / 删除 / 替换各计 1）比较词元与模式，
///    距离不超过 `max_distance` 即视为命中，返回**整个词元**的区间。
///
/// ## 限制
///
/// - 只有「字母数字词元」参与匹配：单字符分隔符仅用于切分，否则搜索 `a` 会把
///   每一个标点都算作命中，产生噪声。
/// - 命中的是整个词元，模式不会跨越词元边界，也不做子串级模糊匹配。
/// - 编辑距离按 Unicode 标量（字符）计算，而不是按字节。
/// - 本函数默认**区分大小写**；`Searcher` 会按 `MatchOptions::case_sensitive`
///   选择是否使用大小写不敏感的变体。
pub fn fuzzy_find(haystack: &[u8], pattern: &str, max_distance: u32) -> Vec<Span> {
    fuzzy_find_with_case(haystack, pattern, max_distance, true)
}

/// 模糊查找的内部实现，可指定是否区分大小写。
pub(crate) fn fuzzy_find_with_case(
    haystack: &[u8],
    pattern: &str,
    max_distance: u32,
    case_sensitive: bool,
) -> Vec<Span> {
    let mut spans = Vec::new();
    fuzzy_find_with_case_in_range(
        haystack,
        pattern,
        max_distance,
        case_sensitive,
        0..haystack.len(),
        |span| {
            spans.push(span);
            true
        },
    );
    spans
}

/// 在给定字节区间内模糊查找，并在回调返回 `false` 时提前停止。
///
/// 扫描会从起点所在的词元边界开始，且只返回完整落在区间内的词元，
/// 因此区间切在词元中间时不会产生虚假的部分词元命中。
pub(crate) fn fuzzy_find_with_case_in_range<F>(
    haystack: &[u8],
    pattern: &str,
    max_distance: u32,
    case_sensitive: bool,
    range: Range<usize>,
    mut emit: F,
) where
    F: FnMut(Span) -> bool,
{
    let pattern_chars: Vec<char> = if case_sensitive {
        pattern.chars().collect()
    } else {
        pattern.chars().flat_map(|c| c.to_lowercase()).collect()
    };
    let range_end = range.end.min(haystack.len());
    if pattern_chars.is_empty() || range.start >= range_end {
        // 空模式不匹配任何内容，避免把整篇文本都命中。
        return;
    }

    let scan_start = fuzzy_scan_start(haystack, range.start, case_sensitive);
    let mut scratch: Vec<usize> = Vec::new();
    let mut token: Vec<char> = Vec::new();
    let mut token_start = 0usize;
    let mut in_token = false;

    let flush = |token: &mut Vec<char>,
                 token_start: usize,
                 end: usize,
                 pattern_chars: &[char],
                 max_distance: u32,
                 scratch: &mut Vec<usize>,
                 emit: &mut F| {
        if token.is_empty() {
            return true;
        }
        let in_range = token_start >= range.start && end <= range_end;
        let len_diff = token.len().abs_diff(pattern_chars.len());
        if !in_range || len_diff > max_distance as usize {
            token.clear();
            return true;
        }
        let distance = levenshtein(token, pattern_chars, scratch);
        let matched = distance <= max_distance as usize;
        token.clear();
        if matched {
            emit(Span::new(token_start as u64, end as u64))
        } else {
            true
        }
    };

    let mut cursor = scan_start;
    while cursor < haystack.len() {
        if in_token {
            if cursor >= range_end && range_end < haystack.len() {
                let (next, _) = decode_utf8_char(haystack, cursor);
                if is_fuzzy_word(next, case_sensitive) {
                    // 词元越过区间终点，完整词元不属于本次查询。
                    return;
                }
            }
        } else if cursor >= range_end {
            break;
        }

        let (character, width) = decode_utf8_char(haystack, cursor);
        let normalized = normalize_char(character, case_sensitive);
        if is_fuzzy_word(character, case_sensitive) {
            if !in_token {
                in_token = true;
                token_start = cursor;
            }
            token.push(normalized);
        } else if in_token {
            if !flush(
                &mut token,
                token_start,
                cursor,
                &pattern_chars,
                max_distance,
                &mut scratch,
                &mut emit,
            ) {
                return;
            }
            in_token = false;
        }
        cursor += width;
    }
    if in_token {
        let _ = flush(
            &mut token,
            token_start,
            haystack.len(),
            &pattern_chars,
            max_distance,
            &mut scratch,
            &mut emit,
        );
    }
}

/// 找到起点之前最近的词元边界，保留跨区间词元的上下文。
fn fuzzy_scan_start(haystack: &[u8], start: usize, case_sensitive: bool) -> usize {
    let mut cursor = start;
    while cursor > 0 {
        let (char_start, character) = decode_utf8_char_before(haystack, cursor);
        if is_fuzzy_word(character, case_sensitive) {
            cursor = char_start;
        } else {
            return char_start;
        }
    }
    cursor
}

/// 模糊匹配使用的词字符判定，与大小写规范化规则保持一致。
fn is_fuzzy_word(character: char, case_sensitive: bool) -> bool {
    let normalized = normalize_char(character, case_sensitive);
    normalized.is_alphanumeric() || normalized == '_'
}

fn normalize_char(character: char, case_sensitive: bool) -> char {
    if case_sensitive {
        character
    } else {
        character.to_lowercase().next().unwrap_or(character)
    }
}

/// 从 `index` 前解码一个字符，返回字符起点与字符本身。
fn decode_utf8_char_before(bytes: &[u8], index: usize) -> (usize, char) {
    let mut start = index - 1;
    while start > 0 && index - start < 4 && bytes[start] & 0xC0 == 0x80 {
        start -= 1;
    }
    let (character, width) = decode_utf8_char(bytes, start);
    if start + width == index {
        (start, character)
    } else {
        (index - 1, char::REPLACEMENT_CHARACTER)
    }
}

/// 计算两个字符序列之间的 Levenshtein 编辑距离。
///
/// `scratch` 为可复用的工作缓冲区，避免在长文本上为每个词元反复分配内存。
fn levenshtein(a: &[char], b: &[char], scratch: &mut Vec<usize>) -> usize {
    let n = b.len();
    if a.is_empty() {
        return n;
    }
    if b.is_empty() {
        return a.len();
    }
    if scratch.len() != 2 * (n + 1) {
        scratch.clear();
        scratch.resize(2 * (n + 1), 0);
    }
    let (mut left, mut right) = scratch.split_at_mut(n + 1);
    for (j, value) in left.iter_mut().enumerate() {
        *value = j;
    }
    for (i, ca) in a.iter().enumerate() {
        right[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            right[j + 1] = (left[j + 1] + 1).min(right[j] + 1).min(left[j] + cost);
        }
        std::mem::swap(&mut left, &mut right);
    }
    left[n]
}

/// 从字节偏移 `index` 处解码一个字符，返回（字符，字节宽度）。
///
/// 非法 UTF-8 序列按单字节处理，保证函数在任何输入下都不会 panic。
fn decode_utf8_char(bytes: &[u8], index: usize) -> (char, usize) {
    let first = bytes[index];
    if first < 0x80 {
        return (first as char, 1);
    }
    let width = utf8_width(first);
    let end = (index + width).min(bytes.len());
    match std::str::from_utf8(&bytes[index..end])
        .ok()
        .and_then(|s| s.chars().next())
    {
        Some(c) => (c, end - index),
        None => (char::REPLACEMENT_CHARACTER, 1),
    }
}

/// 根据 UTF-8 首字节推断字符宽度。
fn utf8_width(first: u8) -> usize {
    if first & 0xE0 == 0xC0 {
        2
    } else if first & 0xF0 == 0xE0 {
        3
    } else if first & 0xF8 == 0xF0 {
        4
    } else {
        1
    }
}
