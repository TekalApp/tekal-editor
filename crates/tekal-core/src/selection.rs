//! 选区模型：单区间、多区间与矩形（列块）选区。

use crate::error::{Result, TekalError};
use crate::line_index::LineIndex;
use crate::position::{ColNo, LineNo, Offset, Span};

/// 选区模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionMode {
    /// 字符选择。
    #[default]
    Char,
    /// 词选择。
    Word,
    /// 行选择。
    Line,
    /// 矩形（列块）选择。
    Block {
        /// 锚点列（UTF-16 码元）。
        anchor_col: ColNo,
    },
}

/// 选区。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    /// 选区区间集合。
    ranges: Vec<Span>,
    /// 锚点偏移。
    anchor: Option<Offset>,
    /// 活动端偏移（主光标）。
    active: Option<Offset>,
    /// 选区模式。
    mode: SelectionMode,
}

impl Selection {
    /// 空选区。
    pub fn new() -> Self {
        Selection::default()
    }

    /// 单区间选区。
    pub fn single(start: Offset, end: Offset) -> Self {
        Selection {
            ranges: vec![Span::new(start, end)],
            anchor: Some(start),
            active: Some(end),
            mode: SelectionMode::Char,
        }
    }

    /// 多区间（多选区）选区。
    pub fn multiple(ranges: Vec<Span>) -> Self {
        Selection {
            ranges,
            anchor: None,
            active: None,
            mode: SelectionMode::Char,
        }
    }

    /// 矩形（列块）选区：给出行区间与起止列。
    ///
    /// 每一行生成一个区间，列号按 UTF-16 码元解释；
    /// 超出该行长度的列会被夹到行尾。
    pub fn block(
        start_line: LineNo,
        end_line: LineNo,
        start_col: ColNo,
        end_col: ColNo,
        index: &LineIndex,
    ) -> Result<Self> {
        if end_line < start_line {
            return Err(TekalError::InvalidRange);
        }
        let mut ranges = Vec::new();
        for line in start_line..=end_line {
            let line_start = index.line_start(line)?;
            let start = line_start
                + index
                    .offset_for_column_lenient(line, start_col)
                    .ok_or(TekalError::InvalidRange)?;
            let end = line_start
                + index
                    .offset_for_column_lenient(line, end_col)
                    .ok_or(TekalError::InvalidRange)?;
            ranges.push(Span::new(start, end));
        }
        Ok(Selection {
            ranges,
            anchor: None,
            active: None,
            mode: SelectionMode::Block {
                anchor_col: start_col,
            },
        })
    }

    /// 选区区间集合。
    pub fn ranges(&self) -> &[Span] {
        &self.ranges
    }

    /// 锚点偏移。
    pub fn anchor(&self) -> Option<Offset> {
        self.anchor
    }

    /// 活动端偏移。
    pub fn active(&self) -> Option<Offset> {
        self.active
    }

    /// 选区模式。
    pub fn mode(&self) -> SelectionMode {
        self.mode
    }

    /// 是否为空选区（没有任何非空区间）。
    pub fn is_empty(&self) -> bool {
        self.ranges.iter().all(|span| span.is_empty())
    }

    /// 主光标位置（活动端）。
    pub fn caret(&self) -> Option<Offset> {
        self.active
    }

    /// 归一化：排序并合并重叠（或相邻）区间。
    pub fn normalized(&self) -> Vec<Span> {
        let mut spans: Vec<Span> = self
            .ranges
            .iter()
            .copied()
            .filter(|span| !span.is_empty())
            .collect();
        spans.sort_by_key(|span| (span.start, span.end));
        let mut out: Vec<Span> = Vec::new();
        for span in spans {
            match out.last_mut() {
                Some(last) if span.start <= last.end => {
                    last.end = last.end.max(span.end);
                }
                _ => out.push(span),
            }
        }
        out
    }
}
