//! `tekal-ffi` —— Rust 核心与外壳之间的薄 C ABI 边界。
//!
//! 输入指针只借用读取权限，调用返回后 Rust 不保留指针；输出缓冲区由调用方通过
//! [`tekal_string_free`] 恰好释放一次。字符串是带长度的 UTF-8 字节，不要求以 NUL 结尾。
//! 空结果返回空指针且长度为零。错误通过线程局部的 [`tekal_last_error`] 读取，错误文本同样
//! 由调用方释放。所有导出函数都会拦截 panic，避免 Rust 异常跨越 C ABI。
//!
//! 搜索结果的 `out_count` 是 `u64` 元素个数；每个匹配占两个元素（起点、终点）。释放搜索
//! 结果时传入的字节长度为 `out_count * size_of::<u64>()`。

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::mem::size_of;
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::slice;
use std::str;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde::Deserialize;
use tekal_core::{Document, Encoding, Eol, Position, TekalError};
use tekal_encoding::{decode, detect, encode, with_bom};
use tekal_search::{MatchMode, MatchOptions, Searcher};

/// 文档句柄。零表示无效句柄。
pub type DocHandle = u64;
/// 搜索会话句柄。零表示无效句柄。
pub type SessionHandle = u64;

/// 操作成功。
pub const TEKAL_OK: i32 = 0;
/// 句柄无效、已关闭或类型不匹配。
pub const TEKAL_ERR_INVALID_HANDLE: i32 = 1;
/// 偏移、行号、列号或必需参数无效。
pub const TEKAL_ERR_INVALID_RANGE: i32 = 2;
/// UTF-8 或文本编码无效。
pub const TEKAL_ERR_ENCODING: i32 = 3;
/// 正则表达式非法。
pub const TEKAL_ERR_REGEX: i32 = 4;
/// 文件读写失败。
pub const TEKAL_ERR_IO: i32 = 5;
/// 操作被取消。
pub const TEKAL_ERR_CANCELLED: i32 = 6;
/// 内存分配失败。
pub const TEKAL_ERR_OUT_OF_MEMORY: i32 = 7;
/// 不支持的能力或内部错误。
pub const TEKAL_ERR_UNSUPPORTED: i32 = 8;

/// UTF-8，无 BOM。
pub const TEKAL_ENCODING_UTF8: i32 = 0;
/// UTF-8；BOM 由保存函数的独立参数控制。
pub const TEKAL_ENCODING_UTF8_BOM: i32 = 1;
/// UTF-16 小端，无 BOM。
pub const TEKAL_ENCODING_UTF16_LE: i32 = 2;
/// UTF-16 小端；BOM 由保存函数的独立参数控制。
pub const TEKAL_ENCODING_UTF16_LE_BOM: i32 = 3;
/// UTF-16 大端，无 BOM。
pub const TEKAL_ENCODING_UTF16_BE: i32 = 4;
/// UTF-16 大端；BOM 由保存函数的独立参数控制。
pub const TEKAL_ENCODING_UTF16_BE_BOM: i32 = 5;
/// UTF-7。
pub const TEKAL_ENCODING_UTF7: i32 = 6;
/// Shift_JIS。
pub const TEKAL_ENCODING_SHIFT_JIS: i32 = 7;
/// EUC-JP。
pub const TEKAL_ENCODING_EUC_JP: i32 = 8;
/// GBK。
pub const TEKAL_ENCODING_GBK: i32 = 9;
/// Big5。
pub const TEKAL_ENCODING_BIG5: i32 = 10;
/// Latin-1。
pub const TEKAL_ENCODING_LATIN1: i32 = 11;
/// 系统默认编码；当前编码层按 UTF-8 处理。
pub const TEKAL_ENCODING_SYSTEM_DEFAULT: i32 = 12;

/// LF 换行。
pub const TEKAL_EOL_LF: i32 = 0;
/// CR 换行。
pub const TEKAL_EOL_CR: i32 = 1;
/// CRLF 换行。
pub const TEKAL_EOL_CRLF: i32 = 2;

/// 字面量搜索。
pub const TEKAL_SEARCH_LITERAL: i32 = 0;
/// 正则搜索。
pub const TEKAL_SEARCH_REGEX: i32 = 1;
/// 转义序列搜索。
pub const TEKAL_SEARCH_ESCAPE_SEQUENCE: i32 = 2;
/// 数字范围搜索。
pub const TEKAL_SEARCH_NUMBER_RANGE: i32 = 3;
/// 模糊搜索。
pub const TEKAL_SEARCH_FUZZY: i32 = 4;

const HANDLE_TAG_DOC: u64 = 1_u64 << 63;
const HANDLE_TAG_SEARCH: u64 = 1_u64 << 62;
const HANDLE_GENERATION_MAX: u64 = 0x3fff_ffff_ffff_ffff;

static NEXT_DOC_HANDLE: AtomicU64 = AtomicU64::new(1);
static NEXT_SEARCH_HANDLE: AtomicU64 = AtomicU64::new(1);
static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
struct Registry {
    documents: HashMap<DocHandle, Arc<Mutex<Document>>>,
    searches: HashMap<SessionHandle, Arc<Searcher>>,
}

static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

struct FfiFailure {
    code: i32,
    message: String,
}

impl FfiFailure {
    fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    fn invalid_handle() -> Self {
        Self::new(TEKAL_ERR_INVALID_HANDLE, "无效句柄")
    }

    fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(TEKAL_ERR_INVALID_RANGE, message)
    }

    fn out_of_memory() -> Self {
        Self::new(TEKAL_ERR_OUT_OF_MEMORY, "内存分配失败")
    }
}

impl From<TekalError> for FfiFailure {
    fn from(error: TekalError) -> Self {
        let code = match error {
            TekalError::InvalidRange => TEKAL_ERR_INVALID_RANGE,
            TekalError::InvalidUtf8 | TekalError::EncodingUnsupported => TEKAL_ERR_ENCODING,
            TekalError::RegexInvalid(_) => TEKAL_ERR_REGEX,
            TekalError::Io(_) | TekalError::NotFound | TekalError::PermissionDenied => TEKAL_ERR_IO,
            TekalError::Cancelled => TEKAL_ERR_CANCELLED,
            TekalError::OutOfMemory => TEKAL_ERR_OUT_OF_MEMORY,
            TekalError::Unsupported(_) => TEKAL_ERR_UNSUPPORTED,
        };
        Self::new(code, error.to_string())
    }
}

impl From<std::io::Error> for FfiFailure {
    fn from(error: std::io::Error) -> Self {
        Self::from(TekalError::from(error))
    }
}

impl From<serde_json::Error> for FfiFailure {
    fn from(error: serde_json::Error) -> Self {
        Self::invalid_argument(format!("搜索选项 JSON 无效: {error}"))
    }
}

type FfiResult<T> = std::result::Result<T, FfiFailure>;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
struct FfiMatchOptions {
    case_sensitive: bool,
    whole_word: bool,
    whole_string: bool,
    reverse: bool,
    regex: bool,
    escape_sequences: bool,
    number_range: bool,
    fuzzy: bool,
    fuzzy_max_distance: u32,
    number_min: Option<i64>,
    number_max: Option<i64>,
}

impl Default for FfiMatchOptions {
    fn default() -> Self {
        let options = MatchOptions::default();
        Self {
            case_sensitive: options.case_sensitive,
            whole_word: options.whole_word,
            whole_string: options.whole_string,
            reverse: options.reverse,
            regex: options.regex,
            escape_sequences: options.escape_sequences,
            number_range: options.number_range,
            fuzzy: options.fuzzy,
            fuzzy_max_distance: options.fuzzy_max_distance,
            number_min: options.number_min,
            number_max: options.number_max,
        }
    }
}

impl From<FfiMatchOptions> for MatchOptions {
    fn from(options: FfiMatchOptions) -> Self {
        Self {
            case_sensitive: options.case_sensitive,
            whole_word: options.whole_word,
            whole_string: options.whole_string,
            reverse: options.reverse,
            regex: options.regex,
            escape_sequences: options.escape_sequences,
            number_range: options.number_range,
            fuzzy: options.fuzzy,
            fuzzy_max_distance: options.fuzzy_max_distance,
            number_min: options.number_min,
            number_max: options.number_max,
        }
    }
}

fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| Mutex::new(Registry::default()))
}

fn registry_guard() -> FfiResult<MutexGuard<'static, Registry>> {
    registry()
        .lock()
        .map_err(|_| FfiFailure::new(TEKAL_ERR_UNSUPPORTED, "句柄表锁已中毒"))
}

fn document_guard(document: &Mutex<Document>) -> FfiResult<MutexGuard<'_, Document>> {
    document
        .lock()
        .map_err(|_| FfiFailure::new(TEKAL_ERR_UNSUPPORTED, "文档锁已中毒"))
}

fn clear_last_error() {
    LAST_ERROR.with(|slot| slot.borrow_mut().clear());
}

fn set_last_error(message: String) {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = message;
    });
}

fn last_error_bytes() -> Vec<u8> {
    LAST_ERROR.with(|slot| slot.borrow().as_bytes().to_vec())
}

fn ffi_call<T>(operation: impl FnOnce() -> FfiResult<T>) -> FfiResult<T> {
    clear_last_error();
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(result) => result,
        Err(_) => Err(FfiFailure::new(
            TEKAL_ERR_UNSUPPORTED,
            "FFI 内部 panic 已拦截",
        )),
    }
}

fn finish<T>(result: FfiResult<T>, fallback: T) -> T {
    match result {
        Ok(value) => value,
        Err(failure) => {
            set_last_error(failure.message);
            fallback
        }
    }
}

fn finish_status(result: FfiResult<()>) -> i32 {
    match result {
        Ok(()) => TEKAL_OK,
        Err(failure) => {
            set_last_error(failure.message);
            failure.code
        }
    }
}

fn next_handle(counter: &AtomicU64, tag: u64) -> FfiResult<u64> {
    let mut current = counter.load(Ordering::Relaxed);
    loop {
        if current == 0 || current >= HANDLE_GENERATION_MAX {
            return Err(FfiFailure::new(TEKAL_ERR_UNSUPPORTED, "句柄空间已耗尽"));
        }
        match counter.compare_exchange_weak(
            current,
            current + 1,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return Ok(tag | current),
            Err(updated) => current = updated,
        }
    }
}

fn insert_document(document: Document) -> FfiResult<DocHandle> {
    let handle = next_handle(&NEXT_DOC_HANDLE, HANDLE_TAG_DOC)?;
    let mut registry = registry_guard()?;
    registry
        .documents
        .try_reserve(1)
        .map_err(|_| FfiFailure::out_of_memory())?;
    registry
        .documents
        .insert(handle, Arc::new(Mutex::new(document)));
    Ok(handle)
}

fn insert_searcher(searcher: Searcher) -> FfiResult<SessionHandle> {
    let handle = next_handle(&NEXT_SEARCH_HANDLE, HANDLE_TAG_SEARCH)?;
    let mut registry = registry_guard()?;
    registry
        .searches
        .try_reserve(1)
        .map_err(|_| FfiFailure::out_of_memory())?;
    registry.searches.insert(handle, Arc::new(searcher));
    Ok(handle)
}

fn get_document(handle: DocHandle) -> FfiResult<Arc<Mutex<Document>>> {
    if handle & HANDLE_TAG_DOC != HANDLE_TAG_DOC {
        return Err(FfiFailure::invalid_handle());
    }
    registry_guard()?
        .documents
        .get(&handle)
        .cloned()
        .ok_or_else(FfiFailure::invalid_handle)
}

fn get_searcher(handle: SessionHandle) -> FfiResult<Arc<Searcher>> {
    if handle & HANDLE_TAG_SEARCH != HANDLE_TAG_SEARCH {
        return Err(FfiFailure::invalid_handle());
    }
    registry_guard()?
        .searches
        .get(&handle)
        .cloned()
        .ok_or_else(FfiFailure::invalid_handle)
}

fn with_bytes<T>(
    pointer: *const u8,
    len: usize,
    operation: impl FnOnce(&[u8]) -> FfiResult<T>,
) -> FfiResult<T> {
    if len == 0 {
        return operation(&[]);
    }
    if pointer.is_null() {
        return Err(FfiFailure::invalid_argument("字节指针为空"));
    }
    // SAFETY: 调用方保证非空指针指向至少 `len` 个可读字节，且覆盖整个调用周期。
    let bytes = unsafe { slice::from_raw_parts(pointer, len) };
    operation(bytes)
}

fn with_text<T>(
    pointer: *const u8,
    len: usize,
    operation: impl FnOnce(&str) -> FfiResult<T>,
) -> FfiResult<T> {
    with_bytes(pointer, len, |bytes| {
        let text = str::from_utf8(bytes).map_err(|_| TekalError::InvalidUtf8)?;
        operation(text)
    })
}

fn path_from_c_str(pointer: *const c_char) -> FfiResult<PathBuf> {
    if pointer.is_null() {
        return Err(FfiFailure::invalid_argument("路径指针为空"));
    }
    // SAFETY: 调用方保证指针指向当前调用周期内有效的 NUL 结尾路径字符串。
    let path = unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .map_err(|_| TekalError::InvalidUtf8)?;
    Ok(PathBuf::from(path))
}

fn write_usize(pointer: *mut usize, value: usize) -> FfiResult<()> {
    if pointer.is_null() {
        return Err(FfiFailure::invalid_argument("输出指针为空"));
    }
    // SAFETY: 已检查非空；调用方保证指针指向一个可写 `usize`。
    unsafe { pointer.write(value) };
    Ok(())
}

fn write_u64(pointer: *mut u64, value: u64) -> FfiResult<()> {
    if pointer.is_null() {
        return Err(FfiFailure::invalid_argument("输出指针为空"));
    }
    // SAFETY: 已检查非空；调用方保证指针指向一个可写 `u64`。
    unsafe { pointer.write(value) };
    Ok(())
}

fn write_u32(pointer: *mut u32, value: u32) -> FfiResult<()> {
    if pointer.is_null() {
        return Err(FfiFailure::invalid_argument("输出指针为空"));
    }
    // SAFETY: 已检查非空；调用方保证指针指向一个可写 `u32`。
    unsafe { pointer.write(value) };
    Ok(())
}

fn allocate_u64_slots(slots: usize) -> FfiResult<Box<[u64]>> {
    let mut storage = Vec::<u64>::new();
    storage
        .try_reserve_exact(slots)
        .map_err(|_| FfiFailure::out_of_memory())?;
    storage.resize(slots, 0);
    Ok(storage.into_boxed_slice())
}

fn bytes_to_ffi(bytes: Vec<u8>) -> FfiResult<*mut u8> {
    if bytes.is_empty() {
        return Ok(std::ptr::null_mut());
    }
    let slots = bytes.len().div_ceil(size_of::<u64>());
    let mut storage = allocate_u64_slots(slots)?;
    // SAFETY: `storage` 至少包含 `bytes.len()` 个字节，且目标区间不与来源重叠。
    let destination =
        unsafe { slice::from_raw_parts_mut(storage.as_mut_ptr().cast::<u8>(), bytes.len()) };
    destination.copy_from_slice(&bytes);
    let pointer = storage.as_mut_ptr().cast::<u8>();
    let _ = Box::into_raw(storage);
    Ok(pointer)
}

fn u64_values_to_ffi(values: Vec<u64>) -> *mut u64 {
    if values.is_empty() {
        return std::ptr::null_mut();
    }
    let mut storage = values.into_boxed_slice();
    let pointer = storage.as_mut_ptr();
    let _ = Box::into_raw(storage);
    pointer
}

fn free_u64_buffer(pointer: *mut u64, slots: usize) {
    if pointer.is_null() || slots == 0 {
        return;
    }
    // SAFETY: 指针必须来自本 crate 的 `u64` 缓冲区，且 `slots` 与分配时一致。
    let storage = std::ptr::slice_from_raw_parts_mut(pointer, slots);
    // SAFETY: 上述切片描述完整覆盖原分配，转换后由 `Box` 恰好释放一次。
    let storage = unsafe { Box::from_raw(storage) };
    drop(storage);
}

fn document_from_bytes(bytes: Vec<u8>) -> FfiResult<Document> {
    let detection = detect(&bytes);
    let text = decode(&bytes, detection.encoding)?;
    let eol = Eol::detect(text.as_bytes());
    Document::from_bytes(text.into_bytes(), Encoding::Utf8, eol).map_err(Into::into)
}

fn doc_open_impl(path: *const c_char) -> FfiResult<DocHandle> {
    let path = path_from_c_str(path)?;
    let bytes = fs::read(path)?;
    insert_document(document_from_bytes(bytes)?)
}

fn doc_open_bytes_impl(pointer: *const u8, len: usize) -> FfiResult<DocHandle> {
    with_bytes(pointer, len, |bytes| {
        insert_document(document_from_bytes(bytes.to_vec())?)
    })
}

fn doc_close_impl(handle: DocHandle) -> FfiResult<()> {
    if handle & HANDLE_TAG_DOC != HANDLE_TAG_DOC {
        return Err(FfiFailure::invalid_handle());
    }
    let mut registry = registry_guard()?;
    registry
        .documents
        .remove(&handle)
        .map(|_| ())
        .ok_or_else(FfiFailure::invalid_handle)
}

fn doc_is_dirty_impl(handle: DocHandle) -> FfiResult<bool> {
    let document = get_document(handle)?;
    let document = document_guard(&document)?;
    Ok(document.is_dirty())
}

fn doc_line_count_impl(handle: DocHandle) -> FfiResult<u64> {
    let document = get_document(handle)?;
    let document = document_guard(&document)?;
    Ok(document.line_count())
}

fn doc_line_text_impl(handle: DocHandle, line: u32, out_len: *mut usize) -> FfiResult<*mut u8> {
    write_usize(out_len, 0)?;
    let document = get_document(handle)?;
    let bytes = document_guard(&document)?.line_text(line)?;
    let text = String::from_utf8(bytes).map_err(|_| TekalError::InvalidUtf8)?;
    let len = text.len();
    let pointer = bytes_to_ffi(text.into_bytes())?;
    write_usize(out_len, len)?;
    Ok(pointer)
}

fn doc_line_span_impl(
    handle: DocHandle,
    line: u32,
    out_start: *mut u64,
    out_end: *mut u64,
) -> FfiResult<()> {
    if out_start.is_null() || out_end.is_null() {
        return Err(FfiFailure::invalid_argument("输出指针为空"));
    }
    let document = get_document(handle)?;
    let span = document_guard(&document)?.line_index().line_span(line)?;
    write_u64(out_start, span.start)?;
    write_u64(out_end, span.end)
}

fn doc_insert_impl(handle: DocHandle, at: u64, text: *const u8, len: usize) -> FfiResult<()> {
    let document = get_document(handle)?;
    with_text(text, len, |text| {
        document_guard(&document)?.insert(at, text)?;
        Ok(())
    })
}

fn doc_delete_impl(handle: DocHandle, start: u64, end: u64) -> FfiResult<()> {
    let document = get_document(handle)?;
    document_guard(&document)?.delete(start..end)?;
    Ok(())
}

fn doc_undo_impl(handle: DocHandle) -> FfiResult<()> {
    let document = get_document(handle)?;
    let _ = document_guard(&document)?.undo();
    Ok(())
}

fn doc_redo_impl(handle: DocHandle) -> FfiResult<()> {
    let document = get_document(handle)?;
    let _ = document_guard(&document)?.redo();
    Ok(())
}

fn encoding_from_i32(value: i32) -> FfiResult<Encoding> {
    match value {
        TEKAL_ENCODING_UTF8 => Ok(Encoding::Utf8),
        TEKAL_ENCODING_UTF8_BOM => Ok(Encoding::Utf8Bom),
        TEKAL_ENCODING_UTF16_LE => Ok(Encoding::Utf16Le),
        TEKAL_ENCODING_UTF16_LE_BOM => Ok(Encoding::Utf16LeBom),
        TEKAL_ENCODING_UTF16_BE => Ok(Encoding::Utf16Be),
        TEKAL_ENCODING_UTF16_BE_BOM => Ok(Encoding::Utf16BeBom),
        TEKAL_ENCODING_UTF7 => Ok(Encoding::Utf7),
        TEKAL_ENCODING_SHIFT_JIS => Ok(Encoding::ShiftJis),
        TEKAL_ENCODING_EUC_JP => Ok(Encoding::EucJp),
        TEKAL_ENCODING_GBK => Ok(Encoding::Gbk),
        TEKAL_ENCODING_BIG5 => Ok(Encoding::Big5),
        TEKAL_ENCODING_LATIN1 => Ok(Encoding::Latin1),
        TEKAL_ENCODING_SYSTEM_DEFAULT => Ok(Encoding::SystemDefault),
        _ => Err(FfiFailure::new(TEKAL_ERR_UNSUPPORTED, "未知编码标识")),
    }
}

fn eol_from_i32(value: i32) -> FfiResult<Eol> {
    match value {
        TEKAL_EOL_LF => Ok(Eol::Lf),
        TEKAL_EOL_CR => Ok(Eol::Cr),
        TEKAL_EOL_CRLF => Ok(Eol::CrLf),
        _ => Err(FfiFailure::new(TEKAL_ERR_UNSUPPORTED, "未知换行标识")),
    }
}

fn match_mode_from_i32(value: i32) -> FfiResult<MatchMode> {
    match value {
        TEKAL_SEARCH_LITERAL => Ok(MatchMode::Literal),
        TEKAL_SEARCH_REGEX => Ok(MatchMode::Regex),
        TEKAL_SEARCH_ESCAPE_SEQUENCE => Ok(MatchMode::EscapeSequence),
        TEKAL_SEARCH_NUMBER_RANGE => Ok(MatchMode::NumberRange),
        TEKAL_SEARCH_FUZZY => Ok(MatchMode::Fuzzy),
        _ => Err(FfiFailure::new(TEKAL_ERR_UNSUPPORTED, "未知搜索模式")),
    }
}

fn normalize_eol(text: &str, eol: Eol) -> String {
    let mut output = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                push_eol(&mut output, eol);
            }
            '\n' => push_eol(&mut output, eol),
            other => output.push(other),
        }
    }
    output
}

fn push_eol(output: &mut String, eol: Eol) {
    match eol {
        Eol::Lf => output.push('\n'),
        Eol::Cr => output.push('\r'),
        Eol::CrLf => output.push_str("\r\n"),
    }
}

/// 在目标同目录创建唯一临时文件，避免跨文件系统 rename。
fn create_temp_file(target: &Path) -> io::Result<(PathBuf, fs::File)> {
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "保存路径缺少文件名"))?;

    for _ in 0..128 {
        let sequence = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
        let temp_path = parent.join(format!(
            ".{}.{}.{}.tmp",
            file_name.to_string_lossy(),
            std::process::id(),
            sequence
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => return Ok((temp_path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "无法创建唯一的保存临时文件",
    ))
}

/// 原子写入：同目录临时文件 → flush/fsync → close → rename。
///
/// Unix 上 rename 原子替换目标；Windows 上目标被占用或只读时 rename 会失败，
/// 此时原文件保持不变。任何一步失败都清理临时文件并返回错误。
fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temp_path, mut file) = create_temp_file(path)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

fn doc_save_impl(
    handle: DocHandle,
    path: *const c_char,
    encoding: i32,
    bom: i32,
    eol: i32,
) -> FfiResult<()> {
    let path = path_from_c_str(path)?;
    let encoding = encoding_from_i32(encoding)?;
    let eol = eol_from_i32(eol)?;
    let document = get_document(handle)?;
    let mut document = document_guard(&document)?;
    let text = document.text()?;
    let normalized = normalize_eol(&text, eol);
    let encoded = encode(&normalized, encoding.without_bom())?;
    let encoded = with_bom(encoded, encoding, bom != 0);
    atomic_write(&path, &encoded)?;
    document.set_dirty(false);
    Ok(())
}

fn doc_position_impl(
    handle: DocHandle,
    offset: u64,
    out_line: *mut u32,
    out_column: *mut u32,
) -> FfiResult<()> {
    if out_line.is_null() || out_column.is_null() {
        return Err(FfiFailure::invalid_argument("输出指针为空"));
    }
    let document = get_document(handle)?;
    let position = document_guard(&document)?.position(offset)?;
    write_u32(out_line, position.line)?;
    write_u32(out_column, position.column)
}

fn doc_offset_impl(
    handle: DocHandle,
    line: u32,
    column: u32,
    out_offset: *mut u64,
) -> FfiResult<()> {
    let document = get_document(handle)?;
    let offset = document_guard(&document)?.offset(Position::new(line, column))?;
    write_u64(out_offset, offset)
}

fn search_new_impl(
    pattern: *const u8,
    len: usize,
    mode: i32,
    options_json: *const u8,
    options_len: usize,
) -> FfiResult<SessionHandle> {
    let mode = match_mode_from_i32(mode)?;
    with_text(pattern, len, |pattern| {
        let options = with_bytes(options_json, options_len, |bytes| {
            if bytes.is_empty() {
                return Ok(MatchOptions::default());
            }
            let options: FfiMatchOptions = serde_json::from_slice(bytes)?;
            Ok(MatchOptions::from(options))
        })?;
        insert_searcher(Searcher::new(pattern, mode, options)?)
    })
}

fn search_find_all_impl(
    handle: SessionHandle,
    document_handle: DocHandle,
    out_count: *mut usize,
) -> FfiResult<*mut u64> {
    write_usize(out_count, 0)?;
    let searcher = get_searcher(handle)?;
    let document = get_document(document_handle)?;
    let document = document_guard(&document)?;
    let bytes = document.bytes();
    let spans = searcher.find_all(&bytes, 0..bytes.len() as u64)?;
    let count = spans
        .len()
        .checked_mul(2)
        .ok_or_else(FfiFailure::out_of_memory)?;
    let mut offsets = Vec::<u64>::new();
    offsets
        .try_reserve_exact(count)
        .map_err(|_| FfiFailure::out_of_memory())?;
    for span in spans {
        offsets.push(span.start);
        offsets.push(span.end);
    }
    let pointer = u64_values_to_ffi(offsets);
    write_usize(out_count, count)?;
    Ok(pointer)
}

fn search_close_impl(handle: SessionHandle) -> FfiResult<()> {
    if handle & HANDLE_TAG_SEARCH != HANDLE_TAG_SEARCH {
        return Err(FfiFailure::invalid_handle());
    }
    let mut registry = registry_guard()?;
    registry
        .searches
        .remove(&handle)
        .map(|_| ())
        .ok_or_else(FfiFailure::invalid_handle)
}

/// 打开 UTF-8 路径指向的文件；失败返回零并通过 `tekal_last_error` 报告。
#[no_mangle]
pub extern "C" fn tekal_doc_open(path: *const c_char) -> DocHandle {
    finish(ffi_call(|| doc_open_impl(path)), 0)
}

/// 打开字节内容；输入编码由编码层检测。失败返回零。
#[no_mangle]
pub extern "C" fn tekal_doc_open_bytes(pointer: *const u8, len: usize) -> DocHandle {
    finish(ffi_call(|| doc_open_bytes_impl(pointer, len)), 0)
}

/// 关闭文档；重复关闭或无效句柄通过 `tekal_last_error` 报告。
#[no_mangle]
pub extern "C" fn tekal_doc_close(handle: DocHandle) {
    if let Err(failure) = ffi_call(|| doc_close_impl(handle)) {
        set_last_error(failure.message);
    }
}

/// 返回文档是否脏；无效句柄返回零并设置最近错误。
#[no_mangle]
pub extern "C" fn tekal_doc_is_dirty(handle: DocHandle) -> i32 {
    i32::from(finish(ffi_call(|| doc_is_dirty_impl(handle)), false))
}

/// 返回文档行数；无效句柄返回零并设置最近错误。
#[no_mangle]
pub extern "C" fn tekal_doc_line_count(handle: DocHandle) -> u64 {
    finish(ffi_call(|| doc_line_count_impl(handle)), 0)
}

/// 返回指定行的 UTF-8 内容（不含行尾符）；缓冲区需用 `tekal_string_free` 释放。
#[no_mangle]
pub extern "C" fn tekal_doc_line_text(
    handle: DocHandle,
    line: u32,
    out_len: *mut usize,
) -> *mut u8 {
    finish(
        ffi_call(|| doc_line_text_impl(handle, line, out_len)),
        std::ptr::null_mut(),
    )
}

/// 返回指定行含行尾符的字节区间 `[start, end)`。
#[no_mangle]
pub extern "C" fn tekal_doc_line_span(
    handle: DocHandle,
    line: u32,
    out_start: *mut u64,
    out_end: *mut u64,
) -> i32 {
    finish_status(ffi_call(|| {
        doc_line_span_impl(handle, line, out_start, out_end)
    }))
}

/// 在字节偏移 `at` 处插入 UTF-8 文本，并记录撤消。
#[no_mangle]
pub extern "C" fn tekal_doc_insert(handle: DocHandle, at: u64, text: *const u8, len: usize) -> i32 {
    finish_status(ffi_call(|| doc_insert_impl(handle, at, text, len)))
}

/// 删除半开字节区间 `[start, end)`，并记录撤消。
#[no_mangle]
pub extern "C" fn tekal_doc_delete(handle: DocHandle, start: u64, end: u64) -> i32 {
    finish_status(ffi_call(|| doc_delete_impl(handle, start, end)))
}

/// 撤消一步；没有可撤消记录时为空操作。
#[no_mangle]
pub extern "C" fn tekal_doc_undo(handle: DocHandle) -> i32 {
    finish_status(ffi_call(|| doc_undo_impl(handle)))
}

/// 重做一步；没有可重做记录时为空操作。
#[no_mangle]
pub extern "C" fn tekal_doc_redo(handle: DocHandle) -> i32 {
    finish_status(ffi_call(|| doc_redo_impl(handle)))
}

/// 保存文档；按 `eol` 统一换行，按 `encoding` 编码，并独立控制是否写入 BOM。
#[no_mangle]
pub extern "C" fn tekal_doc_save(
    handle: DocHandle,
    path: *const c_char,
    encoding: i32,
    bom: i32,
    eol: i32,
) -> i32 {
    finish_status(ffi_call(|| doc_save_impl(handle, path, encoding, bom, eol)))
}

/// 将字节偏移转换为零起始行号与 UTF-16 列号。
#[no_mangle]
pub extern "C" fn tekal_doc_position(
    handle: DocHandle,
    offset: u64,
    out_line: *mut u32,
    out_column: *mut u32,
) -> i32 {
    finish_status(ffi_call(|| {
        doc_position_impl(handle, offset, out_line, out_column)
    }))
}

/// 将零起始行号与 UTF-16 列号转换为字节偏移。
#[no_mangle]
pub extern "C" fn tekal_doc_offset(
    handle: DocHandle,
    line: u32,
    column: u32,
    out_offset: *mut u64,
) -> i32 {
    finish_status(ffi_call(|| {
        doc_offset_impl(handle, line, column, out_offset)
    }))
}

/// 释放本 crate 返回的字节缓冲区；`len` 必须为释放请求时使用的字节长度。
#[no_mangle]
pub extern "C" fn tekal_string_free(pointer: *mut u8, len: usize) {
    if pointer.is_null() || len == 0 {
        return;
    }
    let slots = len.div_ceil(size_of::<u64>());
    // SAFETY: 调用方必须恰好释放一次本 crate 返回的缓冲区，并传入原始字节长度。
    free_u64_buffer(pointer.cast::<u64>(), slots);
}

/// 返回最近一次错误的 UTF-8 文本；缓冲区需用 `tekal_string_free` 释放。
#[no_mangle]
pub extern "C" fn tekal_last_error(out_len: *mut usize) -> *mut u8 {
    if out_len.is_null() {
        return std::ptr::null_mut();
    }
    let bytes = last_error_bytes();
    let len = bytes.len();
    match bytes_to_ffi(bytes) {
        Ok(pointer) => match write_usize(out_len, len) {
            Ok(()) => pointer,
            Err(failure) => {
                tekal_string_free(pointer, len);
                set_last_error(failure.message);
                std::ptr::null_mut()
            }
        },
        Err(failure) => {
            set_last_error(failure.message);
            let _ = write_usize(out_len, 0);
            std::ptr::null_mut()
        }
    }
}

/// 创建搜索会话；`mode` 使用 `TEKAL_SEARCH_*`，选项为 JSON 对象或空字节。
#[no_mangle]
pub extern "C" fn tekal_search_new(
    pattern: *const u8,
    len: usize,
    mode: i32,
    options_json: *const u8,
    options_len: usize,
) -> SessionHandle {
    finish(
        ffi_call(|| search_new_impl(pattern, len, mode, options_json, options_len)),
        0,
    )
}

/// 在文档中查找全部匹配；返回成对的 `u64` 偏移，`out_count` 为元素个数。
#[no_mangle]
pub extern "C" fn tekal_search_find_all(
    handle: SessionHandle,
    document: DocHandle,
    out_count: *mut usize,
) -> *mut u64 {
    finish(
        ffi_call(|| search_find_all_impl(handle, document, out_count)),
        std::ptr::null_mut(),
    )
}

/// 关闭搜索会话；重复关闭或无效句柄通过 `tekal_last_error` 报告。
#[no_mangle]
pub extern "C" fn tekal_search_close(handle: SessionHandle) {
    if let Err(failure) = ffi_call(|| search_close_impl(handle)) {
        set_last_error(failure.message);
    }
}

#[cfg(test)]
mod tests {
    use super::{ffi_call, FfiMatchOptions, FfiResult, MatchOptions, TEKAL_ERR_UNSUPPORTED};

    #[test]
    fn ffi_call_converts_panic_into_an_error() {
        let result = ffi_call(|| -> FfiResult<()> { panic!("测试 panic") });
        let failure = result.expect_err("panic 必须转换为错误");
        assert_eq!(failure.code, TEKAL_ERR_UNSUPPORTED);
        assert!(failure.message.contains("panic"));
    }

    #[test]
    fn ffi_match_options_preserve_optional_number_bounds() {
        let cases = [
            ("{}", None, None),
            (r#"{"number_min":null,"number_max":null}"#, None, None),
            (r#"{"number_min":0,"number_max":0}"#, Some(0), Some(0)),
            (r#"{"number_min":-10,"number_max":-1}"#, Some(-10), Some(-1)),
            (
                r#"{"number_min":-9223372036854775808,"number_max":9223372036854775807}"#,
                Some(i64::MIN),
                Some(i64::MAX),
            ),
            (r#"{"number_min":0}"#, Some(0), None),
        ];

        for (json, expected_min, expected_max) in cases {
            let ffi_options: FfiMatchOptions =
                serde_json::from_str(json).expect("测试 JSON 必须可反序列化");
            let options = MatchOptions::from(ffi_options);
            assert_eq!(options.number_min, expected_min, "JSON: {json}");
            assert_eq!(options.number_max, expected_max, "JSON: {json}");
        }
    }
}
