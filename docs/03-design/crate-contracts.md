# Crate 契约（集成关键路径）

> 本文定义各 crate 的**公开 API 边界**。它是并行开发的契约依据：
> 多个执行者可以同时开发不同 crate，只要各自遵守本文的签名约定，即可在集成期直接编译通过。
> **允许**在各 crate 内部自由组织实现；**不允许**修改本文列出的公开签名。

## 0. 通用约定

```rust
// 字节偏移（全文内的位置）
pub type Offset = u64;
// 行号，从 0 开始
pub type LineNo = u32;
// UTF-16 码元列号，从 0 开始（与主流 UI 文本框一致）
pub type ColNo = u32;
```

| 约定 | 规则 |
| --- | --- |
| 字节 vs 字符 | 引擎内部一律**字节偏移**；行列换算集中在 `tekal-core::position` |
| 错误 | 所有 fallible 公开函数返回 `Result<T, TekalError>`；错误类型定义在 `tekal-core::error` |
| 越界 | 越界一律返回 `Err(TekalError::InvalidRange)`，**不 panic** |
| UTF-8 | 文本编辑 API 接收 `&str`（UTF-8），字节层 API 接收 `&[u8]` |
| 线程 | 所有公开类型除注明外均 `Send + Sync`；不持有全局状态 |
| panic | 公开函数不得 panic；`unsafe` 仅允许出现在 FFI 边界 |

```rust
// tekal-core::error
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TekalError {
    InvalidRange,
    InvalidUtf8,
    EncodingUnsupported,
    RegexInvalid(String),
    Io(String),
    NotFound,
    PermissionDenied,
    Cancelled,
    OutOfMemory,
    Unsupported(String),
}
impl std::fmt::Display for TekalError { /* ... */ }
impl std::error::Error for TekalError {}
pub type Result<T> = std::result::Result<T, TekalError>;
```

## 1. `tekal-core` —— 文本模型

**职责**：缓冲区、行索引、位置换算、选区、撤消栈、文档。
**不依赖**其它内部 crate（仅外部依赖）。

### 1.1 buffer

```rust
pub struct Buffer { /* 私有 */ }

impl Buffer {
    pub fn from_bytes(bytes: Vec<u8>) -> Self;
    pub fn empty() -> Self;
    pub fn len(&self) -> Offset;                 // 字节长度
    pub fn is_empty(&self) -> bool;
    /// 取字节区间；越界返回 InvalidRange
    pub fn slice(&self, range: std::ops::Range<Offset>) -> Result<Vec<u8>>;
    /// 取字节区间并按 UTF-8 解释；非法序列返回 InvalidUtf8
    pub fn slice_str(&self, range: std::ops::Range<Offset>) -> Result<String>;
    /// 全文拷贝
    pub fn to_vec(&self) -> Vec<u8>;
    /// 在 at 处插入，返回插入后的末尾偏移
    pub fn insert(&mut self, at: Offset, data: &[u8]) -> Result<Offset>;
    /// 删除区间，返回被删内容
    pub fn remove(&mut self, range: std::ops::Range<Offset>) -> Result<Vec<u8>>;
    /// 替换区间，返回被替换内容
    pub fn replace(&mut self, range: std::ops::Range<Offset>, data: &[u8]) -> Result<Vec<u8>>;
}
```

### 1.2 line_index

```rust
pub struct LineIndex { /* 私有 */ }

impl LineIndex {
    /// 从缓冲区构建行索引
    pub fn build(buf: &Buffer) -> Self;
    /// 重新构建（内容整体替换后使用）
    pub fn rebuild(&mut self, buf: &Buffer);

    pub fn line_count(&self) -> u64;
    /// 第 line 行（含行尾符）的字节区间
    pub fn line_span(&self, line: LineNo) -> Result<std::ops::Range<Offset>>;
    /// 第 line 行内容（不含行尾符）
    pub fn line_text(&self, buf: &Buffer, line: LineNo) -> Result<Vec<u8>>;
    /// 第 line 行行尾符类型
    pub fn line_ending(&self, buf: &Buffer, line: LineNo) -> Result<Eol>;

    pub fn offset_to_line(&self, off: Offset) -> Result<LineNo>;
    pub fn offset_to_position(&self, off: Offset) -> Result<Position>;
    pub fn position_to_offset(&self, p: Position) -> Result<Offset>;
}
```

### 1.3 position

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Position { pub line: LineNo, pub column: ColNo }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span { pub start: Offset, pub end: Offset }   // 半开区间 [start, end)
impl Span { pub fn new(start: Offset, end: Offset) -> Self; pub fn len(&self) -> Offset; pub fn is_empty(&self) -> bool; }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eol { Lf, Cr, CrLf }
impl Eol { pub fn as_bytes(&self) -> &'static [u8]; pub fn detect(bytes: &[u8]) -> Eol; }
```

### 1.4 selection

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionMode {
    Char,
    Word,
    Line,
    Block { anchor_col: ColNo },   // 矩形列块选择
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    ranges: Vec<Span>,
    anchor: Option<Offset>,
    active: Option<Offset>,
    mode: SelectionMode,
}

impl Selection {
    pub fn new() -> Self;
    /// 单区间选区
    pub fn single(start: Offset, end: Offset) -> Self;
    /// 多区间（多选区）选区
    pub fn multiple(ranges: Vec<Span>) -> Self;
    /// 矩形选区：给出行区间与起止列
    pub fn block(start_line: LineNo, end_line: LineNo, start_col: ColNo, end_col: ColNo, index: &LineIndex) -> Result<Self>;

    pub fn ranges(&self) -> &[Span];
    pub fn anchor(&self) -> Option<Offset>;
    pub fn active(&self) -> Option<Offset>;
    pub fn mode(&self) -> SelectionMode;
    pub fn is_empty(&self) -> bool;
    /// 主光标位置（active）
    pub fn caret(&self) -> Option<Offset>;
    /// 归一化并合并重叠区间
    pub fn normalized(&self) -> Vec<Span>;
}
```

### 1.5 undo

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind { Insert, Delete, Replace }

#[derive(Debug, Clone)]
pub struct EditRecord {
    pub kind: EditKind,
    pub start: Offset,
    pub removed: Vec<u8>,     // 被删除/被替换的原始字节
    pub inserted: Vec<u8>,    // 新插入的字节
    pub caret: Offset,        // 编辑后光标
}

#[derive(Debug, Clone)]
pub struct UndoStack { /* 私有 */ }

impl UndoStack {
    pub fn new(max_steps: usize, max_bytes: usize) -> Self;
    pub fn push(&mut self, rec: EditRecord);
    /// 连续输入合并：位置连续且类型相同则合并上一条
    pub fn push_coalescing(&mut self, rec: EditRecord);
    pub fn undo(&mut self) -> Option<EditRecord>;
    pub fn redo(&mut self) -> Option<EditRecord>;
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;
    pub fn len(&self) -> usize;
    /// 当前文档状态序号；保存时快照该值，不受栈淘汰影响。
    pub fn current_seq(&self) -> u64;
    pub fn clear(&mut self);
    pub fn clear_redo(&mut self);
    /// 已记录字节总量（用于内存预算监控）
    pub fn memory_bytes(&self) -> usize;
}
```

### 1.6 document

```rust
pub struct Document {
    buffer: Buffer,
    line_index: LineIndex,
    undo: UndoStack,
    encoding: Encoding,
    eol: Eol,
    dirty: bool,
    readonly: bool,
    /// 最近一次保存时的编辑状态序号。
    edit_seq_at_save: u64,
}

impl Document {
    pub fn empty() -> Self;
    pub fn from_bytes(bytes: Vec<u8>, encoding: Encoding, eol: Eol) -> Result<Self>;

    pub fn buffer(&self) -> &Buffer;
    pub fn line_index(&self) -> &LineIndex;
    pub fn encoding(&self) -> Encoding;
    pub fn eol(&self) -> Eol;
    pub fn is_dirty(&self) -> bool;
    pub fn set_dirty(&mut self, dirty: bool);
    pub fn is_readonly(&self) -> bool;
    pub fn set_readonly(&mut self, readonly: bool);

    pub fn len(&self) -> Offset;
    pub fn text(&self) -> Result<String>;
    pub fn bytes(&self) -> Vec<u8>;
    pub fn line_count(&self) -> u64;
    pub fn line_text(&self, line: LineNo) -> Result<Vec<u8>>;

    /// 插入并记入撤消栈
    pub fn insert(&mut self, at: Offset, text: &str) -> Result<()>;
    /// 删除并记入撤消栈
    pub fn delete(&mut self, range: std::ops::Range<Offset>) -> Result<()>;
    /// 替换并记入撤消栈
    pub fn replace(&mut self, range: std::ops::Range<Offset>, text: &str) -> Result<()>;
    /// 批量替换（不记撤消，仅用于打开时的规范化）
    pub fn replace_silently(&mut self, range: std::ops::Range<Offset>, text: &str) -> Result<()>;

    pub fn undo(&mut self) -> bool;
    pub fn redo(&mut self) -> bool;
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;

    pub fn position(&self, off: Offset) -> Result<Position>;
    pub fn offset(&self, p: Position) -> Result<Offset>;
}
```

### 1.7 encoding（枚举部分在 core，编解码实现在 `tekal-encoding`）

```rust
// tekal-core::encoding_enum
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8, Utf8Bom,
    Utf16Le, Utf16Be, Utf16LeBom, Utf16BeBom,
    Utf7,
    ShiftJis, EucJp, Gbk, Big5,
    Latin1,
    SystemDefault,
}
impl Encoding {
    pub fn label(&self) -> &'static str;     // UI 显示名
    pub fn has_bom(&self) -> bool;
}
```

> `Encoding` 枚举放 core 是为了让 `Document` 不依赖 `tekal-encoding`；
> 实际的字节转换函数放在 `tekal-encoding`，通过 `Document` 之外显式调用。

## 2. `tekal-encoding` —— 编解码与检测

```rust
pub use tekal_core::encoding_enum::Encoding;

pub struct Detection {
    pub encoding: Encoding,
    pub confidence: f32,        // 0.0 - 1.0
    pub had_bom: bool,
}

/// 检测编码：BOM 优先 → UTF-8 严格校验 → 启发式统计 → SystemDefault
pub fn detect(bytes: &[u8]) -> Detection;
/// 列出全部候选（按置信度降序）
pub fn detect_all(bytes: &[u8]) -> Vec<Detection>;

/// 解码为 UTF-8 字符串
pub fn decode(bytes: &[u8], encoding: Encoding) -> Result<String>;
/// 编码为指定编码的字节序列
pub fn encode(text: &str, encoding: Encoding) -> Result<Vec<u8>>;
/// 去掉 BOM
pub fn strip_bom(bytes: &[u8], encoding: Encoding) -> Vec<u8>;
/// 加/去 BOM 的通用辅助
pub fn with_bom(bytes: Vec<u8>, encoding: Encoding, bom: bool) -> Vec<u8>;
/// 是否为合法的 UTF-8
pub fn is_valid_utf8(bytes: &[u8]) -> bool;
```

## 3. `tekal-search` —— 搜索引擎

```rust
pub use tekal_core::{Offset, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MatchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub whole_string: bool,
    pub reverse: bool,
    pub regex: bool,
    pub escape_sequences: bool,
    pub number_range: bool,
    pub fuzzy: bool,
    /// 模糊匹配的最大编辑距离
    pub fuzzy_max_distance: u32,
    /// 数字范围的显式下界；与 `number_max` 同时设置时覆盖模式解析结果。
    pub number_min: Option<i64>,
    /// 数字范围的显式上界；与 `number_min` 同时设置时覆盖模式解析结果。
    pub number_max: Option<i64>,
}

// `Default` 使用派生语义：所有布尔开关为 `false`，`fuzzy_max_distance` 为 `0`，
// `number_min` / `number_max` 均为 `None`。
//
// 数字范围模式下，两个边界必须同时为 `Some` 且 `number_min <= number_max`；
// 只设置一个边界或下界大于上界时返回 `TekalError::InvalidRange`。两个边界均为
// `None` 时使用模式解析出的范围；显式 `Some(0)` 与未设置可无歧义地区分。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode { Literal, Regex, EscapeSequence, NumberRange, Fuzzy }

pub struct Searcher { /* 私有 */ }

impl Searcher {
    /// 构建搜索器；regex 非法时返回 RegexInvalid
    pub fn new(pattern: &str, mode: MatchMode, opts: MatchOptions) -> Result<Self>;
    /// 在区间内查找全部匹配
    pub fn find_all(&self, haystack: &[u8], range: std::ops::Range<Offset>) -> Result<Vec<Span>>;
    /// 从 offset 起查找下一个匹配
    pub fn find_next(&self, haystack: &[u8], from: Offset) -> Result<Option<Span>>;
    /// 查找上一个匹配
    pub fn find_prev(&self, haystack: &[u8], before: Offset) -> Result<Option<Span>>;
}

/// 解析转义序列（\n \t \r \\ \xHH \uXXXX）
pub fn parse_escapes(pattern: &str) -> Result<Vec<u8>>;
/// 解析数字范围表达式（如 "1-100", "192.168.0.1-192.168.0.255"）
pub fn parse_number_range(pattern: &str) -> Result<(i64, i64)>;
```

## 4. `tekal-data` —— CSV / 排序 / 去重

```rust
pub use tekal_core::Offset;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvFormat {
    pub delimiter: char,
    pub quote: char,
    pub escape: Option<char>,
    pub record_sep: RecordSep,
    pub has_header: bool,
    pub trim_leading_space: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordSep { Lf, Cr, CrLf }
impl Default for CsvFormat { /* RFC4180 默认 */ }

/// 流式 CSV 解析：逐条产出记录，不整体载入
pub struct CsvReader<'a> { /* 私有 */ }
impl<'a> CsvReader<'a> {
    pub fn new(text: &'a str, format: &CsvFormat) -> Self;
    /// 逐条读取；返回 (行号, 字段列表)
    pub fn next_record(&mut self) -> Option<Result<(u64, Vec<String>)>>;
}

/// 一次性解析（仅用于中小文件）
pub fn parse(text: &str, format: &CsvFormat) -> Result<Vec<Vec<String>>>;

/// 序列化
pub fn write(rows: &[Vec<String>], format: &CsvFormat) -> String;

/// 按列排序（多键）。compare 为每列的比较器序列
pub fn sort_rows(rows: &mut [Vec<String>], keys: &[(usize, SortDir)]) -> Result<()>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir { Asc, Desc };

/// 自然序比较（"v2" 排在 "v10" 之前）
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering;

/// 去重：保留首次出现
pub fn dedup_rows(rows: &[Vec<String>]) -> Vec<usize>;
/// 数值列识别与统计
pub fn column_stats(rows: &[Vec<String>], col: usize) -> Option<ColumnStats>;
pub struct ColumnStats { pub count: usize, pub numeric: bool, pub sum: f64, pub mean: f64, pub min: f64, pub max: f64 }
```

## 5. `tekal-diff` —— 差异比较

```rust
pub use tekal_core::{Offset, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiffOptions {
    pub ignore_leading_whitespace: bool,
    pub ignore_trailing_whitespace: bool,
    pub ignore_all_whitespace: bool,
    pub ignore_case: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind { Equal, Insert, Delete, Modify }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffOp {
    pub kind: DiffKind,
    /// 左侧行号（None 表示右侧新增）
    pub left_line: Option<u32>,
    /// 右侧行号（None 表示左侧删除）
    pub right_line: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffStatus {
    /// 结果由最优算法或可证明安全的锚点切分得到。
    Exact,
    /// 输入超出精确算法资源上限；结果仍可重建右侧，但不保证最小编辑距离。
    Approximate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffResult {
    /// 按顺序排列的差异操作。
    pub ops: Vec<DiffOp>,
    /// 结果是否为精确差异。
    pub status: DiffStatus,
}

/// 行级差异；保留原有便捷签名，但会丢弃精确性状态。
pub fn diff_lines(left: &[&str], right: &[&str], opts: DiffOptions) -> Vec<DiffOp>;
/// 行级差异，并明确返回结果的精确性状态。
pub fn diff_lines_with_status(left: &[&str], right: &[&str], opts: DiffOptions) -> DiffResult;
/// 字符级差异（针对单个修改块）
pub fn diff_chars(left: &str, right: &str) -> Vec<(DiffKind, String)>;
/// 归一化：按选项裁剪空白/大小写
pub fn normalize_line(s: &str, opts: DiffOptions) -> String;
/// 生成 unified diff 文本（可被 git apply 使用；不支持文件末尾无换行元数据）
pub fn to_unified_diff(left_name: &str, left: &[&str], right_name: &str, right: &[&str], ops: &[DiffOp], context: usize) -> String;
```

`DiffStatus::Exact` 表示结果来自最优算法或可证明安全的锚点切分；
`DiffStatus::Approximate` 表示输入超出精确算法资源上限，使用了贪心公共锚点。
近似结果仍可配合左侧内容重建右侧内容，但不保证最小编辑距离，也不保证所有可对齐的
公共行都被保留；调用方不应将其呈现为精确差异。需要检查精确性时必须使用
`diff_lines_with_status`，不能依赖会丢弃状态的 `diff_lines`。

`to_unified_diff` 接收已经去除行结束符的逻辑行，函数签名不包含文件末尾是否有换行，
因此无法表达 `\ No newline at end of file`；所有输出条目都按 LF 结尾处理。需要保留
文件末尾无换行状态的调用方不能直接使用本函数生成可精确回环的补丁。

## 6. `tekal-highlight` —— 语法高亮与折叠

```rust
pub use tekal_core::{Offset, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StyleClass { pub id: u16 }   // 对应主题令牌中的语义类

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token { pub range: Span, pub class: StyleClass }

/// 语言定义
pub struct LanguageDef {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub line_comment: Option<&'static str>,
    pub block_comment: Option<(&'static str, &'static str)>,
    pub keywords: &'static [&'static str],
    pub string_delims: &'static [char],
}

pub fn language_for_path(path: &std::path::Path) -> Option<&'static LanguageDef>;
pub fn language_for_name(name: &str) -> Option<&'static LanguageDef>;

/// 对一段行做词法级高亮（不做完整语法分析）
pub fn highlight_lines(lines: &[&str], lang: &LanguageDef) -> Vec<Vec<Token>>;

/// 折叠区间（基于缩进层级）
pub struct FoldRegion { pub start_line: u32, pub end_line: u32, pub indent: usize }
pub fn compute_fold_regions(lines: &[&str]) -> Vec<FoldRegion>;
```

## 7. `tekal-ffi` —— C ABI 边界

> **唯一**允许 `unsafe` 的 crate。

```rust
// 句柄
pub type DocHandle = u64;
pub type SessionHandle = u64;

// 错误码
pub const TEKAL_OK: i32 = 0;
pub const TEKAL_ERR_INVALID_HANDLE: i32 = 1;
pub const TEKAL_ERR_INVALID_RANGE: i32 = 2;
pub const TEKAL_ERR_ENCODING: i32 = 3;
pub const TEKAL_ERR_REGEX: i32 = 4;
pub const TEKAL_ERR_IO: i32 = 5;
pub const TEKAL_ERR_CANCELLED: i32 = 6;
pub const TEKAL_ERR_OUT_OF_MEMORY: i32 = 7;
pub const TEKAL_ERR_UNSUPPORTED: i32 = 8;

// 生命周期
#[no_mangle] pub extern "C" fn tekal_doc_open(path: *const c_char) -> DocHandle;
#[no_mangle] pub extern "C" fn tekal_doc_open_bytes(ptr: *const u8, len: usize) -> DocHandle;
#[no_mangle] pub extern "C" fn tekal_doc_close(h: DocHandle);
#[no_mangle] pub extern "C" fn tekal_doc_is_dirty(h: DocHandle) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_line_count(h: DocHandle) -> u64;
/// 取第 line 行内容（UTF-8）。调用方需用 tekal_string_free 释放
#[no_mangle] pub extern "C" fn tekal_doc_line_text(h: DocHandle, line: u32, out_len: *mut usize) -> *mut u8;
#[no_mangle] pub extern "C" fn tekal_doc_line_span(h: DocHandle, line: u32, out_start: *mut u64, out_end: *mut u64) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_insert(h: DocHandle, at: u64, text: *const u8, len: usize) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_delete(h: DocHandle, start: u64, end: u64) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_undo(h: DocHandle) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_redo(h: DocHandle) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_save(h: DocHandle, path: *const c_char, encoding: i32, bom: i32, eol: i32) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_position(h: DocHandle, off: u64, out_line: *mut u32, out_col: *mut u32) -> i32;
#[no_mangle] pub extern "C" fn tekal_doc_offset(h: DocHandle, line: u32, col: u32, out_off: *mut u64) -> i32;
#[no_mangle] pub extern "C" fn tekal_string_free(ptr: *mut u8, len: usize);

// 错误
#[no_mangle] pub extern "C" fn tekal_last_error(out_len: *mut usize) -> *mut u8;

// 搜索
#[no_mangle] pub extern "C" fn tekal_search_new(pattern: *const u8, len: usize, mode: i32, opts_json: *const u8, opts_len: usize) -> SessionHandle;
#[no_mangle] pub extern "C" fn tekal_search_find_all(h: SessionHandle, doc: DocHandle, out_count: *mut usize) -> *mut u64; // 返回 offsets 成对
#[no_mangle] pub extern "C" fn tekal_search_close(h: SessionHandle);
```

搜索选项 JSON 中，`number_min` / `number_max` 缺失或显式为 `null` 时均表示
`None`；数字按 `i64` 解析，显式 `0`、负数及 `i64::MIN` / `i64::MAX` 均保留。
数字范围模式下只设置一个边界，或 `number_min > number_max` 时，
`tekal_search_new` 返回 `0`，并通过 `tekal_last_error` 报告 `TEKAL_ERR_INVALID_RANGE`，
不会静默回退到模式解析出的范围。

**内存所有权规则**（必须严格遵守）：

| 方向 | 规则 |
| --- | --- |
| Dart → Rust | 只读借用，调用返回后 Rust 不得持有该指针 |
| Rust → Dart | 返回的 `*mut u8` 由 Dart 用 `tekal_string_free` 释放；**恰好一次** |
| 句柄 | 由 Rust 管理，Dart 不得直接持有内部指针 |
| 错误 | 通过 `tekal_last_error` 取最近一次错误的 UTF-8 文本，同样需 free |

### 7.1 M1 编码检测元数据边界（M2 待补接口）

M1 的 `tekal_doc_open` / `tekal_doc_open_bytes` 已在 Rust 内部完成编码检测、BOM
处理和文本解码，但当前 C ABI **不暴露检测元数据**，Dart 无法读取检测到的编码、
置信度、BOM 状态或候选编码列表。该缺口在 M1 最小切片中可接受，不在本里程碑
扩展上述 FFI API。

M2 需在本文先定义并评审新的 C ABI 签名、结构体布局、字符串所有权和错误语义，
再实现检测元数据查询接口，供状态栏展示和用户切换编码使用。

## 8. `tekal-script` —— Lua 与 WASM

```rust
pub struct ScriptContext { /* 私有 */ }

impl ScriptContext {
    pub fn new(capabilities: Capabilities) -> Self;
    pub fn run(&mut self, source: &str) -> Result<ScriptValue>;
    pub fn call(&mut self, func: &str, args: &[ScriptValue]) -> Result<ScriptValue>;
}

/// 能力授权：脚本只能访问被显式授予的能力
#[derive(Debug, Clone, Default)]
pub struct Capabilities {
    pub read_files: Vec<std::path::PathBuf>,
    pub write_files: Vec<std::path::PathBuf>,
    pub allow_network: bool,
    pub allow_clipboard: bool,
}

pub enum ScriptValue { Nil, Bool(bool), Number(f64), Str(String), Table(Vec<(String, ScriptValue)>) }
```

WASM 插件运行时（`tekal-script::wasm`）：

```rust
pub struct WasmPlugin { /* 私有 */ }
impl WasmPlugin {
    pub fn load(bytes: &[u8], caps: Capabilities) -> Result<Self>;
    pub fn call(&mut self, name: &str, input: &[u8]) -> Result<Vec<u8>>;
}
```

## 9. 集成验收

集成期必须通过：

1. `cargo build --workspace` 无警告失败（warning 可接受但不得有错误）。
2. `cargo test --workspace` 全绿。
3. `cargo clippy --workspace -- -D warnings` 无 error。
4. `cargo fmt --all --check` 通过。
5. Flutter 侧 `flutter build linux` 成功，且 bundle 的 `lib/libtekal_ffi.so` 存在并导出 `tekal_doc_open`。

## 10. 变更约定

修改本文任何签名都视为**契约变更**，必须：

1. 在本文记录变更原因与日期；
2. 通知所有受影响的实现者；
3. 重新走一次集成验收。

禁止在未更新本文的情况下单方面修改 crate 间接口。
