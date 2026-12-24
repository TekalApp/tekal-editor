//! 搜索模式、匹配选项与搜索器实现。

use std::ops::Range;

use memchr::memmem;
use regex::bytes::{Regex, RegexBuilder};
use tekal_core::error::{Result, TekalError};
use tekal_core::position::{Offset, Span};

use crate::fuzzy::fuzzy_find_with_case_in_range;
use crate::number::{parse_escapes, parse_number_range_typed, NumberRange};

/// 匹配选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MatchOptions {
    /// 是否区分大小写，默认 `false`。
    pub case_sensitive: bool,
    /// 是否要求整词匹配：命中区间的左右必须是非词字符。
    pub whole_word: bool,
    /// 是否要求整段匹配：命中区间必须与被搜索的区间完全相同。
    pub whole_string: bool,
    /// 是否让 `find_all` 倒序（按起点降序）返回结果；不影响 `find_next` / `find_prev`。
    pub reverse: bool,
    /// 选择正则引擎；当 `MatchMode` 为 `Literal` 时用它切换引擎。
    pub regex: bool,
    /// 选择转义序列引擎；当 `MatchMode` 为 `Literal` 时用它切换引擎。
    pub escape_sequences: bool,
    /// 选择数字范围引擎；当 `MatchMode` 为 `Literal` 时用它切换引擎。
    pub number_range: bool,
    /// 选择模糊匹配引擎；当 `MatchMode` 为 `Literal` 时用它切换引擎。
    pub fuzzy: bool,
    /// 模糊匹配允许的最大编辑距离，默认 `0`。
    pub fuzzy_max_distance: u32,
    /// 数字范围显式下界；与 `number_max` 同时设置时覆盖模式解析结果。
    pub number_min: Option<i64>,
    /// 数字范围显式上界；与 `number_min` 同时设置时覆盖模式解析结果。
    pub number_max: Option<i64>,
}

/// 搜索模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    /// 字面量（字节子串）匹配。
    Literal,
    /// 正则匹配（RE2 风格，不支持反向引用与前后瞻）。
    Regex,
    /// 转义序列匹配：模式中的 `\n` 等转义先被解析成字节，再做字面量匹配。
    EscapeSequence,
    /// 数字范围匹配：命中区间内取值落在上下界之间的整数或 IPv4 地址。
    NumberRange,
    /// 模糊匹配：按编辑距离比较词元。
    Fuzzy,
}

/// 搜索引擎。
///
/// `Searcher` 持有已编译的模式，可以对任意字节缓冲区重复搜索。
/// 它不持有全局状态，且是 `Send + Sync` 的。
#[derive(Debug)]
pub struct Searcher {
    /// 实际生效的搜索模式。
    mode: MatchMode,
    /// 匹配选项。
    opts: MatchOptions,
    /// 原始模式文本（模糊匹配使用）。
    pattern: String,
    /// 字面量 / 转义模式下的待匹配字节。
    literal: Vec<u8>,
    /// 正则模式下的已编译正则。
    regex: Option<Regex>,
    /// 数字范围模式下的闭区间；保留 IPv4 / 整数类型信息。
    number_range: Option<NumberRange>,
    /// 空模式标记：直接返回空结果，绝不死循环。
    empty: bool,
}

impl Searcher {
    /// 构建搜索器。
    ///
    /// `MatchMode` 决定使用哪个引擎；当它为 `MatchMode::Literal` 时，
    /// `MatchOptions` 中的 `regex` / `escape_sequences` / `number_range` / `fuzzy`
    /// 开关可以切换到对应引擎（多个开关同时为真时按上述顺序取第一个）。
    ///
    /// **正则模式的能力边界**：由 `regex` crate（RE2 风格）编译，
    /// **不支持反向引用与前后瞻**——这是为了保证线性时间复杂度、杜绝
    /// 灾难性回溯（ReDoS）。非法模式（例如 `(a)\1`）会返回
    /// `Err(TekalError::RegexInvalid(msg))`，`msg` 包含引擎给出的错误说明，
    /// UI 应据此提示用户「本引擎不支持反向引用与前后瞻」。
    ///
    /// **空模式**：模式为空串且选项有效时构造一个「永不命中」的搜索器，
    /// 所有查询都返回空结果；数字范围的显式选项非法时仍返回 `InvalidRange`。
    ///
    /// **大小写**：大小写不敏感为 ASCII 语义，只折叠 `A-Z` / `a-z`，
    /// 不做完整的 Unicode 大小写折叠。
    pub fn new(pattern: &str, mode: MatchMode, opts: MatchOptions) -> Result<Self> {
        let mode = resolve_mode(mode, opts);
        // 显式范围属于调用方输入，即使模式为空也应先校验，不能静默忽略非法区间。
        let explicit_range = match mode {
            MatchMode::NumberRange => explicit_range(&opts)?,
            _ => None,
        };
        if pattern.is_empty() {
            return Ok(Searcher {
                mode,
                opts,
                pattern: String::new(),
                literal: Vec::new(),
                regex: None,
                number_range: None,
                empty: true,
            });
        }
        match mode {
            MatchMode::Literal => Ok(Searcher {
                mode,
                opts,
                pattern: pattern.to_string(),
                literal: pattern.as_bytes().to_vec(),
                regex: None,
                number_range: None,
                empty: false,
            }),
            MatchMode::EscapeSequence => Ok(Searcher {
                mode,
                opts,
                pattern: pattern.to_string(),
                literal: parse_escapes(pattern)?,
                regex: None,
                number_range: None,
                empty: false,
            }),
            MatchMode::Regex => {
                let regex = RegexBuilder::new(pattern)
                    .case_insensitive(!opts.case_sensitive)
                    .build()
                    .map_err(|err| TekalError::RegexInvalid(err.to_string()))?;
                Ok(Searcher {
                    mode,
                    opts,
                    pattern: pattern.to_string(),
                    literal: Vec::new(),
                    regex: Some(regex),
                    number_range: None,
                    empty: false,
                })
            }
            MatchMode::NumberRange => {
                let range = match explicit_range {
                    // 调用方显式给出了上下界时以选项为准。
                    Some(range) => range,
                    None => parse_number_range_typed(pattern)?,
                };
                Ok(Searcher {
                    mode,
                    opts,
                    pattern: pattern.to_string(),
                    literal: Vec::new(),
                    regex: None,
                    number_range: Some(range),
                    empty: false,
                })
            }
            MatchMode::Fuzzy => Ok(Searcher {
                mode,
                opts,
                pattern: pattern.to_string(),
                literal: Vec::new(),
                regex: None,
                number_range: None,
                empty: false,
            }),
        }
    }

    /// 在区间内查找全部不重叠的命中。
    ///
    /// 返回的区间按起点升序排列；当 `MatchOptions::reverse` 为真时按降序排列。
    /// `range` 越界（起点大于终点，或终点超出缓冲区长度）返回
    /// `Err(TekalError::InvalidRange)`。
    pub fn find_all(&self, haystack: &[u8], range: Range<Offset>) -> Result<Vec<Span>> {
        let length = haystack.len() as Offset;
        if range.start > range.end || range.end > length {
            return Err(TekalError::InvalidRange);
        }
        if self.empty {
            return Ok(Vec::new());
        }
        let start = range.start as usize;
        let end = range.end as usize;
        let mut spans = self.find_spans(haystack, start, end, (start, end), SearchLimit::All);
        if self.opts.reverse {
            spans.reverse();
        }
        Ok(spans)
    }

    /// 从 `from` 开始查找下一个命中。
    ///
    /// `from` 超出缓冲区长度时返回 `Ok(None)`（而不是错误）。
    /// `MatchOptions::whole_string` 在此以「整个缓冲区」为参照。
    pub fn find_next(&self, haystack: &[u8], from: Offset) -> Result<Option<Span>> {
        let length = haystack.len() as Offset;
        if from > length {
            return Ok(None);
        }
        if self.empty {
            return Ok(None);
        }
        let start = from as usize;
        let mut spans = self.find_spans(
            haystack,
            start,
            haystack.len(),
            (0, haystack.len()),
            SearchLimit::First,
        );
        Ok(spans.pop())
    }

    /// 查找上一个命中：返回最后一个「结束位置不超过 `before`」的命中。
    ///
    /// `before` 超出缓冲区长度时按缓冲区长度处理。
    /// `MatchOptions::whole_string` 在此以「整个缓冲区」为参照。
    pub fn find_prev(&self, haystack: &[u8], before: Offset) -> Result<Option<Span>> {
        if self.empty {
            return Ok(None);
        }
        let length = haystack.len() as Offset;
        let end = before.min(length) as usize;
        let mut spans = self.find_spans(haystack, 0, end, (0, haystack.len()), SearchLimit::Last);
        Ok(spans.pop())
    }

    /// 按模式收集区间 `[start, end)` 内的命中，并应用整段 / 整词过滤。
    ///
    /// `SearchLimit::First` 在首个命中后停止扫描；`Last` 只保留最后一个命中，
    /// 因此单个命中的查找不会为全部结果分配内存。
    fn find_spans(
        &self,
        haystack: &[u8],
        start: usize,
        end: usize,
        whole_string_range: (usize, usize),
        limit: SearchLimit,
    ) -> Vec<Span> {
        let mut spans = Vec::with_capacity(match limit {
            SearchLimit::All => 0,
            SearchLimit::First | SearchLimit::Last => 1,
        });
        let mut emit = |span: Span| {
            if !self.span_matches_options(haystack, span, whole_string_range) {
                return true;
            }
            match limit {
                SearchLimit::All => spans.push(span),
                SearchLimit::First => {
                    spans.push(span);
                    return false;
                }
                SearchLimit::Last => {
                    if spans.is_empty() {
                        spans.push(span);
                    } else {
                        spans[0] = span;
                    }
                }
            }
            true
        };
        match self.mode {
            MatchMode::Literal | MatchMode::EscapeSequence => {
                self.find_literal(haystack, start, end, &mut emit)
            }
            MatchMode::Regex => self.find_regex(haystack, start, end, &mut emit),
            MatchMode::NumberRange => self.find_numbers(haystack, start, end, &mut emit),
            MatchMode::Fuzzy => self.find_fuzzy(haystack, start, end, &mut emit),
        }
        spans
    }

    /// 判断一个命中是否满足整段 / 整词选项。
    fn span_matches_options(
        &self,
        haystack: &[u8],
        span: Span,
        whole_string_range: (usize, usize),
    ) -> bool {
        if self.opts.whole_string
            && (span.start as usize != whole_string_range.0
                || span.end as usize != whole_string_range.1)
        {
            return false;
        }
        !self.opts.whole_word || is_word_bounded(haystack, span.start as usize, span.end as usize)
    }

    /// 字面量匹配。
    ///
    /// 区分大小写时使用 `memchr::memmem` 做高效子串查找；
    /// 不区分大小写时先用首字节的两种大小写定位候选位置，再逐字节比较
    /// （ASCII 语义，不做完整 Unicode 大小写折叠）。
    fn find_literal<F>(&self, haystack: &[u8], start: usize, end: usize, mut emit: F)
    where
        F: FnMut(Span) -> bool,
    {
        let pattern = &self.literal[..];
        if pattern.is_empty() {
            return;
        }
        let slice = &haystack[start..end];
        if self.opts.case_sensitive {
            let finder = memmem::Finder::new(pattern);
            for position in finder.find_iter(slice) {
                if !emit(Span::new(
                    (start + position) as Offset,
                    (start + position + pattern.len()) as Offset,
                )) {
                    return;
                }
            }
            return;
        }

        let lower = pattern[0].to_ascii_lowercase();
        let upper = pattern[0].to_ascii_uppercase();
        let mut cursor = 0usize;
        let mut last_end = 0usize;
        while cursor < slice.len() {
            let found = if lower == upper {
                memchr::memchr(lower, &slice[cursor..])
            } else {
                memchr::memchr2(lower, upper, &slice[cursor..])
            };
            let Some(offset) = found else { break };
            let position = cursor + offset;
            cursor = position + 1;
            // 命中不允许与上一个命中重叠。
            if position < last_end || position + pattern.len() > slice.len() {
                continue;
            }
            let candidate = &slice[position..position + pattern.len()];
            let matched = candidate
                .iter()
                .zip(pattern.iter())
                .all(|(left, right)| left.eq_ignore_ascii_case(right));
            if matched {
                if !emit(Span::new(
                    (start + position) as Offset,
                    (start + position + pattern.len()) as Offset,
                )) {
                    return;
                }
                last_end = position + pattern.len();
            }
        }
    }

    /// 正则匹配。
    fn find_regex<F>(&self, haystack: &[u8], start: usize, end: usize, mut emit: F)
    where
        F: FnMut(Span) -> bool,
    {
        let Some(regex) = self.regex.as_ref() else {
            return;
        };
        for found in regex.find_iter(&haystack[start..end]) {
            if !emit(Span::new(
                (start + found.start()) as Offset,
                (start + found.end()) as Offset,
            )) {
                return;
            }
        }
    }

    /// 数字范围匹配：命中取值落在闭区间内的整数。
    ///
    /// 每个位置取**最长**的数字串，因此 `12345` 只会作为一个整体参与判断，
    /// 不会被拆成 `234` 这样的子串命中。数字可以带符号，且符号计入命中区间。
    /// IPv4 范围只识别完整地址，并按大端序转换为 `u32` 比较。
    fn find_numbers<F>(&self, haystack: &[u8], start: usize, end: usize, mut emit: F)
    where
        F: FnMut(Span) -> bool,
    {
        let Some(range) = self.number_range else {
            return;
        };
        match range {
            NumberRange::Integer { min, max } => {
                let mut cursor = start;
                while cursor < end {
                    let byte = haystack[cursor];
                    let mut sign_start = cursor;
                    let mut digits_start = cursor;
                    let mut negative = false;
                    if (byte == b'-' || byte == b'+')
                        && cursor + 1 < end
                        && haystack[cursor + 1].is_ascii_digit()
                    {
                        let previous_is_digit =
                            cursor > start && haystack[cursor - 1].is_ascii_digit();
                        if byte == b'-' && previous_is_digit {
                            // 前一位是数字时，'-' 是运算符而不是符号（如 "1-100"）。
                            cursor += 1;
                            continue;
                        }
                        negative = byte == b'-';
                        sign_start = cursor;
                        digits_start = cursor + 1;
                    }
                    if !haystack[digits_start].is_ascii_digit() {
                        cursor += 1;
                        continue;
                    }
                    let mut digits_end = digits_start;
                    while digits_end < end && haystack[digits_end].is_ascii_digit() {
                        digits_end += 1;
                    }
                    // 小数部分（如 "3.14" 中的 "14"）不是独立整数。
                    let is_fraction = digits_start >= start + 2
                        && haystack[digits_start - 1] == b'.'
                        && haystack[digits_start - 2].is_ascii_digit();
                    if !is_fraction {
                        if let Some(value) =
                            parse_signed_number(&haystack[digits_start..digits_end], negative)
                        {
                            if value >= min
                                && value <= max
                                && !emit(Span::new(sign_start as Offset, digits_end as Offset))
                            {
                                return;
                            }
                        }
                    }
                    cursor = digits_end;
                }
            }
            NumberRange::Ipv4 { min, max } => {
                let mut cursor = start;
                while cursor < end {
                    if haystack[cursor].is_ascii_digit() && ipv4_can_start(haystack, cursor) {
                        if let Some((value, literal_end)) =
                            parse_ipv4_literal(haystack, cursor, end)
                        {
                            if ipv4_can_end(haystack, literal_end)
                                && value >= min
                                && value <= max
                                && !emit(Span::new(cursor as Offset, literal_end as Offset))
                            {
                                return;
                            }
                            cursor = literal_end;
                            continue;
                        }
                    }
                    cursor += 1;
                }
            }
        }
    }

    /// 模糊匹配：按词元与模式的编辑距离命中。
    fn find_fuzzy<F>(&self, haystack: &[u8], start: usize, end: usize, mut emit: F)
    where
        F: FnMut(Span) -> bool,
    {
        fuzzy_find_with_case_in_range(
            haystack,
            &self.pattern,
            self.opts.fuzzy_max_distance,
            self.opts.case_sensitive,
            start..end,
            &mut emit,
        );
    }
}

/// 依据选项开关决定实际使用的引擎。
fn resolve_mode(mode: MatchMode, opts: MatchOptions) -> MatchMode {
    match mode {
        MatchMode::Literal => {
            if opts.regex {
                MatchMode::Regex
            } else if opts.escape_sequences {
                MatchMode::EscapeSequence
            } else if opts.number_range {
                MatchMode::NumberRange
            } else if opts.fuzzy {
                MatchMode::Fuzzy
            } else {
                MatchMode::Literal
            }
        }
        other => other,
    }
}

/// 从选项中读取显式给出的数字范围。
///
/// 两个边界都为 `None` 时使用模式中解析的范围；只设置一个边界或下界大于
/// 上界都属于非法输入。`Option` 让显式 `0..0` 与「未设置」可以无歧义地区分。
fn explicit_range(opts: &MatchOptions) -> Result<Option<NumberRange>> {
    match (opts.number_min, opts.number_max) {
        (None, None) => Ok(None),
        (Some(min), Some(max)) if min <= max => Ok(Some(NumberRange::Integer { min, max })),
        _ => Err(TekalError::InvalidRange),
    }
}

/// 解析带符号的十进制整数；溢出返回 `None`（视为不在任何范围内）。
fn parse_signed_number(digits: &[u8], negative: bool) -> Option<i64> {
    let mut value = 0i64;
    for digit in digits {
        let digit = i64::from(digit - b'0');
        value = if negative {
            value.checked_mul(10)?.checked_sub(digit)?
        } else {
            value.checked_mul(10)?.checked_add(digit)?
        };
    }
    Some(value)
}

/// 在字节区间内解析一个完整 IPv4 字面量，返回大端序值与结束偏移。
fn parse_ipv4_literal(haystack: &[u8], start: usize, end: usize) -> Option<(u32, usize)> {
    let mut cursor = start;
    let mut value = 0u32;
    for part in 0..4 {
        let digits_start = cursor;
        let mut octet = 0u32;
        while cursor < end && haystack[cursor].is_ascii_digit() {
            octet = octet
                .checked_mul(10)?
                .checked_add(u32::from(haystack[cursor] - b'0'))?;
            if octet > 255 {
                return None;
            }
            cursor += 1;
        }
        if cursor == digits_start {
            return None;
        }
        value = (value << 8) | octet;
        if part < 3 {
            if cursor >= end || haystack[cursor] != b'.' {
                return None;
            }
            cursor += 1;
        }
    }
    Some((value, cursor))
}

/// IPv4 起点不能紧邻词字符，也不能是更长点分数字串的后半部分。
fn ipv4_can_start(haystack: &[u8], start: usize) -> bool {
    if start > 0 {
        if char_before(haystack, start).is_some_and(is_word_char) {
            return false;
        }
        if haystack[start - 1] == b'.' && start >= 2 && haystack[start - 2].is_ascii_digit() {
            return false;
        }
    }
    true
}

/// IPv4 终点不能紧邻词字符，也不能是更长点分数字串的前半部分。
fn ipv4_can_end(haystack: &[u8], end: usize) -> bool {
    if char_after(haystack, end).is_some_and(is_word_char) {
        return false;
    }
    if end < haystack.len()
        && haystack[end] == b'.'
        && end + 1 < haystack.len()
        && haystack[end + 1].is_ascii_digit()
    {
        return false;
    }
    true
}

/// 单次查找的结果保留策略。
#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchLimit {
    All,
    First,
    Last,
}

/// 判断命中区间两侧是否为非词字符。
///
/// 词字符为 `[A-Za-z0-9_]` 以及任意非 ASCII 的字母 / 数字
/// （用 `char::is_alphanumeric()` 判定）。
fn is_word_bounded(haystack: &[u8], start: usize, end: usize) -> bool {
    let before = char_before(haystack, start);
    let after = char_after(haystack, end);
    !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
}

/// 是否为词字符。
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 取 `index` 之前的字符（可能跨越多个 UTF-8 字节）。
fn char_before(haystack: &[u8], index: usize) -> Option<char> {
    if index == 0 {
        return None;
    }
    let mut back = 1usize;
    while back <= 4 && back <= index {
        let start = index - back;
        let lead = haystack[start];
        if lead & 0xC0 != 0x80 {
            // 找到 UTF-8 起始字节
            let width = utf8_char_width(lead);
            if start + width == index {
                return decode_char(&haystack[start..index]);
            }
            return None;
        }
        back += 1;
    }
    None
}

/// 取 `index` 处的字符。
fn char_after(haystack: &[u8], index: usize) -> Option<char> {
    if index >= haystack.len() {
        return None;
    }
    let lead = haystack[index];
    if lead < 0x80 {
        return Some(lead as char);
    }
    let width = utf8_char_width(lead);
    let end = (index + width).min(haystack.len());
    decode_char(&haystack[index..end])
}

/// 根据 UTF-8 首字节推断字符宽度。
fn utf8_char_width(lead: u8) -> usize {
    if lead & 0xE0 == 0xC0 {
        2
    } else if lead & 0xF0 == 0xE0 {
        3
    } else if lead & 0xF8 == 0xF0 {
        4
    } else {
        1
    }
}

/// 解码一个 UTF-8 字符；非法序列返回 `None`。
fn decode_char(bytes: &[u8]) -> Option<char> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| text.chars().next())
}
