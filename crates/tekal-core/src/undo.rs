//! 撤消栈：命令级撤消 + 连续输入合并。
//!
//! 每条记录描述一次「把 `removed` 换成 `inserted`」的编辑：
//!
//! - 撤消：删除 `inserted`，在原位插入 `removed`；
//! - 重做：删除 `removed`，在原位插入 `inserted`。

use crate::position::Offset;

/// 编辑类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// 插入。
    Insert,
    /// 删除。
    Delete,
    /// 替换。
    Replace,
}

/// 一条编辑记录。
#[derive(Debug, Clone)]
pub struct EditRecord {
    /// 编辑类型。
    pub kind: EditKind,
    /// 编辑起始偏移。
    pub start: Offset,
    /// 被删除/被替换的原始字节。
    pub removed: Vec<u8>,
    /// 新插入的字节。
    pub inserted: Vec<u8>,
    /// 编辑后光标位置。
    pub caret: Offset,
}

/// 连续输入合并的字节上限。
const COALESCE_LIMIT: usize = 4096;

/// 一条带状态序号的编辑记录。
#[derive(Debug, Clone)]
struct TrackedEdit {
    /// 编辑记录。
    record: EditRecord,
    /// 应用该记录后的文档状态序号。
    seq: u64,
}

/// 撤消栈（撤消栈 + 重做栈）。
#[derive(Debug, Clone)]
pub struct UndoStack {
    /// 撤消栈（栈顶为最近一次编辑）。
    undo: std::collections::VecDeque<TrackedEdit>,
    /// 重做栈（栈顶为最近一次被撤消的编辑）。
    redo: Vec<TrackedEdit>,
    /// 撤消栈最大步数。
    max_steps: usize,
    /// 撤消栈最大字节预算。
    max_bytes: usize,
    /// 撤消栈已记录的字节总量。
    bytes: usize,
    /// 下一个新编辑状态序号；只增不减，避免撤消后复用序号。
    next_seq: u64,
    /// 当前文档状态序号。
    current_seq: u64,
    /// 撤消栈为空时，继续撤消所能回到的状态序号。
    base_seq: u64,
}

impl UndoStack {
    /// 新建撤消栈。
    ///
    /// `max_steps` 为最大步数，`max_bytes` 为记录字节总量上限；
    /// 超限时丢弃最旧的记录。
    pub fn new(max_steps: usize, max_bytes: usize) -> Self {
        UndoStack {
            undo: std::collections::VecDeque::new(),
            redo: Vec::new(),
            max_steps,
            max_bytes,
            bytes: 0,
            next_seq: 1,
            current_seq: 0,
            base_seq: 0,
        }
    }

    /// 压入一条记录（并清空重做栈）。
    pub fn push(&mut self, rec: EditRecord) {
        self.redo.clear();
        if self.undo.is_empty() {
            self.base_seq = self.current_seq;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.current_seq = seq;
        self.push_undo(TrackedEdit { record: rec, seq });
    }

    /// 压入一条记录，并尝试与栈顶的连续输入合并。
    ///
    /// 合并条件：栈顶与新记录都是插入、位置连续、合并后不超过
    /// `COALESCE_LIMIT` 字节，且其后没有发生过撤消（否则历史会被破坏）。
    pub fn push_coalescing(&mut self, rec: EditRecord) {
        if self.redo.is_empty() {
            if let Some(top) = self.undo.back_mut() {
                let contiguous = rec.start == top.record.start + top.record.inserted.len() as u64;
                let small = top.record.inserted.len() + rec.inserted.len() <= COALESCE_LIMIT;
                if top.record.kind == EditKind::Insert
                    && rec.kind == EditKind::Insert
                    && top.record.removed.is_empty()
                    && rec.removed.is_empty()
                    && contiguous
                    && small
                {
                    self.bytes += rec.inserted.len();
                    top.record.inserted.extend_from_slice(&rec.inserted);
                    top.record.caret = rec.caret;
                    top.seq = self.next_seq;
                    self.next_seq += 1;
                    self.current_seq = top.seq;
                    return;
                }
            }
        }
        self.push(rec);
    }

    /// 撤消一步：弹出撤消栈并压入重做栈。
    pub fn undo(&mut self) -> Option<EditRecord> {
        let entry = self.undo.pop_back()?;
        self.redo.push(entry.clone());
        self.current_seq = self.undo.back().map(|top| top.seq).unwrap_or(self.base_seq);
        Some(entry.record)
    }

    /// 重做一步：弹出重做栈并压入撤消栈。
    pub fn redo(&mut self) -> Option<EditRecord> {
        let entry = self.redo.pop()?;
        if self.undo.is_empty() {
            self.base_seq = self.current_seq;
        }
        self.current_seq = entry.seq;
        self.push_undo(entry.clone());
        Some(entry.record)
    }

    /// 是否可以撤消。
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// 是否可以重做。
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// 撤消步数。
    pub fn len(&self) -> usize {
        self.undo.len()
    }

    /// 当前文档状态序号；保存时快照该值即可可靠判断脏状态。
    pub fn current_seq(&self) -> u64 {
        self.current_seq
    }

    /// 撤消栈是否为空。
    pub fn is_empty(&self) -> bool {
        self.undo.is_empty()
    }

    /// 清空撤消栈与重做栈。
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.bytes = 0;
        self.base_seq = self.current_seq;
    }

    /// 只清空重做栈。
    pub fn clear_redo(&mut self) {
        self.redo.clear();
    }

    /// 撤消栈已记录的字节总量（用于内存预算监控）。
    pub fn memory_bytes(&self) -> usize {
        self.bytes
    }

    /// 压入撤消栈并执行限额裁剪。
    fn push_undo(&mut self, entry: TrackedEdit) {
        self.bytes += entry.record.removed.len() + entry.record.inserted.len();
        self.undo.push_back(entry);
        while (self.undo.len() > self.max_steps || self.bytes > self.max_bytes)
            && !self.undo.is_empty()
        {
            if let Some(old) = self.undo.pop_front() {
                self.bytes -= old.record.removed.len() + old.record.inserted.len();
                // 被丢弃记录应用后的状态，正好是新的最旧记录之前的状态。
                self.base_seq = old.seq;
            }
        }
    }
}
