//! 分段表（piece table）缓冲区。
//!
//! 缓冲区由三部分组成：
//!
//! - `original`：打开文档时的原始字节，之后不再修改；
//! - `added`：编辑过程中追加的字节，只增不改；
//! - `pieces`：分段描述表，每段记录「来源 + 起始偏移 + 长度」。
//!
//! 逻辑内容 = 按 `pieces` 顺序拼接各段对应的字节。
//! 因此插入/删除只需改动分段描述表（复杂度 O(被影响的段数)），不搬移整个文档。

use crate::error::{Result, TekalError};
use crate::position::Offset;
use std::ops::Range;

/// 分段来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// 来自 `original`。
    Original,
    /// 来自 `added`。
    Added,
}

/// 分段描述：来源 + 起始偏移 + 长度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    /// 数据来源。
    source: Source,
    /// 在来源缓冲区中的起始偏移。
    start: u64,
    /// 长度（字节）。
    len: u64,
}

/// 文本缓冲区。
#[derive(Debug, Clone, Default)]
pub struct Buffer {
    /// 原始字节。
    original: Vec<u8>,
    /// 编辑过程中追加的字节。
    added: Vec<u8>,
    /// 分段描述表（升序、互不重叠，拼接后等于逻辑内容）。
    pieces: Vec<Piece>,
    /// 逻辑内容总长度。
    len: u64,
}

impl Buffer {
    /// 由原始字节构建缓冲区。
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let len = bytes.len() as u64;
        let pieces = if len == 0 {
            Vec::new()
        } else {
            vec![Piece {
                source: Source::Original,
                start: 0,
                len,
            }]
        };
        Buffer {
            original: bytes,
            added: Vec::new(),
            pieces,
            len,
        }
    }

    /// 空缓冲区。
    pub fn empty() -> Self {
        Buffer::default()
    }

    /// 逻辑内容长度（字节）。
    pub fn len(&self) -> Offset {
        self.len
    }

    /// 内容是否为空。
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// 分段数量（供测试与调试观察合并效果）。
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    /// 取字节区间；越界返回 `InvalidRange`。
    pub fn slice(&self, range: Range<Offset>) -> Result<Vec<u8>> {
        let (start, end) = self.check_range(&range)?;
        let mut out = Vec::with_capacity((end - start) as usize);
        let mut pos = 0u64;
        for piece in &self.pieces {
            let piece_start = pos;
            let piece_end = pos + piece.len;
            pos = piece_end;
            if piece_end <= start {
                continue;
            }
            if piece_start >= end {
                break;
            }
            let from = start.saturating_sub(piece_start);
            let to = (end - piece_start).min(piece.len);
            out.extend_from_slice(&self.piece_bytes(piece)[from as usize..to as usize]);
        }
        Ok(out)
    }

    /// 取字节区间并按 UTF-8 解释；非法序列返回 `InvalidUtf8`。
    pub fn slice_str(&self, range: Range<Offset>) -> Result<String> {
        String::from_utf8(self.slice(range)?).map_err(|_| TekalError::InvalidUtf8)
    }

    /// 全文拷贝。
    pub fn to_vec(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len as usize);
        for piece in &self.pieces {
            out.extend_from_slice(self.piece_bytes(piece));
        }
        out
    }

    /// 在 `at` 处插入字节，返回插入后末尾（即新内容末端）的偏移。
    ///
    /// `at == len()` 是合法的追加位置；越界返回 `InvalidRange`。
    pub fn insert(&mut self, at: Offset, data: &[u8]) -> Result<Offset> {
        if at > self.len {
            return Err(TekalError::InvalidRange);
        }
        if data.is_empty() {
            return Ok(at);
        }
        let added_start = self.added.len() as u64;
        self.added.extend_from_slice(data);
        let index = self.split_at(at);
        self.pieces.insert(
            index,
            Piece {
                source: Source::Added,
                start: added_start,
                len: data.len() as u64,
            },
        );
        self.len += data.len() as u64;
        self.coalesce();
        Ok(at + data.len() as u64)
    }

    /// 删除区间，返回被删内容；越界返回 `InvalidRange`。
    pub fn remove(&mut self, range: Range<Offset>) -> Result<Vec<u8>> {
        let (start, end) = self.check_range(&range)?;
        if start == end {
            return Ok(Vec::new());
        }
        let removed = self.slice(start..end)?;
        let first = self.split_at(start);
        let last = self.split_at(end);
        // first < last：区间非空，两端边界之间至少有一段。
        self.pieces.drain(first..last);
        self.len -= end - start;
        self.coalesce();
        Ok(removed)
    }

    /// 替换区间，返回被替换内容；越界返回 `InvalidRange`。
    pub fn replace(&mut self, range: Range<Offset>, data: &[u8]) -> Result<Vec<u8>> {
        let (start, end) = self.check_range(&range)?;
        let removed = self.remove(start..end)?;
        self.insert(start, data)?;
        Ok(removed)
    }

    /// 校验区间是否落在内容范围内。
    fn check_range(&self, range: &Range<Offset>) -> Result<(Offset, Offset)> {
        if range.start > range.end || range.end > self.len {
            return Err(TekalError::InvalidRange);
        }
        Ok((range.start, range.end))
    }

    /// 取分段对应的字节切片。
    fn piece_bytes(&self, piece: &Piece) -> &[u8] {
        let start = piece.start as usize;
        let end = (piece.start + piece.len) as usize;
        match piece.source {
            Source::Original => &self.original[start..end],
            Source::Added => &self.added[start..end],
        }
    }

    /// 在逻辑偏移 `off` 处切分分段，使其成为一段边界；返回边界所在分段下标。
    ///
    /// 偏移必须落在内容范围内（`0..=len()`）。
    fn split_at(&mut self, off: Offset) -> usize {
        let mut cum = 0u64;
        for index in 0..self.pieces.len() {
            let piece = self.pieces[index];
            if off == cum {
                return index;
            }
            if off < cum + piece.len {
                let inner = off - cum;
                let right = Piece {
                    source: piece.source,
                    start: piece.start + inner,
                    len: piece.len - inner,
                };
                self.pieces[index].len = inner;
                self.pieces.insert(index + 1, right);
                return index + 1;
            }
            cum += piece.len;
        }
        self.pieces.len()
    }

    /// 合并相邻且在来源缓冲中连续的同源分段。
    fn coalesce(&mut self) {
        let mut index = 0;
        while index + 1 < self.pieces.len() {
            let left = self.pieces[index];
            let right = self.pieces[index + 1];
            if left.source == right.source && left.start + left.len == right.start {
                self.pieces[index].len += right.len;
                self.pieces.remove(index + 1);
            } else {
                index += 1;
            }
        }
    }

    /// 取逻辑偏移处的字节；越界返回 `None`。
    pub(crate) fn byte_at(&self, offset: Offset) -> Option<u8> {
        if offset >= self.len {
            return None;
        }
        let mut pos = 0u64;
        for piece in &self.pieces {
            let piece_end = pos + piece.len;
            if offset < piece_end {
                let inner = (offset - pos) as usize;
                return Some(self.piece_bytes(piece)[inner]);
            }
            pos = piece_end;
        }
        None
    }

    /// 若内容恰好是一整段原始字节，直接借用其切片（避免整块拷贝）。
    pub(crate) fn contiguous_slice(&self) -> Option<&[u8]> {
        match self.pieces.as_slice() {
            [piece]
                if piece.source == Source::Original
                    && piece.start == 0
                    && piece.len == self.original.len() as u64 =>
            {
                Some(&self.original)
            }
            _ => None,
        }
    }
}
