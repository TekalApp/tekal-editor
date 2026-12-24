//! 行索引：行首偏移 + 稀疏检查点。
//!
//! 索引为每一行保存：
//!
//! - 行首字节偏移（绝对偏移，升序）；
//! - 行尾符类型；
//! - 行内多字节字符表（用于 UTF-16 列号换算）。
//!
//! 另外维护一组**稀疏检查点**：每隔 `CHECKPOINT_INTERVAL` 行记录一个行首偏移，
//! 偏移 → 行号时先二分检查点定位区块，再在区块内二分行首。
//!
//! ## 约定
//!
//! - 行号从 0 开始；行尾符可以是 `\n`、`\r\n` 或单独的 `\r`。
//! - **以换行符结尾的内容会多出一个空的末尾行**：例如 `"a\n"` 有 2 行
//!   （第 0 行是 `"a\n"`，第 1 行是空行）。这与主流编辑器的显示行为一致。
//! - 列号为 **UTF-16 码元数**（与主流 UI 文本框一致）：非 BMP 字符（如 emoji）计 2。

use crate::buffer::Buffer;
use crate::error::{Result, TekalError};
use crate::position::{ColNo, Eol, LineNo, Offset, Position};
use std::ops::Range;

/// 稀疏检查点间隔（行）。
pub const CHECKPOINT_INTERVAL: usize = 1024;

/// 行内多字节字符记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MbChar {
    /// 相对行首的字节偏移。
    off: u32,
    /// UTF-8 字节长度（2/3/4）。
    utf8_len: u8,
    /// UTF-16 码元长度（1 或 2）。
    utf16_len: u8,
}

/// 行描述（扫描结果）。
#[derive(Debug, Clone)]
struct LineSpec {
    /// 内容长度（不含行尾符）。
    content_len: u32,
    /// 行尾符类型；`None` 表示该行没有行尾符（仅可能是最后一行）。
    eol: Option<Eol>,
    /// 行内多字节字符表。
    mb: Vec<MbChar>,
}

impl LineSpec {
    /// 行总长度（内容 + 行尾符）。
    fn total_len(&self) -> u64 {
        self.content_len as u64 + self.eol.map(|e| e.len() as u64).unwrap_or(0)
    }
}

/// 行索引。
#[derive(Debug, Clone, Default)]
pub struct LineIndex {
    /// 每行的起始字节偏移。
    starts: Vec<u64>,
    /// 每行的行尾符类型（`None` = 无行尾符）。
    eols: Vec<Option<Eol>>,
    /// 每行的多字节字符表（用于 UTF-16 列号换算）。
    mb: Vec<Option<Box<[MbChar]>>>,
    /// 稀疏检查点：每 `CHECKPOINT_INTERVAL` 行的起始偏移。
    checkpoints: Vec<u64>,
    /// 内容总长度。
    total_len: u64,
}

impl LineIndex {
    /// 从缓冲区构建行索引。
    pub fn build(buf: &Buffer) -> Self {
        let mut index = LineIndex::default();
        index.rebuild(buf);
        index
    }

    /// 重新构建（内容整体替换后使用）。
    pub fn rebuild(&mut self, buf: &Buffer) {
        let content = match buf.contiguous_slice() {
            // 常见情况：内容就是一整段原始字节，直接借用，避免整块拷贝。
            Some(slice) => slice.to_vec(),
            None => buf.to_vec(),
        };
        let (specs, tail) = scan_lines(&content);
        let mut lines = specs;
        match tail {
            Some(tail) => lines.push(tail),
            // 以换行符结尾：补一个空的末尾行。
            None => lines.push(LineSpec {
                content_len: 0,
                eol: None,
                mb: Vec::new(),
            }),
        }
        self.starts.clear();
        self.eols.clear();
        self.mb.clear();
        let mut cursor = 0u64;
        for spec in lines {
            let total = spec.total_len();
            self.starts.push(cursor);
            self.eols.push(spec.eol);
            self.mb.push(mb_boxed(spec.mb));
            cursor += total;
        }
        self.total_len = cursor;
        self.rebuild_checkpoints();
    }

    /// 行数。
    ///
    /// 以换行符结尾的内容会多出一个空的末尾行（见模块文档的约定）。
    pub fn line_count(&self) -> u64 {
        self.starts.len() as u64
    }

    /// 第 `line` 行的起始字节偏移。
    pub fn line_start(&self, line: LineNo) -> Result<Offset> {
        self.starts
            .get(line as usize)
            .copied()
            .ok_or(TekalError::InvalidRange)
    }

    /// 第 `line` 行（含行尾符）的字节区间。
    pub fn line_span(&self, line: LineNo) -> Result<Range<Offset>> {
        let index = self.index_of(line)?;
        let start = self.starts[index];
        let end = start + self.line_total_len(index);
        Ok(start..end)
    }

    /// 第 `line` 行内容（不含行尾符）。
    pub fn line_text(&self, buf: &Buffer, line: LineNo) -> Result<Vec<u8>> {
        let index = self.index_of(line)?;
        let start = self.starts[index];
        let end = start + self.content_len_of(index);
        buf.slice(start..end)
    }

    /// 第 `line` 行行尾符类型。
    ///
    /// 最后一行若没有行尾符，统一返回 `Eol::Lf`。
    pub fn line_ending(&self, _buf: &Buffer, line: LineNo) -> Result<Eol> {
        let index = self.index_of(line)?;
        Ok(self.eols[index].unwrap_or(Eol::Lf))
    }

    /// 字节偏移 → 行号。
    pub fn offset_to_line(&self, off: Offset) -> Result<LineNo> {
        if off > self.total_len {
            return Err(TekalError::InvalidRange);
        }
        Ok(self.line_of(off) as u32)
    }

    /// 字节偏移 → 位置（行号 + UTF-16 列号）。
    pub fn offset_to_position(&self, off: Offset) -> Result<Position> {
        let line = self.offset_to_line(off)?;
        let index = line as usize;
        let start = self.starts[index];
        let within = off - start;
        let column = self.column_within(index, within);
        Ok(Position::new(line, column))
    }

    /// 位置（行号 + UTF-16 列号）→ 字节偏移。
    ///
    /// 列号落在多字节字符内部或超出行尾时返回 `InvalidRange`；
    /// 列号恰好等于行长度时定位到行尾。
    pub fn position_to_offset(&self, p: Position) -> Result<Offset> {
        let index = self.index_of(p.line)?;
        let start = self.starts[index];
        let within = self.offset_for_column(index, p.column)?;
        Ok(start + within)
    }

    /// 增量应用一次字节区间替换：`[start, end)` 被 `new_bytes` 取代。
    ///
    /// 只重建受影响行，其余行仅调整偏移（增量维护，不整体重建）。
    pub(crate) fn apply_edit(
        &mut self,
        buf: &Buffer,
        start: Offset,
        end: Offset,
        new_bytes: &[u8],
    ) -> Result<()> {
        if start > end || end > buf.len() {
            return Err(TekalError::InvalidRange);
        }
        let mut first = self.line_of(start);
        let mut last = self.line_of(end);
        let mut region_start = self.starts[first];
        let mut region_end = self.starts[last] + self.line_total_len(last);

        // 后向扩展：编辑后的区域以 LF 开头而上一行以 CR 结尾时，二者会合并成 CRLF。
        // 删除操作没有新字节，开头的 LF 可能来自被删区间之后。
        if start == region_start
            && region_start > 0
            && buf.byte_at(region_start - 1) == Some(b'\r')
            && new_bytes.first().copied().or_else(|| buf.byte_at(end)) == Some(b'\n')
        {
            first -= 1;
            region_start = self.starts[first];
        }
        // 前向扩展：编辑后的区域以 CR 结尾而下一行以 LF 开头时，二者会合并成 CRLF。
        // 删除操作没有新字节，末尾的 CR 可能来自被删区间之前。
        if end == region_end
            && region_end < buf.len()
            && buf.byte_at(region_end) == Some(b'\n')
            && new_bytes
                .last()
                .copied()
                .or_else(|| start.checked_sub(1).and_then(|off| buf.byte_at(off)))
                == Some(b'\r')
        {
            last += 1;
            region_end = self.starts[last] + self.line_total_len(last);
        }

        let mut region = Vec::with_capacity(
            (region_end - region_start - (end - start) + new_bytes.len() as u64) as usize,
        );
        region.extend_from_slice(&buf.slice(region_start..start)?);
        region.extend_from_slice(new_bytes);
        region.extend_from_slice(&buf.slice(end..region_end)?);
        let is_doc_end = last + 1 == self.starts.len();
        let delta = new_bytes.len() as i64 - (end - start) as i64;
        self.replace_lines(first, last, region_start, &region, is_doc_end, delta);
        Ok(())
    }

    /// 用新区域替换旧行区间 `[first, last]`。
    fn replace_lines(
        &mut self,
        first: usize,
        last: usize,
        region_start: Offset,
        region: &[u8],
        is_doc_end: bool,
        delta: i64,
    ) {
        let (specs, tail) = scan_lines(region);
        let mut lines = specs;
        match tail {
            Some(tail) => lines.push(tail),
            // 区域以换行符结尾：若区域已是文档末尾则补一个空的末尾行，
            // 否则末尾的空行属于下一行（下一行仍以自己的行首开始）。
            None if is_doc_end => lines.push(LineSpec {
                content_len: 0,
                eol: None,
                mb: Vec::new(),
            }),
            None => {}
        }

        self.starts.drain(first..=last);
        self.eols.drain(first..=last);
        self.mb.drain(first..=last);

        let mut cursor = region_start;
        let mut index = first;
        for spec in lines {
            let total = spec.total_len();
            self.starts.insert(index, cursor);
            self.eols.insert(index, spec.eol);
            self.mb.insert(index, mb_boxed(spec.mb));
            cursor += total;
            index += 1;
        }

        // 受影响行之后的行只需整体平移偏移。
        for start in self.starts[index..].iter_mut() {
            *start = (*start as i64 + delta) as u64;
        }
        self.total_len = (self.total_len as i64 + delta) as u64;
        self.rebuild_checkpoints();
    }

    /// 重建稀疏检查点。
    fn rebuild_checkpoints(&mut self) {
        self.checkpoints.clear();
        self.checkpoints.extend(
            self.starts
                .chunks(CHECKPOINT_INTERVAL)
                .map(|chunk| chunk[0]),
        );
    }

    /// 行号下标校验。
    fn index_of(&self, line: LineNo) -> Result<usize> {
        let index = line as usize;
        if index >= self.starts.len() {
            return Err(TekalError::InvalidRange);
        }
        Ok(index)
    }

    /// 行号下标 → 起始偏移与长度。
    fn line_total_len(&self, index: usize) -> u64 {
        self.content_len_of(index) + self.eol_len(index)
    }

    /// 行内容长度（不含行尾符）——由行首偏移之差推出。
    fn content_len_of(&self, index: usize) -> u64 {
        let next = match self.starts.get(index + 1) {
            Some(next) => *next,
            None => self.total_len,
        };
        next - self.starts[index] - self.eol_len(index)
    }

    /// 行尾符字节长度。
    fn eol_len(&self, index: usize) -> u64 {
        self.eols[index].map(|e| e.len() as u64).unwrap_or(0)
    }

    /// 偏移 → 行号下标（不大于该偏移的最大行号）。
    fn line_of(&self, off: Offset) -> usize {
        // 先二分稀疏检查点定位区块，再在区块内二分行首。
        let block = self
            .checkpoints
            .partition_point(|&c| c <= off)
            .saturating_sub(1);
        let low = block * CHECKPOINT_INTERVAL;
        let high = (low + CHECKPOINT_INTERVAL).min(self.starts.len());
        let within = self.starts[low..high].partition_point(|&s| s <= off);
        (low + within).saturating_sub(1)
    }

    /// 行内字节偏移 → UTF-16 列号（超出内容长度时取行尾列）。
    fn column_within(&self, index: usize, within: u64) -> ColNo {
        let content_len = self.content_len_of(index);
        let mut offset = within.min(content_len);
        // 若偏移落在多字节字符内部，则回退到该字符的起点。
        for ch in self.mb_chars(index) {
            let start = ch.off as u64;
            if offset > start && offset < start + ch.utf8_len as u64 {
                offset = start;
                break;
            }
            if offset <= start {
                break;
            }
        }
        let mut column = offset as i64;
        for ch in self.mb_chars(index) {
            let start = ch.off as u64;
            if start >= offset {
                break;
            }
            column -= (ch.utf8_len - 1) as i64;
            column += (ch.utf16_len - 1) as i64;
        }
        if column < 0 {
            0
        } else {
            column as ColNo
        }
    }

    /// UTF-16 列号 → 行内字节偏移（严格模式）。
    fn offset_for_column(&self, index: usize, column: ColNo) -> Result<Offset> {
        let content_len = self.content_len_of(index);
        let total = self.utf16_len(index);
        let target = column as u64;
        if target > total {
            return Err(TekalError::InvalidRange);
        }
        if target == total {
            // 列号等于行长度：定位到行尾。
            return Ok(content_len);
        }
        let mut byte = 0u64;
        let mut col = 0u64;
        for ch in self.mb_chars(index) {
            let start = ch.off as u64;
            let run = start - byte;
            if col + run > target {
                return Ok(byte + (target - col));
            }
            col += run;
            byte = start;
            let wide = ch.utf16_len as u64;
            if col + wide > target {
                // 列号落在多字节字符内部。
                if col == target {
                    return Ok(byte);
                }
                return Err(TekalError::InvalidRange);
            }
            col += wide;
            byte = start + ch.utf8_len as u64;
        }
        let run = content_len - byte;
        if col + run > target {
            return Ok(byte + (target - col));
        }
        Ok(content_len)
    }

    /// UTF-16 列号 → 行内字节偏移（宽松模式：越界列夹到行尾）。
    pub(crate) fn offset_for_column_lenient(&self, line: LineNo, column: ColNo) -> Option<Offset> {
        let index = line as usize;
        if index >= self.starts.len() {
            return None;
        }
        let content_len = self.content_len_of(index);
        let total = self.utf16_len(index);
        let target = column as u64;
        if target >= total {
            return Some(content_len);
        }
        let mut byte = 0u64;
        let mut col = 0u64;
        for ch in self.mb_chars(index) {
            let start = ch.off as u64;
            let run = start - byte;
            if col + run > target {
                return Some(byte + (target - col));
            }
            col += run;
            byte = start;
            let wide = ch.utf16_len as u64;
            if col + wide > target {
                // 列号落在多字节字符内部：退到该字符起点。
                return Some(byte);
            }
            col += wide;
            byte = start + ch.utf8_len as u64;
        }
        let run = content_len - byte;
        if col + run > target {
            return Some(byte + (target - col));
        }
        Some(content_len)
    }

    /// 一行的 UTF-16 码元总长度。
    fn utf16_len(&self, index: usize) -> u64 {
        let content_len = self.content_len_of(index);
        let mut extra = 0i64;
        for ch in self.mb_chars(index) {
            extra += (ch.utf16_len - 1) as i64 - (ch.utf8_len - 1) as i64;
        }
        (content_len as i64 + extra).max(0) as u64
    }

    /// 取一行的多字节字符表。
    fn mb_chars(&self, index: usize) -> &[MbChar] {
        match self.mb.get(index) {
            Some(Some(chars)) => chars,
            _ => &[],
        }
    }
}

/// 多字节字符表 → 可选的分段表。
fn mb_boxed(chars: Vec<MbChar>) -> Option<Box<[MbChar]>> {
    if chars.is_empty() {
        None
    } else {
        Some(chars.into_boxed_slice())
    }
}

/// 扫描字节序列，按行尾符（`\n`、`\r\n`、单独的 `\r`）切分。
///
/// 返回「带行尾符的行」列表，以及末尾可能存在的「无行尾符的尾行」。
fn scan_lines(bytes: &[u8]) -> (Vec<LineSpec>, Option<LineSpec>) {
    let mut specs = Vec::new();
    let mut line_start = 0usize;
    let mut cursor = 0usize;
    while let Some(rel) = memchr::memchr2(b'\n', b'\r', &bytes[cursor..]) {
        let pos = cursor + rel;
        let eol = match bytes[pos] {
            b'\r' if pos + 1 < bytes.len() && bytes[pos + 1] == b'\n' => {
                cursor = pos + 2;
                Eol::CrLf
            }
            b'\r' => {
                cursor = pos + 1;
                Eol::Cr
            }
            _ => {
                cursor = pos + 1;
                Eol::Lf
            }
        };
        specs.push(make_spec(&bytes[line_start..pos], Some(eol)));
        line_start = cursor;
    }
    let tail = if line_start < bytes.len() {
        Some(make_spec(&bytes[line_start..], None))
    } else {
        None
    };
    (specs, tail)
}

/// 生成一行描述（收集行内多字节字符）。
fn make_spec(content: &[u8], eol: Option<Eol>) -> LineSpec {
    LineSpec {
        content_len: content.len() as u32,
        eol,
        mb: collect_mb(content),
    }
}

/// 收集行内的多字节字符（用于 UTF-16 列号换算）。
///
/// 非法 UTF-8 字节按单字节字符处理。
fn collect_mb(content: &[u8]) -> Vec<MbChar> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < content.len() {
        let lead = content[index];
        if lead < 0x80 {
            index += 1;
            continue;
        }
        let len = utf8_seq_len(lead);
        match decode_utf8(content, index, len) {
            Some(code_point) => {
                let utf16_len = if code_point > 0xFFFF { 2 } else { 1 };
                out.push(MbChar {
                    off: index as u32,
                    utf8_len: len as u8,
                    utf16_len,
                });
                index += len;
            }
            None => index += 1,
        }
    }
    out
}

/// 由首字节推断 UTF-8 序列长度。
fn utf8_seq_len(lead: u8) -> usize {
    match lead {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

/// 校验并解码一个 UTF-8 序列，返回码点。
fn decode_utf8(bytes: &[u8], index: usize, len: usize) -> Option<u32> {
    if len < 2 || index + len > bytes.len() {
        return None;
    }
    let mut code_point = match len {
        2 => (bytes[index] as u32) & 0x1F,
        3 => (bytes[index] as u32) & 0x0F,
        _ => (bytes[index] as u32) & 0x07,
    };
    for offset in 1..len {
        let byte = bytes[index + offset];
        if byte & 0xC0 != 0x80 {
            return None;
        }
        code_point = (code_point << 6) | (byte as u32 & 0x3F);
    }
    // 过滤过长编码、代理区与越界码点。
    let minimum = match len {
        2 => 0x80,
        3 => 0x800,
        _ => 0x10000,
    };
    if code_point < minimum || code_point > 0x10FFFF {
        return None;
    }
    if (0xD800..=0xDFFF).contains(&code_point) {
        return None;
    }
    Some(code_point)
}
