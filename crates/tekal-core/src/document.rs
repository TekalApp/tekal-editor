//! 文档：缓冲区 + 行索引 + 编码 + 撤消栈。
//!
//! ## 脏状态规则
//!
//! 脏状态由两部分决定：
//!
//! - 显式标记（`set_dirty(true)`，例如外部改动了文件）；
//! - 当前单调编辑序号是否偏离「最近一次保存时的序号」。
//!
//! 即 `is_dirty() == dirty || undo.current_seq() != edit_seq_at_save`。
//! 撤消回到保存时的状态序号会自动变干净；`set_dirty(false)` 视为「已保存」，
//! 同时把当前编辑序号记为保存点。序号不因撤消栈淘汰而复用。

use std::ops::Range;

use crate::buffer::Buffer;
use crate::encoding_enum::Encoding;
use crate::error::{Result, TekalError};
use crate::line_index::LineIndex;
use crate::position::{Eol, LineNo, Offset, Position};
use crate::undo::{EditKind, EditRecord, UndoStack};

/// 撤消栈默认最大步数。
const DEFAULT_MAX_STEPS: usize = 200;
/// 撤消栈默认字节预算（64MB）。
const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;

/// 文本文档。
#[derive(Debug)]
pub struct Document {
    /// 文本缓冲区。
    buffer: Buffer,
    /// 行索引。
    line_index: LineIndex,
    /// 撤消栈。
    undo: UndoStack,
    /// 文本编码。
    encoding: Encoding,
    /// 当前换行符。
    eol: Eol,
    /// 显式脏标记。
    dirty: bool,
    /// 只读标志。
    readonly: bool,
    /// 最近一次保存时的编辑状态序号。
    edit_seq_at_save: u64,
}

impl Document {
    /// 空文档（UTF-8 / LF）。
    pub fn empty() -> Self {
        let buffer = Buffer::empty();
        let line_index = LineIndex::build(&buffer);
        Document {
            buffer,
            line_index,
            undo: UndoStack::new(DEFAULT_MAX_STEPS, DEFAULT_MAX_BYTES),
            encoding: Encoding::Utf8,
            eol: Eol::Lf,
            dirty: false,
            readonly: false,
            edit_seq_at_save: 0,
        }
    }

    /// 由字节内容构建文档。
    ///
    /// `eol` 是保存时偏好的换行符；实际换行符由内容探测（取出现次数最多的
    /// 那种，优先级 CRLF > CR > LF），只有内容中没有任何换行符时才回退到
    /// 传入的 `eol`。
    pub fn from_bytes(bytes: Vec<u8>, encoding: Encoding, eol: Eol) -> Result<Self> {
        let detected = detect_eol(&bytes, eol);
        let buffer = Buffer::from_bytes(bytes);
        let line_index = LineIndex::build(&buffer);
        Ok(Document {
            buffer,
            line_index,
            undo: UndoStack::new(DEFAULT_MAX_STEPS, DEFAULT_MAX_BYTES),
            encoding,
            eol: detected,
            dirty: false,
            readonly: false,
            edit_seq_at_save: 0,
        })
    }

    /// 文本缓冲区。
    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// 行索引。
    pub fn line_index(&self) -> &LineIndex {
        &self.line_index
    }

    /// 文本编码。
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// 当前换行符。
    pub fn eol(&self) -> Eol {
        self.eol
    }

    /// 是否为脏文档（见模块文档的脏状态规则）。
    pub fn is_dirty(&self) -> bool {
        self.dirty || self.undo.current_seq() != self.edit_seq_at_save
    }

    /// 设置脏标记；`false` 表示「已保存」（同时记录当前编辑序号）。
    pub fn set_dirty(&mut self, dirty: bool) {
        if dirty {
            self.dirty = true;
        } else {
            self.dirty = false;
            self.edit_seq_at_save = self.undo.current_seq();
        }
    }

    /// 是否只读。
    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    /// 设置只读标志（只读文档拒绝编辑）。
    pub fn set_readonly(&mut self, readonly: bool) {
        self.readonly = readonly;
    }

    /// 文档长度（字节）。
    pub fn len(&self) -> Offset {
        self.buffer.len()
    }

    /// 文档是否为空。
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// 全文内容（UTF-8）；不是合法 UTF-8 时返回 `InvalidUtf8`。
    pub fn text(&self) -> Result<String> {
        self.buffer.slice_str(0..self.buffer.len())
    }

    /// 全文字节。
    pub fn bytes(&self) -> Vec<u8> {
        self.buffer.to_vec()
    }

    /// 行数（以换行符结尾的内容会多出一个空的末尾行）。
    pub fn line_count(&self) -> u64 {
        self.line_index.line_count()
    }

    /// 第 `line` 行内容（不含行尾符）。
    pub fn line_text(&self, line: LineNo) -> Result<Vec<u8>> {
        self.line_index.line_text(&self.buffer, line)
    }

    /// 插入文本并记入撤消栈。
    pub fn insert(&mut self, at: Offset, text: &str) -> Result<()> {
        self.check_writable()?;
        if at > self.buffer.len() {
            return Err(TekalError::InvalidRange);
        }
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return Ok(());
        }
        self.line_index.apply_edit(&self.buffer, at, at, bytes)?;
        self.buffer.insert(at, bytes)?;
        self.undo.push(EditRecord {
            kind: EditKind::Insert,
            start: at,
            removed: Vec::new(),
            inserted: bytes.to_vec(),
            caret: at + bytes.len() as u64,
        });
        Ok(())
    }

    /// 删除区间并记入撤消栈。
    pub fn delete(&mut self, range: Range<Offset>) -> Result<()> {
        self.check_writable()?;
        let (start, end) = self.check_range(&range)?;
        if start == end {
            return Ok(());
        }
        self.line_index.apply_edit(&self.buffer, start, end, &[])?;
        let removed = self.buffer.remove(start..end)?;
        self.undo.push(EditRecord {
            kind: EditKind::Delete,
            start,
            removed,
            inserted: Vec::new(),
            caret: start,
        });
        Ok(())
    }

    /// 替换区间并记入撤消栈。
    pub fn replace(&mut self, range: Range<Offset>, text: &str) -> Result<()> {
        self.check_writable()?;
        let (start, end) = self.check_range(&range)?;
        let bytes = text.as_bytes();
        if start == end && bytes.is_empty() {
            return Ok(());
        }
        self.line_index
            .apply_edit(&self.buffer, start, end, bytes)?;
        let removed = self.buffer.replace(start..end, bytes)?;
        if removed == bytes {
            return Ok(());
        }
        self.undo.push(EditRecord {
            kind: EditKind::Replace,
            start,
            removed,
            inserted: bytes.to_vec(),
            caret: start + bytes.len() as u64,
        });
        Ok(())
    }

    /// 替换区间但不记入撤消栈、也不改变脏状态（用于打开时的规范化）。
    pub fn replace_silently(&mut self, range: Range<Offset>, text: &str) -> Result<()> {
        self.check_writable()?;
        let (start, end) = self.check_range(&range)?;
        let bytes = text.as_bytes();
        if start == end && bytes.is_empty() {
            return Ok(());
        }
        self.line_index
            .apply_edit(&self.buffer, start, end, bytes)?;
        self.buffer.replace(start..end, bytes)?;
        Ok(())
    }

    /// 撤消一步；返回是否确实撤消了。
    pub fn undo(&mut self) -> bool {
        if self.readonly {
            return false;
        }
        let rec = match self.undo.undo() {
            Some(rec) => rec,
            None => return false,
        };
        self.apply_inverse(&rec).is_ok()
    }

    /// 重做一步；返回是否确实重做了。
    pub fn redo(&mut self) -> bool {
        if self.readonly {
            return false;
        }
        let rec = match self.undo.redo() {
            Some(rec) => rec,
            None => return false,
        };
        self.apply_forward(&rec).is_ok()
    }

    /// 是否可以撤消。
    pub fn can_undo(&self) -> bool {
        self.undo.can_undo()
    }

    /// 是否可以重做。
    pub fn can_redo(&self) -> bool {
        self.undo.can_redo()
    }

    /// 字节偏移 → 位置。
    pub fn position(&self, off: Offset) -> Result<Position> {
        self.line_index.offset_to_position(off)
    }

    /// 位置 → 字节偏移。
    pub fn offset(&self, p: Position) -> Result<Offset> {
        self.line_index.position_to_offset(p)
    }

    /// 应用一条记录的逆操作：删除 `inserted`，插回 `removed`。
    fn apply_inverse(&mut self, rec: &EditRecord) -> Result<()> {
        let start = rec.start;
        let end = start + rec.inserted.len() as u64;
        if end > start {
            self.line_index.apply_edit(&self.buffer, start, end, &[])?;
            self.buffer.remove(start..end)?;
        }
        if !rec.removed.is_empty() {
            self.line_index
                .apply_edit(&self.buffer, start, start, &rec.removed)?;
            self.buffer.insert(start, &rec.removed)?;
        }
        Ok(())
    }

    /// 应用一条记录的正向操作：删除 `removed`，插入 `inserted`。
    fn apply_forward(&mut self, rec: &EditRecord) -> Result<()> {
        let start = rec.start;
        let end = start + rec.removed.len() as u64;
        if end > start {
            self.line_index.apply_edit(&self.buffer, start, end, &[])?;
            self.buffer.remove(start..end)?;
        }
        if !rec.inserted.is_empty() {
            self.line_index
                .apply_edit(&self.buffer, start, start, &rec.inserted)?;
            self.buffer.insert(start, &rec.inserted)?;
        }
        Ok(())
    }

    /// 只读检查。
    fn check_writable(&self) -> Result<()> {
        if self.readonly {
            return Err(TekalError::PermissionDenied);
        }
        Ok(())
    }

    /// 区间合法性检查。
    fn check_range(&self, range: &Range<Offset>) -> Result<(Offset, Offset)> {
        if range.start > range.end || range.end > self.buffer.len() {
            return Err(TekalError::InvalidRange);
        }
        Ok((range.start, range.end))
    }
}

/// 探测内容的主导换行符；内容中没有换行符时返回 `fallback`。
fn detect_eol(bytes: &[u8], fallback: Eol) -> Eol {
    let mut crlf = 0usize;
    let mut lf = 0usize;
    let mut cr = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                if index + 1 < bytes.len() && bytes[index + 1] == b'\n' {
                    crlf += 1;
                    index += 2;
                    continue;
                }
                cr += 1;
            }
            b'\n' => lf += 1,
            _ => {}
        }
        index += 1;
    }
    if crlf == 0 && lf == 0 && cr == 0 {
        return fallback;
    }
    if crlf >= lf && crlf >= cr {
        return Eol::CrLf;
    }
    if cr > lf {
        return Eol::Cr;
    }
    Eol::Lf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document_with_undo_limits(max_steps: usize, max_bytes: usize) -> Document {
        let buffer = Buffer::empty();
        let line_index = LineIndex::build(&buffer);
        Document {
            buffer,
            line_index,
            undo: UndoStack::new(max_steps, max_bytes),
            encoding: Encoding::Utf8,
            eol: Eol::Lf,
            dirty: false,
            readonly: false,
            edit_seq_at_save: 0,
        }
    }

    #[test]
    fn dirty_state_survives_byte_budget_eviction() {
        let mut doc = document_with_undo_limits(200, 4);
        doc.insert(0, "aaaa").unwrap();
        doc.set_dirty(false);
        assert!(!doc.is_dirty());

        doc.insert(4, "bbbb").unwrap();
        assert!(doc.is_dirty());

        // 撤消回到保存点状态时仍应恢复干净，重做后再次变脏。
        assert!(doc.undo());
        assert!(!doc.is_dirty());
        assert!(doc.redo());
        assert!(doc.is_dirty());
    }
}
