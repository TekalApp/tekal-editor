//! 位置与区间模型。

/// 字节偏移（全文内的位置）。
pub type Offset = u64;
/// 行号，从 0 开始。
pub type LineNo = u32;
/// UTF-16 码元列号，从 0 开始。
pub type ColNo = u32;

/// 逻辑位置：行 + 列。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Position {
    /// 行号，从 0 开始。
    pub line: LineNo,
    /// UTF-16 码元列号，从 0 开始。
    pub column: ColNo,
}

impl Position {
    /// 构造位置。
    pub const fn new(line: LineNo, column: ColNo) -> Self {
        Position { line, column }
    }
}

/// 字节区间，半开区间 `[start, end)`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// 起始偏移（含）。
    pub start: Offset,
    /// 结束偏移（不含）。
    pub end: Offset,
}

impl Span {
    /// 构造区间；自动规范化（start > end 时交换）。
    pub fn new(start: Offset, end: Offset) -> Self {
        if start <= end {
            Span { start, end }
        } else {
            Span {
                start: end,
                end: start,
            }
        }
    }

    /// 区间字节长度。
    pub fn len(&self) -> Offset {
        self.end.saturating_sub(self.start)
    }

    /// 是否为空区间。
    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    /// 与另一个区间是否重叠。
    pub fn overlaps(&self, other: &Span) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// 求两个区间的并集（要求存在重叠）。
    pub fn union(&self, other: &Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }
}

/// 换行符类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Eol {
    /// LF（换行符 LF）。
    #[default]
    Lf,
    /// CR（回车符 CR）。
    Cr,
    /// CRLF（回车 + 换行）。
    CrLf,
}

impl Eol {
    /// 换行符字节序列。
    pub fn as_bytes(&self) -> &'static [u8] {
        match self {
            Eol::Lf => b"\n",
            Eol::Cr => b"\r",
            Eol::CrLf => b"\r\n",
        }
    }

    /// 换行符字节长度。
    pub fn len(&self) -> usize {
        match self {
            Eol::Lf | Eol::Cr => 1,
            Eol::CrLf => 2,
        }
    }

    /// 换行符是否为空（恒为 false，保留以备扩展）。
    pub fn is_empty(&self) -> bool {
        false
    }

    /// 探测字节序列的主导换行符；无换行时返回 `Eol::Lf`。
    pub fn detect(bytes: &[u8]) -> Eol {
        let mut crlf = 0usize;
        let mut lf = 0usize;
        let mut cr = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        crlf += 1;
                        i += 2;
                        continue;
                    }
                    cr += 1;
                }
                b'\n' => lf += 1,
                _ => {}
            }
            i += 1;
        }
        if crlf >= lf && crlf >= cr && crlf > 0 {
            Eol::CrLf
        } else if cr > lf && cr > 0 {
            Eol::Cr
        } else {
            Eol::Lf
        }
    }
}
